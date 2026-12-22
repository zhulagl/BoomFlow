use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::error::{CommandError, CommandResult};
use crate::lcsc::client::{self, RawComponentBundle, SearchProductDetail};
use crate::lcsc::fixer;

use super::autofill_catalog::{apply_transform, CATALOG_VERSION, PARAMETER_RULES};
use super::classification;
use super::datasheet;
use super::db;
use super::fields;
use super::footprint_index::{self, LocalFootprintLibrary};
use super::model_input::{classify_model_input, ModelInputKind, MODEL_BATCH_LIMIT};
use super::models::{
    CisAutofillBatchPayload, CisAutofillBatchResponse, CisAutofillCandidate,
    CisAutofillDatasheetSuggestion, CisAutofillFieldSource, CisAutofillRowResult,
    CisClassificationRow, CisColumnMeta, CisFootprintMatch, CisProfile, CisRowIssue,
};
use super::profiles;
use super::schema;
use super::settings;

const SEARCH_LIMIT_MPN: usize = 8;
const SEARCH_LIMIT_LCSC: usize = 5;
const SEARCH_LIMIT_SPEC: usize = 6;
const CACHE_TTL_SECS: u64 = 7 * 24 * 3600;
const QUERY_PACING: Duration = Duration::from_millis(120);
pub const AUTOFILL_PROGRESS_EVENT: &str = "cis-db-autofill-progress";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AutofillProgressEvent<'a> {
    run_id: &'a str,
    completed: usize,
    total: usize,
    row: &'a CisAutofillRowResult,
    done: bool,
}

struct AutofillContext {
    table: String,
    charset: String,
    columns: Vec<CisColumnMeta>,
    material_name: String,
    nas_dir: Option<String>,
    schematic_prefix: Option<String>,
    datasheet_max_length: Option<u32>,
}

#[derive(Debug, Default)]
struct CandidateFields {
    fields: BTreeMap<String, String>,
    sources: BTreeMap<String, CisAutofillFieldSource>,
    warnings: Vec<CisRowIssue>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CachedSearchResults {
    fetched_at_unix: u64,
    source: String,
    query: String,
    results: Vec<SearchProductDetail>,
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn has_column(columns: &[CisColumnMeta], name: &str) -> bool {
    columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case(name))
}

fn find_column<'a>(columns: &'a [CisColumnMeta], name: &str) -> Option<&'a CisColumnMeta> {
    columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case(name))
}

fn is_id_or_generated(column: &CisColumnMeta) -> bool {
    if column.name.eq_ignore_ascii_case("ID") {
        return true;
    }
    let extra = column.extra.to_ascii_uppercase();
    extra.contains("AUTO_INCREMENT")
        || extra.contains("VIRTUAL GENERATED")
        || extra.contains("STORED GENERATED")
}

fn is_excluded_from_autofill(column_name: &str) -> bool {
    [
        "ID",
        "3D",
        "Pspice_Model",
        "替代1",
        "替代2",
        "使用场景",
        "规格书",
        "物料编码",
        "Part_Type",
    ]
    .iter()
    .any(|name| column_name.eq_ignore_ascii_case(name))
}

fn compute_part_type_default(
    columns: &[CisColumnMeta],
    classification: &CisClassificationRow,
) -> Option<String> {
    let column = find_column(columns, "Part_Type")?;
    let material_name = classification.material_name.trim();
    if material_name.is_empty() || fields::is_required_placeholder(material_name) {
        return None;
    }
    if !column.enum_values.is_empty()
        && !column.enum_values.iter().any(|value| value == material_name)
    {
        return None;
    }
    Some(material_name.to_string())
}

fn load_context(
    profile: &CisProfile,
    password: &str,
    payload: &CisAutofillBatchPayload,
) -> CommandResult<AutofillContext> {
    let mut conn = db::connect(profile, password)?;
    let resolved = schema::resolve_category_table(&mut conn, &payload.table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    let charset = schema::table_charset(&mut conn, &resolved.name)?;
    let classification =
        classification::load_classification_by_id(&mut conn, payload.classification_id)?;
    let actual_table = classification.actual_table.as_deref().ok_or_else(|| {
        CommandError::new(
            "CIS_DB_CLASSIFICATION_TABLE_MISSING",
            format!(
                "分类 `{}` 指定的数据表 `{}` 不存在。",
                classification.material_name, classification.database_table
            ),
            format!("classificationId={}", payload.classification_id),
        )
    })?;
    if !actual_table.eq_ignore_ascii_case(&resolved.name) {
        return Err(CommandError::new(
            "CIS_DB_CLASSIFICATION_TABLE_MISMATCH",
            format!(
                "所选分类对应数据表 `{actual_table}`，与当前表 `{}` 不一致。",
                resolved.name
            ),
            format!("classificationId={}", payload.classification_id),
        ));
    }
    let part_type_default = compute_part_type_default(&columns, &classification);
    let schematic_prefix = fields::default_schematic_prefix(
        &resolved.name,
        &classification.material_name,
        part_type_default.as_deref(),
    )
    .map(str::to_string);
    let datasheet_max_length = find_column(&columns, "规格书").and_then(|c| c.max_length);
    Ok(AutofillContext {
        table: resolved.name,
        charset,
        columns,
        material_name: classification.material_name,
        nas_dir: classification.nas_dir,
        schematic_prefix,
        datasheet_max_length,
    })
}

fn validate_queries(queries: &[String]) -> CommandResult<Vec<String>> {
    if queries.is_empty() {
        return Err(CommandError::new(
            "CIS_DB_AUTOFILL_QUERIES_REQUIRED",
            "请至少提供一条型号查询。",
            "",
        ));
    }
    if queries.len() > MODEL_BATCH_LIMIT {
        return Err(CommandError::new(
            "CIS_DB_BATCH_LIMIT_EXCEEDED",
            format!(
                "单次最多处理 {MODEL_BATCH_LIMIT} 条，当前 {} 条。请删减到 {MODEL_BATCH_LIMIT} 条以内或分批录入。",
                queries.len()
            ),
            format!("limit={MODEL_BATCH_LIMIT}, received={}", queries.len()),
        ));
    }
    let mut cleaned = Vec::with_capacity(queries.len());
    for (index, raw) in queries.iter().enumerate() {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(CommandError::new(
                "CIS_DB_AUTOFILL_QUERY_EMPTY",
                format!("第 {} 行查询内容为空。", index + 1),
                "",
            ));
        }
        cleaned.push(trimmed.to_string());
    }
    Ok(cleaned)
}

fn cache_path(app: &AppHandle, source: &str, query: &str, limit: usize) -> Option<PathBuf> {
    let dir = profiles::cis_db_dir(app).ok()?.join("autofill-cache");
    let mut hasher = Sha256::new();
    hasher.update(format!("{source}|{}|{limit}", query.trim().to_lowercase()).as_bytes());
    let digest = hex::encode(hasher.finalize());
    Some(dir.join(format!("{digest}.json")))
}

fn validate_cached_search(
    cached: CachedSearchResults,
    source: &str,
    query: &str,
    now: u64,
) -> Option<(u64, Vec<SearchProductDetail>)> {
    if cached.source != source || cached.query != query.trim() {
        return None;
    }
    if now.saturating_sub(cached.fetched_at_unix) >= CACHE_TTL_SECS {
        return None;
    }
    Some((cached.fetched_at_unix, cached.results))
}

fn read_cached_search(
    app: &AppHandle,
    source: &str,
    query: &str,
    limit: usize,
) -> Option<(u64, Vec<SearchProductDetail>)> {
    let path = cache_path(app, source, query, limit)?;
    let raw = fs::read_to_string(path).ok()?;
    let cached: CachedSearchResults = serde_json::from_str(&raw).ok()?;
    validate_cached_search(cached, source, query, now_unix())
}

fn write_cached_search(
    app: &AppHandle,
    source: &str,
    query: &str,
    limit: usize,
    results: &[SearchProductDetail],
    fetched_at_unix: u64,
) {
    let Some(path) = cache_path(app, source, query, limit) else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let cached = CachedSearchResults {
        fetched_at_unix,
        source: source.to_string(),
        query: query.trim().to_string(),
        results: results.to_vec(),
    };
    if let Ok(serialized) = serde_json::to_string(&cached) {
        let _ = fs::write(path, serialized);
    }
}

fn search_detailed_cached(
    app: &AppHandle,
    source: &str,
    query: &str,
    limit: usize,
) -> Result<(Vec<SearchProductDetail>, u64), String> {
    if let Some((fetched_at_unix, results)) = read_cached_search(app, source, query, limit) {
        return Ok((results, fetched_at_unix));
    }
    let results = if source == "device" {
        client::search_pro_lceda_devices_detailed(query, limit)?
    } else {
        client::search_pro_lceda_detailed(query, limit)?
    };
    let fetched_at_unix = now_unix();
    write_cached_search(app, source, query, limit, &results, fetched_at_unix);
    Ok((results, fetched_at_unix))
}

