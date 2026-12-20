//! Text Block table templates and Allegro Text Block read/apply/undo commands.

use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::{
    bridge,
    error::{CommandError, CommandResult},
    portable,
    util::{parse_skill_json_ok, run_blocking_command, string_field},
};

const TEMPLATE_SCHEMA_VERSION: u32 = 1;
const MAX_TEXT_BLOCKS: u32 = 64;
const MAX_BLOCK_NAME_CHARS: usize = 14;
const MAX_TEMPLATE_NAME_CHARS: usize = 80;
const MAX_IMPORT_BYTES: usize = 1_000_000;

fn default_schema_version() -> u32 {
    TEMPLATE_SCHEMA_VERSION
}

fn default_base_unit() -> String {
    "mil".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TextBlockRow {
    pub id: u32,
    #[serde(default)]
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub line_space: f64,
    pub char_space: f64,
    pub photo_width: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextBlockTemplate {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_base_unit")]
    pub base_unit: String,
    #[serde(default)]
    pub rows: Vec<TextBlockRow>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TextBlockTemplateSummary {
    pub id: String,
    pub name: String,
    pub row_count: usize,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateIndex {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    #[serde(default)]
    templates: Vec<TextBlockTemplateSummary>,
}

#[derive(Debug, Clone)]
struct TextBlockUndoSnapshot {
    design_name: String,
    before_blocks: Vec<TextBlockRow>,
    created_block_ids: Vec<u32>,
}

pub struct TextBlockState {
    undo: Mutex<Option<TextBlockUndoSnapshot>>,
}

impl TextBlockState {
    pub fn new() -> Self {
        Self {
            undo: Mutex::new(None),
        }
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn template_dir(app: &AppHandle) -> CommandResult<PathBuf> {
    Ok(portable::app_data_dir(app)?
        .join("templates")
        .join("text_block"))
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("index.json")
}

fn template_file_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

fn backup_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("file")
        .to_string();
    name.push_str(".bak");
    path.with_file_name(name)
}

fn validation_error(detail: impl Into<String>) -> CommandError {
    CommandError::new(
        "TEXT_BLOCK_TEMPLATE_INVALID",
        "Text Block template is invalid.",
        detail,
    )
}

fn rows_validation_error(detail: impl Into<String>) -> CommandError {
    CommandError::new(
        "TEXT_BLOCK_ROWS_INVALID",
        "Text Block rows are invalid.",
        detail,
    )
}

fn normalize_validate_rows(rows: &mut [TextBlockRow]) -> CommandResult<()> {
    let mut seen = std::collections::HashSet::new();
    for row in rows.iter_mut() {
        if row.id < 1 || row.id > MAX_TEXT_BLOCKS {
            return Err(rows_validation_error(format!(
                "Block id {} is outside the allowed range 1-{}.",
                row.id, MAX_TEXT_BLOCKS
            )));
        }
        if !seen.insert(row.id) {
            return Err(rows_validation_error(format!(
                "Block id {} is duplicated.",
                row.id
            )));
        }
        row.name = row.name.trim().to_string();
        if row.name.chars().count() > MAX_BLOCK_NAME_CHARS {
            return Err(rows_validation_error(format!(
                "Block #{} name must be at most {} characters.",
                row.id, MAX_BLOCK_NAME_CHARS
            )));
        }
        if row.name.chars().any(char::is_control) {
            return Err(rows_validation_error(format!(
                "Block #{} name contains unsupported control characters.",
                row.id
            )));
        }
        if !row.width.is_finite() || row.width <= 0.0 {
            return Err(rows_validation_error(format!(
                "Block #{} width must be greater than 0.",
                row.id
            )));
        }
        if !row.height.is_finite() || row.height <= 0.0 {
            return Err(rows_validation_error(format!(
                "Block #{} height must be greater than 0.",
                row.id
            )));
        }
        if !row.line_space.is_finite() || row.line_space < 0.0 {
            return Err(rows_validation_error(format!(
                "Block #{} lineSpace must be non-negative.",
                row.id
            )));
        }
        if !row.char_space.is_finite() || row.char_space < 0.0 {
            return Err(rows_validation_error(format!(
                "Block #{} charSpace must be non-negative.",
                row.id
            )));
        }
        if !row.photo_width.is_finite() || row.photo_width < 0.0 {
            return Err(rows_validation_error(format!(
                "Block #{} photoWidth must be non-negative.",
                row.id
            )));
        }
        for value in [
            &mut row.width,
            &mut row.height,
            &mut row.line_space,
            &mut row.char_space,
            &mut row.photo_width,
        ] {
            if *value == 0.0 {
                *value = 0.0;
            }
        }
    }
    rows.sort_by_key(|row| row.id);
    Ok(())
}

fn normalize_validate_template(template: &mut TextBlockTemplate) -> CommandResult<()> {
    if template.schema_version != TEMPLATE_SCHEMA_VERSION {
        return Err(validation_error(format!(
            "Unsupported schemaVersion {}. Only version {} is supported.",
            template.schema_version, TEMPLATE_SCHEMA_VERSION
        )));
    }
    template.name = template.name.trim().to_string();
    if template.name.is_empty() {
        return Err(validation_error("Template name cannot be empty."));
    }
    if template.name.chars().count() > MAX_TEMPLATE_NAME_CHARS {
        return Err(validation_error(format!(
            "Template name must be at most {} characters.",
            MAX_TEMPLATE_NAME_CHARS
        )));
    }
    if template.name.chars().any(char::is_control) {
        return Err(validation_error(
            "Template name contains unsupported control characters.",
        ));
    }
    if !template.base_unit.trim().eq_ignore_ascii_case("mil") {
        return Err(validation_error(
            "Only mil is supported as the template base unit.",
        ));
    }
    template.base_unit = "mil".to_string();
    normalize_validate_rows(&mut template.rows)?;
    if template.rows.is_empty() {
        return Err(validation_error(
            "At least one Text Block row is required.",
        ));
    }
    Ok(())
}

fn validate_template_id(id: &str) -> CommandResult<()> {
    let valid = !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
    if valid {
        Ok(())
    } else {
        Err(CommandError::new(
            "TEXT_BLOCK_TEMPLATE_ID_INVALID",
            "Text Block template id is invalid.",
            id.to_string(),
        ))
    }
}

fn write_bytes_atomic_with_backup(path: &Path, bytes: &[u8]) -> CommandResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            CommandError::new(
                "TEXT_BLOCK_DIR_CREATE_FAILED",
                "Failed to create the Text Block template directory.",
                format!("{}: {error}", parent.display()),
            )
        })?;
    }
    let file_name = path
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("file");
    let tmp_path = path.with_file_name(format!(".{file_name}.{}.tmp", Uuid::new_v4()));
    fs::write(&tmp_path, bytes).map_err(|error| {
        CommandError::new(
            "TEXT_BLOCK_TEMPLATE_WRITE_FAILED",
            "Failed to write the Text Block template file.",
            format!("{}: {error}", tmp_path.display()),
        )
    })?;

    let had_existing = path.exists();
    if had_existing {
        let bak_path = backup_path(path);
        if let Err(error) = fs::copy(path, &bak_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(CommandError::new(
                "TEXT_BLOCK_BACKUP_FAILED",
                "Failed to back up the previous Text Block template file.",
                format!("{}: {error}", bak_path.display()),
            ));
        }
        if let Err(error) = fs::remove_file(path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(CommandError::new(
                "TEXT_BLOCK_TEMPLATE_REPLACE_FAILED",
                "Failed to replace the Text Block template file.",
                format!("{}: {error}", path.display()),
            ));
        }
    }

    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        if had_existing {
            let _ = fs::copy(backup_path(path), path);
        }
        return Err(CommandError::new(
            "TEXT_BLOCK_TEMPLATE_WRITE_FAILED",
            "Failed to finalize the Text Block template file.",
            format!("{}: {error}", path.display()),
        ));
    }
    Ok(())
}

