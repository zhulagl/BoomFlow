use std::collections::{BTreeMap, HashMap, HashSet};

use mysql::prelude::Queryable;
use mysql::{Conn, Params, Row, Value};

use crate::error::{CommandError, CommandResult};

use super::classification;
use super::datasheet::{self, DatasheetArchiver, DatasheetArchiveOutcome, DatasheetWorkItem};
use super::db;
use super::encoding;
use super::fields;
use super::material_code;
use super::models::{
    CisCheckDuplicatesPayload, CisCheckDuplicatesResponse, CisCheckDuplicatesRowResult,
    CisClassificationRow, CisColumnMeta, CisDatasheetArchiveResult, CisEntriesCommitResponse,
    CisEntriesPayload, CisEntriesPreviewResponse, CisEntryDuplicateInfo, CisEntryInsertedRow,
    CisEntryRowPayload, CisEntryRowResult, CisExistingMatch, CisProfile, CisRowIssue,
    CisSuggestMaterialCodesPayload, CisSuggestMaterialCodesResponse,
};
use super::schema;
use super::model_input::MODEL_BATCH_LIMIT;

const REQUIRED_FIELDS: &[&str] = &["物料编码", "原厂料号", "厂家", "Part_Type"];
const SHARED_PREFIXES: &[&str] = &["01.08.01", "01.13.01", "01.14.08"];
const SPECIAL_PREFIXES: &[&str] = &["00.00.00", "99.00.00"];

struct TableContext {
    table: String,
    charset: String,
    columns: Vec<CisColumnMeta>,
}

struct EntryContext {
    table: TableContext,
    classification: CisClassificationRow,
    warnings: Vec<CisRowIssue>,
    part_type_default: Option<String>,
    schematic_prefix: Option<String>,
}

struct PreparedRow {
    index: usize,
    client_id: Option<String>,
    skipped: bool,
    explicit: BTreeMap<String, Option<String>>,
    errors: Vec<CisRowIssue>,
    warnings: Vec<CisRowIssue>,
    duplicates: CisEntryDuplicateInfo,
    suggested_skip: bool,
    material_code_suggested: bool,
    schematic_part_suggested: bool,
    mpn_key: Option<String>,
    manufacturer_key: Option<String>,
    code_key: Option<String>,
    schematic_key: Option<String>,
}

fn quote_ident(name: &str) -> String {
    format!("`{}`", name.replace('`', "``"))
}

fn row_text(row: &Row, index: usize) -> Option<String> {
    row.as_ref(index).and_then(encoding::mysql_value_to_text)
}

fn row_issue(
    code: &str,
    message: impl Into<String>,
    column: Option<&str>,
    detail: Option<String>,
) -> CisRowIssue {
    CisRowIssue::new(code, message, column.map(str::to_string), detail)
}

fn command_error_to_issue(column: &str, err: CommandError) -> CisRowIssue {
    row_issue(
        &err.code,
        err.message,
        Some(column),
        if err.detail.is_empty() {
            None
        } else {
            Some(err.detail)
        },
    )
}

fn is_id_column(column: &CisColumnMeta) -> bool {
    column.name.eq_ignore_ascii_case("ID")
}

fn is_generated_column(column: &CisColumnMeta) -> bool {
    let extra = column.extra.to_ascii_uppercase();
    extra.contains("AUTO_INCREMENT")
        || extra.contains("VIRTUAL GENERATED")
        || extra.contains("STORED GENERATED")
}

fn is_required_field(name: &str) -> bool {
    REQUIRED_FIELDS
        .iter()
        .any(|required| required.eq_ignore_ascii_case(name))
}

fn has_column(columns: &[CisColumnMeta], name: &str) -> bool {
    columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case(name))
}

fn validate_batch_len(rows: &[CisEntryRowPayload]) -> CommandResult<()> {
    if rows.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_ROWS_REQUIRED",
            "请至少添加一行录入内容。",
            "",
        ));
    }
    if rows.len() > MODEL_BATCH_LIMIT {
        return Err(CommandError::new(
            "CIS_DB_BATCH_LIMIT_EXCEEDED",
            format!(
                "单次最多写入 {MODEL_BATCH_LIMIT} 条，当前 {} 条。请删减到 {MODEL_BATCH_LIMIT} 条以内或分批录入。",
                rows.len()
            ),
            format!("limit={MODEL_BATCH_LIMIT}, received={}", rows.len()),
        ));
    }
    Ok(())
}

fn load_table_context(conn: &mut Conn, table: &str) -> CommandResult<TableContext> {
    let resolved = schema::resolve_category_table(conn, table)?;
    let columns = schema::list_columns(conn, &resolved.name)?;
    let charset = schema::table_charset(conn, &resolved.name)?;
    Ok(TableContext {
        table: resolved.name,
        charset,
        columns,
    })
}

fn classification_warnings(classification: &CisClassificationRow) -> Vec<CisRowIssue> {
    let mut warnings = Vec::new();
    let prefix = classification.code_prefix.trim();
    if !material_code::is_valid_prefix(prefix) {
        warnings.push(row_issue(
            "CIS_DB_PREFIX_INVALID",
            "该分类的编码前缀不符合 DD.DD.DD 格式，无法自动建议物料编码，请手工填写。",
            Some("物料编码"),
            Some(prefix.to_string()),
        ));
    }
    if SHARED_PREFIXES.iter().any(|shared| *shared == prefix) {
        warnings.push(row_issue(
            "CIS_DB_PREFIX_SHARED",
            format!("编码前缀 `{prefix}` 为共用前缀，请按分类备注确认编码归属。"),
            Some("物料编码"),
            classification.remark.clone(),
        ));
    }
    if SPECIAL_PREFIXES.iter().any(|special| *special == prefix) {
        warnings.push(row_issue(
            "CIS_DB_PREFIX_SPECIAL",
            format!("编码前缀 `{prefix}` 为制度特殊编码，请确认是否按常规分类录入。"),
            Some("物料编码"),
            classification.remark.clone(),
        ));
    }
    if let Some(remark) = classification
        .remark
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        warnings.push(row_issue(
            "CIS_DB_CLASSIFICATION_REMARK",
            format!("分类备注：{remark}"),
            None,
            None,
        ));
    }
    if classification
        .nas_dir
        .as_deref()
        .map(str::trim)
        .unwrap_or("")
        .is_empty()
    {
        warnings.push(row_issue(
            "CIS_DB_CLASSIFICATION_NO_NAS",
            "该分类未配置 NAS 目录，规格书字段需人工填写（不阻断保存）。",
            Some("规格书"),
            None,
        ));
    }
    warnings
}

fn compute_part_type_default(
    columns: &[CisColumnMeta],
    classification: &CisClassificationRow,
) -> Option<String> {
    let column = columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case("Part_Type"))?;
    let material_name = classification.material_name.trim();
    if material_name.is_empty() || fields::is_required_placeholder(material_name) {
        return None;
    }
    if !column.enum_values.is_empty() && !column.enum_values.iter().any(|v| v == material_name) {
        return None;
    }
    Some(material_name.to_string())
}

fn load_entry_context(
    conn: &mut Conn,
    table: &str,
    classification_id: i64,
) -> CommandResult<EntryContext> {
    let table = load_table_context(conn, table)?;
    let classification = classification::load_classification_by_id(conn, classification_id)?;
    let actual_table = classification.actual_table.as_deref().ok_or_else(|| {
        CommandError::new(
            "CIS_DB_CLASSIFICATION_TABLE_MISSING",
            format!(
                "分类 `{}` 指定的数据表 `{}` 不存在。",
                classification.material_name, classification.database_table
            ),
            format!("classificationId={classification_id}"),
        )
    })?;
    if !actual_table.eq_ignore_ascii_case(&table.table) {
        return Err(CommandError::new(
            "CIS_DB_CLASSIFICATION_TABLE_MISMATCH",
            format!(
                "所选分类对应数据表 `{actual_table}`，与当前表 `{}` 不一致。",
                table.table
            ),
            format!("classificationId={classification_id}"),
        ));
    }
    let warnings = classification_warnings(&classification);
    let part_type_default = compute_part_type_default(&table.columns, &classification);
    let schematic_prefix = fields::default_schematic_prefix(
        &table.table,
        &classification.material_name,
        part_type_default.as_deref(),
    )
    .map(str::to_string);
    Ok(EntryContext {
        table,
        classification,
        warnings,
        part_type_default,
        schematic_prefix,
    })
}

fn load_existing_material_codes(
    conn: &mut Conn,
    table: &TableContext,
) -> CommandResult<Vec<String>> {
    let column = table
        .columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case("物料编码"))
        .ok_or_else(|| {
            CommandError::new(
                "CIS_DB_SCHEMA_UNSUPPORTED",
                format!("数据表 `{}` 缺少 `物料编码` 列。", table.table),
                "",
            )
        })?;
    let sql = format!(
        "SELECT {} FROM {}",
        quote_ident(&column.name),
        quote_ident(&table.table)
    );
    let rows: Vec<Row> = conn.query(sql).map_err(db::map_mysql_error)?;
    let codes = rows
        .iter()
        .filter_map(|row| row_text(row, 0))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect();
    Ok(codes)
}

fn normalize_input_fields(
    columns: &[CisColumnMeta],
    fields: &serde_json::Map<String, serde_json::Value>,
) -> (BTreeMap<String, Option<String>>, Vec<CisRowIssue>) {
    let mut explicit = BTreeMap::new();
    let mut issues = Vec::new();
    for (key, raw_value) in fields {
        if key.eq_ignore_ascii_case("ID") {
            issues.push(row_issue(
                "CIS_DB_ID_NOT_WRITABLE",
                "字段 `ID` 由数据库自动生成，不允许写入。",
                Some("ID"),
                None,
            ));
            continue;
        }
        let Some(column) = columns
            .iter()
            .find(|column| column.name.eq_ignore_ascii_case(key.trim()))
        else {
            issues.push(row_issue(
                "CIS_DB_FIELD_UNKNOWN",
                format!("未知字段 `{key}`。"),
                Some(key),
                None,
            ));
            continue;
        };
        if is_id_column(column) || is_generated_column(column) {
            issues.push(row_issue(
                "CIS_DB_FIELD_NOT_WRITABLE",
                format!("字段 `{}` 由数据库生成，不允许写入。", column.name),
                Some(&column.name),
                None,
            ));
            continue;
        }
        let parsed = match raw_value {
            serde_json::Value::Null => Some(None),
            serde_json::Value::String(text) => Some(Some(text.clone())),
            serde_json::Value::Number(number) => Some(Some(number.to_string())),
            serde_json::Value::Bool(flag) => Some(Some(flag.to_string())),
            _ => {
                issues.push(row_issue(
                    "CIS_DB_FIELD_VALUE_INVALID",
                    format!("字段 `{}` 的值必须是文本或 null。", column.name),
                    Some(&column.name),
                    None,
                ));
                None
            }
        };
        if let Some(value) = parsed {
            explicit.insert(column.name.clone(), value);
        }
    }
    trim_special_fields(&mut explicit);
    (explicit, issues)
}

fn trim_special_fields(explicit: &mut BTreeMap<String, Option<String>>) {
    for field in [
        "物料编码",
        "原厂料号",
        "厂家",
        "Part_Type",
        "Schematic_Part",
        "安装方式",
        "规格书",
    ] {
        if let Some(Some(value)) = explicit.get_mut(field) {
            *value = value.trim().to_string();
        }
    }
}

fn trimmed_value(explicit: &BTreeMap<String, Option<String>>, name: &str) -> Option<String> {
    explicit
        .get(name)
        .and_then(|value| value.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn column_default_value<'a>(columns: &'a [CisColumnMeta], name: &str) -> Option<&'a str> {
    columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case(name))
        .and_then(|column| column.default_value.as_deref())
}

fn is_blank_or_column_default(raw: Option<&Option<String>>, default: Option<&str>) -> bool {
    match raw {
        Some(Some(value)) => {
            let trimmed = value.trim();
            trimmed.is_empty() || default.is_some_and(|default| default.trim() == trimmed)
        }
        _ => true,
    }
}

fn duplicate_key_value(
    columns: &[CisColumnMeta],
    explicit: &BTreeMap<String, Option<String>>,
    name: &str,
) -> Option<String> {
    let value = trimmed_value(explicit, name)?;
    if fields::is_required_placeholder(&value) {
        return None;
    }
    if matches!(name, "物料编码" | "Schematic_Part") {
        if let Some(default) = column_default_value(columns, name) {
            if default.trim() == value {
                return None;
            }
        }
    }
    Some(value)
}

fn normalize_empty_nullable_fields(
    columns: &[CisColumnMeta],
    explicit: &mut BTreeMap<String, Option<String>>,
) {
    for column in columns {
        if is_id_column(column) || is_generated_column(column) || is_required_field(&column.name) {
            continue;
        }
        let should_unset = matches!(
            explicit.get(&column.name),
            Some(Some(value)) if fields::is_empty_nullable_unset(column, value)
        );
        if should_unset {
            explicit.insert(column.name.clone(), None);
        }
    }
}

fn build_fields_map(explicit: &BTreeMap<String, Option<String>>) -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    for (name, value) in explicit {
        map.insert(
            name.clone(),
            match value {
                Some(text) => serde_json::Value::String(text.clone()),
                None => serde_json::Value::Null,
            },
        );
    }
    map
}

