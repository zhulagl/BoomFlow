use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;

use crate::error::CommandResult;
use crate::lcsc::client;

use super::fields;
use super::models::{
    CisClassificationRow, CisColumnMeta, CisDatasheetArchiveResult, CisDatasheetPlan,
};

pub const DATASHEET_COLUMN: &str = "规格书";
pub const DATASHEET_ROOT_FIELD: &str = r"\硬件\器件资料库";
pub const STATUS_ARCHIVED: &str = "archived";
pub const STATUS_REUSED: &str = "reused";
pub const STATUS_MANUAL_KEPT: &str = "manual_kept";
pub const STATUS_READY: &str = "ready";
pub const STATUS_MISSING_NAS_DIR: &str = "missing_nas_dir";
pub const STATUS_MISSING_IDENTITY: &str = "missing_identity";
pub const STATUS_PATH_TOO_LONG: &str = "path_too_long";
pub const STATUS_INVALID_PATH: &str = "invalid_path";
pub const STATUS_NO_CHANNEL: &str = "no_channel";
pub const STATUS_DOWNLOAD_FAILED: &str = "download_failed";
pub const STATUS_ARCHIVE_FAILED: &str = "archive_failed";
pub const STATUS_NAS_UNAVAILABLE: &str = "nas_unavailable";

#[derive(Debug, Clone)]
pub struct DatasheetWorkItem {
    pub row_index: usize,
    pub lcsc_code: String,
    pub relative_path: String,
}

#[derive(Debug, Clone)]
pub struct DatasheetArchiveOutcome {
    pub status: String,
    pub field_value: Option<String>,
    pub message: String,
    pub detail: Option<String>,
    pub target_path: Option<String>,
}

impl DatasheetArchiveOutcome {
    pub fn failure(status: &str, message: impl Into<String>, detail: Option<String>) -> Self {
        Self {
            status: status.to_string(),
            field_value: None,
            message: message.into(),
            detail,
            target_path: None,
        }
    }
}

pub trait DatasheetArchiver {
    fn archive(&self, item: &DatasheetWorkItem) -> DatasheetArchiveOutcome;
    fn cleanup(&self) {}
}

pub fn datasheet_column(columns: &[CisColumnMeta]) -> Option<&CisColumnMeta> {
    columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case(DATASHEET_COLUMN))
}

fn is_windows_reserved_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim();
    let upper = stem.to_ascii_uppercase();
    if matches!(upper.as_str(), "CON" | "PRN" | "AUX" | "NUL") {
        return true;
    }
    let bytes = upper.as_bytes();
    bytes.len() == 4
        && (bytes.starts_with(b"COM") || bytes.starts_with(b"LPT"))
        && bytes[3].is_ascii_digit()
}