fn write_json_file<T: Serialize>(path: &Path, value: &T) -> CommandResult<()> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| {
        CommandError::new(
            "TEXT_BLOCK_TEMPLATE_SERIALIZE_FAILED",
            "Failed to serialize Text Block template data.",
            error.to_string(),
        )
    })?;
    bytes.push(b'\n');
    write_bytes_atomic_with_backup(path, &bytes)
}

fn read_json_file<T: DeserializeOwned>(path: &Path) -> CommandResult<T> {
    let bytes = fs::read(path).map_err(|error| {
        CommandError::new(
            "TEXT_BLOCK_TEMPLATE_READ_FAILED",
            "Failed to read a Text Block template file.",
            format!("{}: {error}", path.display()),
        )
    })?;
    serde_json::from_slice(&bytes).map_err(|error| {
        CommandError::new(
            "TEXT_BLOCK_TEMPLATE_PARSE_FAILED",
            "Failed to parse a Text Block template file.",
            format!("{}: {error}", path.display()),
        )
    })
}

fn summary_of(template: &TextBlockTemplate) -> TextBlockTemplateSummary {
    TextBlockTemplateSummary {
        id: template.id.clone(),
        name: template.name.clone(),
        row_count: template.rows.len(),
        updated_at: template.updated_at,
    }
}