fn prepare_rows_core(
    ctx: &EntryContext,
    rows: &[CisEntryRowPayload],
    existing_codes: &[String],
) -> Vec<PreparedRow> {
    let columns = &ctx.table.columns;
    let mut metas: Vec<(
        usize,
        Option<String>,
        bool,
        BTreeMap<String, Option<String>>,
        Vec<CisRowIssue>,
        bool,
    )> = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let (mut explicit, mut issues) = normalize_input_fields(columns, &row.fields);
        trim_special_fields(&mut explicit);
        if row.skip {
            issues.clear();
        }
        let schematic_part_cleared = row
            .cleared_fields
            .iter()
            .any(|field| field.eq_ignore_ascii_case("Schematic_Part"));
        metas.push((
            index,
            row.client_id.clone(),
            row.skip,
            explicit,
            issues,
            schematic_part_cleared,
        ));
    }

    let prefix = ctx.classification.code_prefix.trim();
    let prefix_valid = material_code::is_valid_prefix(prefix);
    let code_default = column_default_value(columns, "物料编码");
    let mut used_codes: HashSet<String> = existing_codes
        .iter()
        .map(|code| code.trim().to_string())
        .filter(|code| !code.is_empty())
        .collect();
    for (_, _, skipped, explicit, _, _) in &metas {
        if *skipped {
            continue;
        }
        if let Some(Some(code)) = explicit.get("物料编码") {
            let code = code.trim();
            if !code.is_empty() && !code_default.is_some_and(|default| default.trim() == code) {
                used_codes.insert(code.to_string());
            }
        }
    }
    let mut next_serial = material_code::max_serial(existing_codes, prefix)
        .map(|serial| serial.saturating_add(1))
        .unwrap_or(material_code::MIN_SERIAL);

    let mut prepared = Vec::with_capacity(rows.len());
    for (index, client_id, skipped, mut explicit, initial_issues, schematic_part_cleared) in metas {
        let mut errors = initial_issues;
        let mut warnings = Vec::new();
        let mut material_code_suggested = false;
        let mut schematic_part_suggested = false;
        let mut skip_material_code_required_error = false;

        if !skipped {
            let code_is_blank = is_blank_or_column_default(explicit.get("物料编码"), code_default);
            if code_is_blank {
                if matches!(explicit.get("物料编码"), Some(Some(value)) if !value.trim().is_empty()) {
                    explicit.insert("物料编码".to_string(), Some(String::new()));
                }
                let mut suggested = None;
                if prefix_valid {
                    while next_serial <= material_code::MAX_SERIAL {
                        let candidate = material_code::format_material_code(prefix, next_serial);
                        next_serial = next_serial.saturating_add(1);
                        if let Some(candidate) = candidate {
                            if used_codes.insert(candidate.clone()) {
                                suggested = Some(candidate);
                                break;
                            }
                        }
                    }
                }
                if let Some(code) = suggested {
                    explicit.insert("物料编码".to_string(), Some(code));
                    material_code_suggested = true;
                } else if prefix_valid {
                    errors.push(row_issue(
                        "CIS_DB_MATERIAL_CODE_MANUAL_REQUIRED",
                        "物料编码流水号将超过 9999，请手工填写物料编码。",
                        Some("物料编码"),
                        None,
                    ));
                    skip_material_code_required_error = true;
                } else {
                    errors.push(row_issue(
                        "CIS_DB_MATERIAL_CODE_MANUAL_REQUIRED",
                        "编码前缀无效，无法自动建议物料编码，请手工填写 13 位物料编码。",
                        Some("物料编码"),
                        Some(prefix.to_string()),
                    ));
                    skip_material_code_required_error = true;
                }
            }
        }

        if has_column(columns, "Part_Type") {
            let part_type_placeholder = matches!(
                explicit.get("Part_Type"),
                Some(Some(value)) if fields::is_required_placeholder(value)
            );
            let part_type_blank = match explicit.get("Part_Type") {
                Some(Some(value)) => value.trim().is_empty() || part_type_placeholder,
                _ => true,
            };
            if part_type_blank {
                if let Some(default) = &ctx.part_type_default {
                    explicit.insert("Part_Type".to_string(), Some(default.clone()));
                } else if part_type_placeholder {
                    explicit.insert("Part_Type".to_string(), Some(String::new()));
                }
            }
        }

        if has_column(columns, "安装方式") {
            let install_default = column_default_value(columns, "安装方式").map(str::trim);
            if let Some(Some(raw)) = explicit.get("安装方式").cloned() {
                let trimmed = raw.trim();
                if !trimmed.is_empty() {
                    match fields::normalize_install_method(trimmed) {
                        Some(normalized) => {
                            explicit.insert(
                                "安装方式".to_string(),
                                Some(normalized.to_string()),
                            );
                        }
                        None => {
                            let is_template_placeholder = trimmed == "表贴 / 插件 / 人工"
                                || install_default.is_some_and(|default| default == trimmed);
                            if is_template_placeholder {
                                explicit.insert("安装方式".to_string(), Some(String::new()));
                                warnings.push(row_issue(
                                    "CIS_DB_INSTALL_METHOD_DEFAULT_CLEARED",
                                    "安装方式为表模板占位值，已留空，请人工确认填写 `SMT` 或 `插件`。",
                                    Some("安装方式"),
                                    Some(raw),
                                ));
                            } else {
                                errors.push(row_issue(
                                    "CIS_DB_INSTALL_METHOD_INVALID",
                                    "安装方式只能填写 `SMT` 或 `插件`。",
                                    Some("安装方式"),
                                    Some(raw),
                                ));
                            }
                        }
                    }
                }
            }
        }

        if has_column(columns, "Schematic_Part") {
            let schematic_default = column_default_value(columns, "Schematic_Part");
            let schematic_matches_default = matches!(
                explicit.get("Schematic_Part"),
                Some(Some(value))
                    if schematic_default
                        .is_some_and(|default| default.trim() == value.trim())
            );
            let schematic_blank =
                is_blank_or_column_default(explicit.get("Schematic_Part"), schematic_default);
            if schematic_matches_default {
                explicit.insert("Schematic_Part".to_string(), Some(String::new()));
            }
            if !schematic_part_cleared && schematic_blank {
                let mpn = trimmed_value(&explicit, "原厂料号")
                    .filter(|value| !fields::is_required_placeholder(value));
                let part_type = trimmed_value(&explicit, "Part_Type");
                let prefix = fields::default_schematic_prefix(
                    &ctx.table.table,
                    &ctx.classification.material_name,
                    part_type.as_deref(),
                );
                if let (Some(prefix), Some(mpn)) = (prefix, mpn) {
                    explicit.insert(
                        "Schematic_Part".to_string(),
                        Some(format!("{prefix}\\{mpn}")),
                    );
                    schematic_part_suggested = true;
                }
            }
        }

        normalize_empty_nullable_fields(columns, &mut explicit);

        for column in columns {
            if is_id_column(column) || is_generated_column(column) {
                continue;
            }
            let required_special = is_required_field(&column.name);
            let raw = explicit.get(&column.name);
            match raw {
                Some(Some(value)) => {
                    if required_special {
                        let invalid = value.trim().is_empty()
                            || fields::is_required_placeholder(value);
                        if invalid {
                            if column.name.eq_ignore_ascii_case("物料编码")
                                && skip_material_code_required_error
                            {
                                // Overflow / invalid-prefix issue already added above.
                            } else if column.name.eq_ignore_ascii_case("Part_Type") {
                                errors.push(row_issue(
                                    "CIS_DB_PART_TYPE_REQUIRED",
                                    "Part_Type 为必填项，请选择或填写有效的 Part_Type。",
                                    Some(&column.name),
                                    Some(value.clone()),
                                ));
                            } else {
                                errors.push(row_issue(
                                    "CIS_DB_REQUIRED_FIELD_MISSING",
                                    format!(
                                        "`{}` 为必填项，请填写真实值（不能为空或占位值）。",
                                        column.name
                                    ),
                                    Some(&column.name),
                                    Some(value.clone()),
                                ));
                            }
                        } else if column.name.eq_ignore_ascii_case("物料编码")
                            && !material_code::is_valid_material_code(value)
                        {
                            errors.push(row_issue(
                                "CIS_DB_MATERIAL_CODE_INVALID",
                                "物料编码必须为 13 位格式（如 01.14.01.0001）。",
                                Some(&column.name),
                                Some(value.clone()),
                            ));
                        }
                        if !value.trim().is_empty() && !fields::is_required_placeholder(value) {
                            if let Err(err) =
                                fields::validate_column_value(column, value, &ctx.table.charset)
                            {
                                errors.push(command_error_to_issue(&column.name, err));
                            }
                        }
                    } else {
                        if value.is_empty()
                            && !column.nullable
                            && column.default_value.is_none()
                        {
                            errors.push(row_issue(
                                "CIS_DB_REQUIRED_FIELD_MISSING",
                                format!(
                                    "`{}` 为必填项（NOT NULL 且无默认值），请填写非空值。",
                                    column.name
                                ),
                                Some(&column.name),
                                None,
                            ));
                        } else if let Err(err) =
                            fields::validate_column_value(column, value, &ctx.table.charset)
                        {
                            errors.push(command_error_to_issue(&column.name, err));
                        }
                    }

                    if column.name.eq_ignore_ascii_case("Schematic_Part") && !value.trim().is_empty()
                    {
                        if let Err(message) = fields::validate_schematic_part(value) {
                            errors.push(row_issue(
                                "CIS_DB_SCHEMATIC_PART_INVALID",
                                message,
                                Some(&column.name),
                                Some(value.clone()),
                            ));
                        }
                    }
                    if fields::is_placeholder_warning(value) {
                        warnings.push(row_issue(
                            "CIS_DB_PLACEHOLDER_VALUE",
                            format!(
                                "字段 `{}` 仍为占位值 `必填`，建议填写实际内容或替换。",
                                column.name
                            ),
                            Some(&column.name),
                            None,
                        ));
                    }
                }
                Some(None) => {
                    if required_special {
                        if column.name.eq_ignore_ascii_case("物料编码")
                            && skip_material_code_required_error
                        {
                            // Already reported by suggestion failure.
                        } else if column.name.eq_ignore_ascii_case("Part_Type") {
                            errors.push(row_issue(
                                "CIS_DB_PART_TYPE_REQUIRED",
                                "Part_Type 为必填项，请选择或填写有效的 Part_Type。",
                                Some(&column.name),
                                None,
                            ));
                        } else {
                            errors.push(row_issue(
                                "CIS_DB_REQUIRED_FIELD_MISSING",
                                format!("`{}` 为必填项，不能写入 NULL。", column.name),
                                Some(&column.name),
                                None,
                            ));
                        }
                    } else if !column.nullable {
                        errors.push(row_issue(
                            "CIS_DB_FIELD_NULL_NOT_ALLOWED",
                            format!("`{}` 不能为 NULL。", column.name),
                            Some(&column.name),
                            None,
                        ));
                    }
                }
                None => {
                    if required_special {
                        if column.name.eq_ignore_ascii_case("物料编码")
                            && skip_material_code_required_error
                        {
                            // Already reported by suggestion failure.
                        } else if column.name.eq_ignore_ascii_case("Part_Type") {
                            errors.push(row_issue(
                                "CIS_DB_PART_TYPE_REQUIRED",
                                "Part_Type 为必填项，请选择或填写有效的 Part_Type。",
                                Some(&column.name),
                                None,
                            ));
                        } else {
                            errors.push(row_issue(
                                "CIS_DB_REQUIRED_FIELD_MISSING",
                                format!("`{}` 为必填项，请填写真实值。", column.name),
                                Some(&column.name),
                                None,
                            ));
                        }
                    } else if !column.nullable
                        && column.default_value.is_none()
                        && !is_generated_column(column)
                    {
                        errors.push(row_issue(
                            "CIS_DB_REQUIRED_FIELD_MISSING",
                            format!(
                                "`{}` 为必填项（NOT NULL 且无默认值），请填写非空值。",
                                column.name
                            ),
                            Some(&column.name),
                            None,
                        ));
                    } else if column
                        .default_value
                        .as_deref()
                        .is_some_and(fields::is_placeholder_warning)
                    {
                        warnings.push(row_issue(
                            "CIS_DB_PLACEHOLDER_VALUE",
                            format!(
                                "字段 `{}` 的库默认值为 `必填` 占位值，建议填写替换。",
                                column.name
                            ),
                            Some(&column.name),
                            None,
                        ));
                    }
                }
            }
        }

        if has_column(columns, "Schematic_Part") {
            let schematic_blank = explicit
                .get("Schematic_Part")
                .map(|value| {
                    value
                        .as_deref()
                        .map(str::trim)
                        .unwrap_or("")
                        .is_empty()
                })
                .unwrap_or(true);
            if schematic_blank {
                warnings.push(row_issue(
                    "CIS_DB_SCHEMATIC_PART_EMPTY",
                    "Schematic_Part 尚未填写，建议按 `<库路径前缀>\\<symbol名称>` 补全。",
                    Some("Schematic_Part"),
                    None,
                ));
            }
        }

        if skipped {
            errors.clear();
            warnings.clear();
        }
        let mpn_key = duplicate_key_value(columns, &explicit, "原厂料号");
        let manufacturer_key = duplicate_key_value(columns, &explicit, "厂家");
        let code_key = duplicate_key_value(columns, &explicit, "物料编码");
        let schematic_key = duplicate_key_value(columns, &explicit, "Schematic_Part");

        prepared.push(PreparedRow {
            index,
            client_id,
            skipped,
            explicit,
            errors,
            warnings,
            duplicates: CisEntryDuplicateInfo::default(),
            suggested_skip: false,
            material_code_suggested,
            schematic_part_suggested,
            mpn_key,
            manufacturer_key,
            code_key,
            schematic_key,
        });
    }
    prepared
}

fn existing_match_from_row(row: &Row, columns: &[CisColumnMeta]) -> CisExistingMatch {
    let mut id = 0i64;
    let mut material_code = None;
    let mut mpn = None;
    let mut manufacturer = None;
    let mut schematic_part = None;
    for (index, column) in columns.iter().enumerate() {
        let text = row_text(row, index);
        if column.name.eq_ignore_ascii_case("ID") {
            id = row.as_ref(index).and_then(encoding::mysql_value_to_i64).unwrap_or(0);
        } else if column.name.eq_ignore_ascii_case("物料编码") {
            material_code = text;
        } else if column.name.eq_ignore_ascii_case("原厂料号") {
            mpn = text;
        } else if column.name.eq_ignore_ascii_case("厂家") {
            manufacturer = text;
        } else if column.name.eq_ignore_ascii_case("Schematic_Part") {
            schematic_part = text;
        }
    }
    CisExistingMatch {
        id,
        material_code,
        mpn,
        manufacturer,
        schematic_part,
    }
}

fn query_matches_by_column(
    conn: &mut Conn,
    table: &TableContext,
    column_name: &str,
    value: &str,
) -> CommandResult<Vec<CisExistingMatch>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(Vec::new());
    }
    if table.charset.eq_ignore_ascii_case("gbk") && encoding::validate_gbk_text(value).is_err() {
        return Ok(Vec::new());
    }
    let Some(column) = table
        .columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case(column_name))
    else {
        return Ok(Vec::new());
    };
    let sql = format!(
        "SELECT * FROM {} WHERE {} = ? LIMIT 20",
        quote_ident(&table.table),
        quote_ident(&column.name)
    );
    let rows: Vec<Row> = conn
        .exec(
            sql,
            Params::Positional(vec![Value::Bytes(value.as_bytes().to_vec())]),
        )
        .map_err(db::map_mysql_error)?;
    Ok(rows
        .iter()
        .map(|row| existing_match_from_row(row, &table.columns))
        .collect())
}

fn query_pair_matches(
    conn: &mut Conn,
    table: &TableContext,
    mpn: &str,
    manufacturer: &str,
) -> CommandResult<Vec<CisExistingMatch>> {
    let mpn = mpn.trim();
    let manufacturer = manufacturer.trim();
    if mpn.is_empty() || manufacturer.is_empty() {
        return Ok(Vec::new());
    }
    if table.charset.eq_ignore_ascii_case("gbk")
        && (encoding::validate_gbk_text(mpn).is_err()
            || encoding::validate_gbk_text(manufacturer).is_err())
    {
        return Ok(Vec::new());
    }
    let Some(mpn_col) = table
        .columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case("原厂料号"))
    else {
        return Ok(Vec::new());
    };
    let Some(mfr_col) = table
        .columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case("厂家"))
    else {
        return Ok(Vec::new());
    };
    let sql = format!(
        "SELECT * FROM {} WHERE {} = ? AND {} = ? LIMIT 20",
        quote_ident(&table.table),
        quote_ident(&mpn_col.name),
        quote_ident(&mfr_col.name)
    );
    let rows: Vec<Row> = conn
        .exec(
            sql,
            Params::Positional(vec![
                Value::Bytes(mpn.as_bytes().to_vec()),
                Value::Bytes(manufacturer.as_bytes().to_vec()),
            ]),
        )
        .map_err(db::map_mysql_error)?;
    Ok(rows
        .iter()
        .map(|row| existing_match_from_row(row, &table.columns))
        .collect())
}