pub fn sanitize_path_segment(value: &str) -> String {
    let mapped: String = value
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_control()
                || matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
            {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let trimmed = mapped.trim_end_matches([' ', '.']);
    if trimmed.is_empty() || trimmed.chars().all(|ch| ch == '.') {
        return String::new();
    }
    if is_windows_reserved_name(trimmed) {
        format!("_{trimmed}")
    } else {
        trimmed.to_string()
    }
}

fn sanitize_nas_segments(nas_dir: &str) -> Option<Vec<String>> {
    let normalized = nas_dir.trim().replace('/', "\\");
    let trimmed = normalized.trim_matches('\\');
    if trimmed.is_empty() {
        return None;
    }
    let mut segments = Vec::new();
    for segment in trimmed.split('\\') {
        let clean = sanitize_path_segment(segment);
        if clean.is_empty() {
            return None;
        }
        segments.push(clean);
    }
    Some(segments)
}

pub fn is_valid_lcsc_code(raw: &str) -> bool {
    let trimmed = raw.trim();
    let Some(rest) = trimmed
        .strip_prefix('C')
        .or_else(|| trimmed.strip_prefix('c'))
    else {
        return false;
    };
    !rest.is_empty() && rest.len() <= 12 && rest.bytes().all(|byte| byte.is_ascii_digit())
}

pub fn build_relative_path(nas_dir: &str, manufacturer: &str, mpn: &str) -> Option<String> {
    let nas = sanitize_nas_segments(nas_dir)?.join("\\");
    let manufacturer = sanitize_path_segment(manufacturer);
    let mpn = sanitize_path_segment(mpn);
    if manufacturer.is_empty() || mpn.is_empty() {
        return None;
    }
    Some(format!(
        r"{DATASHEET_ROOT_FIELD}\{nas}\{manufacturer}\{mpn}\{mpn}.pdf"
    ))
}

pub fn build_archive_path(nas_root: &str, relative_path: &str) -> PathBuf {
    let root = nas_root.trim().trim_end_matches(['\\', '/']);
    let relative = relative_path.trim().trim_start_matches(['\\', '/']);
    if root.is_empty() {
        return PathBuf::from(relative);
    }
    Path::new(root).join(relative)
}

fn explicit_text(
    explicit: &BTreeMap<String, Option<String>>,
    name: &str,
) -> Option<String> {
    let raw = explicit
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .and_then(|(_, value)| value.as_deref())?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || fields::is_required_placeholder(trimmed) {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn is_blank_or_default(raw: Option<&Option<String>>, default: Option<&str>) -> bool {
    match raw {
        Some(Some(value)) => {
            let trimmed = value.trim();
            if trimmed.is_empty() || fields::is_required_placeholder(trimmed) {
                return true;
            }
            default.is_some_and(|default| default.trim() == trimmed)
        }
        _ => true,
    }
}

/// Plans the datasheet field without touching the network or NAS.
/// `manual_kept` preserves a value the user supplied explicitly; otherwise
/// the returned relative path is the commit-time archive target.
pub fn plan_for_fields(
    columns: &[CisColumnMeta],
    classification: &CisClassificationRow,
    explicit: &BTreeMap<String, Option<String>>,
    charset: &str,
) -> Option<CisDatasheetPlan> {
    let column = datasheet_column(columns)?;
    let max_length = column.max_length.or(Some(255));
    let default = column.default_value.as_deref();
    let raw_current = explicit
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(&column.name))
        .map(|(_, value)| value.clone());
    if !is_blank_or_default(raw_current.as_ref(), default) {
        let current = raw_current
            .and_then(|value| value)
            .map(|value| value.trim().to_string())
            .unwrap_or_default();
        let length = current.chars().count();
        return Some(CisDatasheetPlan {
            status: STATUS_MANUAL_KEPT.to_string(),
            field_value: Some(current),
            message: "已保留人工填写的规格书路径；提交时不会下载或覆盖。".to_string(),
            length: Some(length),
            max_length,
        });
    }

    let nas_dir = classification
        .nas_dir
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let Some(nas_dir) = nas_dir else {
        return Some(CisDatasheetPlan {
            status: STATUS_MISSING_NAS_DIR.to_string(),
            field_value: None,
            message: "该分类未配置 NAS 目录，无法自动归档规格书，请人工填写（不阻断保存）。"
                .to_string(),
            length: None,
            max_length,
        });
    };
    let manufacturer = explicit_text(explicit, "厂家");
    let mpn = explicit_text(explicit, "原厂料号");
    let (Some(manufacturer), Some(mpn)) = (manufacturer, mpn) else {
        return Some(CisDatasheetPlan {
            status: STATUS_MISSING_IDENTITY.to_string(),
            field_value: None,
            message: "缺少有效的厂家或原厂料号，无法构造规格书路径，请人工填写（不阻断保存）。"
                .to_string(),
            length: None,
            max_length,
        });
    };
    let Some(path) = build_relative_path(nas_dir, &manufacturer, &mpn) else {
        return Some(CisDatasheetPlan {
            status: STATUS_MISSING_IDENTITY.to_string(),
            field_value: None,
            message: "厂家或原厂料号无法规范化为 Windows 路径片段，请人工填写规格书。"
                .to_string(),
            length: None,
            max_length,
        });
    };
    let length = path.chars().count();
    if let Some(max_length) = max_length {
        if length > max_length as usize {
            return Some(CisDatasheetPlan {
                status: STATUS_PATH_TOO_LONG.to_string(),
                field_value: None,
                message: format!(
                    "规格书路径 {length} 字符，超过列上限 {max_length} 字符，请人工简化规格书路径（不自动截断，不阻断保存）。"
                ),
                length: Some(length),
                max_length: Some(max_length),
            });
        }
    }
    if let Err(err) = fields::validate_column_value(column, &path, charset) {
        return Some(CisDatasheetPlan {
            status: STATUS_INVALID_PATH.to_string(),
            field_value: None,
            message: format!(
                "规格书路径未通过列校验，请人工填写（不阻断保存）：{}",
                err.message
            ),
            length: Some(length),
            max_length,
        });
    }
    Some(CisDatasheetPlan {
        status: STATUS_READY.to_string(),
        field_value: Some(path),
        message: "提交时将下载/归档规格书，并在归档成功后写入该相对路径（预览阶段不下载）。"
            .to_string(),
        length: Some(length),
        max_length,
    })
}

pub fn is_valid_pdf_file(path: &Path) -> bool {
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    let mut header = [0u8; 5];
    file.read_exact(&mut header).is_ok() && &header == b"%PDF-"
}

/// Archives a pre-planned relative path using a testable download callback.
/// A valid existing target PDF is reused and never overwritten.
pub fn archive_relative_with<F>(
    relative_path: &str,
    lcsc_code: &str,
    datasheet_url: &str,
    nas_root: &Path,
    temp_file: &Path,
    download: F,
) -> DatasheetArchiveOutcome
where
    F: FnOnce(&Path, &str, &str) -> CommandResult<PathBuf>,
{
    if !nas_root.is_dir() {
        return DatasheetArchiveOutcome::failure(
            STATUS_NAS_UNAVAILABLE,
            "NAS 根目录不存在或不可达，未能归档规格书，请人工补充规格书（不阻断保存）。",
            Some(nas_root.to_string_lossy().to_string()),
        );
    }
    let target = build_archive_path(&nas_root.to_string_lossy(), relative_path);
    if target.exists() {
        if target.is_file() && is_valid_pdf_file(&target) {
            return DatasheetArchiveOutcome {
                status: STATUS_REUSED.to_string(),
                field_value: Some(relative_path.to_string()),
                message: "目标位置已有有效的原厂料号 PDF，已直接复用（未重复下载、未覆盖）。"
                    .to_string(),
                detail: None,
                target_path: Some(target.to_string_lossy().to_string()),
            };
        }
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "目标位置存在同名文件但不是有效 PDF，未覆盖，请人工确认并补充规格书。",
            Some(target.to_string_lossy().to_string()),
        );
    }

    let lcsc_code = lcsc_code.trim();
    let datasheet_url = datasheet_url.trim();
    if !is_valid_lcsc_code(lcsc_code) || datasheet_url.is_empty() {
        return DatasheetArchiveOutcome::failure(
            STATUS_NO_CHANNEL,
            "缺少有效的立创料号（C+数字）或规格书下载链接，无法自动下载，请人工补充规格书（不阻断保存）。",
            None,
        );
    }

    if let Some(parent) = temp_file.parent() {
        if let Err(err) = fs::create_dir_all(parent) {
            return DatasheetArchiveOutcome::failure(
                STATUS_DOWNLOAD_FAILED,
                "无法创建本地规格书临时目录，请人工补充规格书（不阻断保存）。",
                Some(err.to_string()),
            );
        }
    }
    if temp_file.exists() {
        let _ = fs::remove_file(temp_file);
    }
    match download(temp_file, lcsc_code, datasheet_url) {
        Ok(downloaded) => {
            if !is_valid_pdf_file(&downloaded) {
                return DatasheetArchiveOutcome::failure(
                    STATUS_DOWNLOAD_FAILED,
                    "下载内容不是有效 PDF（缺少 %PDF 文件头），请人工补充规格书。",
                    Some(downloaded.to_string_lossy().to_string()),
                );
            }
        }
        Err(err) => {
            let status = if err.code == "LCSC_NO_DATASHEET" {
                STATUS_NO_CHANNEL
            } else {
                STATUS_DOWNLOAD_FAILED
            };
            let message = if status == STATUS_NO_CHANNEL {
                "没有可用的立创规格书下载链接，请人工补充规格书（不阻断保存）。".to_string()
            } else {
                format!("规格书下载失败，请人工补充规格书（不阻断保存）：{}", err.message)
            };
            let detail = if err.detail.trim().is_empty() {
                Some(err.code)
            } else {
                Some(format!("{}: {}", err.code, err.detail))
            };
            return DatasheetArchiveOutcome::failure(status, message, detail);
        }
    }

    if let Some(parent) = target.parent() {
        if let Err(err) = fs::create_dir_all(parent) {
            return DatasheetArchiveOutcome::failure(
                STATUS_ARCHIVE_FAILED,
                "无法创建 NAS 归档目录，请人工补充规格书（不阻断保存）。",
                Some(err.to_string()),
            );
        }
    }
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("datasheet.pdf");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging = target.with_file_name(format!(
        ".{file_name}.part-{}-{nonce}.tmp",
        std::process::id()
    ));
    if let Err(err) = fs::copy(temp_file, &staging) {
        let _ = fs::remove_file(&staging);
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "复制规格书到 NAS 归档临时文件失败，请人工补充规格书（不阻断保存）。",
            Some(err.to_string()),
        );
    }
    if !is_valid_pdf_file(&staging) {
        let _ = fs::remove_file(&staging);
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "归档临时文件校验失败（不是有效 PDF），已清理临时文件，请人工补充规格书。",
            Some(staging.to_string_lossy().to_string()),
        );
    }
    if let Err(err) = fs::rename(&staging, &target) {
        let _ = fs::remove_file(&staging);
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "归档临时文件重命名到 NAS 目标位置失败，已清理临时文件，请人工补充规格书（不阻断保存）。",
            Some(err.to_string()),
        );
    }
    DatasheetArchiveOutcome {
        status: STATUS_ARCHIVED.to_string(),
        field_value: Some(relative_path.to_string()),
        message: "规格书已下载到本地临时区、校验为有效 PDF 并归档到 NAS。".to_string(),
        detail: None,
        target_path: Some(target.to_string_lossy().to_string()),
    }
}