fn sort_summaries(summaries: &mut [TextBlockTemplateSummary]) {
    summaries.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn read_template_file(path: &Path, expected_id: &str) -> CommandResult<TextBlockTemplate> {
    let mut template: TextBlockTemplate = read_json_file(path)?;
    if template.id.is_empty() {
        template.id = expected_id.to_string();
    }
    if template.id != expected_id {
        return Err(CommandError::new(
            "TEXT_BLOCK_TEMPLATE_ID_MISMATCH",
            "Text Block template file id does not match its file name.",
            format!("{} contains id '{}'", path.display(), template.id),
        ));
    }
    normalize_validate_template(&mut template)?;
    Ok(template)
}

fn validate_index(index: &mut TemplateIndex) -> CommandResult<()> {
    if index.schema_version != TEMPLATE_SCHEMA_VERSION {
        return Err(CommandError::new(
            "TEXT_BLOCK_INDEX_VERSION_UNSUPPORTED",
            "Text Block template index uses an unsupported schema version.",
            format!("Found schemaVersion {}, expected {}.", index.schema_version, TEMPLATE_SCHEMA_VERSION),
        ));
    }
    for summary in &index.templates {
        validate_template_id(&summary.id)?;
    }
    Ok(())
}

fn rebuild_index(dir: &Path) -> CommandResult<TemplateIndex> {
    let mut summaries = Vec::new();
    let entries = fs::read_dir(dir).map_err(|error| {
        CommandError::new(
            "TEXT_BLOCK_DIR_READ_FAILED",
            "Failed to read the Text Block template directory.",
            format!("{}: {error}", dir.display()),
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            CommandError::new(
                "TEXT_BLOCK_DIR_READ_FAILED",
                "Failed to read the Text Block template directory.",
                error.to_string(),
            )
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.file_name().and_then(OsStr::to_str) == Some("index.json") {
            continue;
        }
        if path.extension().and_then(OsStr::to_str) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(OsStr::to_str) else {
            continue;
        };
        validate_template_id(stem)?;
        let template = read_template_file(&path, stem)?;
        if template.id != stem {
            return Err(CommandError::new(
                "TEXT_BLOCK_TEMPLATE_ID_MISMATCH",
                "Text Block template file id does not match its file name.",
                format!("{} contains id '{}'", path.display(), template.id),
            ));
        }
        summaries.push(summary_of(&template));
    }
    sort_summaries(&mut summaries);
    let index = TemplateIndex {
        schema_version: TEMPLATE_SCHEMA_VERSION,
        templates: summaries,
    };
    write_json_file(&index_path(dir), &index)?;
    Ok(index)
}

fn load_index(dir: &Path) -> CommandResult<TemplateIndex> {
    let path = index_path(dir);
    if path.exists() {
        let mut index: TemplateIndex = read_json_file(&path)?;
        validate_index(&mut index)?;
        return Ok(index);
    }
    if dir.exists() {
        return rebuild_index(dir);
    }
    Ok(TemplateIndex {
        schema_version: TEMPLATE_SCHEMA_VERSION,
        templates: Vec::new(),
    })
}

fn list_templates_in(dir: &Path) -> CommandResult<Vec<TextBlockTemplateSummary>> {
    let mut index = load_index(dir)?;
    for summary in &index.templates {
        if !template_file_path(dir, &summary.id).is_file() {
            return Err(CommandError::new(
                "TEXT_BLOCK_TEMPLATE_MISSING",
                "A Text Block template listed in the index is missing.",
                format!("Missing {}", template_file_path(dir, &summary.id).display()),
            ));
        }
    }
    sort_summaries(&mut index.templates);
    Ok(index.templates)
}

fn get_template_in(dir: &Path, id: &str) -> CommandResult<TextBlockTemplate> {
    validate_template_id(id)?;
    let path = template_file_path(dir, id);
    if !path.is_file() {
        return Err(CommandError::new(
            "TEXT_BLOCK_TEMPLATE_NOT_FOUND",
            "Text Block template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    read_template_file(&path, id)
}

fn save_template_in(dir: &Path, mut template: TextBlockTemplate) -> CommandResult<TextBlockTemplate> {
    let existing = if template.id.is_empty() {
        None
    } else {
        validate_template_id(&template.id)?;
        let path = template_file_path(dir, &template.id);
        if path.is_file() {
            Some(read_template_file(&path, &template.id)?)
        } else {
            return Err(CommandError::new(
                "TEXT_BLOCK_TEMPLATE_NOT_FOUND",
                "Text Block template not found.",
                format!("No template with id '{}'.", template.id),
            ));
        }
    };

    let now = now_ms();
    if template.id.is_empty() {
        template.id = Uuid::new_v4().to_string();
    }
    template.schema_version = TEMPLATE_SCHEMA_VERSION;
    template.created_at = existing.as_ref().map(|item| item.created_at).unwrap_or(now);
    template.updated_at = now;
    normalize_validate_template(&mut template)?;

    let mut index = load_index(dir)?;
    index.schema_version = TEMPLATE_SCHEMA_VERSION;
    index.templates.retain(|summary| summary.id != template.id);
    index.templates.push(summary_of(&template));
    sort_summaries(&mut index.templates);

    let template_path = template_file_path(dir, &template.id);
    write_json_file(&template_path, &template)?;
    write_json_file(&index_path(dir), &index)?;
    Ok(template)
}

fn delete_template_in(dir: &Path, id: &str) -> CommandResult<()> {
    validate_template_id(id)?;
    let mut index = load_index(dir)?;
    let before = index.templates.len();
    index.templates.retain(|summary| summary.id != id);
    if index.templates.len() == before {
        return Err(CommandError::new(
            "TEXT_BLOCK_TEMPLATE_NOT_FOUND",
            "Text Block template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    let path = template_file_path(dir, id);
    if path.is_file() {
        fs::remove_file(&path).map_err(|error| {
            CommandError::new(
                "TEXT_BLOCK_TEMPLATE_DELETE_FAILED",
                "Failed to delete the Text Block template file.",
                format!("{}: {error}", path.display()),
            )
        })?;
    }
    write_json_file(&index_path(dir), &index)?;
    Ok(())
}

fn parse_imported_template(
    content: &str,
    name_override: Option<&str>,
) -> CommandResult<TextBlockTemplate> {
    if content.len() > MAX_IMPORT_BYTES {
        return Err(CommandError::new(
            "TEXT_BLOCK_IMPORT_TOO_LARGE",
            "Text Block template JSON is too large.",
            format!("Input is {} bytes; limit is {} bytes.", content.len(), MAX_IMPORT_BYTES),
        ));
    }
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(CommandError::new(
            "TEXT_BLOCK_IMPORT_EMPTY",
            "Text Block template JSON is empty.",
            String::new(),
        ));
    }
    let value: Value = serde_json::from_str(trimmed).map_err(|error| {
        CommandError::new(
            "TEXT_BLOCK_IMPORT_PARSE_FAILED",
            "Text Block template JSON is invalid.",
            error.to_string(),
        )
    })?;

    let mut template = match value {
        Value::Array(rows_value) => {
            let rows: Vec<TextBlockRow> =
                serde_json::from_value(Value::Array(rows_value)).map_err(|error| {
                CommandError::new(
                    "TEXT_BLOCK_IMPORT_ROWS_INVALID",
                    "Text Block rows in the JSON file are invalid.",
                    error.to_string(),
                )
            })?;
            TextBlockTemplate {
                schema_version: TEMPLATE_SCHEMA_VERSION,
                id: String::new(),
                name: "Imported Text Block Table".to_string(),
                base_unit: "mil".to_string(),
                rows,
                created_at: 0,
                updated_at: 0,
            }
        }
        Value::Object(map) => {
            if !map.get("rows").map(Value::is_array).unwrap_or(false) {
                return Err(CommandError::new(
                    "TEXT_BLOCK_IMPORT_ROWS_MISSING",
                    "Text Block template JSON must contain a rows array.",
                    String::new(),
                ));
            }
            serde_json::from_value::<TextBlockTemplate>(Value::Object(map)).map_err(|error| {
                CommandError::new(
                    "TEXT_BLOCK_IMPORT_PARSE_FAILED",
                    "Text Block template JSON has an invalid structure.",
                    error.to_string(),
                )
            })?
        }
        _ => {
            return Err(CommandError::new(
                "TEXT_BLOCK_IMPORT_PARSE_FAILED",
                "Text Block template JSON must be an object or a rows array.",
                String::new(),
            ))
        }
    };

    template.id.clear();
    template.created_at = 0;
    template.updated_at = 0;
    if let Some(name) = name_override.map(str::trim).filter(|value| !value.is_empty()) {
        template.name = name.to_string();
    }
    if template.name.trim().is_empty() {
        template.name = "Imported Text Block Table".to_string();
    }
    normalize_validate_template(&mut template)?;
    Ok(template)
}

fn import_template_in(
    dir: &Path,
    content: &str,
    name_override: Option<&str>,
) -> CommandResult<TextBlockTemplate> {
    let template = parse_imported_template(content, name_override)?;
    save_template_in(dir, template)
}

fn skill_string_literal(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if ch.is_control() => {}
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn skill_number_literal(value: f64) -> String {
    if !value.is_finite() {
        return "0.0".to_string();
    }
    let normalized = if value == 0.0 { 0.0 } else { value };
    let text = format!("{normalized}");
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

fn build_rows_skill_list(rows: &[TextBlockRow]) -> String {
    if rows.is_empty() {
        return "nil".to_string();
    }
    let items = rows
        .iter()
        .map(|row| {
            format!(
                "(list {} {} {} {} {} {} {})",
                row.id,
                skill_string_literal(&row.name),
                skill_number_literal(row.width),
                skill_number_literal(row.height),
                skill_number_literal(row.line_space),
                skill_number_literal(row.char_space),
                skill_number_literal(row.photo_width),
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("(list {items})")
}

fn parse_u32_list(value: Option<&Value>) -> Vec<u32> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_u64)
                .map(|item| item as u32)
                .collect()
        })
        .unwrap_or_default()
}

fn parse_row_list(value: Option<&Value>, field: &str) -> CommandResult<Vec<TextBlockRow>> {
    let Some(value) = value.cloned() else {
        return Err(CommandError::new(
            "TEXT_BLOCK_RESULT_INVALID",
            "Allegro returned an incomplete Text Block result.",
            format!("Missing {field} array."),
        ));
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    serde_json::from_value(value).map_err(|error| {
        CommandError::new(
            "TEXT_BLOCK_RESULT_INVALID",
            "Allegro returned an invalid Text Block result.",
            format!("Invalid {field}: {error}"),
        )
    })
}

fn lock_undo<'a>(
    state: &'a TextBlockState,
) -> CommandResult<std::sync::MutexGuard<'a, Option<TextBlockUndoSnapshot>>> {
    state.undo.lock().map_err(|_| {
        CommandError::new(
            "TEXT_BLOCK_STATE_LOCK_FAILED",
            "Text Block undo state is unavailable.",
            "The internal undo state lock is poisoned.",
        )
    })
}

fn undo_availability(state: &TextBlockState, design_name: &str) -> (bool, Vec<u32>) {
    let Ok(guard) = state.undo.lock() else {
        return (false, Vec::new());
    };
    match guard.as_ref() {
        Some(snapshot) if snapshot.design_name == design_name => {
            (true, snapshot.created_block_ids.clone())
        }
        _ => (false, Vec::new()),
    }
}

// ── Tauri commands ─────────────────────────────────────────────────────────

#[tauri::command]
pub async fn text_block_list_templates(
    app: AppHandle,
) -> CommandResult<Vec<TextBlockTemplateSummary>> {
    run_blocking_command(move || {
        let dir = template_dir(&app)?;
        list_templates_in(&dir)
    })
    .await
}

#[tauri::command]
pub async fn text_block_get_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<TextBlockTemplate> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        get_template_in(&dir, &id)
    })
    .await
}

#[tauri::command]
pub async fn text_block_save_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<TextBlockTemplate> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            CommandError::new(
                "TEXT_BLOCK_TEMPLATE_MISSING",
                "No Text Block template was provided.",
                "Expected payload.template.",
            )
        })?;
        let template: TextBlockTemplate =
            serde_json::from_value(template_value).map_err(|error| {
                CommandError::new(
                    "TEXT_BLOCK_TEMPLATE_INVALID",
                    "Text Block template is invalid.",
                    error.to_string(),
                )
            })?;
        let dir = template_dir(&app)?;
        save_template_in(&dir, template)
    })
    .await
}