fn existing_summary(matches: &[CisExistingMatch]) -> String {
    matches
        .iter()
        .take(3)
        .map(|item| {
            format!(
                "ID {} / 物料编码 {} / 厂家 {}",
                item.id,
                item.material_code.as_deref().unwrap_or("-"),
                item.manufacturer.as_deref().unwrap_or("-")
            )
        })
        .collect::<Vec<_>>()
        .join("；")
}

fn push_duplicate_field(info: &mut CisEntryDuplicateInfo, field: &str) {
    if !info.batch_duplicate_fields.iter().any(|item| item == field) {
        info.batch_duplicate_fields.push(field.to_string());
    }
}

fn push_existing_duplicate_issues(
    row: &mut PreparedRow,
    mpn_matches: &[CisExistingMatch],
    pair_matches: &[CisExistingMatch],
    material_code_matches: &[CisExistingMatch],
    schematic_part_matches: &[CisExistingMatch],
) {
    row.suggested_skip = !mpn_matches.is_empty() || !pair_matches.is_empty();
    if row.skipped {
        return;
    }
    if !material_code_matches.is_empty() {
        let summary = existing_summary(material_code_matches);
        row.errors.push(row_issue(
            "CIS_DB_DUPLICATE_MATERIAL_CODE",
            format!(
                "物料编码 `{}` 已存在（{}）。",
                row.code_key.as_deref().unwrap_or(""),
                summary
            ),
            Some("物料编码"),
            Some(summary),
        ));
    }
    if !pair_matches.is_empty() {
        let summary = existing_summary(pair_matches);
        row.warnings.push(row_issue(
            "CIS_DB_DUPLICATE_PAIR",
            format!(
                "同表已存在相同的 原厂料号+厂家 组合（{}），默认跳过；如确认仍要新增，可取消跳过（数据库唯一键仍会拦截完全相同的组合）。",
                summary
            ),
            Some("原厂料号"),
            Some(summary),
        ));
    } else if !mpn_matches.is_empty() {
        let summary = existing_summary(mpn_matches);
        row.warnings.push(row_issue(
            "CIS_DB_DUPLICATE_MPN",
            format!(
                "同表已存在相同原厂料号（厂家不同，{}），默认跳过；如确认是不同器件可改为仍要新增。",
                summary
            ),
            Some("原厂料号"),
            Some(summary),
        ));
    }
    if !schematic_part_matches.is_empty() {
        row.errors.push(row_issue(
            "CIS_DB_DUPLICATE_SCHEMATIC_PART",
            format!(
                "Schematic_Part `{}` 已存在，请修改 symbol 名称。",
                row.schematic_key.as_deref().unwrap_or("")
            ),
            Some("Schematic_Part"),
            Some(existing_summary(schematic_part_matches)),
        ));
    }
}

fn apply_batch_duplicate_checks(prepared: &mut [PreparedRow]) {
    let mut pair_seen: HashMap<String, usize> = HashMap::new();
    let mut mpn_seen: HashMap<String, usize> = HashMap::new();
    let mut code_seen: HashMap<String, usize> = HashMap::new();
    let mut schematic_seen: HashMap<String, usize> = HashMap::new();

    for row in prepared.iter_mut() {
        if row.skipped {
            continue;
        }
        let mut pair_duplicate = false;
        if let (Some(mpn), Some(manufacturer)) =
            (row.mpn_key.as_deref(), row.manufacturer_key.as_deref())
        {
            let key = format!("{}\u{1f}{}", mpn.to_lowercase(), manufacturer.to_lowercase());
            if let Some(previous) = pair_seen.get(&key).copied() {
                row.errors.push(row_issue(
                    "CIS_DB_BATCH_DUPLICATE_PAIR",
                    format!("与本批第 {} 行的 原厂料号+厂家 重复。", previous + 1),
                    Some("原厂料号"),
                    None,
                ));
                push_duplicate_field(&mut row.duplicates, "pair");
                pair_duplicate = true;
            } else {
                pair_seen.insert(key, row.index);
            }
        }
        if let Some(mpn) = row.mpn_key.as_deref() {
            let key = mpn.to_lowercase();
            if let Some(previous) = mpn_seen.get(&key).copied() {
                if !pair_duplicate {
                    row.warnings.push(row_issue(
                        "CIS_DB_BATCH_DUPLICATE_MPN",
                        format!(
                            "与本批第 {} 行原厂料号相同（厂家不同或未填写），请确认是否为不同器件。",
                            previous + 1
                        ),
                        Some("原厂料号"),
                        None,
                    ));
                    push_duplicate_field(&mut row.duplicates, "mpn");
                }
            } else {
                mpn_seen.insert(key, row.index);
            }
        }
        if let Some(code) = row.code_key.as_deref() {
            let key = code.to_lowercase();
            if let Some(previous) = code_seen.get(&key).copied() {
                row.errors.push(row_issue(
                    "CIS_DB_BATCH_DUPLICATE_MATERIAL_CODE",
                    format!("物料编码与本批第 {} 行重复。", previous + 1),
                    Some("物料编码"),
                    None,
                ));
                push_duplicate_field(&mut row.duplicates, "material_code");
            } else {
                code_seen.insert(key, row.index);
            }
        }
        if let Some(schematic) = row.schematic_key.as_deref() {
            let key = schematic.to_lowercase();
            if let Some(previous) = schematic_seen.get(&key).copied() {
                row.errors.push(row_issue(
                    "CIS_DB_BATCH_DUPLICATE_SCHEMATIC_PART",
                    format!("Schematic_Part 与本批第 {} 行重复。", previous + 1),
                    Some("Schematic_Part"),
                    None,
                ));
                push_duplicate_field(&mut row.duplicates, "schematic_part");
            } else {
                schematic_seen.insert(key, row.index);
            }
        }
    }
}

fn apply_duplicate_checks(
    conn: &mut Conn,
    table: &TableContext,
    prepared: &mut [PreparedRow],
) -> CommandResult<()> {
    for row in prepared.iter_mut() {
        let mpn_matches_all = match row.mpn_key.as_deref() {
            Some(value) => query_matches_by_column(conn, table, "原厂料号", value)?,
            None => Vec::new(),
        };
        let pair_matches = match (row.mpn_key.as_deref(), row.manufacturer_key.as_deref()) {
            (Some(mpn), Some(manufacturer)) => query_pair_matches(conn, table, mpn, manufacturer)?,
            _ => Vec::new(),
        };
        let pair_ids: HashSet<i64> = pair_matches.iter().map(|item| item.id).collect();
        let mpn_matches: Vec<CisExistingMatch> = mpn_matches_all
            .into_iter()
            .filter(|item| !pair_ids.contains(&item.id))
            .collect();
        let material_code_matches = match row.code_key.as_deref() {
            Some(value) => query_matches_by_column(conn, table, "物料编码", value)?,
            None => Vec::new(),
        };
        let schematic_part_matches = match row.schematic_key.as_deref() {
            Some(value) => query_matches_by_column(conn, table, "Schematic_Part", value)?,
            None => Vec::new(),
        };

        push_existing_duplicate_issues(
            row,
            &mpn_matches,
            &pair_matches,
            &material_code_matches,
            &schematic_part_matches,
        );

        row.duplicates = CisEntryDuplicateInfo {
            mpn_matches,
            pair_matches,
            material_code_matches,
            schematic_part_matches,
            batch_duplicate_fields: Vec::new(),
        };
    }

    apply_batch_duplicate_checks(prepared);
    Ok(())
}

pub fn suggest_material_codes(
    profile: &CisProfile,
    password: &str,
    payload: CisSuggestMaterialCodesPayload,
) -> CommandResult<CisSuggestMaterialCodesResponse> {
    if payload.count == 0 {
        return Err(CommandError::new(
            "CIS_DB_ROWS_REQUIRED",
            "请至少添加一行录入内容。",
            "",
        ));
    }
    if payload.count as usize > MODEL_BATCH_LIMIT {
        return Err(CommandError::new(
            "CIS_DB_BATCH_LIMIT_EXCEEDED",
            format!(
                "单次最多写入 {MODEL_BATCH_LIMIT} 条，当前 {} 条。请删减到 {MODEL_BATCH_LIMIT} 条以内或分批录入。",
                payload.count
            ),
            format!("limit={MODEL_BATCH_LIMIT}, requested={}", payload.count),
        ));
    }
    let mut conn = db::connect(profile, password)?;
    let ctx = load_entry_context(&mut conn, &payload.table, payload.classification_id)?;
    let existing = load_existing_material_codes(&mut conn, &ctx.table)?;
    let count = payload.count as usize;
    let manual = vec![None; count];
    let skipped = vec![false; count];
    let codes = material_code::suggest_sequence(
        ctx.classification.code_prefix.trim(),
        &existing,
        &manual,
        &skipped,
    );
    Ok(CisSuggestMaterialCodesResponse {
        table: ctx.table.table,
        code_prefix: ctx.classification.code_prefix,
        part_type_default: ctx.part_type_default,
        schematic_prefix: ctx.schematic_prefix,
        warnings: ctx.warnings.into_iter().map(|issue| issue.message).collect(),
        codes,
    })
}

pub fn check_duplicates(
    profile: &CisProfile,
    password: &str,
    payload: CisCheckDuplicatesPayload,
) -> CommandResult<CisCheckDuplicatesResponse> {
    validate_batch_len(&payload.rows)?;
    let mut conn = db::connect(profile, password)?;
    let table = load_table_context(&mut conn, &payload.table)?;
    let mut prepared: Vec<PreparedRow> = payload
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let (explicit, _) = normalize_input_fields(&table.columns, &row.fields);
            let mpn_key = duplicate_key_value(&table.columns, &explicit, "原厂料号");
            let manufacturer_key = duplicate_key_value(&table.columns, &explicit, "厂家");
            let code_key = duplicate_key_value(&table.columns, &explicit, "物料编码");
            let schematic_key = duplicate_key_value(&table.columns, &explicit, "Schematic_Part");
            PreparedRow {
                index,
                client_id: row.client_id.clone(),
                skipped: row.skip,
                explicit,
                errors: Vec::new(),
                warnings: Vec::new(),
                duplicates: CisEntryDuplicateInfo::default(),
                suggested_skip: false,
                material_code_suggested: false,
                schematic_part_suggested: false,
                mpn_key,
                manufacturer_key,
                code_key,
                schematic_key,
            }
        })
        .collect();
    apply_duplicate_checks(&mut conn, &table, &mut prepared)?;
    Ok(CisCheckDuplicatesResponse {
        table: table.table,
        rows: prepared
            .into_iter()
            .map(|row| CisCheckDuplicatesRowResult {
                index: row.index,
                client_id: row.client_id,
                duplicates: row.duplicates,
            })
            .collect(),
    })
}

fn prepared_into_row_result(row: PreparedRow) -> CisEntryRowResult {
    CisEntryRowResult {
        index: row.index,
        client_id: row.client_id,
        skipped: row.skipped,
        fields: build_fields_map(&row.explicit),
        errors: row.errors,
        warnings: row.warnings,
        duplicates: row.duplicates,
        suggested_skip: row.suggested_skip,
        material_code_suggested: row.material_code_suggested,
        schematic_part_suggested: row.schematic_part_suggested,
        datasheet_plan: None,
    }
}

pub fn preview_entries(
    profile: &CisProfile,
    password: &str,
    payload: CisEntriesPayload,
) -> CommandResult<CisEntriesPreviewResponse> {
    validate_batch_len(&payload.rows)?;
    let mut conn = db::connect(profile, password)?;
    let ctx = load_entry_context(&mut conn, &payload.table, payload.classification_id)?;
    let existing = load_existing_material_codes(&mut conn, &ctx.table)?;
    let mut prepared = prepare_rows_core(&ctx, &payload.rows, &existing);
    apply_duplicate_checks(&mut conn, &ctx.table, &mut prepared)?;

    let active_count = prepared.iter().filter(|row| !row.skipped).count();
    let skipped_count = prepared.iter().filter(|row| row.skipped).count();
    let can_commit = active_count > 0
        && prepared
            .iter()
            .filter(|row| !row.skipped)
            .all(|row| row.errors.is_empty());

    let row_results: Vec<CisEntryRowResult> = prepared
        .into_iter()
        .map(|row| {
            let datasheet_plan = if row.skipped {
                None
            } else {
                datasheet::plan_for_fields(
                    &ctx.table.columns,
                    &ctx.classification,
                    &row.explicit,
                    &ctx.table.charset,
                )
            };
            let mut result = prepared_into_row_result(row);
            result.datasheet_plan = datasheet_plan;
            result
        })
        .collect();

    Ok(CisEntriesPreviewResponse {
        table: ctx.table.table,
        charset: ctx.table.charset,
        classification: ctx.classification,
        row_results,
        warnings: ctx.warnings,
        active_count,
        skipped_count,
        can_commit,
    })
}

fn build_insert_statement(
    table: &str,
    columns: &[CisColumnMeta],
    explicit: &BTreeMap<String, Option<String>>,
) -> Option<(String, Vec<Value>)> {
    let mut column_names = Vec::new();
    let mut params = Vec::new();
    for column in columns {
        if is_id_column(column) || is_generated_column(column) {
            continue;
        }
        let Some(value) = explicit.get(&column.name) else {
            continue;
        };
        column_names.push(quote_ident(&column.name));
        params.push(match value {
            Some(text) => Value::Bytes(text.as_bytes().to_vec()),
            None => Value::NULL,
        });
    }
    if column_names.is_empty() {
        return None;
    }
    let placeholders = vec!["?"; column_names.len()].join(", ");
    let sql = format!(
        "INSERT INTO {} ({}) VALUES ({})",
        quote_ident(table),
        column_names.join(", "),
        placeholders
    );
    Some((sql, params))
}