fn relative_path_is_safe(relative_path: &str) -> bool {
    let trimmed = relative_path.trim();
    if trimmed.is_empty()
        || trimmed.contains(':')
        || trimmed.starts_with('/')
        || trimmed.starts_with('\\')
        || trimmed.starts_with('~')
    {
        return false;
    }
    let normalized = trimmed.replace('/', "\\");
    let parts: Vec<&str> = normalized.split('\\').collect();
    parts.iter().all(|part| {
        let clean = sanitize_path_segment(part);
        !part.is_empty() && clean == *part && *part != "." && *part != ".."
    })
}

/// Archives a PDF that was already downloaded and validated in the local
/// staging area. Never overwrites an invalid target and never deletes
/// unrelated files.
pub fn archive_prepared_pdf(
    relative_path: &str,
    staged_pdf: &Path,
    nas_root: &Path,
) -> DatasheetArchiveOutcome {
    if !relative_path_is_safe(relative_path) {
        return DatasheetArchiveOutcome::failure(
            STATUS_INVALID_PATH,
            "规格书归档相对路径不合法，未执行归档。",
            Some(relative_path.to_string()),
        );
    }
    if !staged_pdf.is_file() || !is_valid_pdf_file(staged_pdf) {
        return DatasheetArchiveOutcome::failure(
            STATUS_DOWNLOAD_FAILED,
            "暂存规格书不是有效 PDF（缺少 %PDF 文件头），未执行归档。",
            Some(staged_pdf.to_string_lossy().to_string()),
        );
    }
    if !nas_root.is_dir() {
        return DatasheetArchiveOutcome::failure(
            STATUS_NAS_UNAVAILABLE,
            "NAS 根目录不存在或不可达，未能归档规格书。",
            Some(nas_root.to_string_lossy().to_string()),
        );
    }
    let target = build_archive_path(&nas_root.to_string_lossy(), relative_path);
    if target.exists() {
        if target.is_file() && is_valid_pdf_file(&target) {
            return DatasheetArchiveOutcome {
                status: STATUS_REUSED.to_string(),
                field_value: Some(relative_path.to_string()),
                message: "目标位置已有有效的原厂料号 PDF，已直接复用（未覆盖）。".to_string(),
                detail: None,
                target_path: Some(target.to_string_lossy().to_string()),
            };
        }
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "目标位置存在同名文件但不是有效 PDF，未覆盖，请人工确认规格书。",
            Some(target.to_string_lossy().to_string()),
        );
    }
    if let Some(parent) = target.parent() {
        if let Err(err) = fs::create_dir_all(parent) {
            return DatasheetArchiveOutcome::failure(
                STATUS_ARCHIVE_FAILED,
                "无法创建 NAS 归档目录，规格书归档失败。",
                Some(err.to_string()),
            );
        }
    }
    let file_name = target
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("datasheet.pdf");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let staging = target.with_file_name(format!(
        ".{file_name}.part-{}-{nonce}.tmp",
        std::process::id()
    ));
    if let Err(err) = fs::copy(staged_pdf, &staging) {
        let _ = fs::remove_file(&staging);
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "复制暂存规格书到 NAS 归档临时文件失败。",
            Some(err.to_string()),
        );
    }
    if !is_valid_pdf_file(&staging) {
        let _ = fs::remove_file(&staging);
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "归档临时文件校验失败（不是有效 PDF），已清理临时文件。",
            Some(staging.to_string_lossy().to_string()),
        );
    }
    if let Err(err) = fs::rename(&staging, &target) {
        let _ = fs::remove_file(&staging);
        return DatasheetArchiveOutcome::failure(
            STATUS_ARCHIVE_FAILED,
            "归档临时文件重命名到 NAS 目标位置失败，已清理临时文件。",
            Some(err.to_string()),
        );
    }
    DatasheetArchiveOutcome {
        status: STATUS_ARCHIVED.to_string(),
        field_value: Some(relative_path.to_string()),
        message: "规格书已从暂存区校验并归档到 NAS。".to_string(),
        detail: None,
        target_path: Some(target.to_string_lossy().to_string()),
    }
}