fn search_with_fallback(
    app: &AppHandle,
    query: &str,
    limit: usize,
) -> Result<(Vec<SearchProductDetail>, u64), String> {
    match search_detailed_cached(app, "product", query, limit) {
        Ok((list, fetched_at)) if !list.is_empty() => Ok((list, fetched_at)),
        Ok(_) => search_detailed_cached(app, "device", query, limit),
        Err(product_err) => match search_detailed_cached(app, "device", query, limit) {
            Ok((list, fetched_at)) if !list.is_empty() => Ok((list, fetched_at)),
            Ok(_) => Err(product_err),
            Err(device_err) => Err(format!("{product_err}; {device_err}")),
        },
    }
}

fn bundle_cache_timestamp(app: &AppHandle, lcsc_code: &str) -> Option<u64> {
    let dir = client::component_cache_dir(app, lcsc_code).ok()?;
    let meta = fs::metadata(dir.join("bundle.json")).ok()?;
    let modified = meta.modified().ok()?;
    modified
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| duration.as_secs())
}

fn json_string<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a str> {
    value
        .and_then(|object| object.get(key))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn non_empty_trimmed<'a>(value: Option<&'a str>) -> Option<&'a str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

fn detail_from_component_bundle(
    bundle: &RawComponentBundle,
    lcsc_code: &str,
) -> Option<SearchProductDetail> {
    let normalized_code = lcsc_code.trim().to_uppercase();
    if normalized_code.is_empty() {
        return None;
    }
    let result = bundle.component_json.get("result")?;
    let c_para = result.pointer("/dataStr/head/c_para");
    let package_detail = result.get("packageDetail");
    let mut meta = bundle
        .search_meta
        .clone()
        .filter(|item| item.lcsc_code.trim().eq_ignore_ascii_case(&normalized_code))
        .unwrap_or_default();
    meta.lcsc_code = normalized_code;

    let c_para_package = non_empty_trimmed(json_string(c_para, "package"));
    let package_detail_title = non_empty_trimmed(json_string(package_detail, "title"));
    let generator_package = package_detail_title
        .map(str::to_string)
        .or_else(|| c_para_package.map(str::to_string))
        .or_else(|| non_empty_trimmed(Some(meta.package_name.as_str())).map(str::to_string));
    if let Some(package) = &generator_package {
        meta.package_name = package.clone();
    }
    if meta.mpn.trim().is_empty() {
        meta.mpn = json_string(c_para, "Manufacturer Part")
            .or_else(|| json_string(Some(result), "title"))
            .map(str::to_string)
            .unwrap_or_else(|| meta.lcsc_code.clone());
    }
    if meta.manufacturer.trim().is_empty() {
        meta.manufacturer = json_string(c_para, "Manufacturer")
            .map(str::to_string)
            .unwrap_or_default();
    }
    if meta.name.trim().is_empty() {
        meta.name = json_string(Some(result), "title")
            .map(str::to_string)
            .unwrap_or_else(|| meta.mpn.clone());
    }
    if meta.description.trim().is_empty() {
        meta.description = json_string(Some(result), "description")
            .map(str::to_string)
            .unwrap_or_else(|| meta.name.clone());
    }
    if meta.datasheet_url.trim().is_empty() {
        let package_link = package_detail
            .and_then(|detail| detail.pointer("/dataStr/head/c_para/link"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty());
        meta.datasheet_url = package_link
            .or_else(|| non_empty_trimmed(json_string(c_para, "link")))
            .map(client::normalize_http_url)
            .unwrap_or_default();
    }
    if meta.product_url.trim().is_empty() {
        meta.product_url = result
            .pointer("/lcsc/url")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_default();
    }
    if meta.price.is_none() {
        meta.price = result.pointer("/lcsc/price").and_then(Value::as_f64);
    }
    if meta.stock.is_none() {
        meta.stock = result.pointer("/lcsc/stock").and_then(Value::as_i64);
    }
    meta.has_device = true;

    let mut attributes = BTreeMap::new();
    if let Some(map) = c_para.and_then(Value::as_object) {
        for (key, value) in map {
            match value {
                Value::String(text) => {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        attributes.insert(key.clone(), trimmed.to_string());
                    }
                }
                Value::Number(number) => {
                    attributes.insert(key.clone(), number.to_string());
                }
                _ => {}
            }
        }
    }
    if let Some(supplier_footprint) = c_para_package.or(generator_package.as_deref()) {
        attributes
            .entry("Supplier Footprint".to_string())
            .or_insert_with(|| supplier_footprint.to_string());
    }
    let device_description = json_string(Some(result), "description")
        .map(str::to_string)
        .unwrap_or_default();
    Some(SearchProductDetail {
        meta,
        attributes,
        device_description,
        catalog_name: String::new(),
        pdf_file_url: String::new(),
    })
}

fn lookup_candidates(
    app: &AppHandle,
    raw: &str,
    kind: ModelInputKind,
) -> Result<Vec<(SearchProductDetail, u64)>, String> {
    match kind {
        ModelInputKind::LcscCode => {
            let normalized = raw.trim().to_uppercase();
            let search_result = search_with_fallback(app, &normalized, SEARCH_LIMIT_LCSC);
            let bundle_result = client::fetch_component_raw(app, &normalized, false);
            let mut entries: Vec<(SearchProductDetail, u64)> = match &search_result {
                Ok((list, fetched_at)) => list
                    .iter()
                    .cloned()
                    .map(|item| (item, *fetched_at))
                    .collect(),
                Err(_) => Vec::new(),
            };
            let bundle_error = match bundle_result {
                Ok(bundle) => match detail_from_component_bundle(&bundle, &normalized) {
                    Some(detail) => {
                        entries.retain(|(item, _)| {
                            !item
                                .meta
                                .lcsc_code
                                .trim()
                                .eq_ignore_ascii_case(&normalized)
                        });
                        let fetched_at =
                            bundle_cache_timestamp(app, &normalized).unwrap_or_else(now_unix);
                        entries.insert(0, (detail, fetched_at));
                        None
                    }
                    None => Some("立创元件详情缺少可用字段".to_string()),
                },
                Err(err) => Some(format!("{}: {}", err.code, err.message)),
            };
            if entries.is_empty() {
                if let Err(search_err) = search_result {
                    return Err(match bundle_error {
                        Some(bundle_err) => format!("{search_err}; {bundle_err}"),
                        None => search_err,
                    });
                }
            }
            Ok(entries)
        }
        ModelInputKind::Mpn => {
            let (list, fetched_at) = search_with_fallback(app, raw, SEARCH_LIMIT_MPN)?;
            Ok(list.into_iter().map(|item| (item, fetched_at)).collect())
        }
        ModelInputKind::SpecDescription => {
            let (list, fetched_at) = search_with_fallback(app, raw, SEARCH_LIMIT_SPEC)?;
            Ok(list.into_iter().map(|item| (item, fetched_at)).collect())
        }
    }
}

fn lookup_attribute<'a>(detail: &'a SearchProductDetail, key: &str) -> Option<&'a str> {
    let is_usable = |value: &str| {
        let trimmed = value.trim();
        !trimmed.is_empty()
            && !matches!(
                trimmed.to_ascii_lowercase().as_str(),
                "-" | "—" | "n/a" | "null" | "none"
            )
    };
    if let Some(value) = detail.attributes.get(key) {
        if is_usable(value) {
            return Some(value.as_str());
        }
    }
    detail
        .attributes
        .iter()
        .find(|(attr_key, _)| attr_key.eq_ignore_ascii_case(key))
        .map(|(_, value)| value.as_str())
        .filter(|value| is_usable(value))
}

fn attr_evidence(code: &str, key: &str, value: &str) -> String {
    if code.is_empty() {
        format!("{key}={value}")
    } else {
        format!("LCSC {code} · {key}={value}")
    }
}

fn compose_description(detail: &SearchProductDetail) -> String {
    let name = detail.meta.name.trim();
    let device = detail.device_description.trim();
    let fallback = detail.meta.description.trim();
    if !name.is_empty() && !device.is_empty() {
        if device.contains(name) {
            device.to_string()
        } else {
            format!("{name}；{device}")
        }
    } else if !name.is_empty() {
        name.to_string()
    } else if !device.is_empty() {
        device.to_string()
    } else {
        fallback.to_string()
    }
}