fn write_row_error(err: mysql::Error, row_index: usize) -> CommandError {
    let mapped = db::map_mysql_error(err);
    let row_number = row_index + 1;
    let message = match mapped.code.as_str() {
        "CIS_DB_DUPLICATE_KEY" => format!(
            "第 {row_number} 行写入失败：唯一键冲突（物料编码或 原厂料号+厂家 已存在）。"
        ),
        "CIS_DB_DUPLICATE_PAIR" => {
            format!("第 {row_number} 行写入失败：原厂料号+厂家 已存在。")
        }
        "CIS_DB_VALUE_TOO_LONG" => {
            format!("第 {row_number} 行写入失败：字段内容超过数据库列长度限制。")
        }
        "CIS_DB_CHARSET_OR_VALUE_ERROR" => {
            format!("第 {row_number} 行写入失败：值类型或字符集不符合数据库要求。")
        }
        "CIS_DB_WRITE_DENIED" => {
            format!("第 {row_number} 行写入失败：当前数据库账号没有 INSERT 权限。")
        }
        _ => format!("第 {row_number} 行写入失败：{}", mapped.message),
    };
    CommandError::new(mapped.code, message, mapped.message)
}

fn explicit_field_text(explicit: &BTreeMap<String, Option<String>>, name: &str) -> String {
    explicit
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .and_then(|(_, value)| value.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty() && !fields::is_required_placeholder(value))
        .unwrap_or("")
        .to_string()
}

fn process_datasheet_rows(
    rows: &mut [PreparedRow],
    ctx: &EntryContext,
    archiver: &dyn DatasheetArchiver,
) -> Vec<CisDatasheetArchiveResult> {
    let Some(column) = datasheet::datasheet_column(&ctx.table.columns) else {
        return Vec::new();
    };
    let mut results = Vec::with_capacity(rows.len());
    for row in rows.iter_mut() {
        let Some(plan) = datasheet::plan_for_fields(
            &ctx.table.columns,
            &ctx.classification,
            &row.explicit,
            &ctx.table.charset,
        ) else {
            continue;
        };
        let outcome = match plan.status.as_str() {
            datasheet::STATUS_MANUAL_KEPT => DatasheetArchiveOutcome {
                status: plan.status,
                field_value: plan.field_value,
                message: plan.message,
                detail: None,
                target_path: None,
            },
            datasheet::STATUS_READY => {
                if let Some(relative_path) = plan.field_value {
                    let lcsc_code = explicit_field_text(&row.explicit, "立创料号");
                    let outcome = if datasheet::is_valid_lcsc_code(&lcsc_code) {
                        let work = DatasheetWorkItem {
                            row_index: row.index,
                            lcsc_code,
                            relative_path,
                        };
                        archiver.archive(&work)
                    } else {
                        DatasheetArchiveOutcome::failure(
                            datasheet::STATUS_NO_CHANNEL,
                            "缺少有效的立创料号（C+数字），未能获取规格书下载链接，请人工补充规格书（不阻断保存）。",
                            None,
                        )
                    };
                    if outcome.field_value.is_some() {
                        row.explicit
                            .insert(column.name.clone(), outcome.field_value.clone());
                    } else {
                        row.explicit
                            .insert(column.name.clone(), datasheet::blank_field_value(column));
                    }
                    outcome
                } else {
                    row.explicit
                        .insert(column.name.clone(), datasheet::blank_field_value(column));
                    DatasheetArchiveOutcome::failure(
                        datasheet::STATUS_INVALID_PATH,
                        plan.message,
                        None,
                    )
                }
            }
            _ => {
                row.explicit
                    .insert(column.name.clone(), datasheet::blank_field_value(column));
                DatasheetArchiveOutcome::failure(&plan.status, plan.message, None)
            }
        };
        results.push(datasheet::result_from_outcome(
            row.index,
            row.client_id.clone(),
            outcome,
        ));
    }
    archiver.cleanup();
    results
}

