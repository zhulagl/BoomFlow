use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

use crate::error::{CommandError, CommandResult};

use super::gate_models::*;
use super::schema;

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

pub fn sha256_file(path: &Path) -> CommandResult<String> {
    let bytes = fs::read(path).map_err(|err| {
        CommandError::new(
            "CIS_GATE_FILE_READ_FAILED",
            "无法读取校验文件。",
            format!("{}: {err}", path.display()),
        )
    })?;
    Ok(sha256_hex(&bytes))
}

pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> CommandResult<()> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|err| {
        CommandError::new(
            "CIS_GATE_SERIALIZE_FAILED",
            "无法序列化本地草稿数据。",
            err.to_string(),
        )
    })?;
    bytes.push(b'\n');
    write_bytes_atomic(path, &bytes)
}

pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> CommandResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| {
            CommandError::new(
                "CIS_GATE_DIR_CREATE_FAILED",
                "无法创建本地草稿目录。",
                format!("{}: {err}", parent.display()),
            )
        })?;
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("data.json");
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = path.with_file_name(format!(
        ".{file_name}.tmp-{}-{nonce}",
        std::process::id()
    ));
    fs::write(&tmp, bytes).map_err(|err| {
        let _ = fs::remove_file(&tmp);
        CommandError::new(
            "CIS_GATE_WRITE_FAILED",
            "无法写入本地草稿文件。",
            format!("{}: {err}", path.display()),
        )
    })?;
    if path.exists() {
        let bak = path.with_file_name(format!("{file_name}.bak"));
        let _ = fs::remove_file(&bak);
        if let Err(err) = fs::rename(path, &bak) {
            let _ = fs::remove_file(&tmp);
            return Err(CommandError::new(
                "CIS_GATE_WRITE_FAILED",
                "无法备份旧的本地草稿文件。",
                format!("{}: {err}", path.display()),
            ));
        }
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::rename(&bak, path);
            let _ = fs::remove_file(&tmp);
            return Err(CommandError::new(
                "CIS_GATE_WRITE_FAILED",
                "无法替换本地草稿文件。",
                format!("{}: {err}", path.display()),
            ));
        }
    } else if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(CommandError::new(
            "CIS_GATE_WRITE_FAILED",
            "无法保存本地草稿文件。",
            format!("{}: {err}", path.display()),
        ));
    }
    Ok(())
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> CommandResult<T> {
    let bytes = fs::read(path).map_err(|err| {
        CommandError::new(
            "CIS_GATE_READ_FAILED",
            "无法读取本地草稿文件。",
            format!("{}: {err}", path.display()),
        )
    })?;
    serde_json::from_slice(&bytes).map_err(|err| {
        CommandError::new(
            "CIS_GATE_PARSE_FAILED",
            "本地草稿文件损坏，无法解析。",
            format!("{}: {err}", path.display()),
        )
    })
}