fn extract_value(table: &str, detail: &SearchProductDetail) -> Option<(String, String)> {
    if let Some(value) = lookup_attribute(detail, "Value") {
        return Some((value.trim().to_string(), "Value".to_string()));
    }
    let name = detail.meta.name.trim();
    if name.is_empty() {
        return None;
    }
    if table.eq_ignore_ascii_case("电阻") {
        let re = Regex::new(r"(?i)(\d+(?:\.\d+)?\s*[kKmMgG]?(?:Ω|ohm))").ok()?;
        if let Some(captures) = re.captures(name) {
            if let Some(matched) = captures.get(1) {
                return Some((matched.as_str().trim().to_string(), "name".to_string()));
            }
        }
    } else if table.eq_ignore_ascii_case("电容") {
        let re = Regex::new(r"(?i)(\d+(?:\.\d+)?\s*(?:p|n|u|µ|μ|m)?F)(?:\s|$|[±,，;；])").ok()?;
        if let Some(captures) = re.captures(name) {
            if let Some(matched) = captures.get(1) {
                return Some((matched.as_str().trim().to_string(), "name".to_string()));
            }
        }
    } else if table.eq_ignore_ascii_case("电感") {
        let re = Regex::new(r"(?i)(\d+(?:\.\d+)?\s*(?:p|n|u|µ|μ|m)?H)(?:\s|$|[±,，;；])").ok()?;
        if let Some(captures) = re.captures(name) {
            if let Some(matched) = captures.get(1) {
                return Some((matched.as_str().trim().to_string(), "name".to_string()));
            }
        }
    }
    None
}

fn add_field(
    ctx: &AutofillContext,
    out: &mut CandidateFields,
    requested_column: &str,
    value: &str,
    origin: &str,
    basis: &str,
    label: &str,
    evidence: Option<String>,
    requires_datasheet_confirmation: bool,
) {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return;
    }
    let Some(column) = find_column(&ctx.columns, requested_column) else {
        return;
    };
    if is_id_or_generated(column) || is_excluded_from_autofill(&column.name) {
        return;
    }
    if out.fields.contains_key(&column.name) {
        return;
    }
    if let Err(err) = fields::validate_column_value(column, trimmed, &ctx.charset) {
        out.warnings.push(CisRowIssue::new(
            "CIS_AUTOFILL_FIELD_REJECTED",
            format!("字段 `{}` 的自动补全值未采用：{}", column.name, err.message),
            Some(column.name.clone()),
            Some(trimmed.chars().take(120).collect::<String>()),
        ));
        return;
    }
    if column.name.eq_ignore_ascii_case("Schematic_Part") {
        if let Err(message) = fields::validate_schematic_part(trimmed) {
            out.warnings.push(CisRowIssue::new(
                "CIS_AUTOFILL_FIELD_REJECTED",
                format!("字段 `{}` 的自动补全值未采用：{message}", column.name),
                Some(column.name.clone()),
                Some(trimmed.to_string()),
            ));
            return;
        }
    }
    out.fields.insert(column.name.clone(), trimmed.to_string());
    out.sources.insert(
        column.name.clone(),
        CisAutofillFieldSource {
            field: column.name.clone(),
            origin: origin.to_string(),
            basis: basis.to_string(),
            label: label.to_string(),
            evidence,
            requires_datasheet_confirmation,
        },
    );
}

fn infer_install_method_for(detail: &SearchProductDetail) -> Option<String> {
    let candidates = [
        detail.meta.package_name.as_str(),
        detail.meta.name.as_str(),
        detail.catalog_name.as_str(),
    ];
    for text in candidates {
        if text.trim().is_empty() {
            continue;
        }
        if let Some(method) = fields::infer_install_method(text) {
            return Some(method.to_string());
        }
    }
    None
}

fn suggest_datasheet(
    ctx: &AutofillContext,
    manufacturer: &str,
    mpn: &str,
) -> CisAutofillDatasheetSuggestion {
    let max_length = ctx.datasheet_max_length.or(Some(255));
    let nas_dir = ctx
        .nas_dir
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let Some(nas_dir) = nas_dir else {
        return CisAutofillDatasheetSuggestion {
            field_value: None,
            status: "missing_nas_dir".to_string(),
            message: "该分类未配置 NAS 目录，无法自动构造规格书路径，请人工填写（本阶段不下载）。"
                .to_string(),
            length: None,
            max_length,
        };
    };
    let manufacturer = manufacturer.trim();
    let mpn = mpn.trim();
    if manufacturer.is_empty() || mpn.is_empty() {
        return CisAutofillDatasheetSuggestion {
            field_value: None,
            status: "missing_identity".to_string(),
            message: "缺少厂家或原厂料号，无法构造规格书路径。".to_string(),
            length: None,
            max_length,
        };
    }
    let Some(path) = datasheet::build_relative_path(nas_dir, manufacturer, mpn) else {
        return CisAutofillDatasheetSuggestion {
            field_value: None,
            status: "missing_identity".to_string(),
            message: "厂家或原厂料号无法规范化为 Windows 路径片段。".to_string(),
            length: None,
            max_length,
        };
    };
    let length = path.chars().count();
    if let Some(max_length) = max_length {
        if length > max_length as usize {
            return CisAutofillDatasheetSuggestion {
                field_value: None,
                status: "path_too_long".to_string(),
                message: format!(
                    "规格书建议路径 {length} 字符，超过列上限 {max_length} 字符，请人工简化规格书路径（本阶段不截断、不下载）。"
                ),
                length: Some(length),
                max_length: Some(max_length),
            };
        }
    }
    CisAutofillDatasheetSuggestion {
        field_value: Some(path),
        status: "ready".to_string(),
        message: "规格书建议路径已生成；仅在保存提交时下载归档（预览和自动补全阶段不下载、不自动写入规格书字段）。"
            .to_string(),
        length: Some(length),
        max_length,
    }
}

#[cfg(test)]
fn build_candidate(
    detail: &SearchProductDetail,
    exact_match: bool,
    ctx: &AutofillContext,
    queried_at_unix: u64,
) -> CisAutofillCandidate {
    build_candidate_with_library(detail, exact_match, ctx, queried_at_unix, None)
}