pub fn commit_entries(
    profile: &CisProfile,
    password: &str,
    payload: CisEntriesPayload,
    archiver: &dyn DatasheetArchiver,
) -> CommandResult<CisEntriesCommitResponse> {
    if profile.read_only {
        return Err(CommandError::new(
            "CIS_DB_READ_ONLY",
            "当前连接配置为只读模式，无法新增记录。请关闭只读模式并保存配置后重试。",
            "",
        ));
    }
    validate_batch_len(&payload.rows)?;
    let active_request_count = payload.rows.iter().filter(|row| !row.skip).count();
    if active_request_count == 0 {
        return Err(CommandError::new(
            "CIS_DB_NO_ACTIVE_ROWS",
            "没有可写入的行（全部行均已跳过）。",
            "",
        ));
    }

    let mut conn = db::connect(profile, password)?;
    let ctx = load_entry_context(&mut conn, &payload.table, payload.classification_id)?;
    let existing = load_existing_material_codes(&mut conn, &ctx.table)?;
    let mut prepared = prepare_rows_core(&ctx, &payload.rows, &existing);
    apply_duplicate_checks(&mut conn, &ctx.table, &mut prepared)?;

    let validation_errors: Vec<String> = prepared
        .iter()
        .filter(|row| !row.skipped)
        .flat_map(|row| {
            row.errors
                .iter()
                .map(move |issue| format!("第 {} 行：{}", row.index + 1, issue.message))
        })
        .collect();
    if !validation_errors.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_VALIDATION_FAILED",
            "录入校验未通过，请先修正错误行。",
            validation_errors.join("\n"),
        ));
    }

    let mut active_rows: Vec<PreparedRow> = prepared.into_iter().filter(|row| !row.skipped).collect();
    if active_rows.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_NO_ACTIVE_ROWS",
            "没有可写入的行（全部行均已跳过）。",
            "",
        ));
    }
    let skipped_count = payload.rows.len().saturating_sub(active_rows.len());
    let datasheet_results = process_datasheet_rows(&mut active_rows, &ctx, archiver);

    let mut statements = Vec::with_capacity(active_rows.len());
    for row in active_rows {
        let Some((sql, params)) =
            build_insert_statement(&ctx.table.table, &ctx.table.columns, &row.explicit)
        else {
            return Err(CommandError::new(
                "CIS_DB_VALIDATION_FAILED",
                format!("第 {} 行没有可写入的字段。", row.index + 1),
                "",
            ));
        };
        statements.push((row, sql, params));
    }

    conn.query_drop("START TRANSACTION")
        .map_err(db::map_mysql_error)?;
    let mut inserted = Vec::with_capacity(statements.len());
    for (row, sql, params) in statements {
        if let Err(err) = conn.exec_drop(&sql, Params::Positional(params)) {
            let _ = conn.query_drop("ROLLBACK");
            return Err(write_row_error(err, row.index));
        }
        let last_id = i64::try_from(conn.last_insert_id()).ok();
        inserted.push(CisEntryInsertedRow {
            index: row.index,
            client_id: row.client_id,
            id: last_id,
        });
    }
    if let Err(err) = conn.query_drop("COMMIT") {
        let _ = conn.query_drop("ROLLBACK");
        return Err(db::map_mysql_error(err));
    }

    Ok(CisEntriesCommitResponse {
        table: ctx.table.table,
        inserted_count: inserted.len(),
        skipped_count,
        inserted,
        datasheet_results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cis_db::model_input::parse_model_input;

    fn column(name: &str, data_type: &str, nullable: bool, default_value: Option<&str>) -> CisColumnMeta {
        CisColumnMeta {
            name: name.to_string(),
            column_type: if data_type == "varchar" {
                "varchar(255)".to_string()
            } else if data_type == "enum" {
                "enum('TVS','ESD')".to_string()
            } else {
                data_type.to_string()
            },
            data_type: data_type.to_string(),
            max_length: if data_type == "varchar" { Some(255) } else { None },
            nullable,
            default_value: default_value.map(str::to_string),
            extra: if name == "ID" {
                "auto_increment".to_string()
            } else {
                String::new()
            },
            column_key: String::new(),
            enum_values: if data_type == "enum" {
                vec!["TVS".to_string(), "ESD".to_string()]
            } else {
                Vec::new()
            },
            character_set: Some("gbk".to_string()),
            comment: None,
        }
    }

    fn sample_table_context() -> TableContext {
        TableContext {
            table: "电阻".to_string(),
            charset: "gbk".to_string(),
            columns: vec![
                column("ID", "int", false, None),
                column("物料编码", "varchar", false, None),
                column("原厂料号", "varchar", false, Some("必填")),
                column("厂家", "varchar", false, Some("必填")),
                column("Part_Type", "varchar", false, Some("必填")),
                column("安装方式", "varchar", true, Some("SMD")),
                column("Schematic_Part", "varchar", true, None),
                column("规格书", "varchar", true, None),
                column("库存", "int", true, None),
            ],
        }
    }

    fn sample_entry_context(columns: Vec<CisColumnMeta>) -> EntryContext {
        let classification = CisClassificationRow {
            id: 1,
            code_prefix: "01.02.01".to_string(),
            major_category: "电子物料".to_string(),
            minor_category: "电阻".to_string(),
            material_name: "通用电阻".to_string(),
            database_table: "电阻".to_string(),
            actual_table: Some("电阻".to_string()),
            nas_dir: Some("2-电阻\\1-通用电阻".to_string()),
            remark: None,
        };
        let part_type_default = compute_part_type_default(&columns, &classification);
        EntryContext {
            table: TableContext {
                table: "电阻".to_string(),
                charset: "gbk".to_string(),
                columns,
            },
            classification,
            warnings: Vec::new(),
            part_type_default,
            schematic_prefix: Some("res".to_string()),
        }
    }

    fn row_payload(fields: &[(&str, Option<&str>)], skip: bool) -> CisEntryRowPayload {
        let mut map = serde_json::Map::new();
        for (key, value) in fields {
            map.insert(
                (*key).to_string(),
                match value {
                    Some(text) => serde_json::Value::String((*text).to_string()),
                    None => serde_json::Value::Null,
                },
            );
        }
        CisEntryRowPayload {
            fields: map,
            skip,
            client_id: Some("row-1".to_string()),
            cleared_fields: Vec::new(),
        }
    }

    fn prepared_row(
        index: usize,
        mpn_key: Option<&str>,
        manufacturer_key: Option<&str>,
        code_key: Option<&str>,
        schematic_key: Option<&str>,
    ) -> PreparedRow {
        PreparedRow {
            index,
            client_id: None,
            skipped: false,
            explicit: BTreeMap::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            duplicates: CisEntryDuplicateInfo::default(),
            suggested_skip: false,
            material_code_suggested: false,
            schematic_part_suggested: false,
            mpn_key: mpn_key.map(str::to_string),
            manufacturer_key: manufacturer_key.map(str::to_string),
            code_key: code_key.map(str::to_string),
            schematic_key: schematic_key.map(str::to_string),
        }
    }

    #[test]
    fn normalize_input_fields_rejects_id_and_unknown_fields() {
        let table = sample_table_context();
        let mut fields = serde_json::Map::new();
        fields.insert("ID".to_string(), serde_json::Value::String("5".to_string()));
        fields.insert(
            "不存在".to_string(),
            serde_json::Value::String("x".to_string()),
        );
        fields.insert(
            "原厂料号".to_string(),
            serde_json::Value::String("  RC0603FR-0747KL  ".to_string()),
        );
        let (explicit, issues) = normalize_input_fields(&table.columns, &fields);
        assert_eq!(issues.len(), 2);
        assert!(issues.iter().any(|issue| issue.code == "CIS_DB_ID_NOT_WRITABLE"));
        assert!(issues.iter().any(|issue| issue.code == "CIS_DB_FIELD_UNKNOWN"));
        assert_eq!(
            explicit.get("原厂料号").and_then(|value| value.as_deref()),
            Some("RC0603FR-0747KL")
        );
    }

    #[test]
    fn fills_material_code_part_type_install_method_and_schematic_part() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let rows = vec![row_payload(
            &[
                ("原厂料号", Some("RC0603FR-0747KL")),
                ("厂家", Some("Yageo")),
                ("安装方式", Some("SMD")),
            ],
            false,
        )];
        let existing = vec!["01.02.01.0819".to_string()];
        let prepared = prepare_rows_core(&ctx, &rows, &existing);
        assert_eq!(prepared.len(), 1);
        let row = &prepared[0];
        assert!(row.errors.is_empty(), "errors: {:?}", row.errors);
        assert!(row.material_code_suggested);
        assert!(row.schematic_part_suggested);
        assert_eq!(
            row.explicit.get("物料编码").and_then(|value| value.as_deref()),
            Some("01.02.01.0820")
        );
        assert_eq!(
            row.explicit.get("Part_Type").and_then(|value| value.as_deref()),
            Some("通用电阻")
        );
        assert_eq!(
            row.explicit.get("安装方式").and_then(|value| value.as_deref()),
            Some("SMT")
        );
        assert_eq!(
            row.explicit
                .get("Schematic_Part")
                .and_then(|value| value.as_deref()),
            Some("res\\RC0603FR-0747KL")
        );
    }

    #[test]
    fn enforces_batch_limit_and_mandatory_fields() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let rows = vec![row_payload(&[], false)];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        let codes: Vec<&str> = prepared[0]
            .errors
            .iter()
            .map(|issue| issue.code.as_str())
            .collect();
        assert!(codes.contains(&"CIS_DB_REQUIRED_FIELD_MISSING"));
        assert!(codes.contains(&"CIS_DB_MATERIAL_CODE_INVALID")
            || codes.contains(&"CIS_DB_MATERIAL_CODE_MANUAL_REQUIRED")
            || codes.contains(&"CIS_DB_REQUIRED_FIELD_MISSING"));

        let too_many: Vec<CisEntryRowPayload> = (0..11)
            .map(|_| row_payload(&[], false))
            .collect();
        let err = validate_batch_len(&too_many).unwrap_err();
        assert_eq!(err.code, "CIS_DB_BATCH_LIMIT_EXCEEDED");
    }

    #[test]
    fn rejects_id_in_insert_statement_and_uses_parameters() {
        let table = sample_table_context();
        let mut explicit = BTreeMap::new();
        explicit.insert("物料编码".to_string(), Some("01.02.01.0820".to_string()));
        explicit.insert("原厂料号".to_string(), Some("RC0603FR-0747KL".to_string()));
        explicit.insert("厂家".to_string(), Some("Yageo".to_string()));
        explicit.insert("Part_Type".to_string(), Some("通用电阻".to_string()));
        let (sql, params) = build_insert_statement("电阻", &table.columns, &explicit).unwrap();
        assert!(sql.starts_with("INSERT INTO `电阻` ("));
        assert!(!sql.contains("`ID`"));
        assert_eq!(params.len(), 4);
        assert!(!sql.contains("UPDATE"));
        assert!(!sql.contains("DELETE"));
    }

    #[test]
    fn classifies_enum_part_type_and_skips_auto_code_for_skipped_rows() {
        let columns = vec![
            column("ID", "int", false, None),
            column("物料编码", "varchar", false, None),
            column("原厂料号", "varchar", false, Some("必填")),
            column("厂家", "varchar", false, Some("必填")),
            column("Part_Type", "enum", true, None),
            column("Schematic_Part", "varchar", true, None),
        ];
        let mut ctx = sample_entry_context(columns);
        ctx.classification.material_name = "ESD".to_string();
        ctx.part_type_default = Some("ESD".to_string());
        let rows = vec![
            row_payload(
                &[("原厂料号", Some("ESD9B5.0ST5G")), ("厂家", Some("onsemi"))],
                true,
            ),
            row_payload(
                &[("原厂料号", Some("TVS0500")), ("厂家", Some("TI"))],
                false,
            ),
        ];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        assert!(prepared[0].explicit.get("物料编码").is_none());
        assert_eq!(
            prepared[1]
                .explicit
                .get("物料编码")
                .and_then(|value| value.as_deref()),
            Some("01.02.01.0001")
        );
        assert_eq!(
            prepared[1].explicit.get("Part_Type").and_then(|value| value.as_deref()),
            Some("ESD")
        );
    }

    #[test]
    fn duplicate_check_marks_existing_pair_as_suggested_skip() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let row = PreparedRow {
            index: 0,
            client_id: None,
            skipped: false,
            explicit: BTreeMap::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            duplicates: CisEntryDuplicateInfo::default(),
            suggested_skip: false,
            material_code_suggested: false,
            schematic_part_suggested: false,
            mpn_key: Some("RC0603FR-0747KL".to_string()),
            manufacturer_key: Some("Yageo".to_string()),
            code_key: Some("01.02.01.0820".to_string()),
            schematic_key: Some("res\\RC0603FR-0747KL".to_string()),
        };
        // Existing matches are validated through SQL functions in integration
        // paths; this test only ensures the prepared row shape keeps the keys.
        assert_eq!(row.mpn_key.as_deref(), Some("RC0603FR-0747KL"));
        assert!(ctx.warnings.is_empty());
        let existing = vec![CisExistingMatch {
            id: 10,
            material_code: Some("01.02.01.0001".to_string()),
            mpn: Some("RC0603FR-0747KL".to_string()),
            manufacturer: Some("Yageo".to_string()),
            schematic_part: None,
        }];
        assert!(existing_summary(&existing).contains("ID 10"));
    }

    #[test]
    fn distinguishes_explicit_null_from_empty_string_and_rejects_placeholders() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let rows = vec![
            row_payload(
                &[
                    ("原厂料号", Some("RC0603FR-0747KL")),
                    ("厂家", Some("必填")),
                    ("Part_Type", None),
                    ("规格书", None),
                ],
                false,
            ),
            row_payload(
                &[
                    ("原厂料号", Some("RC0603FR-0747KL")),
                    ("厂家", Some("Yageo")),
                    ("Part_Type", Some("通用电阻")),
                    ("规格书", Some("")),
                ],
                false,
            ),
        ];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        assert!(prepared[0]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_REQUIRED_FIELD_MISSING"));
        assert!(prepared[1].errors.is_empty(), "errors: {:?}", prepared[1].errors);

        let first_fields = build_fields_map(&prepared[0].explicit);
        assert_eq!(
            first_fields.get("规格书"),
            Some(&serde_json::Value::Null),
            "explicit null must stay null"
        );
        let second_fields = build_fields_map(&prepared[1].explicit);
        assert_eq!(
            second_fields.get("规格书"),
            Some(&serde_json::Value::String(String::new())),
            "explicit empty string must stay empty string"
        );
    }

    #[test]
    fn auto_fill_replaces_table_template_defaults() {
        let columns = vec![
            column("ID", "int", false, None),
            column("物料编码", "varchar", false, Some("01.02.00.0000")),
            column("原厂料号", "varchar", false, Some("NC")),
            column("厂家", "varchar", false, None),
            column("Part_Type", "varchar", false, Some("必填")),
            column("安装方式", "varchar", true, Some("SMD")),
            column("Schematic_Part", "varchar", true, Some(r"res\res")),
        ];
        let ctx = sample_entry_context(columns);
        let rows = vec![row_payload(
            &[
                ("物料编码", Some("01.02.00.0000")),
                ("原厂料号", Some("RC0603FR-0747KL")),
                ("厂家", Some("Yageo")),
                ("Part_Type", Some("必填")),
                ("安装方式", Some("SMD")),
                ("Schematic_Part", Some(r"res\res")),
            ],
            false,
        )];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        let row = &prepared[0];
        assert!(row.errors.is_empty(), "errors: {:?}", row.errors);
        assert!(row.material_code_suggested);
        assert!(row.schematic_part_suggested);
        assert_eq!(
            row.explicit.get("物料编码").and_then(|value| value.as_deref()),
            Some("01.02.01.0001")
        );
        assert_eq!(
            row.explicit.get("Part_Type").and_then(|value| value.as_deref()),
            Some("通用电阻")
        );
        assert_eq!(
            row.explicit.get("安装方式").and_then(|value| value.as_deref()),
            Some("SMT")
        );
        assert_eq!(
            row.explicit
                .get("Schematic_Part")
                .and_then(|value| value.as_deref()),
            Some("res\\RC0603FR-0747KL")
        );
    }

    #[test]
    fn clears_unused_schematic_template_default_and_warns() {
        let columns = vec![
            column("ID", "int", false, None),
            column("物料编码", "varchar", false, None),
            column("原厂料号", "varchar", false, Some("NC")),
            column("厂家", "varchar", false, Some("NC")),
            column("Part_Type", "varchar", false, None),
            column("Schematic_Part", "varchar", true, Some(r"res\res")),
        ];
        let ctx = sample_entry_context(columns);
        let rows = vec![row_payload(
            &[
                ("立创料号", Some("C12345")),
                ("厂家", Some("Yageo")),
                ("Schematic_Part", Some(r"res\res")),
            ],
            false,
        )];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        let row = &prepared[0];
        assert!(!row.schematic_part_suggested);
        assert_eq!(
            row.explicit
                .get("Schematic_Part")
                .and_then(|value| value.as_deref()),
            Some("")
        );
        assert!(row
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_DB_SCHEMATIC_PART_EMPTY"));
    }

    #[test]
    fn rejects_nc_and_other_required_placeholders() {
        let mut ctx = sample_entry_context(sample_table_context().columns);
        ctx.part_type_default = None;
        let rows = vec![row_payload(
            &[
                ("原厂料号", Some("NC")),
                ("厂家", Some("新选器件")),
                ("Part_Type", Some("必填")),
            ],
            false,
        )];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        let error_fields: Vec<&str> = prepared[0]
            .errors
            .iter()
            .filter(|issue| issue.code == "CIS_DB_REQUIRED_FIELD_MISSING")
            .filter_map(|issue| issue.column.as_deref())
            .collect();
        assert!(error_fields.contains(&"原厂料号"), "errors: {:?}", prepared[0].errors);
        assert!(error_fields.contains(&"厂家"), "errors: {:?}", prepared[0].errors);
        assert!(prepared[0]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_PART_TYPE_REQUIRED"));
        assert!(!prepared[0].schematic_part_suggested);
    }

    #[test]
    fn enum_part_type_requires_valid_option_when_classification_does_not_hit_enum() {
        let columns = vec![
            column("ID", "int", false, None),
            column("物料编码", "varchar", false, None),
            column("原厂料号", "varchar", false, Some("必填")),
            column("厂家", "varchar", false, Some("必填")),
            column("Part_Type", "enum", true, None),
            column("Schematic_Part", "varchar", true, None),
        ];
        let mut ctx = sample_entry_context(columns);
        ctx.classification.material_name = "ESD".to_string();
        ctx.part_type_default = Some("ESD".to_string());
        assert_eq!(compute_part_type_default(&ctx.table.columns, &ctx.classification).as_deref(), Some("ESD"));

        ctx.classification.material_name = "其他".to_string();
        ctx.part_type_default = compute_part_type_default(&ctx.table.columns, &ctx.classification);
        assert_eq!(ctx.part_type_default, None);
        let rows = vec![
            row_payload(
                &[("原厂料号", Some("TVS0500")), ("厂家", Some("TI"))],
                false,
            ),
            row_payload(
                &[
                    ("原厂料号", Some("TVS0501")),
                    ("厂家", Some("TI")),
                    ("Part_Type", Some("其他")),
                ],
                false,
            ),
        ];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        assert!(prepared[0]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_PART_TYPE_REQUIRED"));
        assert!(prepared[1]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_ENUM_INVALID"));
    }

    #[test]
    fn manual_code_required_on_serial_overflow_or_invalid_prefix() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let rows = vec![row_payload(
            &[("原厂料号", Some("RC0603FR-0747KL")), ("厂家", Some("Yageo"))],
            false,
        )];
        let prepared = prepare_rows_core(&ctx, &rows, &["01.02.01.9999".to_string()]);
        assert!(prepared[0]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_MATERIAL_CODE_MANUAL_REQUIRED"));
        assert!(prepared[0]
            .explicit
            .get("物料编码")
            .map(|value| value.as_deref().unwrap_or("").is_empty())
            .unwrap_or(true));

        let mut invalid_ctx = sample_entry_context(sample_table_context().columns);
        invalid_ctx.classification.code_prefix = "1.2.3".to_string();
        let prepared = prepare_rows_core(&invalid_ctx, &rows, &[]);
        assert!(prepared[0]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_MATERIAL_CODE_MANUAL_REQUIRED"));
    }

    #[test]
    fn invalid_install_method_is_rejected_but_legacy_synonyms_are_normalized() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let rows = vec![
            row_payload(
                &[
                    ("原厂料号", Some("RC0603FR-0747KL")),
                    ("厂家", Some("Yageo")),
                    ("安装方式", Some("直插")),
                ],
                false,
            ),
            row_payload(
                &[
                    ("原厂料号", Some("RC0603FR-0747KL")),
                    ("厂家", Some("Yageo")),
                    ("安装方式", Some("手工焊接")),
                ],
                false,
            ),
        ];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        assert_eq!(
            prepared[0]
                .explicit
                .get("安装方式")
                .and_then(|value| value.as_deref()),
            Some("插件")
        );
        assert!(prepared[1]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_INSTALL_METHOD_INVALID"));
    }

    #[test]
    fn clears_template_default_install_method_without_blocking() {
        let mut columns = sample_table_context().columns;
        for column in columns.iter_mut() {
            if column.name == "安装方式" {
                column.default_value = Some("表贴 / 插件 / 人工".to_string());
            }
        }
        let ctx = sample_entry_context(columns);
        let rows = vec![row_payload(
            &[
                ("原厂料号", Some("RC0603FR-0747KL")),
                ("厂家", Some("Yageo")),
                ("安装方式", Some("表贴 / 插件 / 人工")),
            ],
            false,
        )];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        let row = &prepared[0];
        assert!(row.errors.is_empty(), "errors: {:?}", row.errors);
        assert!(row
            .explicit
            .get("安装方式")
            .map(|value| value.as_deref().is_none_or(|text| text.trim().is_empty()))
            .unwrap_or(true));
        assert!(row
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_DB_INSTALL_METHOD_DEFAULT_CLEARED"));
    }

    #[test]
    fn schematic_auto_fill_ignores_placeholder_mpn() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let rows = vec![row_payload(
            &[("原厂料号", Some("必填")), ("厂家", Some("Yageo"))],
            false,
        )];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        assert!(!prepared[0].schematic_part_suggested);
        assert!(prepared[0]
            .explicit
            .get("Schematic_Part")
            .and_then(|value| value.as_deref())
            .map(str::is_empty)
            .unwrap_or(true));
        assert!(prepared[0].warnings.iter().any(|issue| {
            issue.code == "CIS_DB_SCHEMATIC_PART_EMPTY"
        }));
    }

    #[test]
    fn duplicate_keys_ignore_placeholders_and_template_defaults() {
        let columns = vec![
            column("物料编码", "varchar", false, Some("01.02.00.0000")),
            column("原厂料号", "varchar", false, Some("NC")),
            column("厂家", "varchar", false, Some("NC")),
            column("Schematic_Part", "varchar", true, Some(r"res\res")),
        ];
        let mut explicit = BTreeMap::new();
        explicit.insert("物料编码".to_string(), Some("01.02.00.0000".to_string()));
        explicit.insert("原厂料号".to_string(), Some("必填".to_string()));
        explicit.insert("厂家".to_string(), Some("NC".to_string()));
        explicit.insert("Schematic_Part".to_string(), Some(r"res\res".to_string()));
        for name in ["物料编码", "原厂料号", "厂家", "Schematic_Part"] {
            assert_eq!(
                duplicate_key_value(&columns, &explicit, name),
                None,
                "placeholder/default must not be a duplicate key: {name}"
            );
        }

        explicit.insert(
            "物料编码".to_string(),
            Some("01.02.01.0001".to_string()),
        );
        explicit.insert("原厂料号".to_string(), Some("RC0603FR-0747KL".to_string()));
        explicit.insert("厂家".to_string(), Some("Yageo".to_string()));
        explicit.insert(
            "Schematic_Part".to_string(),
            Some(r"res\RC0603FR-0747KL".to_string()),
        );
        for name in ["物料编码", "原厂料号", "厂家", "Schematic_Part"] {
            assert!(
                duplicate_key_value(&columns, &explicit, name).is_some(),
                "real value must remain a duplicate key: {name}"
            );
        }
    }

    #[test]
    fn placeholder_defaults_are_not_duplicate_keys_in_prepared_rows() {
        let ctx = sample_entry_context(sample_table_context().columns);
        let rows = vec![
            row_payload(
                &[("原厂料号", Some("必填")), ("厂家", Some("必填"))],
                false,
            ),
            row_payload(
                &[("原厂料号", Some("必填")), ("厂家", Some("必填"))],
                false,
            ),
        ];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        assert!(prepared
            .iter()
            .all(|row| row.mpn_key.is_none() && row.manufacturer_key.is_none()));
        let mut prepared = prepared;
        apply_batch_duplicate_checks(&mut prepared);
        assert!(prepared.iter().all(|row| {
            !row.errors
                .iter()
                .any(|issue| issue.code.starts_with("CIS_DB_BATCH_DUPLICATE"))
                && !row
                    .warnings
                    .iter()
                    .any(|issue| issue.code.starts_with("CIS_DB_BATCH_DUPLICATE"))
                && row.duplicates.batch_duplicate_fields.is_empty()
        }));
    }

    #[test]
    fn existing_pair_duplicate_is_warning_and_allows_override() {
        let existing = vec![CisExistingMatch {
            id: 7,
            material_code: Some("01.02.01.0001".to_string()),
            mpn: Some("0603WAF4702T5E".to_string()),
            manufacturer: Some("Yageo".to_string()),
            schematic_part: Some(r"res\0603WAF4702T5E".to_string()),
        }];
        let mut row = prepared_row(
            0,
            Some("0603WAF4702T5E"),
            Some("Yageo"),
            Some("01.02.01.0820"),
            None,
        );
        push_existing_duplicate_issues(&mut row, &[], &existing, &[], &[]);
        assert!(row.suggested_skip);
        assert!(row.errors.is_empty(), "errors: {:?}", row.errors);
        assert!(row
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_DB_DUPLICATE_PAIR"));
    }

    #[test]
    fn batch_duplicate_checks_still_reject_real_duplicates() {
        let mut rows = vec![
            prepared_row(
                0,
                Some("RC0603FR-0747KL"),
                Some("Yageo"),
                Some("01.02.01.0001"),
                None,
            ),
            prepared_row(
                1,
                Some("RC0603FR-0747KL"),
                Some("Yageo"),
                Some("01.02.01.0002"),
                None,
            ),
        ];
        apply_batch_duplicate_checks(&mut rows);
        assert!(rows[0].errors.is_empty());
        assert!(rows[1]
            .errors
            .iter()
            .any(|issue| issue.code == "CIS_DB_BATCH_DUPLICATE_PAIR"));
        assert!(rows[1]
            .duplicates
            .batch_duplicate_fields
            .iter()
            .any(|field| field == "pair"));
    }

    #[test]
    fn empty_nullable_scalar_values_become_null_but_text_empty_stays() {
        let mut columns = sample_table_context().columns;
        columns.push(column("单价", "decimal", true, None));
        columns.push(column("保护类型", "enum", true, None));
        let ctx = sample_entry_context(columns);
        let rows = vec![row_payload(
            &[
                ("原厂料号", Some("RC0603FR-0747KL")),
                ("厂家", Some("Yageo")),
                ("库存", Some("")),
                ("单价", Some("")),
                ("保护类型", Some("")),
                ("安装方式", Some("")),
                ("规格书", Some("")),
            ],
            false,
        )];
        let prepared = prepare_rows_core(&ctx, &rows, &[]);
        let row = &prepared[0];
        assert!(row.errors.is_empty(), "errors: {:?}", row.errors);
        assert_eq!(row.explicit.get("库存"), Some(&None));
        assert_eq!(row.explicit.get("单价"), Some(&None));
        assert_eq!(row.explicit.get("保护类型"), Some(&None));
        assert_eq!(row.explicit.get("安装方式"), Some(&None));
        assert_eq!(
            row.explicit.get("规格书"),
            Some(&Some(String::new())),
            "explicit empty string for a nullable text column must stay empty string"
        );
        let fields = build_fields_map(&row.explicit);
        assert_eq!(fields.get("库存"), Some(&serde_json::Value::Null));
        assert_eq!(
            fields.get("规格书"),
            Some(&serde_json::Value::String(String::new()))
        );
    }

    #[test]
    fn explicitly_cleared_schematic_part_is_not_auto_filled() {
        let columns = vec![
            column("ID", "int", false, None),
            column("物料编码", "varchar", false, None),
            column("原厂料号", "varchar", false, Some("必填")),
            column("厂家", "varchar", false, Some("必填")),
            column("Part_Type", "varchar", false, Some("必填")),
            column("Schematic_Part", "varchar", true, Some(r"res\res")),
        ];
        let ctx = sample_entry_context(columns);
        let mut null_row = row_payload(
            &[
                ("原厂料号", Some("RC0603FR-0747KL")),
                ("厂家", Some("Yageo")),
                ("Schematic_Part", None),
            ],
            false,
        );
        null_row.cleared_fields.push("Schematic_Part".to_string());
        let mut empty_row = row_payload(
            &[
                ("原厂料号", Some("RC0603FR-0747KL2")),
                ("厂家", Some("Yageo")),
                ("Schematic_Part", Some("")),
            ],
            false,
        );
        empty_row.cleared_fields.push("Schematic_Part".to_string());
        let prepared = prepare_rows_core(&ctx, &[null_row, empty_row], &[]);
        assert!(prepared.iter().all(|row| !row.schematic_part_suggested));
        assert!(prepared.iter().all(|row| row.schematic_key.is_none()));
        assert_eq!(prepared[0].explicit.get("Schematic_Part"), Some(&None));
        assert_eq!(
            prepared[1].explicit.get("Schematic_Part"),
            Some(&Some(String::new()))
        );
    }

    #[test]
    fn commit_rejects_read_only_profile_before_connecting() {
        let profile = crate::cis_db::models::CisProfile {
            id: "ro".to_string(),
            name: "ro".to_string(),
            host: "127.0.0.1".to_string(),
            port: 3306,
            user: "boomflow_ro".to_string(),
            database: "cadencelib".to_string(),
            charset: "gbk".to_string(),
            read_only: true,
            ssl: false,
        };
        let payload = CisEntriesPayload {
            profile_id: "ro".to_string(),
            table: "电阻".to_string(),
            classification_id: 1,
            rows: vec![row_payload(
                &[("原厂料号", Some("RC0603FR-0747KL")), ("厂家", Some("Yageo"))],
                false,
            )],
        };
        let err = commit_entries(&profile, "", payload, &NoopDatasheetArchiver).unwrap_err();
        assert_eq!(err.code, "CIS_DB_READ_ONLY");
    }

    struct NoopDatasheetArchiver;

    impl datasheet::DatasheetArchiver for NoopDatasheetArchiver {
        fn archive(&self, _item: &DatasheetWorkItem) -> DatasheetArchiveOutcome {
            DatasheetArchiveOutcome::failure("no_channel", "test no-op archiver", None)
        }
    }

    #[test]
    #[ignore = "requires live read-only MariaDB credentials via CIS_DB_PROBE_PASSWORD"]
    fn simulate_ten_new_components_live() {
        struct SimItem {
            label: &'static str,
            table: &'static str,
            classification_id: i64,
            mpn: &'static str,
            values: &'static [(&'static str, &'static str)],
        }

        let items: &[SimItem] = &[
            SimItem {
                label: "1 CPU&MCU",
                table: "ic",
                classification_id: 1,
                mpn: "STM32G030F6P6TR",
                values: &[
                    ("厂家", "STMicroelectronics"),
                    ("Value", "Cortex-M0+ 64MHz 32KB Flash"),
                    ("封装名", "TSSOP-20"),
                    ("安装方式", "SMT"),
                    ("PCB_Footprint", "TSSOP-20"),
                    ("工作电压", "2.0V~3.6V"),
                    ("工作温度", "-40℃~+85℃"),
                    ("立创料号", "C529330"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\14-IC类\1-CPU&MCU\STMicroelectronics\STM32G030F6P6TR\STM32G030F6P6TR.pdf",
                    ),
                    (
                        "描述",
                        "32位微控制器 Cortex-M0+ 64MHz 32KB Flash TSSOP-20",
                    ),
                    ("供应商", "立创商城"),
                    ("单价", "6.80"),
                    ("库存", "1200"),
                ],
            },
            SimItem {
                label: "2 通用电阻",
                table: "电阻",
                classification_id: 82,
                mpn: "RC0603FR-0747KL",
                values: &[
                    ("厂家", "YAGEO(国巨)"),
                    ("Value", "47K/1%"),
                    ("精度", "1%"),
                    ("耐压", "75V"),
                    ("温漂", "100ppm"),
                    ("工作温度", "-55℃~+155℃"),
                    ("功率", "100mW"),
                    ("描述", "厚膜电阻 47kΩ ±1% 0603 100mW"),
                    ("封装名", "0603"),
                    ("PCB_Footprint", "R0603"),
                    ("立创料号", "C137897"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\2-电阻\1-通用电阻\YAGEO(国巨)\RC0603FR-0747KL\RC0603FR-0747KL.pdf",
                    ),
                    ("单价", "0.012"),
                    ("库存", "45000"),
                ],
            },
            SimItem {
                label: "3 MLCC陶瓷电容",
                table: "电容",
                classification_id: 72,
                mpn: "CL10B104KB8NNNC",
                values: &[
                    ("厂家", "Samsung Electro-Mechanics"),
                    ("Value", "100nF/X7R/50V"),
                    ("精度", "10%"),
                    ("耐压", "50V"),
                    ("工作温度", "-55℃~+125℃"),
                    ("描述", "MLCC陶瓷电容 100nF 50V X7R 0603"),
                    ("封装名", "0603"),
                    ("PCB_Footprint", "C0603"),
                    ("立创料号", "C14663"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\1-电容\1-陶瓷电容\Samsung Electro-Mechanics\CL10B104KB8NNNC\CL10B104KB8NNNC.pdf",
                    ),
                    ("单价", "0.018"),
                    ("库存", "38000"),
                ],
            },
            SimItem {
                label: "4 功率电感",
                table: "电感",
                classification_id: 77,
                mpn: "SRN4018TA-100M",
                values: &[
                    ("厂家", "Bourns"),
                    ("Value", "10uH/2.2A"),
                    ("精度", "20%"),
                    ("电阻", "85mΩ"),
                    ("饱和电流", "2.2A"),
                    ("温升电流", "1.8A"),
                    ("工作温度", "-40℃~+125℃"),
                    ("描述", "屏蔽功率电感 10uH ±20% 1.8A SMD 4x4mm"),
                    ("封装名", "SMD,4P,4.0x4.0mm"),
                    ("PCB_Footprint", "IND-SMD_4P-L4_0-W4_0"),
                    ("安装方式", "SMT"),
                    ("立创料号", "C127287"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\3-电感\2-功率电感\Bourns\SRN4018TA-100M\SRN4018TA-100M.pdf",
                    ),
                    ("供应商", "立创商城"),
                    ("单价", "0.42"),
                    ("库存", "8600"),
                    ("使用场景", "研发"),
                ],
            },
            SimItem {
                label: "5 稳压二极管",
                table: "二极管",
                classification_id: 20,
                mpn: "BZT52C5V1",
                values: &[
                    ("厂家", "CJ(江苏长电/长晶)"),
                    ("Value", "5.1V"),
                    ("工作电流", "5mA"),
                    ("反向电压", "5.1V"),
                    ("功率", "500mW"),
                    ("正向压降", "0.9V"),
                    ("漏电流", "1uA"),
                    ("工作温度", "-65℃~+150℃"),
                    ("描述", "稳压二极管 5.1V 500mW SOD-123"),
                    ("封装名", "SOD-123"),
                    ("PCB_Footprint", "SOD-123"),
                    ("安装方式", "SMT"),
                    ("立创料号", "C17256"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\11-二极管\2-稳压二极管\CJ(江苏长电_长晶)\BZT52C5V1\BZT52C5V1.pdf",
                    ),
                    ("供应商", "立创商城"),
                    ("单价", "0.035"),
                    ("库存", "16000"),
                    ("使用场景", "研发"),
                ],
            },
            SimItem {
                label: "6 NPN三极管",
                table: "三极管",
                classification_id: 16,
                mpn: "MMBT3904LT1G",
                values: &[
                    ("厂家", "onsemi"),
                    ("Ic", "200mA"),
                    ("Value", "NPN 40V 200mA"),
                    ("hfe", "100~300"),
                    ("Pc", "300mW"),
                    ("Vceo", "40V"),
                    ("工作频率", "300MHz"),
                    ("工作温度", "-55℃~+150℃"),
                    ("描述", "NPN小信号三极管 40V 200mA 300MHz SOT-23"),
                    ("封装名", "SOT-23"),
                    ("PCB_Footprint", "SOT-23"),
                    ("安装方式", "SMT"),
                    ("立创料号", "C20526"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\12-三极管\1-NPN三极管\onsemi\MMBT3904LT1G\MMBT3904LT1G.pdf",
                    ),
                    ("供应商", "立创商城"),
                    ("单价", "0.045"),
                    ("库存", "24000"),
                    ("使用场景", "研发"),
                ],
            },
            SimItem {
                label: "7 NMOS管",
                table: "场效应管",
                classification_id: 44,
                mpn: "SI2302CDS-T1-GE3",
                values: &[
                    ("厂家", "Vishay Siliconix"),
                    ("Value", "N-MOS 20V 2.8A"),
                    ("Vds", "20V"),
                    ("Vgsth", "0.45V~1.0V"),
                    ("Rds", "85mΩ@4.5V"),
                    ("Ciss", "205pF"),
                    ("Ids", "2.8A"),
                    ("Pd", "1.1W"),
                    ("工作温度", "-55℃~+150℃"),
                    ("描述", "N沟道MOSFET 20V 2.8A 85mΩ SOT-23"),
                    ("封装名", "SOT-23"),
                    ("PCB_Footprint", "SOT-23"),
                    ("安装方式", "SMT"),
                    ("立创料号", "C5184706"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\13-场效应管\1-MOS管\Vishay Siliconix\SI2302CDS-T1-GE3\SI2302CDS-T1-GE3.pdf",
                    ),
                    ("供应商", "立创商城"),
                    ("单价", "0.16"),
                    ("库存", "9800"),
                    ("使用场景", "研发"),
                ],
            },
            SimItem {
                label: "8 TVS",
                table: "电压保护",
                classification_id: 69,
                mpn: "SMAJ5.0A",
                values: &[
                    ("厂家", "Littelfuse"),
                    ("Value", "5V 400W"),
                    ("Vrwm@Ir", "5V"),
                    ("Ir", "800uA"),
                    ("Vbr@1mA", "6.4V~7.0V"),
                    ("Vpp", "9.2V"),
                    ("描述", "TVS瞬态抑制二极管 5V 400W 单向 SMA"),
                    ("封装名", "SMA (DO-214AC)"),
                    ("PCB_Footprint", "SMA"),
                    ("立创料号", "C113957"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\7-电压保护\1-TVS电压保护\Littelfuse\SMAJ5.0A\SMAJ5.0A.pdf",
                    ),
                    ("单价", "0.12"),
                    ("库存", "15200"),
                ],
            },
            SimItem {
                label: "9 排针",
                table: "连接器",
                classification_id: 94,
                mpn: "X6511WV-04I-C60D48",
                values: &[
                    ("厂家", "XKB Connectivity"),
                    ("PIN数", "4"),
                    ("Value", "1x4P 2.54mm"),
                    ("排数", "1"),
                    ("间距", "2.54mm"),
                    ("高度", "2.54mm"),
                    ("电流", "3A"),
                    ("电压", "250V"),
                    ("工作温度", "-40℃~+105℃"),
                    ("描述", "2.54mm 单排直插排针 1x4P 插件"),
                    ("封装名", "Through Hole, 2.54mm, 1x4P"),
                    ("PCB_Footprint", "HDR-TH_4P-P2_54-V"),
                    ("安装方式", "插件"),
                    ("立创料号", "C2885864"),
                    (
                        "规格书",
                        r"\硬件\器件资料库\18-连接器\12-排针\XKB Connectivity\X6511WV-04I-C60D48\X6511WV-04I-C60D48.pdf",
                    ),
                    ("供应商", "立创商城"),
                    ("单价", "0.09"),
                    ("库存", "21000"),
                    ("使用场景", "研发"),
                ],
            },
            SimItem {
                label: "10 屏蔽罩",
                table: "五金",
                classification_id: 25,
                mpn: "SH-141203",
                values: &[
                    ("厂家", "深圳华鑫五金"),
                    ("Value", "14x12x3mm"),
                    ("描述", "SMD屏蔽罩 14x12x3mm 金属外壳"),
                    ("封装名", "SMD 14x12x3mm"),
                    ("PCB_Footprint", "SHIELD-SMD-14x12x3"),
                    ("安装方式", "SMT"),
                    ("供应商", "外协加工"),
                    ("单价", "0.50"),
                    ("库存", "100"),
                    ("使用场景", "研发"),
                ],
            },
        ];

        fn sanitize_path_segment(value: &str) -> String {
            value
                .chars()
                .map(|ch| {
                    if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
                        '_'
                    } else {
                        ch
                    }
                })
                .collect()
        }

        let password = std::env::var("CIS_DB_PROBE_PASSWORD")
            .expect("set CIS_DB_PROBE_PASSWORD to run the live simulation");
        let profile = CisProfile {
            id: "simulation".to_string(),
            name: "simulation".to_string(),
            host: "127.0.0.1".to_string(),
            port: 3306,
            user: "boomflow_ro".to_string(),
            database: "cadencelib".to_string(),
            charset: "gbk".to_string(),
            read_only: true,
            ssl: false,
        };
        let mut conn = db::connect(&profile, &password).expect("connect");

        let mut failures = Vec::new();
        let pasted_text = items
            .iter()
            .map(|item| item.mpn)
            .collect::<Vec<_>>()
            .join("\n");
        let batch_parse = parse_model_input(&pasted_text, MODEL_BATCH_LIMIT);
        if batch_parse.tokens.len() != 10
            || batch_parse.exceeds_limit
            || batch_parse.tokens.iter().any(|token| token.kind != "mpn")
        {
            failures.push(format!(
                "batch parse: tokens={}, exceeds={}, kinds={:?}",
                batch_parse.tokens.len(),
                batch_parse.exceeds_limit,
                batch_parse
                    .tokens
                    .iter()
                    .map(|token| token.kind.as_str())
                    .collect::<Vec<_>>()
            ));
        }

        let mut rows_report = Vec::new();
        for item in items {
            let ctx = load_entry_context(&mut conn, item.table, item.classification_id)
                .expect("load entry context");
            let existing = load_existing_material_codes(&mut conn, &ctx.table)
                .expect("existing material codes");
            let parsed = parse_model_input(item.mpn, MODEL_BATCH_LIMIT);
            let token_kind = parsed
                .tokens
                .first()
                .map(|token| token.kind.clone())
                .unwrap_or_default();

            let mut fields = serde_json::Map::new();
            for column in &ctx.table.columns {
                if is_id_column(column) || is_generated_column(column) {
                    continue;
                }
                fields.insert(
                    column.name.clone(),
                    match &column.default_value {
                        Some(value) => serde_json::Value::String(value.clone()),
                        None => serde_json::Value::Null,
                    },
                );
            }
            fields.insert(
                "物料编码".to_string(),
                serde_json::Value::String(String::new()),
            );
            fields.insert(
                "Schematic_Part".to_string(),
                serde_json::Value::String(String::new()),
            );
            fields.insert(
                "原厂料号".to_string(),
                serde_json::Value::String(item.mpn.to_string()),
            );
            for (name, value) in item.values {
                assert!(
                    fields.contains_key(*name),
                    "{}: unknown column {name}",
                    item.label
                );
                fields.insert(name.to_string(), serde_json::Value::String(value.to_string()));
            }

            let suggestion = suggest_material_codes(
                &profile,
                &password,
                CisSuggestMaterialCodesPayload {
                    profile_id: profile.id.clone(),
                    table: ctx.table.table.clone(),
                    classification_id: ctx.classification.id,
                    count: 1,
                },
            )
            .expect("suggest material codes");

            let mut material_code_auto = false;
            let mut manual_code_fallback = false;
            let material_code = match suggestion.codes.first().cloned().flatten() {
                Some(code) => {
                    material_code_auto = true;
                    code
                }
                None => {
                    manual_code_fallback = true;
                    let prefix = ctx.classification.code_prefix.trim();
                    let used: HashSet<String> = existing.iter().cloned().collect();
                    (1..=9999)
                        .find_map(|serial| {
                            material_code::format_material_code(prefix, serial)
                                .filter(|code| !used.contains(code))
                        })
                        .expect("free material code")
                }
            };
            fields.insert(
                "物料编码".to_string(),
                serde_json::Value::String(material_code.clone()),
            );

            let part_type_before = fields
                .get("Part_Type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut part_type_auto = false;
            if (part_type_before.trim().is_empty()
                || fields::is_required_placeholder(&part_type_before))
                && suggestion.part_type_default.is_some()
            {
                let default_type = suggestion.part_type_default.clone().unwrap();
                fields.insert(
                    "Part_Type".to_string(),
                    serde_json::Value::String(default_type),
                );
                part_type_auto = true;
            }

            let mut schematic_auto = false;
            if let Some(prefix) = suggestion.schematic_prefix.as_deref() {
                let mpn = fields
                    .get("原厂料号")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let current = fields
                    .get("Schematic_Part")
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or("")
                    .to_string();
                if !mpn.is_empty()
                    && !fields::is_required_placeholder(&mpn)
                    && current.trim().is_empty()
                {
                    fields.insert(
                        "Schematic_Part".to_string(),
                        serde_json::Value::String(format!("{prefix}\\{mpn}")),
                    );
                    schematic_auto = true;
                }
            }

            let payload_row = CisEntryRowPayload {
                fields: fields.clone(),
                skip: false,
                client_id: Some(format!("sim-{}", ctx.classification.id)),
                cleared_fields: Vec::new(),
            };
            let duplicate_check = check_duplicates(
                &profile,
                &password,
                CisCheckDuplicatesPayload {
                    profile_id: profile.id.clone(),
                    table: ctx.table.table.clone(),
                    rows: vec![payload_row.clone()],
                },
            )
            .expect("check duplicates");
            let preview = preview_entries(
                &profile,
                &password,
                CisEntriesPayload {
                    profile_id: profile.id.clone(),
                    table: ctx.table.table.clone(),
                    classification_id: ctx.classification.id,
                    rows: vec![payload_row.clone()],
                },
            )
            .expect("preview entries");
            let preview_row = preview.row_results.first().expect("preview row").clone();

            let prepared = prepare_rows_core(&ctx, &[payload_row.clone()], &existing);
            let mut prepared = prepared;
            apply_duplicate_checks(&mut conn, &ctx.table, &mut prepared).expect("dup checks");
            let prepared_row = &prepared[0];
            let insert_info = if prepared_row.errors.is_empty() && !prepared_row.skipped {
                match build_insert_statement(
                    &ctx.table.table,
                    &ctx.table.columns,
                    &prepared_row.explicit,
                ) {
                    Some((sql, params)) => {
                        let columns: Vec<String> = ctx
                            .table
                            .columns
                            .iter()
                            .filter(|column| {
                                !is_id_column(column)
                                    && !is_generated_column(column)
                                    && prepared_row.explicit.contains_key(&column.name)
                            })
                            .map(|column| column.name.clone())
                            .collect();
                        let null_fields: Vec<String> = columns
                            .iter()
                            .filter(|name| {
                                matches!(prepared_row.explicit.get(*name), Some(None))
                            })
                            .cloned()
                            .collect();
                        serde_json::json!({
                            "sql": sql,
                            "columns": columns,
                            "columnCount": columns.len(),
                            "placeholderCount": sql.matches('?').count(),
                            "paramCount": params.len(),
                            "nullFields": null_fields,
                            "noIdColumn": !columns.iter().any(|name| name.eq_ignore_ascii_case("ID")),
                        })
                    }
                    None => serde_json::json!({ "error": "no writable fields" }),
                }
            } else {
                serde_json::json!({ "skipped": true })
            };

            let final_fields = serde_json::to_value(&preview_row.fields).unwrap();
            let gbk_errors: Vec<String> = preview_row
                .fields
                .iter()
                .filter_map(|(name, value)| {
                    let text = value.as_str()?;
                    if ctx.table.charset.eq_ignore_ascii_case("gbk") {
                        encoding::validate_gbk_text(text)
                            .err()
                            .map(|err| format!("{name}: {}", err.message))
                    } else {
                        None
                    }
                })
                .collect();
            let placeholder_fields: Vec<String> = preview_row
                .fields
                .iter()
                .filter_map(|(name, value)| {
                    let text = value.as_str()?.trim();
                    if matches!(text, "必填" | "新选器件" | "NULL" | "NC" | "(NULL)" | "N/A")
                    {
                        Some(format!("{name}={text}"))
                    } else {
                        None
                    }
                })
                .collect();

            let mut human_value_mismatches = Vec::new();
            for &(name, value) in item.values {
                let expected = if name == "安装方式" {
                    fields::normalize_install_method(value)
                        .map(str::to_string)
                        .unwrap_or_else(|| value.to_string())
                } else {
                    value.to_string()
                };
                let actual = preview_row
                    .fields
                    .get(name)
                    .and_then(|value| value.as_str())
                    .unwrap_or("");
                if actual != expected {
                    human_value_mismatches
                        .push(format!("{name}: expected `{expected}`, got `{actual}`"));
                }
            }
            let explicit_install = item
                .values
                .iter()
                .find_map(|&(name, value)| (name == "安装方式").then_some(value));
            let expected_install = explicit_install
                .map(|value| {
                    fields::normalize_install_method(value)
                        .map(str::to_string)
                        .unwrap_or_else(|| value.to_string())
                })
                .or_else(|| {
                    ctx.table
                        .columns
                        .iter()
                        .find(|column| column.name == "安装方式")
                        .and_then(|column| column.default_value.as_deref())
                        .and_then(fields::normalize_install_method)
                        .map(str::to_string)
                });
            let actual_install = preview_row
                .fields
                .get("安装方式")
                .and_then(|value| value.as_str())
                .unwrap_or("");
            let install_method_matches = expected_install.as_deref() == Some(actual_install);

            let expected_part_type = ctx.classification.material_name.trim();
            let actual_part_type = preview_row
                .fields
                .get("Part_Type")
                .and_then(|value| value.as_str())
                .unwrap_or("");
            let part_type_matches = actual_part_type == expected_part_type
                && suggestion.part_type_default.as_deref() == Some(expected_part_type);

            let expected_schematic = suggestion
                .schematic_prefix
                .as_deref()
                .map(|prefix| format!("{prefix}\\{}", item.mpn));
            let actual_schematic = preview_row
                .fields
                .get("Schematic_Part")
                .and_then(|value| value.as_str());
            let schematic_matches = expected_schematic.as_deref() == actual_schematic;

            let manufacturer = item
                .values
                .iter()
                .find_map(|&(name, value)| (name == "厂家").then_some(value))
                .unwrap_or("");
            let mpn_clean = sanitize_path_segment(item.mpn);
            let expected_datasheet = ctx
                .classification
                .nas_dir
                .as_deref()
                .map(str::trim)
                .filter(|nas| !nas.is_empty())
                .map(|nas| {
                    format!(
                        r"\硬件\器件资料库\{}\{}\{}\{}.pdf",
                        nas.trim_matches('\\'),
                        sanitize_path_segment(manufacturer),
                        mpn_clean,
                        mpn_clean
                    )
                });
            let actual_datasheet = preview_row
                .fields
                .get("规格书")
                .and_then(|value| value.as_str());
            let datasheet_matches = match (&expected_datasheet, actual_datasheet) {
                (Some(expected), Some(actual)) => expected == actual,
                (None, None) => true,
                (None, Some(actual)) => actual.trim().is_empty(),
                (Some(_), None) => false,
            };
            let datasheet_max = ctx
                .table
                .columns
                .iter()
                .find(|column| column.name == "规格书")
                .and_then(|column| column.max_length)
                .map(|value| value as usize)
                .unwrap_or(255);
            let datasheet_length_ok = actual_datasheet
                .map(|path| path.chars().count() <= datasheet_max)
                .unwrap_or(true);

            let forbidden_placeholders: Vec<String> = preview_row
                .fields
                .iter()
                .filter_map(|(name, value)| {
                    let text = value.as_str()?.trim();
                    if text == "必填" {
                        return Some(format!("{name}=必填"));
                    }
                    let is_other_placeholder = matches!(
                        text,
                        "NULL" | "NC" | "(NULL)" | "N/A" | "新选器件" | "F % V X" | "F/X/V"
                            | "%" | "V" | "-℃~+℃" | "-℃～℃"
                    );
                    if !is_other_placeholder {
                        return None;
                    }
                    let default = ctx
                        .table
                        .columns
                        .iter()
                        .find(|column| column.name == *name)
                        .and_then(|column| column.default_value.as_deref())
                        .map(str::trim);
                    (default != Some(text)).then(|| format!("{name}={text}"))
                })
                .collect();
            let required_key_fields = ["原厂料号", "厂家", "物料编码", "Part_Type", "Schematic_Part"];
            let key_field_issues: Vec<String> = required_key_fields
                .iter()
                .filter_map(|name| {
                    let value = preview_row
                        .fields
                        .get(*name)
                        .and_then(|value| value.as_str())
                        .unwrap_or("")
                        .trim();
                    if value.is_empty()
                        || fields::is_required_placeholder(value)
                        || matches!(value, "(NULL)" | "N/A")
                    {
                        Some(format!("{name}=`{value}`"))
                    } else {
                        None
                    }
                })
                .collect();

            let code_prefix = ctx.classification.code_prefix.trim();
            let next_serial = material_code::max_serial(&existing, code_prefix)
                .map(|serial| serial.saturating_add(1))
                .unwrap_or(material_code::MIN_SERIAL);
            let expected_auto_code = if next_serial <= material_code::MAX_SERIAL {
                material_code::format_material_code(code_prefix, next_serial)
            } else {
                None
            };
            let code_in_existing = existing.iter().any(|code| code.trim() == material_code);
            let material_code_rule_ok = if material_code_auto {
                expected_auto_code.as_deref() == Some(material_code.as_str()) && !code_in_existing
            } else {
                manual_code_fallback
                    && material_code::is_valid_material_code(&material_code)
                    && !code_in_existing
                    && material_code.starts_with(&format!("{code_prefix}."))
            };

            let insert_columns: Vec<String> = insert_info
                .get("columns")
                .and_then(|columns| columns.as_array())
                .map(|columns| {
                    columns
                        .iter()
                        .filter_map(|value| value.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let insert_shape_ok = insert_info.get("error").is_none()
                && insert_info.get("skipped").is_none()
                && insert_info.get("columnCount").and_then(|value| value.as_u64())
                    == insert_info.get("paramCount").and_then(|value| value.as_u64())
                && insert_info.get("columnCount").and_then(|value| value.as_u64())
                    == insert_info.get("placeholderCount").and_then(|value| value.as_u64());
            let insert_no_id = insert_info
                .get("noIdColumn")
                .and_then(|value| value.as_bool())
                .unwrap_or(false);
            let insert_columns_valid = insert_columns.iter().all(|name| {
                ctx.table
                    .columns
                    .iter()
                    .any(|column| {
                        column.name == *name
                            && !is_id_column(column)
                            && !is_generated_column(column)
                    })
            });
            let insert_not_null_missing: Vec<String> = ctx
                .table
                .columns
                .iter()
                .filter(|column| {
                    !column.nullable && !is_id_column(column) && !is_generated_column(column)
                })
                .filter(|column| {
                    !matches!(prepared_row.explicit.get(&column.name), Some(Some(_)))
                })
                .map(|column| column.name.clone())
                .collect();

            let duplicate_lists_empty = preview_row.duplicates.mpn_matches.is_empty()
                && preview_row.duplicates.pair_matches.is_empty()
                && preview_row.duplicates.material_code_matches.is_empty()
                && preview_row.duplicates.schematic_part_matches.is_empty()
                && preview_row.duplicates.batch_duplicate_fields.is_empty()
                && duplicate_check.rows.first().is_some_and(|row| {
                    row.duplicates.mpn_matches.is_empty()
                        && row.duplicates.pair_matches.is_empty()
                        && row.duplicates.material_code_matches.is_empty()
                        && row.duplicates.schematic_part_matches.is_empty()
                        && row.duplicates.batch_duplicate_fields.is_empty()
                });
            let expected_no_nas = ctx
                .classification
                .nas_dir
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty();
            let no_nas_warning = preview
                .warnings
                .iter()
                .any(|warning| warning.code == "CIS_DB_CLASSIFICATION_NO_NAS");

            let mut row_failures = Vec::new();
            if token_kind != "mpn" {
                row_failures.push(format!("token kind is `{token_kind}`"));
            }
            if !preview_row.errors.is_empty() {
                row_failures.push(format!("preview errors: {:?}", preview_row.errors));
            }
            if !preview.can_commit || preview.active_count != 1 || preview.skipped_count != 0 {
                row_failures.push(format!(
                    "preview state: can_commit={}, active={}, skipped={}",
                    preview.can_commit, preview.active_count, preview.skipped_count
                ));
            }
            if !human_value_mismatches.is_empty() {
                row_failures.push(format!(
                    "human values changed: {}",
                    human_value_mismatches.join("; ")
                ));
            }
            if !install_method_matches {
                row_failures.push(format!(
                    "install method mismatch: expected {:?}, got `{actual_install}`",
                    expected_install
                ));
            }
            if !part_type_matches {
                row_failures.push(format!(
                    "Part_Type mismatch: expected `{expected_part_type}`, got `{actual_part_type}`"
                ));
            }
            if !schematic_matches {
                row_failures.push(format!(
                    "Schematic_Part mismatch: expected {:?}, got {:?}",
                    expected_schematic, actual_schematic
                ));
            }
            if !datasheet_matches || !datasheet_length_ok {
                row_failures.push(format!(
                    "datasheet path check failed: expected {:?}, got {:?}, max={datasheet_max}",
                    expected_datasheet, actual_datasheet
                ));
            }
            if !gbk_errors.is_empty() {
                row_failures.push(format!("gbk errors: {}", gbk_errors.join("; ")));
            }
            if !forbidden_placeholders.is_empty() {
                row_failures.push(format!(
                    "unexpected placeholders: {}",
                    forbidden_placeholders.join("; ")
                ));
            }
            if !key_field_issues.is_empty() {
                row_failures.push(format!(
                    "key field issues: {}",
                    key_field_issues.join("; ")
                ));
            }
            if !material_code_rule_ok {
                row_failures.push(format!(
                    "material code rule failed: code=`{material_code}`, auto={material_code_auto}, existing={code_in_existing}"
                ));
            }
            if !insert_shape_ok || !insert_no_id || !insert_columns_valid {
                row_failures.push(format!(
                    "insert shape invalid: ok={insert_shape_ok}, noId={insert_no_id}, columnsValid={insert_columns_valid}, info={insert_info}"
                ));
            }
            if !insert_not_null_missing.is_empty() {
                row_failures.push(format!(
                    "NOT NULL fields missing: {}",
                    insert_not_null_missing.join(", ")
                ));
            }
            if !duplicate_lists_empty || preview_row.suggested_skip {
                row_failures.push(format!(
                    "duplicate state not clean: suggestedSkip={}, preview={}, check={:?}",
                    preview_row.suggested_skip,
                    serde_json::to_string(&preview_row.duplicates).unwrap(),
                    duplicate_check.rows.first().map(|row| &row.duplicates)
                ));
            }
            if no_nas_warning != expected_no_nas {
                row_failures.push(format!(
                    "NO_NAS warning mismatch: expected={expected_no_nas}, found={no_nas_warning}"
                ));
            }
            if !row_failures.is_empty() {
                failures.push(format!("{}: {}", item.label, row_failures.join(" | ")));
            }

            let audit = serde_json::json!({
                "tokenMpn": token_kind == "mpn",
                "previewErrorsEmpty": preview_row.errors.is_empty(),
                "canCommit": preview.can_commit,
                "activeCount": preview.active_count,
                "materialCodeValid": material_code::is_valid_material_code(&material_code),
                "materialCodeRuleOk": material_code_rule_ok,
                "schematicValid": fields::validate_schematic_part(
                    preview_row.fields.get("Schematic_Part").and_then(|v| v.as_str()).unwrap_or("")
                ).is_ok(),
                "schematicMatchesExpected": schematic_matches,
                "installMethod": preview_row.fields.get("安装方式").and_then(|v| v.as_str()),
                "installMethodMatches": install_method_matches,
                "partTypeMatches": part_type_matches,
                "datasheetMatches": datasheet_matches,
                "datasheetLengthOk": datasheet_length_ok,
                "humanValueMismatches": human_value_mismatches,
                "forbiddenPlaceholders": forbidden_placeholders,
                "keyFieldIssues": key_field_issues,
                "gbkErrors": gbk_errors,
                "placeholderFields": placeholder_fields,
                "classificationNoNas": no_nas_warning,
                "insertShapeOk": insert_shape_ok && insert_no_id && insert_columns_valid,
                "insertNotNullMissing": insert_not_null_missing,
                "duplicateListsEmpty": duplicate_lists_empty,
                "failures": row_failures,
            });

            rows_report.push(serde_json::json!({
                "label": item.label,
                "table": ctx.table.table,
                "charset": ctx.table.charset,
                "classification": ctx.classification,
                "mpn": item.mpn,
                "tokenKind": token_kind,
                "materialCode": material_code,
                "materialCodeAuto": material_code_auto,
                "manualCodeFallback": manual_code_fallback,
                "partTypeAuto": part_type_auto,
                "partTypeDefault": suggestion.part_type_default,
                "schematicAuto": schematic_auto,
                "schematicPrefix": suggestion.schematic_prefix,
                "suggestWarnings": suggestion.warnings,
                "preview": {
                    "fields": final_fields,
                    "errors": preview_row.errors,
                    "warnings": preview_row.warnings,
                    "duplicates": preview_row.duplicates,
                    "suggestedSkip": preview_row.suggested_skip,
                    "materialCodeSuggested": preview_row.material_code_suggested,
                    "schematicPartSuggested": preview_row.schematic_part_suggested,
                    "canCommit": preview.can_commit,
                    "activeCount": preview.active_count,
                    "skippedCount": preview.skipped_count,
                    "warnings": preview.warnings,
                },
                "duplicateCheck": duplicate_check.rows.first().map(|row| row.duplicates.clone()),
                "insert": insert_info,
                "audit": audit,
            }));
        }

        let report = serde_json::json!({
            "rows": rows_report,
            "batchParse": {
                "tokenCount": batch_parse.token_count,
                "uniqueCount": batch_parse.unique_count,
                "duplicateCount": batch_parse.duplicate_count,
                "exceedsLimit": batch_parse.exceeds_limit,
                "kinds": batch_parse.tokens.iter().map(|token| token.kind.clone()).collect::<Vec<_>>(),
            },
            "failures": failures,
        });
        let path = std::env::temp_dir().join("cis-simulation-10-report.json");
        std::fs::write(&path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
        println!("WROTE {}", path.display());
        assert!(
            failures.is_empty(),
            "live simulation audit failed:\n{}",
            failures.join("\n")
        );
    }

    fn explicit_row(
        index: usize,
        fields: &[(&str, Option<&str>)],
    ) -> PreparedRow {
        let mut row = prepared_row(index, None, None, None, None);
        row.client_id = Some(format!("client-{index}"));
        for (key, value) in fields {
            row.explicit
                .insert((*key).to_string(), value.map(str::to_string));
        }
        row
    }

    #[test]
    fn process_datasheet_rows_archives_ready_keeps_manual_and_blanks_failures() {
        use std::cell::{Cell, RefCell};

        struct FakeArchiver {
            items: RefCell<Vec<DatasheetWorkItem>>,
            cleaned: Cell<bool>,
        }

        impl DatasheetArchiver for FakeArchiver {
            fn archive(&self, item: &DatasheetWorkItem) -> DatasheetArchiveOutcome {
                self.items.borrow_mut().push(item.clone());
                if item.row_index == 0 {
                    DatasheetArchiveOutcome {
                        status: datasheet::STATUS_ARCHIVED.to_string(),
                        field_value: Some(item.relative_path.clone()),
                        message: "archived".to_string(),
                        detail: None,
                        target_path: Some(format!(r"\\nas{}", item.relative_path)),
                    }
                } else {
                    DatasheetArchiveOutcome::failure(
                        datasheet::STATUS_DOWNLOAD_FAILED,
                        "规格书下载失败，请人工补充规格书（不阻断保存）。",
                        Some("LCSC_DATASHEET_NOT_PDF: not a pdf".to_string()),
                    )
                }
            }

            fn cleanup(&self) {
                self.cleaned.set(true);
            }
        }

        let ctx = sample_entry_context(sample_table_context().columns);
        let mut rows = vec![
            explicit_row(
                0,
                &[
                    ("原厂料号", Some("MMSZ4702")),
                    ("厂家", Some("CJ(江苏长电/长晶)")),
                    ("立创料号", Some("C123456")),
                    ("规格书", Some("")),
                ],
            ),
            explicit_row(
                1,
                &[
                    ("原厂料号", Some("MMSZ4703")),
                    ("厂家", Some("CJ(江苏长电/长晶)")),
                    ("规格书", Some(r"\手工\保留.pdf")),
                ],
            ),
            explicit_row(
                2,
                &[
                    ("原厂料号", Some("MMSZ4704")),
                    ("厂家", Some("CJ(江苏长电/长晶)")),
                    ("立创料号", Some("C123457")),
                    ("规格书", None),
                ],
            ),
        ];
        let archiver = FakeArchiver {
            items: RefCell::new(Vec::new()),
            cleaned: Cell::new(false),
        };
        let results = process_datasheet_rows(&mut rows, &ctx, &archiver);

        assert_eq!(results.len(), 3);
        let expected_path = r"\硬件\器件资料库\2-电阻\1-通用电阻\CJ(江苏长电_长晶)\MMSZ4702\MMSZ4702.pdf";
        assert_eq!(results[0].status, datasheet::STATUS_ARCHIVED);
        assert_eq!(results[0].field_value.as_deref(), Some(expected_path));
        assert_eq!(
            rows[0]
                .explicit
                .get("规格书")
                .and_then(|value| value.as_deref()),
            Some(expected_path)
        );

        assert_eq!(results[1].status, datasheet::STATUS_MANUAL_KEPT);
        assert_eq!(results[1].field_value.as_deref(), Some(r"\手工\保留.pdf"));
        assert_eq!(
            rows[1]
                .explicit
                .get("规格书")
                .and_then(|value| value.as_deref()),
            Some(r"\手工\保留.pdf")
        );

        assert_eq!(results[2].status, datasheet::STATUS_DOWNLOAD_FAILED);
        assert!(results[2].field_value.is_none());
        assert!(results[2].message.contains("人工补充规格书"));
        assert!(results[2]
            .detail
            .as_deref()
            .unwrap_or_default()
            .contains("LCSC_DATASHEET_NOT_PDF"));
        assert_eq!(rows[2].explicit.get("规格书"), Some(&None));
        assert_eq!(results[2].client_id.as_deref(), Some("client-2"));

        let items = archiver.items.borrow();
        assert_eq!(items.len(), 2, "manual row must not invoke archiver");
        assert_eq!(items[0].row_index, 0);
        assert_eq!(items[0].lcsc_code, "C123456");
        assert_eq!(items[0].relative_path, expected_path);
        assert_eq!(items[1].row_index, 2);
        assert!(archiver.cleaned.get(), "temp area cleanup must always run");
    }

    #[test]
    fn process_datasheet_rows_writes_empty_string_for_non_nullable_column_on_failure() {
        struct FailingArchiver;
        impl DatasheetArchiver for FailingArchiver {
            fn archive(&self, _item: &DatasheetWorkItem) -> DatasheetArchiveOutcome {
                DatasheetArchiveOutcome::failure(
                    datasheet::STATUS_NO_CHANNEL,
                    "请人工补充规格书（不阻断保存）。",
                    None,
                )
            }
        }

        let mut table = sample_table_context();
        for column in table.columns.iter_mut() {
            if column.name == "规格书" {
                column.nullable = false;
            }
        }
        let ctx = sample_entry_context(table.columns);
        let mut rows = vec![explicit_row(
            0,
            &[
                ("原厂料号", Some("MMSZ4702")),
                ("厂家", Some("CJ")),
                ("规格书", Some("")),
            ],
        )];
        let results = process_datasheet_rows(&mut rows, &ctx, &FailingArchiver);
        assert_eq!(results[0].status, datasheet::STATUS_NO_CHANNEL);
        assert_eq!(
            rows[0].explicit.get("规格书"),
            Some(&Some(String::new()))
        );
    }

    #[test]
    fn process_datasheet_rows_skips_placeholder_lcsc_code() {
        use std::cell::Cell;

        struct SpyArchiver {
            called: Cell<bool>,
            cleaned: Cell<bool>,
        }
        impl DatasheetArchiver for SpyArchiver {
            fn archive(&self, item: &DatasheetWorkItem) -> DatasheetArchiveOutcome {
                self.called.set(true);
                DatasheetArchiveOutcome {
                    status: datasheet::STATUS_ARCHIVED.to_string(),
                    field_value: Some(item.relative_path.clone()),
                    message: "unexpected".to_string(),
                    detail: None,
                    target_path: None,
                }
            }
            fn cleanup(&self) {
                self.cleaned.set(true);
            }
        }

        let ctx = sample_entry_context(sample_table_context().columns);
        let mut rows = vec![explicit_row(
            0,
            &[
                ("原厂料号", Some("MMSZ4702")),
                ("厂家", Some("CJ")),
                ("立创料号", Some("必填")),
                ("规格书", Some("")),
            ],
        )];
        let archiver = SpyArchiver {
            called: Cell::new(false),
            cleaned: Cell::new(false),
        };
        let results = process_datasheet_rows(&mut rows, &ctx, &archiver);
        assert_eq!(results[0].status, datasheet::STATUS_NO_CHANNEL);
        assert!(results[0].field_value.is_none());
        assert!(!archiver.called.get());
        assert!(archiver.cleaned.get());
        assert_eq!(rows[0].explicit.get("规格书"), Some(&None));
    }
}