pub struct RealDatasheetArchiver<'a> {
    app: &'a AppHandle,
    nas_root: String,
    temp_root: PathBuf,
}

impl<'a> RealDatasheetArchiver<'a> {
    pub fn new(app: &'a AppHandle, nas_root: impl Into<String>, temp_root: PathBuf) -> Self {
        Self {
            app,
            nas_root: nas_root.into(),
            temp_root,
        }
    }
}

impl DatasheetArchiver for RealDatasheetArchiver<'_> {
    fn archive(&self, item: &DatasheetWorkItem) -> DatasheetArchiveOutcome {
        let nas_root = Path::new(self.nas_root.trim());
        if !nas_root.is_dir() {
            return DatasheetArchiveOutcome::failure(
                STATUS_NAS_UNAVAILABLE,
                "NAS 根目录不存在或不可达，未能归档规格书，请人工补充规格书（不阻断保存）。",
                Some(self.nas_root.clone()),
            );
        }
        let target = build_archive_path(&self.nas_root, &item.relative_path);
        if target.exists() {
            return if target.is_file() && is_valid_pdf_file(&target) {
                DatasheetArchiveOutcome {
                    status: STATUS_REUSED.to_string(),
                    field_value: Some(item.relative_path.clone()),
                    message:
                        "目标位置已有有效的原厂料号 PDF，已直接复用（未重复下载、未覆盖）。"
                            .to_string(),
                    detail: None,
                    target_path: Some(target.to_string_lossy().to_string()),
                }
            } else {
                DatasheetArchiveOutcome::failure(
                    STATUS_ARCHIVE_FAILED,
                    "目标位置存在同名文件但不是有效 PDF，未覆盖，请人工确认并补充规格书。",
                    Some(target.to_string_lossy().to_string()),
                )
            };
        }

        let code = item.lcsc_code.trim().to_uppercase();
        if !is_valid_lcsc_code(&code) {
            return DatasheetArchiveOutcome::failure(
                STATUS_NO_CHANNEL,
                "缺少有效的立创料号（C+数字），无法获取规格书下载链接，请人工补充规格书（不阻断保存）。",
                (!item.lcsc_code.trim().is_empty()).then(|| item.lcsc_code.trim().to_string()),
            );
        }
        let datasheet_url = match super::autofill::resolve_datasheet_url(self.app, &code) {
            Ok(Some(url)) => url,
            Ok(None) => {
                return DatasheetArchiveOutcome::failure(
                    STATUS_NO_CHANNEL,
                    "未找到该立创料号对应的规格书下载链接，请人工补充规格书（不阻断保存）。",
                    Some(code),
                )
            }
            Err(err) => {
                return DatasheetArchiveOutcome::failure(
                    STATUS_NO_CHANNEL,
                    "解析立创规格书链接失败，请人工补充规格书（不阻断保存）。",
                    Some(err),
                )
            }
        };
        let file_name = item
            .relative_path
            .rsplit(['\\', '/'])
            .next()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("datasheet.pdf");
        let temp_file = self
            .temp_root
            .join(format!("row-{}", item.row_index))
            .join(file_name);
        archive_relative_with(
            &item.relative_path,
            &code,
            &datasheet_url,
            nas_root,
            &temp_file,
            |dest, code, url| client::download_datasheet_pdf_to_path(dest, code, url),
        )
    }

    fn cleanup(&self) {
        let _ = fs::remove_dir_all(&self.temp_root);
    }
}