fn build_candidate_with_library(
    detail: &SearchProductDetail,
    exact_match: bool,
    ctx: &AutofillContext,
    queried_at_unix: u64,
    library: Option<&LocalFootprintLibrary>,
) -> CisAutofillCandidate {
    let code = detail.meta.lcsc_code.trim().to_uppercase();
    let mpn = lookup_attribute(detail, "Manufacturer Part")
        .unwrap_or(detail.meta.mpn.trim())
        .trim()
        .to_string();
    let manufacturer = lookup_attribute(detail, "Manufacturer")
        .unwrap_or(detail.meta.manufacturer.trim())
        .trim()
        .to_string();
    let generator_package = detail.meta.package_name.trim();
    let package_name = lookup_attribute(detail, "Supplier Footprint")
        .unwrap_or(generator_package)
        .trim()
        .to_string();
    let name = detail.meta.name.trim().to_string();
    let description = compose_description(detail);
    let candidate_id = format!(
        "{}|{}|{}",
        code.to_lowercase(),
        mpn.to_lowercase(),
        manufacturer.to_lowercase()
    );

    let mut out = CandidateFields::default();

    if !mpn.is_empty() {
        add_field(
            ctx,
            &mut out,
            "原厂料号",
            &mpn,
            "lcsc",
            "S2",
            "立创 · S2 预填",
            Some(if code.is_empty() {
                format!("Manufacturer Part={mpn}")
            } else {
                format!("LCSC {code} · Manufacturer Part={mpn}")
            }),
            false,
        );
    }
    if !manufacturer.is_empty() {
        add_field(
            ctx,
            &mut out,
            "厂家",
            &manufacturer,
            "lcsc",
            "S2",
            "立创 · S2 预填",
            Some(attr_evidence(&code, "Manufacturer", &manufacturer)),
            false,
        );
    }
    if !code.is_empty() {
        add_field(
            ctx,
            &mut out,
            "立创料号",
            &code,
            "lcsc",
            "S2",
            "立创 · S2 预填",
            Some(format!("Supplier Part={code}")),
            false,
        );
    }
    if !package_name.is_empty() {
        add_field(
            ctx,
            &mut out,
            "封装名",
            &package_name,
            "lcsc",
            "S2",
            "立创 · S2 预填",
            Some(attr_evidence(&code, "Supplier Footprint", &package_name)),
            true,
        );
    } else if has_column(&ctx.columns, "封装名") {
        out.warnings.push(CisRowIssue::new(
            "CIS_AUTOFILL_PACKAGE_MISSING",
            "渠道候选未提供封装名，封装名已留空，请人工确认。",
            Some("封装名"),
            None::<String>,
        ));
    }
    if !description.is_empty() {
        add_field(
            ctx,
            &mut out,
            "描述",
            &description,
            "lcsc",
            "S2",
            "立创 · S2 预填",
            Some(if code.is_empty() {
                "name + device_info.description".to_string()
            } else {
                format!("LCSC {code} · name + device_info.description")
            }),
            false,
        );
    }
    if let Some((value, source_key)) = extract_value(&ctx.table, detail) {
        add_field(
            ctx,
            &mut out,
            "Value",
            &value,
            "lcsc",
            "S2",
            "立创 · S2 预填",
            Some(attr_evidence(&code, &source_key, &value)),
            true,
        );
    }
    if let Some(price) = detail.meta.price {
        let price_text = price.to_string();
        add_field(
            ctx,
            &mut out,
            "单价",
            &price_text,
            "lcsc",
            "T",
            "立创 · T 查询时点",
            Some(format!(
                "LCSC {code} · priceList[0].price · unix:{queried_at_unix}"
            )),
            false,
        );
    }
    if let Some(stock) = detail.meta.stock {
        let stock_text = stock.to_string();
        add_field(
            ctx,
            &mut out,
            "库存",
            &stock_text,
            "lcsc",
            "T",
            "立创 · T 查询时点",
            Some(format!("LCSC {code} · stockNumber · unix:{queried_at_unix}")),
            false,
        );
    }
    if !code.is_empty() {
        add_field(
            ctx,
            &mut out,
            "供应商",
            "立创商城",
            "lcsc",
            "T",
            "立创 · T 查询时点",
            Some(format!("LCSC {code} · Supplier=LCSC/立创商城")),
            false,
        );
    }

    let install_method = infer_install_method_for(detail);
    if let Some(method) = install_method.as_deref() {
        add_field(
            ctx,
            &mut out,
            "安装方式",
            method,
            "lcsc",
            "S2",
            "立创 · S2 预填",
            Some(if package_name.is_empty() {
                "按渠道器件名称判断封装安装方式".to_string()
            } else {
                format!("Supplier Footprint={package_name}")
            }),
            true,
        );
    } else if has_column(&ctx.columns, "安装方式") {
        out.warnings.push(CisRowIssue::new(
            "CIS_AUTOFILL_INSTALL_UNKNOWN",
            "无法从渠道封装判断安装方式，已留空，请人工确认。",
            Some("安装方式"),
            None::<String>,
        ));
    }

    let mut footprint_match: Option<CisFootprintMatch> = None;
    if has_column(&ctx.columns, "PCB_Footprint") {
        let fallback_code = if code.is_empty() { "LCSC" } else { code.as_str() };
        let raw_fallback = format!("PKG_{fallback_code}");
        let sanitize_fallback = format!("FP_{fallback_code}");
        let raw_footprint = if generator_package.is_empty() {
            raw_fallback
        } else {
            generator_package.to_string()
        };
        let generated =
            fixer::sanitize_cadence_identifier(&raw_footprint, 64, &sanitize_fallback);
        let expected_pin_count = ["Number of Pins", "Number of Contacts", "Pin Count", "Pins"]
            .iter()
            .find_map(|key| {
                lookup_attribute(detail, key).and_then(footprint_index::parse_pin_count_text)
            });
        let empty_library = LocalFootprintLibrary::default();
        let matched = footprint_index::match_footprint(
            library.unwrap_or(&empty_library),
            &raw_footprint,
            &generated,
            &code,
            expected_pin_count,
        );
        let selected = matched
            .selected_name
            .clone()
            .unwrap_or_else(|| generated.clone());
        let (origin, label) = match matched.status.as_str() {
            footprint_index::STATUS_REUSED_EXACT | footprint_index::STATUS_REUSED_ALIAS => {
                ("local", "本地封装库 · I 复用")
            }
            _ => ("boomflow", "BoomFlow · I 封装建议"),
        };
        let evidence = match matched.status.as_str() {
            footprint_index::STATUS_REUSED_EXACT | footprint_index::STATUS_REUSED_ALIAS => Some(
                footprint_index::footprint_evidence(&matched, &selected).unwrap_or_else(|| {
                    format!("本地封装库 `{selected}` · {}", matched.message)
                }),
            ),
            footprint_index::STATUS_NAME_CONFLICT => Some(format!(
                "渠道封装名 `{raw_footprint}` 与本地同名封装冲突，改用区分名称 `{selected}`"
            )),
            footprint_index::STATUS_NOT_CONFIGURED => Some(format!(
                "按渠道封装名 `{raw_footprint}` 规范化；{}",
                matched.message
            )),
            _ => Some(format!(
                "按渠道封装名 `{raw_footprint}` 规范化；{}",
                matched.message
            )),
        };
        add_field(
            ctx,
            &mut out,
            "PCB_Footprint",
            &selected,
            origin,
            "I",
            label,
            evidence,
            false,
        );
        match matched.status.as_str() {
            footprint_index::STATUS_NEEDS_CONFIRMATION => out.warnings.push(CisRowIssue::new(
                "CIS_AUTOFILL_FOOTPRINT_NEEDS_CONFIRMATION",
                matched.message.clone(),
                Some("PCB_Footprint"),
                None::<String>,
            )),
            footprint_index::STATUS_NAME_CONFLICT => out.warnings.push(CisRowIssue::new(
                "CIS_AUTOFILL_FOOTPRINT_NAME_CONFLICT",
                matched.message.clone(),
                Some("PCB_Footprint"),
                Some(selected.clone()),
            )),
            footprint_index::STATUS_NOT_CONFIGURED => {
                let mut message = matched.message.clone();
                if let Some(note) = library
                    .map(|lib| lib.warnings.join("；"))
                    .filter(|note| !note.trim().is_empty())
                {
                    message = format!("{message} {note}");
                }
                out.warnings.push(CisRowIssue::new(
                    "CIS_AUTOFILL_FOOTPRINT_LIBRARY_UNCONFIGURED",
                    message,
                    Some("PCB_Footprint"),
                    None::<String>,
                ));
            }
            _ => {}
        }
        footprint_match = Some(matched);
    }

    if let Some(prefix) = ctx.schematic_prefix.as_deref() {
        if !mpn.is_empty() && !mpn.contains('\\') && !mpn.contains('/') {
            let schematic = format!("{prefix}\\{mpn}");
            add_field(
                ctx,
                &mut out,
                "Schematic_Part",
                &schematic,
                "internal",
                "I",
                "内部 · I 前缀规则",
                Some(format!(
                    "默认库路径前缀 {prefix}（表 {} / 分类 {}）",
                    ctx.table, ctx.material_name
                )),
                false,
            );
        }
    }

    for rule in PARAMETER_RULES.iter().filter(|rule| {
        rule.table.is_empty() || rule.table.eq_ignore_ascii_case(&ctx.table)
    }) {
        let Some(column) = find_column(&ctx.columns, rule.column) else {
            continue;
        };
        if out.fields.contains_key(&column.name) {
            continue;
        }
        for key in rule.attributes {
            let Some(raw) = lookup_attribute(detail, key) else {
                continue;
            };
            let Some(value) = apply_transform(rule.transform, raw) else {
                continue;
            };
            add_field(
                ctx,
                &mut out,
                &column.name,
                &value,
                "lcsc",
                "S2",
                "立创 · S2 预填",
                Some(attr_evidence(&code, key, raw)),
                rule.requires_datasheet_confirmation,
            );
            if out.fields.contains_key(&column.name) {
                break;
            }
        }
    }

    let datasheet_suggestion = suggest_datasheet(ctx, &manufacturer, &mpn);
    CisAutofillCandidate {
        candidate_id,
        lcsc_code: code,
        mpn,
        manufacturer,
        name,
        package_name,
        description,
        catalog_name: detail.catalog_name.trim().to_string(),
        datasheet_url: (!detail.meta.datasheet_url.trim().is_empty())
            .then(|| detail.meta.datasheet_url.trim().to_string()),
        product_url: (!detail.meta.product_url.trim().is_empty())
            .then(|| detail.meta.product_url.trim().to_string()),
        price: detail.meta.price,
        stock: detail.meta.stock,
        exact_match,
        install_method,
        fields: out.fields,
        field_sources: out.sources,
        datasheet_suggestion: Some(datasheet_suggestion),
        footprint_match,
        warnings: out.warnings,
    }
}

