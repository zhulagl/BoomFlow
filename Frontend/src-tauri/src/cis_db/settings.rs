use std::fs;
use std::path::Path;

use tauri::AppHandle;

use crate::error::{CommandError, CommandResult};

use super::models::{CisStorageSettings, CisStorageSettingsInfo};
use super::profiles;

pub const DEFAULT_NAS_ROOT: &str = r"\\192.168.10.100\仪器研发部\研发资料类";
const SETTINGS_FILE: &str = "storage-settings.json";
const MAX_DIRS_PER_KIND: usize = 64;
const MAX_PATH_CHARS: usize = 1024;

impl Default for CisStorageSettings {
    fn default() -> Self {
        Self {
            nas_root: DEFAULT_NAS_ROOT.to_string(),
            dra_dirs: Vec::new(),
            psm_dirs: Vec::new(),
            include_subdirs: false,
        }
    }
}

fn settings_path(base: &Path) -> std::path::PathBuf {
    base.join(SETTINGS_FILE)
}

pub fn load_settings(base: &Path) -> CisStorageSettings {
    let path = settings_path(base);
    let Ok(raw) = fs::read_to_string(&path) else {
        return CisStorageSettings::default();
    };
    let mut settings: CisStorageSettings = serde_json::from_str(&raw).unwrap_or_default();
    if settings.nas_root.trim().is_empty() {
        settings.nas_root = DEFAULT_NAS_ROOT.to_string();
    }
    settings
}

fn normalize_dirs(dirs: &[String], label: &str) -> CommandResult<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for raw in dirs {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() > MAX_PATH_CHARS {
            return Err(CommandError::new(
                "CIS_DB_STORAGE_SETTINGS_INVALID",
                format!("{label} 路径过长（最多 {MAX_PATH_CHARS} 字符）。"),
                format!("length={}", trimmed.chars().count()),
            ));
        }
        if trimmed.contains('\0') || trimmed.contains('\n') || trimmed.contains('\r') {
            return Err(CommandError::new(
                "CIS_DB_STORAGE_SETTINGS_INVALID",
                format!("{label} 路径包含非法字符。"),
                trimmed.chars().take(120).collect::<String>(),
            ));
        }
        if !out.iter().any(|existing| existing.eq_ignore_ascii_case(trimmed)) {
            out.push(trimmed.to_string());
        }
        if out.len() > MAX_DIRS_PER_KIND {
            return Err(CommandError::new(
                "CIS_DB_STORAGE_SETTINGS_INVALID",
                format!("{label} 数量不能超过 {MAX_DIRS_PER_KIND} 个。"),
                format!("count>{}", MAX_DIRS_PER_KIND),
            ));
        }
    }
    Ok(out)
}

pub fn save_settings(
    base: &Path,
    settings: CisStorageSettings,
) -> CommandResult<CisStorageSettings> {
    let nas_root = settings.nas_root.trim().to_string();
    if nas_root.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_STORAGE_SETTINGS_INVALID",
            "NAS 根目录不能为空。",
            "",
        ));
    }
    if nas_root.chars().count() > MAX_PATH_CHARS
        || nas_root.contains('\0')
        || nas_root.contains('\n')
        || nas_root.contains('\r')
    {
        return Err(CommandError::new(
            "CIS_DB_STORAGE_SETTINGS_INVALID",
            "NAS 根目录格式不正确。",
            format!("length={}", nas_root.chars().count()),
        ));
    }
    let normalized = CisStorageSettings {
        nas_root,
        dra_dirs: normalize_dirs(&settings.dra_dirs, "DRA 封装库目录")?,
        psm_dirs: normalize_dirs(&settings.psm_dirs, "PSM 封装库目录")?,
        include_subdirs: settings.include_subdirs,
    };
    let dir = settings_path(base);
    fs::create_dir_all(base).map_err(|err| {
        CommandError::new(
            "CIS_DB_STORAGE_SETTINGS_WRITE_FAILED",
            "无法创建设置目录。",
            err.to_string(),
        )
    })?;
    let tmp = dir.with_extension("json.tmp");
    let serialized = serde_json::to_string_pretty(&normalized).map_err(|err| {
        CommandError::new(
            "CIS_DB_STORAGE_SETTINGS_WRITE_FAILED",
            "无法序列化存储设置。",
            err.to_string(),
        )
    })?;
    fs::write(&tmp, serialized).map_err(|err| {
        CommandError::new(
            "CIS_DB_STORAGE_SETTINGS_WRITE_FAILED",
            "无法写入存储设置临时文件。",
            err.to_string(),
        )
    })?;
    fs::rename(&tmp, &dir).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        CommandError::new(
            "CIS_DB_STORAGE_SETTINGS_WRITE_FAILED",
            "无法保存存储设置。",
            err.to_string(),
        )
    })?;
    Ok(normalized)
}

pub fn load_settings_for_app(app: &AppHandle) -> CommandResult<CisStorageSettingsInfo> {
    let base = profiles::cis_db_dir(app)?;
    Ok(CisStorageSettingsInfo {
        settings: load_settings(&base),
        default_nas_root: DEFAULT_NAS_ROOT.to_string(),
    })
}

pub fn save_settings_for_app(
    app: &AppHandle,
    settings: CisStorageSettings,
) -> CommandResult<CisStorageSettingsInfo> {
    let base = profiles::cis_db_dir(app)?;
    let saved = save_settings(&base, settings)?;
    Ok(CisStorageSettingsInfo {
        settings: saved,
        default_nas_root: DEFAULT_NAS_ROOT.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_base(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "boomflow_cis_settings_{tag}_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_to_requirement_nas_root_and_normalizes_dirs() {
        let base = temp_base("defaults");
        let loaded = load_settings(&base);
        assert_eq!(loaded.nas_root, DEFAULT_NAS_ROOT);
        assert!(loaded.dra_dirs.is_empty());

        let saved = save_settings(
            &base,
            CisStorageSettings {
                nas_root: "  \\\\server\\share\\root  ".to_string(),
                dra_dirs: vec![
                    " C:\\lib\\dra ".to_string(),
                    "c:\\lib\\dra".to_string(),
                    "   ".to_string(),
                ],
                psm_dirs: vec!["C:\\lib\\psm".to_string()],
                include_subdirs: true,
            },
        )
        .unwrap();
        assert_eq!(saved.nas_root, r"\\server\share\root");
        assert_eq!(saved.dra_dirs, vec!["C:\\lib\\dra".to_string()]);
        assert_eq!(saved.psm_dirs, vec!["C:\\lib\\psm".to_string()]);
        assert!(saved.include_subdirs);
        let reloaded = load_settings(&base);
        assert_eq!(reloaded.nas_root, saved.nas_root);
        assert_eq!(reloaded.dra_dirs, saved.dra_dirs);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_empty_nas_root() {
        let base = temp_base("invalid");
        let err = save_settings(
            &base,
            CisStorageSettings {
                nas_root: "   ".to_string(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "CIS_DB_STORAGE_SETTINGS_INVALID");
        let _ = fs::remove_dir_all(&base);
    }
}