pub fn blank_field_value(column: &CisColumnMeta) -> Option<String> {
    if column.nullable {
        None
    } else {
        Some(String::new())
    }
}

pub fn result_from_outcome(
    row_index: usize,
    client_id: Option<String>,
    outcome: DatasheetArchiveOutcome,
) -> CisDatasheetArchiveResult {
    CisDatasheetArchiveResult {
        index: row_index,
        client_id,
        status: outcome.status,
        field_value: outcome.field_value,
        message: outcome.message,
        detail: outcome.detail,
        target_path: outcome.target_path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::CommandError;

    fn column(name: &str, max_length: Option<u32>, nullable: bool, default_value: Option<&str>) -> CisColumnMeta {
        CisColumnMeta {
            name: name.to_string(),
            column_type: "varchar(255)".to_string(),
            data_type: "varchar".to_string(),
            max_length,
            nullable,
            default_value: default_value.map(str::to_string),
            extra: String::new(),
            column_key: String::new(),
            enum_values: Vec::new(),
            character_set: Some("gbk".to_string()),
            comment: None,
        }
    }

    fn columns(max_length: Option<u32>, default_value: Option<&str>) -> Vec<CisColumnMeta> {
        vec![
            column("原厂料号", Some(255), false, None),
            column("厂家", Some(255), false, None),
            column("规格书", max_length, true, default_value),
        ]
    }

    fn classification(nas_dir: Option<&str>) -> CisClassificationRow {
        CisClassificationRow {
            id: 1,
            code_prefix: "11.02.01".to_string(),
            major_category: "二极管".to_string(),
            minor_category: "稳压二极管".to_string(),
            material_name: "稳压二极管".to_string(),
            database_table: "二极管".to_string(),
            actual_table: Some("二极管".to_string()),
            nas_dir: nas_dir.map(str::to_string),
            remark: None,
        }
    }

    fn explicit(pairs: &[(&str, Option<&str>)]) -> BTreeMap<String, Option<String>> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_string(), value.map(str::to_string)))
            .collect()
    }

    #[test]
    fn builds_relative_path_with_sanitized_segments_and_archive_path() {
        let path = build_relative_path(
            r"11-二极管\2-稳压二极管",
            "CJ(江苏长电/长晶)",
            "MMSZ4702",
        )
        .unwrap();
        assert_eq!(
            path,
            r"\硬件\器件资料库\11-二极管\2-稳压二极管\CJ(江苏长电_长晶)\MMSZ4702\MMSZ4702.pdf"
        );
        let full = build_archive_path(r"\\192.168.10.100\仪器研发部\研发资料类", &path);
        assert_eq!(
            full.to_string_lossy().replace('/', "\\"),
            r"\\192.168.10.100\仪器研发部\研发资料类\硬件\器件资料库\11-二极管\2-稳压二极管\CJ(江苏长电_长晶)\MMSZ4702\MMSZ4702.pdf"
        );
    }

    #[test]
    fn plans_ready_manual_missing_and_overlength() {
        let cols = columns(Some(255), None);
        let plan = plan_for_fields(
            &cols,
            &classification(Some(r"11-二极管\2-稳压二极管")),
            &explicit(&[
                ("原厂料号", Some("MMSZ4702")),
                ("厂家", Some("CJ(江苏长电/长晶)")),
                ("规格书", Some("")),
            ]),
            "gbk",
        )
        .unwrap();
        assert_eq!(plan.status, STATUS_READY);
        assert!(plan.field_value.as_deref().unwrap().ends_with("MMSZ4702.pdf"));

        let manual = plan_for_fields(
            &cols,
            &classification(Some(r"11-二极管\2-稳压二极管")),
            &explicit(&[
                ("原厂料号", Some("MMSZ4702")),
                ("厂家", Some("CJ(江苏长电/长晶)")),
                ("规格书", Some(r"\手工\路径.pdf")),
            ]),
            "gbk",
        )
        .unwrap();
        assert_eq!(manual.status, STATUS_MANUAL_KEPT);
        assert_eq!(manual.field_value.as_deref(), Some(r"\手工\路径.pdf"));

        let default_overridden = plan_for_fields(
            &columns(Some(255), Some(r"\硬件\器件资料库\11-二极管")),
            &classification(Some(r"11-二极管\2-稳压二极管")),
            &explicit(&[
                ("原厂料号", Some("MMSZ4702")),
                ("厂家", Some("CJ(江苏长电/长晶)")),
                ("规格书", Some(r"\硬件\器件资料库\11-二极管")),
            ]),
            "gbk",
        )
        .unwrap();
        assert_eq!(default_overridden.status, STATUS_READY);

        let missing_nas = plan_for_fields(
            &cols,
            &classification(None),
            &explicit(&[("原厂料号", Some("MMSZ4702")), ("厂家", Some("CJ"))]),
            "gbk",
        )
        .unwrap();
        assert_eq!(missing_nas.status, STATUS_MISSING_NAS_DIR);
        assert!(missing_nas.field_value.is_none());

        let too_long = plan_for_fields(
            &columns(Some(20), None),
            &classification(Some(r"11-二极管\2-稳压二极管")),
            &explicit(&[("原厂料号", Some("MMSZ4702")), ("厂家", Some("CJ"))]),
            "gbk",
        )
        .unwrap();
        assert_eq!(too_long.status, STATUS_PATH_TOO_LONG);
        assert!(too_long.field_value.is_none());
    }

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "boomflow_cis_datasheet_{tag}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn reuses_valid_target_pdf_without_downloading() {
        let root = temp_root("reuse");
        let relative = r"\硬件\器件资料库\2-电阻\1-通用电阻\YAGEO\RC0603\RC0603.pdf";
        let target = build_archive_path(&root.to_string_lossy(), relative);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"%PDF-1.4 existing").unwrap();
        let called = std::cell::Cell::new(false);
        let outcome = archive_relative_with(
            relative,
            "C105579",
            "https://example.invalid/a.pdf",
            &root,
            &root.join("tmp").join("RC0603.pdf"),
            |_, _, _| {
                called.set(true);
                Err(CommandError::new("UNEXPECTED", "must not download", ""))
            },
        );
        assert_eq!(outcome.status, STATUS_REUSED);
        assert_eq!(outcome.field_value.as_deref(), Some(relative));
        assert!(!called.get());
        assert_eq!(fs::read(&target).unwrap(), b"%PDF-1.4 existing");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_traversal_and_unsafe_path_segments() {
        assert!(build_relative_path(r"11-二极管\..\secret", "CJ", "MMSZ4702").is_none());
        assert!(build_relative_path("..", "CJ", "MMSZ4702").is_none());
        assert!(build_relative_path(r"11-二极管", "..", "MMSZ4702").is_none());
        assert!(build_relative_path(r"11-二极管", "CJ", "..").is_none());
        assert!(build_relative_path(r"11-二极管", "CJ", "...").is_none());
        assert!(build_relative_path(r"11-二极管", "CJ", "  ").is_none());
        let trailing_dot = build_relative_path(r"11-二极管", "CJ", "MMSZ4702.").unwrap();
        assert_eq!(
            trailing_dot,
            r"\硬件\器件资料库\11-二极管\CJ\MMSZ4702\MMSZ4702.pdf"
        );
        assert_eq!(sanitize_path_segment("a\u{0001}b"), "a_b");
        assert_eq!(sanitize_path_segment("CON"), "_CON");
        assert_eq!(sanitize_path_segment("nul.pdf"), "_nul.pdf");
        assert_eq!(sanitize_path_segment("COM1"), "_COM1");
        assert_eq!(sanitize_path_segment("LPT9"), "_LPT9");
        assert_eq!(sanitize_path_segment("COM10"), "COM10");
        assert_eq!(sanitize_path_segment("NULX"), "NULX");
        assert!(build_relative_path(r"11-二极管", "CON", "NUL").is_some());
        assert_eq!(
            build_relative_path(r"11-二极管", "CON", "NUL").unwrap(),
            r"\硬件\器件资料库\11-二极管\_CON\_NUL\_NUL.pdf"
        );
    }

    #[test]
    fn downloads_to_temp_verifies_and_archives_with_fixed_name() {
        let root = temp_root("archive");
        let relative = r"\硬件\器件资料库\11-二极管\2-稳压二极管\CJ(江苏长电_长晶)\MMSZ4702\MMSZ4702.pdf";
        let temp = root.join("tmp").join("row-0").join("MMSZ4702.pdf");
        let outcome = archive_relative_with(
            relative,
            "C123456",
            "https://example.invalid/ds.pdf",
            &root,
            &temp,
            |dest, code, url| {
                assert_eq!(code, "C123456");
                assert_eq!(url, "https://example.invalid/ds.pdf");
                fs::create_dir_all(dest.parent().unwrap()).unwrap();
                fs::write(dest, b"%PDF-1.7 mock").unwrap();
                Ok(dest.to_path_buf())
            },
        );
        assert_eq!(outcome.status, STATUS_ARCHIVED);
        assert_eq!(outcome.field_value.as_deref(), Some(relative));
        let target = build_archive_path(&root.to_string_lossy(), relative);
        assert!(target.is_file());
        assert_eq!(fs::read(&target).unwrap(), b"%PDF-1.7 mock");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reports_no_channel_download_failure_and_invalid_existing_target() {
        let root = temp_root("failures");
        let relative = r"\硬件\器件资料库\2-电阻\1-通用电阻\YAGEO\RC0603\RC0603.pdf";
        let no_channel = archive_relative_with(
            relative,
            "C1",
            "",
            &root,
            &root.join("tmp").join("RC0603.pdf"),
            |_, _, _| Err(CommandError::new("UNEXPECTED", "", "")),
        );
        assert_eq!(no_channel.status, STATUS_NO_CHANNEL);
        assert!(no_channel.field_value.is_none());

        let download_failed = archive_relative_with(
            relative,
            "C1",
            "https://example.invalid/a.pdf",
            &root,
            &root.join("tmp").join("RC0603.pdf"),
            |_, _, _| {
                Err(CommandError::new(
                    "LCSC_DATASHEET_NOT_PDF",
                    "not a pdf",
                    "https://example.invalid/a.pdf",
                ))
            },
        );
        assert_eq!(download_failed.status, STATUS_DOWNLOAD_FAILED);
        assert!(download_failed.field_value.is_none());
        assert!(download_failed
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("LCSC_DATASHEET_NOT_PDF"));

        let not_pdf = archive_relative_with(
            relative,
            "C1",
            "https://example.invalid/a.pdf",
            &root,
            &root.join("tmp").join("RC0603.pdf"),
            |dest, _, _| {
                fs::create_dir_all(dest.parent().unwrap()).unwrap();
                fs::write(dest, b"<html>blocked</html>").unwrap();
                Ok(dest.to_path_buf())
            },
        );
        assert_eq!(not_pdf.status, STATUS_DOWNLOAD_FAILED);
        assert!(not_pdf.field_value.is_none());

        let target = build_archive_path(&root.to_string_lossy(), relative);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(&target, b"not a pdf").unwrap();
        let conflict = archive_relative_with(
            relative,
            "C1",
            "https://example.invalid/a.pdf",
            &root,
            &root.join("tmp").join("RC0603.pdf"),
            |_, _, _| Err(CommandError::new("UNEXPECTED", "", "")),
        );
        assert_eq!(conflict.status, STATUS_ARCHIVE_FAILED);
        assert_eq!(fs::read(&target).unwrap(), b"not a pdf");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_placeholder_or_invalid_lcsc_code_without_downloading() {
        let root = temp_root("invalid_code");
        let relative = r"\硬件\器件资料库\2-电阻\1-通用电阻\YAGEO\RC0603\RC0603.pdf";
        let called = std::cell::Cell::new(false);
        for code in ["", "NC", "必填", "新选器件", "C", "C123X", "X123"] {
            let outcome = archive_relative_with(
                relative,
                code,
                "https://example.invalid/a.pdf",
                &root,
                &root.join("tmp").join("RC0603.pdf"),
                |_, _, _| {
                    called.set(true);
                    Err(CommandError::new("UNEXPECTED", "must not download", ""))
                },
            );
            assert_eq!(outcome.status, STATUS_NO_CHANNEL, "code={code}");
            assert!(outcome.field_value.is_none());
        }
        assert!(!called.get());
        assert!(is_valid_lcsc_code("C1"));
        assert!(is_valid_lcsc_code("c12345678"));
        assert!(!is_valid_lcsc_code("C1234567890123"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn archives_via_staging_file_without_leaving_partial_files() {
        let root = temp_root("atomic");
        let relative = r"\硬件\器件资料库\2-电阻\1-通用电阻\YAGEO\RC0603\RC0603.pdf";
        let temp = root.join("tmp").join("row-0").join("RC0603.pdf");
        let outcome = archive_relative_with(
            relative,
            "C105579",
            "https://example.invalid/a.pdf",
            &root,
            &temp,
            |dest, _, _| {
                fs::create_dir_all(dest.parent().unwrap()).unwrap();
                fs::write(dest, b"%PDF-1.4 atomic").unwrap();
                Ok(dest.to_path_buf())
            },
        );
        assert_eq!(outcome.status, STATUS_ARCHIVED);
        let target = build_archive_path(&root.to_string_lossy(), relative);
        assert!(is_valid_pdf_file(&target));
        let leftovers: Vec<String> = fs::read_dir(target.parent().unwrap())
            .unwrap()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty(), "leftover staging files: {leftovers:?}");
        let _ = fs::remove_dir_all(&root);
    }
}