pub(super) fn resolve_datasheet_url(
    app: &AppHandle,
    lcsc_code: &str,
) -> Result<Option<String>, String> {
    let normalized = lcsc_code.trim().to_uppercase();
    if !datasheet::is_valid_lcsc_code(&normalized) {
        return Ok(None);
    }
    let details = lookup_candidates(app, &normalized, ModelInputKind::LcscCode)?;
    Ok(details
        .into_iter()
        .find(|(detail, _)| {
            detail
                .meta
                .lcsc_code
                .trim()
                .eq_ignore_ascii_case(&normalized)
        })
        .and_then(|(detail, _)| {
            let url = detail.meta.datasheet_url.trim();
            (!url.is_empty()).then(|| url.to_string())
        }))
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AutoDecision {
    Matched(usize),
    NeedsSelection(String),
    NoMatch(String),
}

fn decide_auto_selection(
    kind: ModelInputKind,
    raw: &str,
    candidates: &[CisAutofillCandidate],
) -> AutoDecision {
    if matches!(kind, ModelInputKind::SpecDescription) {
        return if candidates.is_empty() {
            AutoDecision::NoMatch(
                "未找到规格描述候选；规格描述不会写入原厂料号，请手工填写。".to_string(),
            )
        } else {
            AutoDecision::NeedsSelection(
                "规格描述不是原厂料号，不自动写入；请从候选中人工选择或手工填写。".to_string(),
            )
        };
    }
    if candidates.is_empty() {
        return AutoDecision::NoMatch(if matches!(kind, ModelInputKind::LcscCode) {
            "未找到该立创料号对应的候选，请手工填写。".to_string()
        } else {
            "未找到精确匹配的原厂料号，请手工填写或稍后重试。".to_string()
        });
    }
    let exact_indices: Vec<usize> = candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| match kind {
            ModelInputKind::LcscCode => candidate
                .lcsc_code
                .trim()
                .eq_ignore_ascii_case(raw.trim()),
            ModelInputKind::Mpn => candidate.mpn.trim().eq_ignore_ascii_case(raw.trim()),
            ModelInputKind::SpecDescription => false,
        })
        .map(|(index, _)| index)
        .collect();
    match exact_indices.as_slice() {
        [single] => AutoDecision::Matched(*single),
        [] => AutoDecision::NeedsSelection(if matches!(kind, ModelInputKind::LcscCode) {
            "未找到完全一致的立创料号，请从候选中人工选择或手工填写。".to_string()
        } else {
            "未找到精确匹配的原厂料号，请从相似候选人工选择或手工填写。".to_string()
        }),
        _ => AutoDecision::NeedsSelection(if matches!(kind, ModelInputKind::LcscCode) {
            "存在多个相同立创料号的候选，请人工选择。".to_string()
        } else {
            "存在多个精确匹配的原厂料号候选，请人工选择。".to_string()
        }),
    }
}

fn build_row_result(
    index: usize,
    raw: &str,
    kind: ModelInputKind,
    queried_at_unix: u64,
    candidates: Vec<CisAutofillCandidate>,
    lookup_error: Option<String>,
) -> CisAutofillRowResult {
    let base = || CisAutofillRowResult {
        index,
        input: raw.to_string(),
        kind: kind.as_str().to_string(),
        status: "no_match".to_string(),
        message: None,
        auto_selected_candidate_id: None,
        candidates: Vec::new(),
        fields: BTreeMap::new(),
        field_sources: BTreeMap::new(),
        datasheet_suggestion: None,
        queried_at_unix: Some(queried_at_unix),
        warnings: Vec::new(),
    };
    if let Some(error) = lookup_error {
        let mut row = base();
        row.status = "error".to_string();
        row.message = Some(format!(
            "立创查询失败（失败不阻断，可手工填写）：{error}"
        ));
        row.warnings.push(CisRowIssue::new(
            "CIS_AUTOFILL_QUERY_FAILED",
            "立创查询失败，本行未自动补全，可手工填写或稍后重试。",
            None::<String>,
            Some(error),
        ));
        return row;
    }
    if candidates.is_empty() {
        let decision = decide_auto_selection(kind, raw, &candidates);
        let mut row = base();
        match decision {
            AutoDecision::NoMatch(message) => {
                row.status = "no_match".to_string();
                row.message = Some(message.clone());
                row.warnings.push(CisRowIssue::new(
                    "CIS_AUTOFILL_NO_MATCH",
                    message,
                    None::<String>,
                    None::<String>,
                ));
            }
            AutoDecision::NeedsSelection(message) => {
                row.status = "needs_selection".to_string();
                row.message = Some(message);
            }
            AutoDecision::Matched(_) => {}
        }
        return row;
    }
    let decision = decide_auto_selection(kind, raw, &candidates);
    let mut row = base();
    row.candidates = candidates;
    match decision {
        AutoDecision::Matched(chosen_index) => {
            let chosen = &row.candidates[chosen_index];
            row.status = "matched".to_string();
            row.auto_selected_candidate_id = Some(chosen.candidate_id.clone());
            row.fields = chosen.fields.clone();
            row.field_sources = chosen.field_sources.clone();
            row.datasheet_suggestion = chosen.datasheet_suggestion.clone();
            row.warnings = chosen.warnings.clone();
        }
        AutoDecision::NeedsSelection(message) => {
            row.status = "needs_selection".to_string();
            row.message = Some(message);
        }
        AutoDecision::NoMatch(message) => {
            row.status = "no_match".to_string();
            row.message = Some(message);
            row.warnings.push(CisRowIssue::new(
                "CIS_AUTOFILL_NO_MATCH",
                row.message.clone().unwrap_or_default(),
                None::<String>,
                None::<String>,
            ));
        }
    }
    row
}

fn resolve_row(
    app: &AppHandle,
    ctx: &AutofillContext,
    library: &LocalFootprintLibrary,
    index: usize,
    raw: &str,
) -> CisAutofillRowResult {
    let kind = classify_model_input(raw);
    match lookup_candidates(app, raw, kind) {
        Ok(entries) => {
            let queried_at_unix = entries
                .iter()
                .map(|(_, fetched_at)| *fetched_at)
                .max()
                .unwrap_or_else(now_unix);
            let mut seen = HashSet::new();
            let mut candidates = Vec::new();
            for (detail, fetched_at) in entries {
                let exact_match = match kind {
                    ModelInputKind::LcscCode => detail
                        .meta
                        .lcsc_code
                        .trim()
                        .eq_ignore_ascii_case(raw.trim()),
                    ModelInputKind::Mpn => detail.meta.mpn.trim().eq_ignore_ascii_case(raw.trim()),
                    ModelInputKind::SpecDescription => false,
                };
                let candidate = build_candidate_with_library(
                    &detail,
                    exact_match,
                    ctx,
                    fetched_at,
                    Some(library),
                );
                if seen.insert(candidate.candidate_id.clone()) {
                    candidates.push(candidate);
                }
            }
            build_row_result(index, raw, kind, queried_at_unix, candidates, None)
        }
        Err(error) => build_row_result(
            index,
            raw,
            kind,
            now_unix(),
            Vec::new(),
            Some(error),
        ),
    }
}