#[tauri::command]
pub async fn text_block_delete_template(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        delete_template_in(&dir, &id)?;
        Ok(json!({ "deleted": id }))
    })
    .await
}

#[tauri::command]
pub async fn text_block_import_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<TextBlockTemplate> {
    run_blocking_command(move || {
        let content = payload
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or("");
        if content.is_empty() {
            return Err(CommandError::new(
                "TEXT_BLOCK_IMPORT_EMPTY",
                "Text Block template JSON is empty.",
                String::new(),
            ));
        }
        let name_override = payload.get("name").and_then(Value::as_str);
        let dir = template_dir(&app)?;
        import_template_in(&dir, content, name_override)
    })
    .await
}

#[tauri::command]
pub async fn text_block_get_current(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let result = bridge::execute_allegro_command(
            &app,
            "boomflow_TextBlock_GetCurrent",
            vec![],
            Some("text_block"),
            false,
            30_000,
        )?;
        let mut parsed = parse_skill_json_ok(
            &result,
            "TEXT_BLOCK_CONTEXT_INVALID",
            "Failed to read the Text Block table from Allegro.",
            "TEXT_BLOCK_CONTEXT_FAILED",
            "Failed to read the Text Block table in Allegro.",
        )?;
        let design_name = parsed
            .get("designName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let state = app.state::<TextBlockState>();
        let (available, created_ids) = undo_availability(&state, &design_name);
        if let Some(object) = parsed.as_object_mut() {
            object.insert("undoAvailable".to_string(), Value::Bool(available));
            object.insert("undoCreatedBlockIds".to_string(), json!(created_ids));
        }
        Ok(parsed)
    })
    .await
}