pub fn validate_draft_id(id: &str) -> CommandResult<String> {
    let trimmed = id.trim();
    let valid = !trimmed.is_empty()
        && trimmed.len() <= 64
        && trimmed
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    if !valid {
        return Err(CommandError::new(
            "CIS_GATE_DRAFT_ID_INVALID",
            "草稿编号不合法。",
            id.to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn drafts_root(base: &Path) -> PathBuf {
    base.join("drafts")
}

pub fn draft_dir(base: &Path, draft_id: &str) -> PathBuf {
    drafts_root(base).join(draft_id)
}

pub fn draft_file_path(base: &Path, draft_id: &str) -> PathBuf {
    draft_dir(base, draft_id).join("draft.json")
}

pub fn report_dir(base: &Path, draft_id: &str) -> PathBuf {
    draft_dir(base, draft_id).join("reports")
}

pub fn report_file_path(base: &Path, draft_id: &str, report_id: &str) -> PathBuf {
    report_dir(base, draft_id).join(format!("{report_id}.json"))
}

pub fn staging_root(base: &Path) -> PathBuf {
    base.join("staging")
}

pub fn staging_footprint_root(base: &Path, draft_id: &str) -> PathBuf {
    staging_root(base)
        .join("footprints")
        .join(draft_id)
}

pub fn staging_datasheet_dir(base: &Path, draft_id: &str) -> PathBuf {
    staging_root(base).join("datasheets").join(draft_id)
}

pub fn audit_dir(base: &Path) -> PathBuf {
    base.join("audit")
}

pub fn load_draft(base: &Path, draft_id: &str) -> CommandResult<CisEntryDraft> {
    let id = validate_draft_id(draft_id)?;
    let path = draft_file_path(base, &id);
    if !path.is_file() {
        return Err(CommandError::new(
            "CIS_GATE_DRAFT_NOT_FOUND",
            "草稿不存在或已被清理。",
            format!("draftId={id}"),
        ));
    }
    read_json(&path)
}

pub fn save_draft(base: &Path, draft: &mut CisEntryDraft) -> CommandResult<()> {
    let id = validate_draft_id(&draft.draft_id)?;
    draft.draft_id = id;
    draft.updated_at = now_ms();
    write_json_atomic(&draft_file_path(base, &draft.draft_id), draft)
}

pub fn save_report(base: &Path, report: &mut CisValidationReport) -> CommandResult<()> {
    if report.report_id.trim().is_empty() {
        report.report_id = uuid::Uuid::new_v4().to_string();
    }
    if report.created_at == 0 {
        report.created_at = now_ms();
    }
    let path = report_file_path(base, &report.draft_id, &report.report_id);
    write_json_atomic(&path, report)?;
    // Keep the latest report accessible under a stable name for recovery/debugging.
    let latest = report_dir(base, &report.draft_id).join("latest.json");
    write_json_atomic(&latest, report)
}

pub fn load_report(
    base: &Path,
    draft_id: &str,
    report_id: Option<&str>,
) -> CommandResult<CisValidationReport> {
    let draft = load_draft(base, draft_id)?;
    let id = match report_id.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => value.to_string(),
        None => draft.validation_report_id.clone().ok_or_else(|| {
            CommandError::new(
                "CIS_GATE_REPORT_NOT_FOUND",
                "尚未生成校验报告，请先执行步骤 3。",
                format!("draftId={}", draft.draft_id),
            )
        })?,
    };
    let valid_id = !id.is_empty()
        && id.len() <= 96
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    if !valid_id {
        return Err(CommandError::new(
            "CIS_GATE_REPORT_NOT_FOUND",
            "校验报告编号不合法。",
            id,
        ));
    }
    let path = report_file_path(base, &draft.draft_id, &id);
    if !path.is_file() {
        return Err(CommandError::new(
            "CIS_GATE_REPORT_NOT_FOUND",
            "校验报告不存在。",
            format!("draftId={}, reportId={id}", draft.draft_id),
        ));
    }
    read_json(&path)
}

pub fn remove_dir_if_exists(path: &Path) -> CommandResult<()> {
    if path.exists() {
        fs::remove_dir_all(path).map_err(|err| {
            CommandError::new(
                "CIS_GATE_CLEANUP_FAILED",
                "清理本地暂存目录失败。",
                format!("{}: {err}", path.display()),
            )
        })?;
    }
    Ok(())
}

// -- Gate profiles -----------------------------------------------------------

const NO_FOOTPRINT_DEFAULT_TABLES: &[&str] = &["五金", "配件", "线材"];

pub fn default_profile_for_table(table: &str, has_nas_dir: bool) -> CisGateProfile {
    let trimmed = table.trim();
    let is_wildcard = trimmed == "*";
    let normalized_table = if is_wildcard {
        "*".to_string()
    } else {
        schema::CATEGORY_TABLES
            .iter()
            .find(|item| item.eq_ignore_ascii_case(trimmed))
            .map(|item| (*item).to_string())
            .unwrap_or_else(|| trimmed.to_string())
    };
    let lightweight = !is_wildcard
        && NO_FOOTPRINT_DEFAULT_TABLES
            .iter()
            .any(|item| item.eq_ignore_ascii_case(trimmed));
    let mut required_check_keys = vec![
        "schema.classification".to_string(),
        "schema.fields".to_string(),
        "schema.gbk".to_string(),
        "parameter.identity".to_string(),
    ];
    if !lightweight {
        required_check_keys.push("footprint.candidate_available".to_string());
        required_check_keys.push("footprint.geometry_snapshot".to_string());
        if has_nas_dir {
            required_check_keys.push("evidence.datasheet".to_string());
        }
    }
    CisGateProfile {
        id: format!("default:{}", if is_wildcard { "*" } else { &normalized_table }),
        name: if is_wildcard {
            "严格默认策略（全部电子分类）".to_string()
        } else if lightweight {
            format!("默认策略 · {normalized_table}（结构/配件类）")
        } else {
            format!("默认策略 · {normalized_table}")
        },
        table: normalized_table,
        classification_id: None,
        // Structural/accessory tables without NAS directories default to not requiring
        // datasheet evidence; every electronic table requires a valid staged PDF.
        datasheet_required: !lightweight && has_nas_dir,
        require_archive_path: !lightweight && has_nas_dir,
        footprint_check_required: !lightweight,
        footprint_template_required: !lightweight,
        allow_non_critical_exception: false,
        allow_datasheet_archive_exception: false,
        required_check_keys,
        version: 1,
    }
}

pub fn builtin_gate_profiles() -> Vec<CisGateProfile> {
    let mut profiles = vec![default_profile_for_table("*", true)];
    for table in schema::CATEGORY_TABLES {
        profiles.push(default_profile_for_table(table, true));
    }
    profiles
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct GateProfilesFile {
    schema_version: u32,
    overrides: Vec<CisGateProfile>,
}

pub fn gate_profiles_path(base: &Path) -> PathBuf {
    base.join(GATE_PROFILES_FILE)
}

pub fn load_profile_overrides(base: &Path) -> CommandResult<Vec<CisGateProfile>> {
    let path = gate_profiles_path(base);
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let file: GateProfilesFile = read_json(&path)?;
    Ok(file.overrides)
}

pub fn resolve_gate_profile(
    base: &Path,
    table: &str,
    classification_id: i64,
    has_nas_dir: bool,
) -> CisGateProfile {
    let overrides = load_profile_overrides(base).unwrap_or_default();
    if let Some(profile) = overrides
        .iter()
        .find(|profile| profile.classification_id == Some(classification_id))
    {
        return profile.clone();
    }
    let table_key = table.trim();
    if let Some(profile) = overrides.iter().find(|profile| {
        profile.classification_id.is_none() && profile.table.eq_ignore_ascii_case(table_key)
    }) {
        return profile.clone();
    }
    if let Some(profile) = overrides
        .iter()
        .find(|profile| profile.classification_id.is_none() && profile.table.trim() == "*")
    {
        return profile.clone();
    }
    default_profile_for_table(table_key, has_nas_dir)
}

pub fn save_gate_profile(
    base: &Path,
    mut profile: CisGateProfile,
) -> CommandResult<CisGateProfile> {
    let table = profile.table.trim().to_string();
    if table != "*" && !schema::is_category_table(&table) {
        return Err(CommandError::new(
            "CIS_GATE_PROFILE_TABLE_INVALID",
            "门禁策略分类表不在允许的 24 张分类表内。",
            table,
        ));
    }
    profile.table = if table == "*" {
        "*".to_string()
    } else {
        schema::CATEGORY_TABLES
            .iter()
            .find(|item| item.eq_ignore_ascii_case(&table))
            .map(|item| (*item).to_string())
            .unwrap_or(table)
    };
    profile.classification_id = profile.classification_id.filter(|id| *id > 0);
    if profile.id.trim().is_empty() {
        profile.id = match profile.classification_id {
            Some(id) => format!("override:{}:{id}", profile.table),
            None => format!("override:{}", profile.table),
        };
    }
    let id = profile.id.trim().to_string();
    let valid = !id.is_empty()
        && id.len() <= 96
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || ch == ':' || ch == '.');
    if !valid {
        return Err(CommandError::new(
            "CIS_GATE_PROFILE_ID_INVALID",
            "门禁策略编号不合法。",
            id,
        ));
    }
    profile.id = id.clone();
    if profile.name.trim().is_empty() {
        profile.name = format!("自定义策略 · {}", profile.table);
    }
    let mut file: GateProfilesFile = {
        let path = gate_profiles_path(base);
        if path.is_file() {
            read_json(&path)?
        } else {
            GateProfilesFile {
                schema_version: GATE_SCHEMA_VERSION,
                overrides: Vec::new(),
            }
        }
    };
    let previous_version = file
        .overrides
        .iter()
        .find(|item| item.id == id)
        .map(|item| item.version)
        .unwrap_or(0);
    profile.version = previous_version.saturating_add(1).max(1);
    if let Some(existing) = file.overrides.iter_mut().find(|item| item.id == id) {
        *existing = profile.clone();
    } else {
        file.overrides.push(profile.clone());
    }
    file.schema_version = GATE_SCHEMA_VERSION;
    write_json_atomic(&gate_profiles_path(base), &file)?;
    Ok(profile)
}

// -- Field / fingerprint helpers --------------------------------------------

pub fn fields_to_db_map(fields: &BTreeMap<String, Option<String>>) -> Map<String, Value> {
    let mut map = Map::new();
    for (name, value) in fields {
        map.insert(
            name.clone(),
            match value {
                Some(text) => Value::String(text.clone()),
                None => Value::Null,
            },
        );
    }
    map
}

pub fn fields_from_string_map(map: &BTreeMap<String, String>) -> BTreeMap<String, Option<String>> {
    map.iter()
        .map(|(key, value)| (key.clone(), Some(value.clone())))
        .collect()
}

pub fn db_fields_to_btree(map: &Map<String, Value>) -> BTreeMap<String, Option<String>> {
    let mut out = BTreeMap::new();
    for (key, value) in map {
        let text = match value {
            Value::String(text) => Some(text.clone()),
            Value::Null => None,
            other => Some(other.to_string()),
        };
        out.insert(key.clone(), text);
    }
    out
}


pub fn fingerprint_draft(
    draft: &CisEntryDraft,
    schema_hash: &str,
    template_fingerprint: Option<&str>,
) -> String {
    let payload = serde_json::json!({
        "schemaVersion": draft.schema_version,
        "engineVersion": GATE_ENGINE_VERSION,
        "ruleSetVersion": GATE_RULE_SET_VERSION,
        "gateProfile": draft.gate_profile,
        "schemaHash": schema_hash,
        "table": draft.table,
        "classificationId": draft.classification_id,
        "classification": draft.classification,
        "input": draft.input,
        "fields": draft.fields,
        "datasheet": {
            "status": draft.datasheet.status,
            "url": draft.datasheet.url,
            "lcscCode": draft.datasheet.lcsc_code,
            "stagedPath": draft.datasheet.staged_path,
            "localPath": draft.datasheet.local_path,
            "relativePath": draft.datasheet.relative_path,
            "fieldValue": draft.datasheet.field_value,
            "sha256": draft.datasheet.sha256,
            "planStatus": draft.datasheet.plan_status,
        },
        "footprint": {
            "requestedName": draft.footprint.requested_name,
            "generatedName": draft.footprint.generated_name,
            "selectedName": draft.footprint.selected_name,
            "pinCountExpected": draft.footprint.pin_count_expected,
            "matchStatus": draft.footprint.match_status,
            "source": draft.footprint.source,
            "stagingDir": draft.footprint.staging_dir,
            "files": draft.footprint.files,
            "generationStatus": draft.footprint.generation_status,
            "needsPromotion": draft.footprint.needs_promotion,
            "geometry": draft.footprint.geometry,
            "irSnapshotPath": draft.footprint.ir_snapshot_path,
            "geometrySnapshotPath": draft.footprint.geometry_snapshot_path,
        },
        "template": {
            "id": draft.template_binding.template_id,
            "name": draft.template_binding.template_name,
            "updatedAt": draft.template_binding.template_updated_at,
            "fingerprint": template_fingerprint,
            "status": draft.template_binding.status,
        },
    });
    let canonical = serde_json::to_vec(&payload).unwrap_or_default();
    sha256_hex(&canonical)
}

pub fn template_fingerprint(template: &crate::footprint_check::FcTemplate) -> String {
    let bytes = serde_json::to_vec(template).unwrap_or_default();
    sha256_hex(&bytes)
}

pub fn schema_fingerprint(columns: &[super::models::CisColumnMeta], charset: &str) -> String {
    let summary: Vec<Value> = columns
        .iter()
        .map(|column| {
            serde_json::json!({
                "name": column.name,
                "columnType": column.column_type,
                "dataType": column.data_type,
                "maxLength": column.max_length,
                "nullable": column.nullable,
                "default": column.default_value,
                "enumValues": column.enum_values,
                "characterSet": column.character_set,
            })
        })
        .collect();
    let payload = serde_json::json!({ "charset": charset, "columns": summary });
    sha256_hex(&serde_json::to_vec(&payload).unwrap_or_default())
}

pub fn sort_files(files: &mut Vec<CisDraftFootprintFile>) {
    files.sort_by(|left, right| left.relative_path.cmp(&right.relative_path));
}

pub fn classify_footprint_file(extension: &str) -> (String, bool) {
    let lower = extension.trim_start_matches('.').to_ascii_lowercase();
    let promote = matches!(lower.as_str(), "dra" | "psm" | "pad" | "ssm");
    (lower, promote)
}