pub fn autofill_batch(
    app: &AppHandle,
    profile: &CisProfile,
    password: &str,
    payload: CisAutofillBatchPayload,
) -> CommandResult<CisAutofillBatchResponse> {
    let queries = validate_queries(&payload.queries)?;
    let ctx = load_context(profile, password, &payload)?;
    let saved_settings = profiles::cis_db_dir(app)
        .map(|base| settings::load_settings(&base))
        .unwrap_or_default();
    let footprint_config = payload.footprint_config.as_ref();
    let library =
        footprint_index::load_local_footprint_library(app, &saved_settings, footprint_config);
    let run_id = payload
        .run_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let total = queries.len();
    let mut rows = Vec::with_capacity(total);
    for (index, raw) in queries.iter().enumerate() {
        if index > 0 {
            std::thread::sleep(QUERY_PACING);
        }
        let result = resolve_row(app, &ctx, &library, index, raw);
        if let Some(run_id) = run_id.as_deref() {
            let completed = index + 1;
            let _ = app.emit(
                AUTOFILL_PROGRESS_EVENT,
                AutofillProgressEvent {
                    run_id,
                    completed,
                    total,
                    row: &result,
                    done: completed == total,
                },
            );
        }
        rows.push(result);
    }
    Ok(CisAutofillBatchResponse {
        table: ctx.table,
        catalog_version: CATALOG_VERSION.to_string(),
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lcsc::client::SearchProductMeta;
    use serde_json::json;

    fn column(name: &str, data_type: &str, column_type: &str, nullable: bool) -> CisColumnMeta {
        CisColumnMeta {
            name: name.to_string(),
            column_type: column_type.to_string(),
            data_type: data_type.to_string(),
            max_length: if data_type == "varchar" && column_type.starts_with("varchar(") {
                column_type
                    .trim_start_matches("varchar(")
                    .trim_end_matches(')')
                    .parse::<u32>()
                    .ok()
            } else {
                None
            },
            nullable,
            default_value: None,
            extra: if name.eq_ignore_ascii_case("ID") {
                "auto_increment".to_string()
            } else {
                String::new()
            },
            column_key: String::new(),
            enum_values: Vec::new(),
            character_set: Some("gbk".to_string()),
            comment: None,
        }
    }

    fn text_column(name: &str) -> CisColumnMeta {
        column(name, "varchar", "varchar(255)", true)
    }

    fn context(table: &str, material_name: &str, nas_dir: Option<&str>) -> AutofillContext {
        let names = [
            "ID",
            "物料编码",
            "原厂料号",
            "厂家",
            "Part_Type",
            "立创料号",
            "封装名",
            "描述",
            "Value",
            "单价",
            "库存",
            "供应商",
            "安装方式",
            "PCB_Footprint",
            "Schematic_Part",
            "工作温度",
            "精度",
            "功率",
            "耐压",
            "温漂",
            "阻值",
            "PIN数",
            "排数",
            "间距",
            "高度",
            "电流",
            "电压",
            "规格书",
            "3D",
            "Pspice_Model",
            "替代1",
            "替代2",
            "使用场景",
        ];
        let mut columns = Vec::new();
        for name in names {
            columns.push(match name {
                "ID" => column("ID", "int", "int(11)", false),
                "单价" => column("单价", "decimal", "decimal(18,4)", true),
                "库存" => column("库存", "int", "int(11)", true),
                _ => text_column(name),
            });
        }
        let part_type_default = Some(material_name.to_string());
        AutofillContext {
            table: table.to_string(),
            charset: "gbk".to_string(),
            columns,
            material_name: material_name.to_string(),
            nas_dir: nas_dir.map(str::to_string),
            schematic_prefix: fields::default_schematic_prefix(
                table,
                material_name,
                part_type_default.as_deref(),
            )
            .map(str::to_string),
            datasheet_max_length: Some(255),
        }
    }

    fn detail(
        code: &str,
        mpn: &str,
        manufacturer: &str,
        package: &str,
        name: &str,
        attrs: &[(&str, &str)],
    ) -> SearchProductDetail {
        let mut attributes = BTreeMap::new();
        for (key, value) in attrs {
            attributes.insert((*key).to_string(), (*value).to_string());
        }
        SearchProductDetail {
            meta: SearchProductMeta {
                lcsc_code: code.to_string(),
                mpn: mpn.to_string(),
                manufacturer: manufacturer.to_string(),
                name: name.to_string(),
                description: name.to_string(),
                package_name: package.to_string(),
                product_image_url: String::new(),
                datasheet_url: "https://example.invalid/ds.pdf".to_string(),
                product_url: "https://example.invalid/item".to_string(),
                price: Some(0.0127),
                stock: Some(45000),
                has_device: true,
            },
            attributes,
            device_description: "阻值:47kΩ;精度:±1%;".to_string(),
            catalog_name: "贴片电阻".to_string(),
            pdf_file_url: String::new(),
        }
    }

    #[test]
    fn maps_resistor_common_and_category_fields_with_sources() {
        let ctx = context("电阻", "通用电阻", Some(r"2-电阻\1-通用电阻"));
        let item = detail(
            "C105579",
            "RC0603FR-0747KL",
            "YAGEO(国巨)",
            "0603",
            "厚膜电阻 47kΩ ±1% 100mW",
            &[
                ("Value", "47kΩ"),
                ("Tolerance", "±1%"),
                ("Power(Watts)", "100mW"),
                ("Overload Voltage (Max)", "75V"),
                ("Temperature Coefficient", "±100ppm/℃"),
                ("Operating Temperature Range", "-55℃~+155℃"),
            ],
        );
        let candidate = build_candidate(&item, true, &ctx, 1_700_000_000);
        assert_eq!(
            candidate.fields.get("原厂料号").map(String::as_str),
            Some("RC0603FR-0747KL")
        );
        assert_eq!(
            candidate.fields.get("厂家").map(String::as_str),
            Some("YAGEO(国巨)")
        );
        assert_eq!(
            candidate.fields.get("立创料号").map(String::as_str),
            Some("C105579")
        );
        assert_eq!(
            candidate.fields.get("安装方式").map(String::as_str),
            Some("SMT")
        );
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("0603")
        );
        assert_eq!(
            candidate
                .fields
                .get("Schematic_Part")
                .map(String::as_str),
            Some(r"res\RC0603FR-0747KL")
        );
        assert_eq!(
            candidate.fields.get("Value").map(String::as_str),
            Some("47kΩ")
        );
        assert_eq!(
            candidate.fields.get("精度").map(String::as_str),
            Some("1%")
        );
        assert_eq!(
            candidate.fields.get("功率").map(String::as_str),
            Some("100mW")
        );
        assert_eq!(
            candidate.fields.get("耐压").map(String::as_str),
            Some("75V")
        );
        assert_eq!(
            candidate.fields.get("温漂").map(String::as_str),
            Some("100ppm/℃")
        );
        assert_eq!(
            candidate.fields.get("工作温度").map(String::as_str),
            Some("-55℃~+155℃")
        );
        assert_eq!(
            candidate.fields.get("单价").map(String::as_str),
            Some("0.0127")
        );
        assert_eq!(
            candidate.fields.get("库存").map(String::as_str),
            Some("45000")
        );
        assert_eq!(
            candidate.fields.get("供应商").map(String::as_str),
            Some("立创商城")
        );
        assert!(!candidate.fields.contains_key("规格书"));
        assert!(!candidate.fields.contains_key("3D"));
        assert!(!candidate.fields.contains_key("Part_Type"));
        assert!(!candidate.fields.contains_key("物料编码"));

        let source = candidate.field_sources.get("厂家").unwrap();
        assert_eq!(source.origin, "lcsc");
        assert_eq!(source.basis, "S2");
        assert!(!source.requires_datasheet_confirmation);
        let price_source = candidate.field_sources.get("单价").unwrap();
        assert_eq!(price_source.basis, "T");
        assert!(price_source
            .evidence
            .as_deref()
            .unwrap_or_default()
            .contains("unix:1700000000"));
        let footprint_source = candidate.field_sources.get("PCB_Footprint").unwrap();
        assert_eq!(footprint_source.origin, "boomflow");
        assert_eq!(footprint_source.basis, "I");
        let tolerance_source = candidate.field_sources.get("精度").unwrap();
        assert!(tolerance_source.requires_datasheet_confirmation);

        let suggestion = candidate.datasheet_suggestion.as_ref().unwrap();
        assert_eq!(suggestion.status, "ready");
        assert_eq!(
            suggestion.field_value.as_deref(),
            Some(
                r"\硬件\器件资料库\2-电阻\1-通用电阻\YAGEO(国巨)\RC0603FR-0747KL\RC0603FR-0747KL.pdf"
            )
        );
    }

    #[test]
    fn maps_connector_installation_pin_count_and_rows() {
        let ctx = context("连接器", "排针", Some(r"18-连接器\12-排针"));
        let item = detail(
            "C2883760",
            "X6511WVS-03H-C60D48R2",
            "XKB Connection(中国星坤)",
            "插件",
            "1x3P 间距:2.54mm 方针 立贴",
            &[
                ("Number of Pins", "4P"),
                ("Number of Rows", "单排"),
                ("Pitch", "2.54mm"),
                ("Insulation Height", "2.5mm"),
                ("Current Rating", "3A"),
                ("Voltage Rating (Max)", "250V"),
                ("Operating Temperature", "-40℃~+105℃"),
            ],
        );
        let candidate = build_candidate(&item, true, &ctx, 1_700_000_000);
        assert_eq!(
            candidate.fields.get("安装方式").map(String::as_str),
            Some("插件")
        );
        assert_eq!(candidate.fields.get("PIN数").map(String::as_str), Some("4"));
        assert_eq!(candidate.fields.get("排数").map(String::as_str), Some("1"));
        assert_eq!(
            candidate.fields.get("间距").map(String::as_str),
            Some("2.54mm")
        );
        assert_eq!(
            candidate.fields.get("高度").map(String::as_str),
            Some("2.5mm")
        );
        assert_eq!(candidate.fields.get("电流").map(String::as_str), Some("3A"));
        assert_eq!(
            candidate.fields.get("电压").map(String::as_str),
            Some("250V")
        );
        assert_eq!(
            candidate.fields.get("Schematic_Part").map(String::as_str),
            Some(r"CONN\X6511WVS-03H-C60D48R2")
        );
        assert_eq!(candidate.install_method.as_deref(), Some("插件"));
    }

    #[test]
    fn leaves_install_method_blank_when_package_is_unknown() {
        let ctx = context("五金", "屏蔽罩", None);
        let item = detail(
            "C123456",
            "SH-141203",
            "深圳华鑫五金",
            "自定义封装",
            "屏蔽罩",
            &[],
        );
        let mut item = item;
        item.catalog_name.clear();
        let candidate = build_candidate(&item, true, &ctx, 1_700_000_000);
        assert!(!candidate.fields.contains_key("安装方式"));
        assert!(candidate
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_AUTOFILL_INSTALL_UNKNOWN"));
        let suggestion = candidate.datasheet_suggestion.as_ref().unwrap();
        assert_eq!(suggestion.status, "missing_nas_dir");
        assert!(suggestion.field_value.is_none());
    }

    #[test]
    fn datasheet_suggestion_sanitizes_path_segments_and_flags_overlength() {
        let ctx = context("二极管", "稳压二极管", Some(r"11-二极管\2-稳压二极管"));
        let suggestion = suggest_datasheet(&ctx, "CJ(江苏长电/长晶)", "BZT52C5V1");
        assert_eq!(suggestion.status, "ready");
        assert_eq!(
            suggestion.field_value.as_deref(),
            Some(
                r"\硬件\器件资料库\11-二极管\2-稳压二极管\CJ(江苏长电_长晶)\BZT52C5V1\BZT52C5V1.pdf"
            )
        );
        let mut short_ctx = context("二极管", "稳压二极管", Some(r"11-二极管\2-稳压二极管"));
        short_ctx.datasheet_max_length = Some(20);
        let too_long = suggest_datasheet(&short_ctx, "CJ(江苏长电/长晶)", "BZT52C5V1");
        assert_eq!(too_long.status, "path_too_long");
        assert!(too_long.field_value.is_none());
    }

    #[test]
    fn skips_fields_that_fail_table_validation_and_warns() {
        let mut ctx = context("电阻", "通用电阻", Some(r"2-电阻\1-通用电阻"));
        ctx.columns.push(text_column("备注"));
        let item = detail(
            "C123456",
            "TEST-EMOJI",
            "Test",
            "0603",
            "测试器件",
            &[("Value", "bad 😀")],
        );
        let candidate = build_candidate(&item, true, &ctx, 1_700_000_000);
        assert!(!candidate.fields.contains_key("Value"));
        assert!(candidate
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_AUTOFILL_FIELD_REJECTED"));
    }

    #[test]
    fn decides_auto_fill_only_for_unique_exact_match() {
        let ctx = context("电阻", "通用电阻", Some(r"2-电阻\1-通用电阻"));
        let a = detail(
            "C105579",
            "RC0603FR-0747KL",
            "YAGEO(国巨)",
            "0603",
            "电阻 47kΩ",
            &[],
        );
        let b = detail(
            "C25804",
            "RC0603FR-0747KL",
            "UNI-ROYAL(厚声)",
            "0603",
            "电阻 47kΩ",
            &[],
        );
        let one = vec![build_candidate(&a, true, &ctx, 1)];
        assert_eq!(
            decide_auto_selection(ModelInputKind::Mpn, "rc0603fr-0747kl", &one),
            AutoDecision::Matched(0)
        );
        let multiple = vec![
            build_candidate(&a, true, &ctx, 1),
            build_candidate(&b, true, &ctx, 1),
        ];
        assert!(matches!(
            decide_auto_selection(ModelInputKind::Mpn, "RC0603FR-0747KL", &multiple),
            AutoDecision::NeedsSelection(_)
        ));
        let non_exact = vec![build_candidate(&a, false, &ctx, 1)];
        assert!(matches!(
            decide_auto_selection(ModelInputKind::Mpn, "RC0603FR-0747KL-T", &non_exact),
            AutoDecision::NeedsSelection(_)
        ));
        assert!(matches!(
            decide_auto_selection(ModelInputKind::SpecDescription, "10kΩ 0603", &one),
            AutoDecision::NeedsSelection(_)
        ));
        assert!(matches!(
            decide_auto_selection(ModelInputKind::Mpn, "NOPE", &[]),
            AutoDecision::NoMatch(_)
        ));
    }

    #[test]
    fn builds_row_results_for_matched_selection_no_match_and_errors() {
        let ctx = context("电阻", "通用电阻", Some(r"2-电阻\1-通用电阻"));
        let item = detail(
            "C105579",
            "RC0603FR-0747KL",
            "YAGEO(国巨)",
            "0603",
            "厚膜电阻 47kΩ ±1% 100mW",
            &[("Value", "47kΩ"), ("Tolerance", "±1%")],
        );
        let candidate = build_candidate(&item, true, &ctx, 1_700_000_000);
        let matched = build_row_result(
            0,
            "RC0603FR-0747KL",
            ModelInputKind::Mpn,
            1_700_000_000,
            vec![candidate.clone()],
            None,
        );
        assert_eq!(matched.status, "matched");
        assert_eq!(
            matched.auto_selected_candidate_id.as_deref(),
            Some(candidate.candidate_id.as_str())
        );
        assert_eq!(
            matched.fields.get("厂家").map(String::as_str),
            Some("YAGEO(国巨)")
        );
        assert!(matched.datasheet_suggestion.is_some());

        let needs_selection = build_row_result(
            1,
            "10kΩ 0603",
            ModelInputKind::SpecDescription,
            1_700_000_000,
            vec![candidate.clone()],
            None,
        );
        assert_eq!(needs_selection.status, "needs_selection");
        assert!(needs_selection.fields.is_empty());

        let no_match = build_row_result(
            2,
            "UNKNOWN-1",
            ModelInputKind::Mpn,
            1_700_000_000,
            Vec::new(),
            None,
        );
        assert_eq!(no_match.status, "no_match");
        assert!(no_match.fields.is_empty());

        let error = build_row_result(
            3,
            "C105579",
            ModelInputKind::LcscCode,
            1_700_000_000,
            Vec::new(),
            Some("network timeout".to_string()),
        );
        assert_eq!(error.status, "error");
        assert!(error.message.unwrap_or_default().contains("network timeout"));
    }

    #[test]
    fn extracts_component_fallback_from_bundle_shape() {
        let bundle = RawComponentBundle {
            component_json: json!({
                "success": true,
                "result": {
                    "title": "STM32G030F6P6TR",
                    "description": "",
                    "lcsc": { "price": 1.37, "stock": 16, "url": "https://lcsc.example/C529330" },
                    "dataStr": { "head": { "c_para": {
                        "Supplier Part": "C529330",
                        "Manufacturer": "ST(意法半导体)",
                        "Manufacturer Part": "STM32G030F6P6TR",
                        "package": "TSSOP-20"
                    } } },
                    "packageDetail": { "title": "TSSOP-20_L6.5-W4.4" }
                }
            }),
            search_meta: None,
        };
        let detail = detail_from_component_bundle(&bundle, "C529330").expect("fallback detail");
        assert_eq!(detail.meta.lcsc_code, "C529330");
        assert_eq!(detail.meta.mpn, "STM32G030F6P6TR");
        assert_eq!(detail.meta.manufacturer, "ST(意法半导体)");
        assert_eq!(detail.meta.package_name, "TSSOP-20_L6.5-W4.4");
        assert_eq!(
            detail.attributes.get("Supplier Footprint").map(String::as_str),
            Some("TSSOP-20")
        );
        assert_eq!(detail.meta.price, Some(1.37));
        assert_eq!(detail.meta.stock, Some(16));
        assert_eq!(detail.meta.has_device, true);
    }

    #[test]
    fn component_bundle_rejects_mismatched_search_meta_and_follows_generator_package_chain() {
        let meta = SearchProductMeta {
            lcsc_code: "C999999".to_string(),
            mpn: "WRONG-MPN".to_string(),
            manufacturer: "WRONG-MFR".to_string(),
            name: "WRONG".to_string(),
            description: "WRONG".to_string(),
            package_name: "WRONG-PKG".to_string(),
            product_image_url: String::new(),
            datasheet_url: "https://example.invalid/wrong.pdf".to_string(),
            product_url: String::new(),
            price: Some(99.0),
            stock: Some(1),
            has_device: true,
        };
        let bundle = RawComponentBundle {
            component_json: json!({
                "success": true,
                "result": {
                    "title": "REAL-REPLACEMENT",
                    "description": "真实器件",
                    "lcsc": { "price": 1.37, "stock": 16 },
                    "dataStr": { "head": { "c_para": {
                        "Supplier Part": "C529330",
                        "Manufacturer": "ST(意法半导体)",
                        "Manufacturer Part": "STM32G030F6P6TR",
                        "package": "TSSOP-20"
                    } } },
                    "packageDetail": {
                        "title": "TSSOP-20_L6.5-W4.4",
                        "dataStr": { "head": { "c_para": {
                            "link": "https://example.invalid/package-datasheet.pdf"
                        } } }
                    }
                }
            }),
            search_meta: Some(meta),
        };
        let detail = detail_from_component_bundle(&bundle, "c529330").expect("bundle detail");
        assert_eq!(detail.meta.lcsc_code, "C529330");
        assert_eq!(detail.meta.mpn, "STM32G030F6P6TR");
        assert_eq!(detail.meta.manufacturer, "ST(意法半导体)");
        assert_eq!(detail.meta.package_name, "TSSOP-20_L6.5-W4.4");
        assert_eq!(
            detail.attributes.get("Supplier Footprint").map(String::as_str),
            Some("TSSOP-20")
        );
        assert_eq!(detail.meta.name, "REAL-REPLACEMENT");
        assert_eq!(detail.meta.price, Some(1.37));
        assert_eq!(detail.meta.stock, Some(16));
        assert_eq!(
            detail.meta.datasheet_url,
            "https://example.invalid/package-datasheet.pdf"
        );

        let no_package_detail = RawComponentBundle {
            component_json: json!({
                "success": true,
                "result": {
                    "title": "PART-A",
                    "dataStr": { "head": { "c_para": {
                        "Supplier Part": "C100001",
                        "Manufacturer": "M",
                        "Manufacturer Part": "PART-A",
                        "package": "SOD-123",
                        "link": "https://example.invalid/cpara.pdf"
                    } } }
                }
            }),
            search_meta: None,
        };
        let detail =
            detail_from_component_bundle(&no_package_detail, "C100001").expect("c_para package");
        assert_eq!(detail.meta.package_name, "SOD-123");
        assert_eq!(
            detail.meta.datasheet_url,
            "https://example.invalid/cpara.pdf"
        );
    }

    #[test]
    fn candidate_footprint_uses_generator_package_and_fp_fallback() {
        let ctx = context("电阻", "通用电阻", Some(r"2-电阻-通用电阻"));
        let bundle = RawComponentBundle {
            component_json: json!({
                "success": true,
                "result": {
                    "title": "PART-B",
                    "dataStr": { "head": { "c_para": {
                        "Supplier Part": "C123456",
                        "Manufacturer": "M",
                        "Manufacturer Part": "PART-B",
                        "package": "SOIC-8"
                    } } },
                    "packageDetail": { "title": "SOP-8" }
                }
            }),
            search_meta: None,
        };
        let parsed = detail_from_component_bundle(&bundle, "C123456").unwrap();
        let candidate = build_candidate(&parsed, true, &ctx, 1_700_000_000);
        assert_eq!(
            candidate.fields.get("封装名").map(String::as_str),
            Some("SOIC-8")
        );
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("SOP-8")
        );

        let mut empty_package = detail("C222222", "PART-C", "M", "", "器件", &[]);
        empty_package.meta.package_name.clear();
        let candidate = build_candidate(&empty_package, true, &ctx, 1_700_000_000);
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("PKG_C222222")
        );

        let mut unsanitizable = detail("C333333", "PART-D", "M", "###", "器件", &[]);
        unsanitizable.meta.package_name = "###".to_string();
        let candidate = build_candidate(&unsanitizable, true, &ctx, 1_700_000_000);
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("FP_C333333")
        );
    }

    #[test]
    fn cached_search_validation_preserves_original_fetch_timestamp() {
        let item = detail(
            "C105579",
            "RC0603FR-0747KL",
            "YAGEO(国巨)",
            "0603",
            "电阻 47kΩ",
            &[],
        );
        let cached = CachedSearchResults {
            fetched_at_unix: 1_600_000_000,
            source: "product".to_string(),
            query: "C105579".to_string(),
            results: vec![item.clone()],
        };
        let (fetched_at, results) = validate_cached_search(
            CachedSearchResults {
                fetched_at_unix: cached.fetched_at_unix,
                source: cached.source.clone(),
                query: cached.query.clone(),
                results: cached.results.clone(),
            },
            "product",
            " C105579 ",
            1_600_000_100,
        )
        .expect("fresh cache");
        assert_eq!(fetched_at, 1_600_000_000);
        assert_eq!(results.len(), 1);
        assert!(validate_cached_search(cached, "product", "C105579", 1_600_000_000 + CACHE_TTL_SECS + 1).is_none());

        let fresh = validate_cached_search(
            CachedSearchResults {
                fetched_at_unix: 1_600_000_000,
                source: "product".to_string(),
                query: "C105579".to_string(),
                results: vec![item],
            },
            "product",
            "C105579",
            1_600_000_000 + CACHE_TTL_SECS - 1,
        );
        assert!(fresh.is_some());
    }

    #[test]
    fn validates_query_batch_limits_and_empty_values() {
        assert!(validate_queries(&[]).is_err());
        let too_many: Vec<String> = (0..11).map(|i| format!("PART{i}")).collect();
        let err = validate_queries(&too_many).unwrap_err();
        assert_eq!(err.code, "CIS_DB_BATCH_LIMIT_EXCEEDED");
        let empty = vec!["C105579".to_string(), "  ".to_string()];
        let err = validate_queries(&empty).unwrap_err();
        assert_eq!(err.code, "CIS_DB_AUTOFILL_QUERY_EMPTY");
        let trimmed = validate_queries(&[" C105579 ".to_string()]).unwrap();
        assert_eq!(trimmed, vec!["C105579".to_string()]);
    }

    fn footprint_entry(
        name: &str,
        pin_count: Option<usize>,
    ) -> footprint_index::LocalFootprintEntry {
        footprint_index::LocalFootprintEntry {
            name: name.to_string(),
            name_key: footprint_index::normalize_key(name),
            dra_path: Some(format!(r"C:\lib\dra\{name}.dra")),
            psm_path: Some(format!(r"C:\lib\psm\{name}.psm")),
            pin_count,
            indexed: pin_count.is_some(),
        }
    }

    #[test]
    fn candidate_reuses_local_footprints_and_warns_on_confirmation_conflict_or_unconfigured() {
        let ctx = context("电阻", "通用电阻", Some(r"2-电阻\1-通用电阻"));

        let exact_lib =
            LocalFootprintLibrary::entries_for_tests(vec![footprint_entry("0603", Some(2))]);
        let item = detail(
            "C105579",
            "RC0603FR-0747KL",
            "YAGEO(国巨)",
            "0603",
            "厚膜电阻 47kΩ ±1% 100mW",
            &[("Number of Pins", "2")],
        );
        let candidate =
            build_candidate_with_library(&item, true, &ctx, 1_700_000_000, Some(&exact_lib));
        let matched = candidate.footprint_match.as_ref().unwrap();
        assert_eq!(matched.status, footprint_index::STATUS_REUSED_EXACT);
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("0603")
        );
        let source = candidate.field_sources.get("PCB_Footprint").unwrap();
        assert_eq!(source.origin, "local");
        assert_eq!(source.basis, "I");
        assert!(source
            .evidence
            .as_deref()
            .unwrap_or_default()
            .contains("0603.dra"));

        let alias_lib =
            LocalFootprintLibrary::entries_for_tests(vec![footprint_entry("SOD123", Some(2))]);
        let diode = detail(
            "C123456",
            "BZT52C5V1",
            "CJ(江苏长电/长晶)",
            "SOD-123",
            "稳压二极管",
            &[("Number of Pins", "2")],
        );
        let candidate =
            build_candidate_with_library(&diode, true, &ctx, 1_700_000_000, Some(&alias_lib));
        assert_eq!(
            candidate.footprint_match.as_ref().unwrap().status,
            footprint_index::STATUS_REUSED_ALIAS
        );
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("SOD123")
        );
        assert_eq!(
            candidate.field_sources.get("PCB_Footprint").unwrap().origin,
            "local"
        );

        let alias_no_pin =
            LocalFootprintLibrary::entries_for_tests(vec![footprint_entry("SOD123", None)]);
        let candidate =
            build_candidate_with_library(&diode, true, &ctx, 1_700_000_000, Some(&alias_no_pin));
        assert_eq!(
            candidate.footprint_match.as_ref().unwrap().status,
            footprint_index::STATUS_NEEDS_CONFIRMATION
        );
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("SOD-123")
        );
        assert!(candidate
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_AUTOFILL_FOOTPRINT_NEEDS_CONFIRMATION"));

        let conflict_lib =
            LocalFootprintLibrary::entries_for_tests(vec![footprint_entry("SOT-23", Some(5))]);
        let sot = detail(
            "C123457",
            "TEST-SOT23",
            "CJ(江苏长电/长晶)",
            "SOT-23",
            "三极管",
            &[("Number of Pins", "3")],
        );
        let candidate =
            build_candidate_with_library(&sot, true, &ctx, 1_700_000_000, Some(&conflict_lib));
        assert_eq!(
            candidate.footprint_match.as_ref().unwrap().status,
            footprint_index::STATUS_NAME_CONFLICT
        );
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("SOT-23_3P")
        );
        assert_eq!(
            candidate.field_sources.get("PCB_Footprint").unwrap().origin,
            "boomflow"
        );
        assert!(candidate
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_AUTOFILL_FOOTPRINT_NAME_CONFLICT"));

        let candidate = build_candidate(&item, true, &ctx, 1_700_000_000);
        assert_eq!(
            candidate.footprint_match.as_ref().unwrap().status,
            footprint_index::STATUS_NOT_CONFIGURED
        );
        assert_eq!(
            candidate.fields.get("PCB_Footprint").map(String::as_str),
            Some("0603")
        );
        assert!(candidate
            .warnings
            .iter()
            .any(|issue| issue.code == "CIS_AUTOFILL_FOOTPRINT_LIBRARY_UNCONFIGURED"));

        let unreadable_lib = LocalFootprintLibrary {
            configured: false,
            entries: Vec::new(),
            warnings: vec!["读取本地封装库索引失败，无法校验已有封装：permission denied".to_string()],
        };
        let candidate =
            build_candidate_with_library(&item, true, &ctx, 1_700_000_000, Some(&unreadable_lib));
        assert_eq!(
            candidate.footprint_match.as_ref().unwrap().status,
            footprint_index::STATUS_NOT_CONFIGURED
        );
        let warning = candidate
            .warnings
            .iter()
            .find(|issue| issue.code == "CIS_AUTOFILL_FOOTPRINT_LIBRARY_UNCONFIGURED")
            .expect("unconfigured warning");
        assert!(warning.message.contains("permission denied"));
    }
}