#[tauri::command]
pub async fn text_block_apply(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let rows_value = payload
            .get("rows")
            .cloned()
            .ok_or_else(|| rows_validation_error("Missing rows array."))?;
        let mut rows: Vec<TextBlockRow> =
            serde_json::from_value(rows_value).map_err(|error| {
                rows_validation_error(format!("Invalid rows: {error}"))
            })?;
        normalize_validate_rows(&mut rows)?;
        if rows.is_empty() {
            return Err(rows_validation_error(
                "At least one Text Block row is required.",
            ));
        }

        let expression = format!(
            "boomflow_TextBlock_Apply({})",
            build_rows_skill_list(&rows)
        );
        let result = bridge::execute_allegro_expression(
            &app,
            &expression,
            Some("text_block"),
            Some("boomflow_TextBlock_Apply"),
            false,
            90_000,
        )?;
        let mut parsed = parse_skill_json_ok(
            &result,
            "TEXT_BLOCK_APPLY_INVALID",
            "Failed to apply the Text Block table in Allegro.",
            "TEXT_BLOCK_APPLY_FAILED",
            "Failed to apply the Text Block table in Allegro.",
        )?;

        let before_blocks = parse_row_list(parsed.get("beforeBlocks"), "beforeBlocks")?;
        let _after_blocks = parse_row_list(parsed.get("afterBlocks"), "afterBlocks")?;
        let updated = parse_u32_list(parsed.get("updated"));
        let created = parse_u32_list(parsed.get("created"));
        let design_name = parsed
            .get("designName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let changed = !updated.is_empty() || !created.is_empty();

        let state = app.state::<TextBlockState>();
        let (available, created_ids) = {
            let mut guard = lock_undo(&state)?;
            if changed {
                *guard = Some(TextBlockUndoSnapshot {
                    design_name: design_name.clone(),
                    before_blocks,
                    created_block_ids: created.clone(),
                });
            }
            match guard.as_ref() {
                Some(snapshot) if snapshot.design_name == design_name => {
                    (true, snapshot.created_block_ids.clone())
                }
                _ => (false, Vec::new()),
            }
        };
        if let Some(object) = parsed.as_object_mut() {
            object.insert("undoAvailable".to_string(), Value::Bool(available));
            object.insert("undoCreatedBlockIds".to_string(), json!(created_ids));
        }
        Ok(parsed)
    })
    .await
}

#[tauri::command]
pub async fn text_block_undo(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let state = app.state::<TextBlockState>();
        let snapshot = {
            let guard = lock_undo(&state)?;
            guard.clone().ok_or_else(|| {
                CommandError::new(
                    "TEXT_BLOCK_UNDO_UNAVAILABLE",
                    "No Text Block import is available to undo.",
                    String::new(),
                )
            })?
        };

        let expression = format!(
            "boomflow_TextBlock_Restore({}, {})",
            build_rows_skill_list(&snapshot.before_blocks),
            skill_string_literal(&snapshot.design_name)
        );
        let result = bridge::execute_allegro_expression(
            &app,
            &expression,
            Some("text_block"),
            Some("boomflow_TextBlock_Restore"),
            false,
            90_000,
        )?;
        let mut parsed = parse_skill_json_ok(
            &result,
            "TEXT_BLOCK_UNDO_INVALID",
            "Failed to undo the Text Block import in Allegro.",
            "TEXT_BLOCK_UNDO_FAILED",
            "Failed to restore the previous Text Block values in Allegro.",
        )?;

        let failed_count = parsed
            .get("failed")
            .and_then(Value::as_array)
            .map(Vec::len)
            .unwrap_or(0);
        let after_blocks = parse_row_list(parsed.get("afterBlocks"), "afterBlocks")
            .unwrap_or_else(|_| Vec::new());
        let after_ids: std::collections::HashSet<u32> =
            after_blocks.iter().map(|row| row.id).collect();
        let remaining_created: Vec<u32> = if after_blocks.is_empty() {
            snapshot.created_block_ids.clone()
        } else {
            snapshot
                .created_block_ids
                .iter()
                .copied()
                .filter(|id| after_ids.contains(id))
                .collect()
        };

        let cleared = if failed_count == 0 {
            let mut guard = lock_undo(&state)?;
            let matches_snapshot = guard
                .as_ref()
                .map(|current| {
                    current.design_name == snapshot.design_name
                        && current.created_block_ids == snapshot.created_block_ids
                        && current.before_blocks == snapshot.before_blocks
                })
                .unwrap_or(false);
            if matches_snapshot {
                *guard = None;
                true
            } else {
                false
            }
        } else {
            false
        };
        let design_name = parsed
            .get("designName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let (available, _) = undo_availability(&state, &design_name);
        if let Some(object) = parsed.as_object_mut() {
            object.insert("createdBlockIds".to_string(), json!(remaining_created));
            object.insert("undoAvailable".to_string(), Value::Bool(available));
            object.insert("cleared".to_string(), Value::Bool(cleared));
        }
        Ok(parsed)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "boomflow_text_block_test_{}_{}",
            name,
            Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).expect("create test dir");
        dir
    }

    fn row(id: u32, name: &str, width: f64, height: f64, line: f64, chars: f64, photo: f64) -> TextBlockRow {
        TextBlockRow {
            id,
            name: name.to_string(),
            width,
            height,
            line_space: line,
            char_space: chars,
            photo_width: photo,
        }
    }

    fn valid_template(name: &str) -> TextBlockTemplate {
        TextBlockTemplate {
            schema_version: TEMPLATE_SCHEMA_VERSION,
            id: String::new(),
            name: name.to_string(),
            base_unit: "mil".to_string(),
            rows: vec![
                row(2, "Name2", 23.0, 31.0, 39.0, 8.0, 5.0),
                row(1, "", 16.0, 25.0, 31.0, 6.0, 0.0),
            ],
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn validates_and_sorts_rows() {
        let mut rows = valid_template("T").rows;
        normalize_validate_rows(&mut rows).expect("valid rows");
        assert_eq!(rows[0].id, 1);
        assert_eq!(rows[1].id, 2);
    }

    #[test]
    fn rejects_invalid_rows() {
        let mut duplicate = vec![row(1, "", 1.0, 1.0, 0.0, 0.0, 0.0), row(1, "", 2.0, 2.0, 0.0, 0.0, 0.0)];
        assert!(normalize_validate_rows(&mut duplicate).is_err());

        let mut zero_height = vec![row(1, "", 1.0, 0.0, 0.0, 0.0, 0.0)];
        assert!(normalize_validate_rows(&mut zero_height).is_err());

        let mut negative = vec![row(1, "", 1.0, 1.0, -1.0, 0.0, 0.0)];
        assert!(normalize_validate_rows(&mut negative).is_err());

        let mut long_name = vec![row(1, "123456789012345", 1.0, 1.0, 0.0, 0.0, 0.0)];
        assert!(normalize_validate_rows(&mut long_name).is_err());

        let mut out_of_range = vec![row(65, "", 1.0, 1.0, 0.0, 0.0, 0.0)];
        assert!(normalize_validate_rows(&mut out_of_range).is_err());

        let mut non_finite = vec![row(1, "", f64::NAN, 1.0, 0.0, 0.0, 0.0)];
        assert!(normalize_validate_rows(&mut non_finite).is_err());
    }

    #[test]
    fn rejects_invalid_template_metadata() {
        let mut empty_name = valid_template("   ");
        assert!(normalize_validate_template(&mut empty_name).is_err());

        let mut bad_unit = valid_template("T");
        bad_unit.base_unit = "mm".to_string();
        assert!(normalize_validate_template(&mut bad_unit).is_err());

        let mut bad_version = valid_template("T");
        bad_version.schema_version = 2;
        assert!(normalize_validate_template(&mut bad_version).is_err());

        let mut long_name = valid_template(&"x".repeat(MAX_TEMPLATE_NAME_CHARS + 1));
        assert!(normalize_validate_template(&mut long_name).is_err());

        let mut empty_rows = valid_template("T");
        empty_rows.rows.clear();
        assert!(normalize_validate_template(&mut empty_rows).is_err());
    }

    #[test]
    fn template_store_roundtrip_backup_and_delete() {
        let dir = test_dir("store");
        let first = save_template_in(&dir, valid_template("Standard")).expect("save new");
        assert!(!first.id.is_empty());
        assert_eq!(first.created_at, first.updated_at);
        assert!(template_file_path(&dir, &first.id).is_file());
        assert!(index_path(&dir).is_file());

        let list = list_templates_in(&dir).expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].row_count, 2);
        assert_eq!(list[0].name, "Standard");

        let loaded = get_template_in(&dir, &first.id).expect("get");
        assert_eq!(loaded.rows[0].id, 1);
        assert_eq!(loaded.rows[1].name, "Name2");

        let mut updated = loaded.clone();
        updated.name = "Renamed".to_string();
        updated.rows[1].width = 30.0;
        let saved = save_template_in(&dir, updated).expect("update");
        assert_eq!(saved.id, first.id);
        assert_eq!(saved.created_at, first.created_at);
        assert!(saved.updated_at >= first.updated_at);
        let bak = backup_path(&template_file_path(&dir, &first.id));
        assert!(bak.is_file(), "template backup should exist");
        let backup_text = fs::read_to_string(&bak).expect("read backup");
        assert!(backup_text.contains("\"Standard\""));

        delete_template_in(&dir, &first.id).expect("delete");
        assert!(!template_file_path(&dir, &first.id).exists());
        assert!(list_templates_in(&dir).expect("list empty").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_template_assigns_new_id_and_honors_override() {
        let dir = test_dir("import");
        let content = r#"{
          "schemaVersion": 1,
          "id": "should-be-ignored",
          "name": "Original",
          "baseUnit": "mil",
          "rows": [
            {"id": 3, "name": "Refdes", "width": 24, "height": 30, "lineSpace": 30, "charSpace": 5, "photoWidth": 4}
          ]
        }"#;
        let imported = import_template_in(&dir, content, Some("Imported")).expect("import");
        assert!(!imported.id.is_empty());
        assert_ne!(imported.id, "should-be-ignored");
        assert_eq!(imported.name, "Imported");
        assert_eq!(imported.rows.len(), 1);
        assert_eq!(imported.rows[0].id, 3);

        let array_content = r#"[{"id": 1, "name": "", "width": 10, "height": 20, "lineSpace": 0, "charSpace": 0, "photoWidth": 0}]"#;
        let from_array = import_template_in(&dir, array_content, None).expect("import array");
        assert_eq!(from_array.name, "Imported Text Block Table");
        assert_eq!(from_array.rows[0].width, 10.0);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn import_rejects_bad_unit_schema_and_payload() {
        let dir = test_dir("import_bad");
        let bad_unit = r#"{"schemaVersion":1,"name":"X","baseUnit":"mm","rows":[]}"#;
        assert!(import_template_in(&dir, bad_unit, None).is_err());
        let bad_version = r#"{"schemaVersion":2,"name":"X","baseUnit":"mil","rows":[]}"#;
        assert!(import_template_in(&dir, bad_version, None).is_err());
        let missing_rows = r#"{"schemaVersion":1,"name":"X"}"#;
        assert!(import_template_in(&dir, missing_rows, None).is_err());
        assert!(import_template_in(&dir, "not json", None).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_files_return_explicit_errors() {
        let dir = test_dir("corrupt");
        fs::write(index_path(&dir), "{broken").expect("write corrupt index");
        let error = list_templates_in(&dir).expect_err("must reject corrupt index");
        assert_eq!(error.code, "TEXT_BLOCK_TEMPLATE_PARSE_FAILED");

        let dir2 = test_dir("corrupt_template");
        let template = save_template_in(&dir2, valid_template("T")).expect("save");
        fs::write(template_file_path(&dir2, &template.id), "{broken").expect("corrupt template");
        let error = get_template_in(&dir2, &template.id).expect_err("must reject corrupt template");
        assert_eq!(error.code, "TEXT_BLOCK_TEMPLATE_PARSE_FAILED");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&dir2);
    }

    #[test]
    fn missing_index_rebuilds_from_template_files() {
        let dir = test_dir("rebuild");
        let template = save_template_in(&dir, valid_template("Rebuild Me")).expect("save");
        fs::remove_file(index_path(&dir)).expect("remove index");
        let list = list_templates_in(&dir).expect("rebuild index");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, template.id);
        assert!(index_path(&dir).is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn skill_expression_escapes_strings_and_numbers() {
        let rows = vec![row(1, "A\"B\\C", 16.0, 25.5, 0.1, 6.0, 4.0)];
        let list = build_rows_skill_list(&rows);
        assert_eq!(
            list,
            "(list (list 1 \"A\\\"B\\\\C\" 16.0 25.5 0.1 6.0 4.0))"
        );
    }

    #[test]
    fn template_update_requires_existing_id() {
        let dir = test_dir("missing");
        let mut template = valid_template("Ghost");
        template.id = "missing-id".to_string();
        let error = save_template_in(&dir, template).expect_err("missing update should fail");
        assert_eq!(error.code, "TEXT_BLOCK_TEMPLATE_NOT_FOUND");
        let _ = fs::remove_dir_all(&dir);
    }
}
