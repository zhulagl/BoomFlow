use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use regex::Regex;
use reqwest::blocking::Client;
use reqwest::header::ACCEPT;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::AppHandle;

use crate::error::{CommandError, CommandResult};

const DEFAULT_TIMEOUT_SECS: u64 = 18;
const CACHE_TTL_SECS: u64 = 7 * 24 * 3600;
const CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

const LCEDA_COMPONENT_API: &str = "https://lceda.cn/api/products";
const PRO_LCEDA_SEARCH_API: &str = "https://pro.lceda.cn/api/eda/product/search";
const PRO_LCEDA_DEVICE_SEARCH_API: &str = "https://pro.lceda.cn/api/devices/search";
const LCSC_OFFICIAL_OWNER_UUID: &str = "0819f05c4eef4c71ace90d822a990e87";
const LCEDA_STEP_BASE_URL: &str = "https://modules.lceda.cn/qAxj6KHrDKw4blvCG8QJPs7Y";
const LCEDA_OBJ_BASE_URL: &str = "https://modules.lceda.cn/3dmodel";
const SZLCSC_ATTACH_BASE: &str = "https://atta.szlcsc.com";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawComponentBundle {
    pub component_json: Value,
    #[serde(default)]
    pub search_meta: Option<SearchProductMeta>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchProductMeta {
    pub lcsc_code: String,
    pub mpn: String,
    pub manufacturer: String,
    pub name: String,
    pub description: String,
    pub package_name: String,
    pub product_image_url: String,
    pub datasheet_url: String,
    pub product_url: String,
    pub price: Option<f64>,
    pub stock: Option<i64>,
    pub has_device: bool,
}

/// Search/product metadata plus the raw EasyEDA/LCSC attribute map and device
/// summary. CIS autofill uses the attributes for S2 parameter prefill without
/// changing the legacy library-creator search shape.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchProductDetail {
    #[serde(flatten)]
    pub meta: SearchProductMeta,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
    #[serde(default)]
    pub device_description: String,
    #[serde(default)]
    pub catalog_name: String,
    #[serde(default)]
    pub pdf_file_url: String,
}

pub fn normalize_lcsc_code(input: &str) -> CommandResult<String> {
    let trimmed = input.trim().to_uppercase();
    let re = Regex::new(r"^C\d{3,}$").expect("valid regex");
    if !re.is_match(&trimmed) {
        return Err(CommandError::new(
            "LCSC_INVALID_CODE",
            "Invalid LCSC part code (expected format like C165948).",
            input.to_string(),
        ));
    }
    Ok(trimmed)
}

pub fn extract_lcsc_codes_if_batch(query: &str) -> Option<Vec<String>> {
    let tokens: Vec<String> = query
        .split(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '，' || c == '；')
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.is_empty() {
        return None;
    }
    let re = Regex::new(r"^C\d{3,}$").expect("valid regex");
    if tokens.iter().all(|tok| re.is_match(tok)) {
        let mut deduped = Vec::new();
        for tok in tokens {
            if !deduped.contains(&tok) {
                deduped.push(tok);
            }
        }
        Some(deduped)
    } else {
        None
    }
}

pub fn build_direct_client() -> Result<Client, String> {
    Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
        .user_agent(CHROME_UA)
        .build()
        .map_err(|e| e.to_string())
}

pub fn build_proxy_client() -> Result<Client, String> {
    Client::builder()
        .timeout(Duration::from_secs(DEFAULT_TIMEOUT_SECS))
        .user_agent(CHROME_UA)
        .build()
        .map_err(|e| e.to_string())
}

fn get_bytes_direct_then_proxy(url: &str, accept: &str) -> Result<Vec<u8>, String> {
    let direct = build_direct_client()?;
    match fetch_bytes_once(&direct, url, accept) {
        Ok(bytes) => Ok(bytes),
        Err(direct_err) => {
            let proxy = build_proxy_client()?;
            fetch_bytes_once(&proxy, url, accept)
                .map_err(|proxy_err| format!("direct: {direct_err}; proxy: {proxy_err}"))
        }
    }
}

fn fetch_bytes_once(client: &Client, url: &str, accept: &str) -> Result<Vec<u8>, String> {
    let resp = client
        .get(url)
        .header(ACCEPT, accept)
        .send()
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    resp.bytes().map(|b| b.to_vec()).map_err(|e| e.to_string())
}

fn post_form_bytes_once(
    client: &Client,
    url: &str,
    form: &[(&str, String)],
    accept: &str,
) -> Result<Vec<u8>, String> {
    let resp = client
        .post(url)
        .header(ACCEPT, accept)
        .form(form)
        .send()
        .map_err(|e| e.to_string())?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {status}"));
    }
    resp.bytes().map(|b| b.to_vec()).map_err(|e| e.to_string())
}

fn post_form_json_direct_then_proxy(
    url: &str,
    form: &[(&str, String)],
) -> Result<Value, String> {
    const ACCEPT_JSON: &str = "application/json, text/plain, */*";
    let direct = build_direct_client()?;
    let bytes = match post_form_bytes_once(&direct, url, form, ACCEPT_JSON) {
        Ok(bytes) => bytes,
        Err(direct_err) => {
            let proxy = build_proxy_client()?;
            post_form_bytes_once(&proxy, url, form, ACCEPT_JSON)
                .map_err(|proxy_err| format!("direct: {direct_err}; proxy: {proxy_err}"))?
        }
    };
    serde_json::from_slice::<Value>(&bytes).map_err(|e| format!("Invalid JSON: {e}"))
}

fn get_json_direct_then_proxy(url: &str) -> Result<Value, String> {
    let bytes = get_bytes_direct_then_proxy(url, "application/json, text/plain, */*")?;
    serde_json::from_slice::<Value>(&bytes).map_err(|e| format!("Invalid JSON: {e}"))
}

pub fn search_pro_lceda(query: &str, limit: usize) -> Result<Vec<SearchProductMeta>, String> {
    Ok(search_pro_lceda_detailed(query, limit)?
        .into_iter()
        .map(|item| item.meta)
        .collect())
}

pub fn search_pro_lceda_detailed(
    query: &str,
    limit: usize,
) -> Result<Vec<SearchProductDetail>, String> {
    let page_size = limit.clamp(1, 30);
    let url = format!(
        "{PRO_LCEDA_SEARCH_API}?keyword={}&currPage=1&pageSize={page_size}",
        urlencoding::encode(query.trim())
    );
    let data = get_json_direct_then_proxy(&url)?;
    let list = data
        .pointer("/result/productList")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for item in list.into_iter().take(limit) {
        if let Some(detail) = parse_pro_search_detail(&item) {
            out.push(detail);
        }
    }
    Ok(out)
}

/// Queries the official JLCEDA Pro LCSC device library (`POST /api/devices/search`).
/// Covers discontinued or mall-delisted parts (e.g. `C891005` / `FDMF5820DC`) that no longer
/// appear in `api/eda/product/search` yet still have full EasyEDA symbol/footprint/3D data.
pub fn search_pro_lceda_devices(
    query: &str,
    limit: usize,
) -> Result<Vec<SearchProductMeta>, String> {
    Ok(search_pro_lceda_devices_detailed(query, limit)?
        .into_iter()
        .map(|item| item.meta)
        .collect())
}

pub fn search_pro_lceda_devices_detailed(
    query: &str,
    limit: usize,
) -> Result<Vec<SearchProductDetail>, String> {
    let page_size = limit.clamp(1, 30);
    let form = [
        ("wd", query.trim().to_string()),
        ("page", "1".to_string()),
        ("pageSize", page_size.to_string()),
        ("path", LCSC_OFFICIAL_OWNER_UUID.to_string()),
    ];
    let data = post_form_json_direct_then_proxy(PRO_LCEDA_DEVICE_SEARCH_API, &form)?;
    let list = data
        .pointer("/result/lists/lcsc")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for item in list {
        if out.len() >= limit {
            break;
        }
        if let Some(detail) = parse_pro_device_detail(&item) {
            out.push(detail);
        }
    }
    Ok(out)
}

fn json_scalar_to_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_string()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        _ => None,
    }
}

fn insert_attribute(
    attributes: &mut BTreeMap<String, String>,
    key: &str,
    value: impl Into<String>,
) {
    let key = key.trim();
    if key.is_empty() {
        return;
    }
    let text = value.into();
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed == "-" {
        return;
    }
    attributes
        .entry(key.to_string())
        .or_insert_with(|| trimmed.to_string());
}

fn parse_pro_search_detail(item: &Value) -> Option<SearchProductDetail> {
    let meta = parse_pro_search_item(item)?;
    let mut attributes = BTreeMap::new();
    if let Some(map) = item
        .pointer("/device_info/attributes")
        .and_then(Value::as_object)
    {
        for (key, value) in map {
            if let Some(text) = json_scalar_to_text(value) {
                insert_attribute(&mut attributes, key, text);
            }
        }
    }
    let device_description = item
        .pointer("/device_info/description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let catalog_name = item
        .get("catalogName")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let pdf_file_url = item
        .get("pdfFileUrl")
        .and_then(Value::as_str)
        .map(resolve_szlcsc_url)
        .unwrap_or_default();
    Some(SearchProductDetail {
        meta,
        attributes,
        device_description,
        catalog_name,
        pdf_file_url,
    })
}

fn parse_pro_device_detail(item: &Value) -> Option<SearchProductDetail> {
    let meta = parse_pro_device_item(item)?;
    let mut attributes = BTreeMap::new();
    if let Some(map) = item.get("attributes").and_then(Value::as_object) {
        for (key, value) in map {
            if let Some(text) = json_scalar_to_text(value) {
                insert_attribute(&mut attributes, key, text);
            }
        }
    }
    let device_description = item
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    for pair in device_description.split(|ch| ch == ';' || ch == '；') {
        if let Some((key, value)) = pair.split_once(':' ).or_else(|| pair.split_once('：')) {
            insert_attribute(&mut attributes, key, value);
        }
    }
    let catalog_name = meta.name.clone();
    let pdf_file_url = meta.datasheet_url.clone();
    Some(SearchProductDetail {
        meta,
        attributes,
        device_description,
        catalog_name,
        pdf_file_url,
    })
}

fn resolve_szlcsc_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        String::new()
    } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_string()
    } else if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else if trimmed.starts_with('/') {
        format!("{SZLCSC_ATTACH_BASE}{trimmed}")
    } else {
        format!("{SZLCSC_ATTACH_BASE}/{trimmed}")
    }
}

fn parse_pro_device_item(item: &Value) -> Option<SearchProductMeta> {
    let attrs = item.get("attributes").and_then(Value::as_object);
    let attr_str = |key: &str| -> String {
        attrs
            .and_then(|m| m.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string()
    };

    let raw_code = item
        .get("product_code")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| attr_str("Supplier Part"));
    let code = raw_code.trim().to_uppercase();
    if code.is_empty() || !code.starts_with('C') || !code[1..].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let display_title = item
        .get("display_title")
        .and_then(Value::as_str)
        .or_else(|| item.get("title").and_then(Value::as_str))
        .unwrap_or_default()
        .trim()
        .to_string();
    let mpn_attr = attr_str("Manufacturer Part");
    let mpn = if !mpn_attr.is_empty() {
        mpn_attr
    } else if !display_title.is_empty() {
        display_title.clone()
    } else {
        code.clone()
    };
    let name_attr = attr_str("LCSC Part Name");
    let name = if !name_attr.is_empty() {
        name_attr
    } else if !display_title.is_empty() {
        display_title
    } else {
        mpn.clone()
    };
    let manufacturer = attr_str("Manufacturer");
    let package_name = attr_str("Supplier Footprint");
    let device_desc = item
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let tag_name = item
        .pointer("/tags/child_tag/name_cn")
        .or_else(|| item.pointer("/tags/parent_tag/name_cn"))
        .or_else(|| item.pointer("/tags/child_tag/name"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();

    let mut desc_parts = Vec::new();
    if !name.is_empty() {
        desc_parts.push(name.clone());
    }
    if !package_name.is_empty() {
        desc_parts.push(format!("封装: {package_name}"));
    }
    if !device_desc.is_empty() {
        desc_parts.push(device_desc);
    } else if !tag_name.is_empty() {
        desc_parts.push(tag_name);
    }

    let product_image_url = item
        .pointer("/images/0")
        .and_then(Value::as_str)
        .map(normalize_http_url)
        .unwrap_or_default();
    let datasheet_url = normalize_http_url(&attr_str("Datasheet"));
    let product_url = format!("https://so.szlcsc.com/global.html?k={code}");

    Some(SearchProductMeta {
        lcsc_code: code,
        mpn,
        manufacturer,
        name,
        description: desc_parts.join(" | "),
        package_name,
        product_image_url,
        datasheet_url,
        product_url,
        price: None,
        stock: None,
        has_device: true,
    })
}

fn parse_pro_search_item(item: &Value) -> Option<SearchProductMeta> {
    let code = item
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_uppercase();
    let mpn = item
        .get("model")
        .and_then(Value::as_str)
        .or_else(|| {
            item.pointer("/device_info/attributes/Manufacturer Part")
                .and_then(Value::as_str)
        })
        .unwrap_or_default()
        .trim()
        .to_string();
    if code.is_empty() && mpn.is_empty() {
        return None;
    }

    let manufacturer = item
        .get("brandName")
        .and_then(Value::as_str)
        .or_else(|| {
            item.pointer("/device_info/attributes/Manufacturer")
                .and_then(Value::as_str)
        })
        .unwrap_or_default()
        .trim()
        .to_string();
    let name = item
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let package_name = item
        .get("standard")
        .and_then(Value::as_str)
        .or_else(|| {
            item.pointer("/device_info/attributes/Supplier Footprint")
                .and_then(Value::as_str)
        })
        .unwrap_or_default()
        .trim()
        .to_string();

    let device_desc = item
        .pointer("/device_info/description")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();
    let catalog_name = item
        .get("catalogName")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string();

    let mut desc_parts = Vec::new();
    if !name.is_empty() {
        desc_parts.push(name.clone());
    }
    if !package_name.is_empty() {
        desc_parts.push(format!("封装: {package_name}"));
    }
    if !device_desc.is_empty() {
        desc_parts.push(device_desc);
    } else if !catalog_name.is_empty() {
        desc_parts.push(catalog_name);
    }

    let product_image_url = item
        .get("image")
        .and_then(Value::as_str)
        .and_then(|s| s.split("<$>").next())
        .or_else(|| {
            item.pointer("/device_info/images/0")
                .and_then(Value::as_str)
        })
        .map(normalize_http_url)
        .unwrap_or_default();

    let datasheet_url = item
        .get("pdfFileUrl")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|raw| {
            let trimmed = raw.trim();
            if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
                trimmed.to_string()
            } else if trimmed.starts_with("//") {
                format!("https:{trimmed}")
            } else if trimmed.starts_with('/') {
                format!("{SZLCSC_ATTACH_BASE}{trimmed}")
            } else {
                format!("{SZLCSC_ATTACH_BASE}/{trimmed}")
            }
        })
        .or_else(|| {
            item.pointer("/device_info/attributes/Datasheet")
                .and_then(Value::as_str)
                .map(normalize_http_url)
        })
        .unwrap_or_default();

    let product_id = item
        .get("id")
        .and_then(Value::as_i64)
        .map(|v| v.to_string())
        .unwrap_or_default();
    let product_url = if !product_id.is_empty() {
        format!("https://item.szlcsc.com/{product_id}.html")
    } else if !code.is_empty() {
        format!("https://so.szlcsc.com/global.html?k={code}")
    } else {
        String::new()
    };

    let price = item
        .pointer("/priceList/0/price")
        .and_then(Value::as_f64);

    let stock = item.get("stockNumber").and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
    });

    let has_device = item
        .get("hasDevice")
        .and_then(Value::as_str)
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false)
        || item.get("device_info").map(Value::is_object).unwrap_or(false);

    Some(SearchProductMeta {
        lcsc_code: code,
        mpn: if mpn.is_empty() { name.clone() } else { mpn },
        manufacturer,
        name,
        description: desc_parts.join(" | "),
        package_name,
        product_image_url,
        datasheet_url,
        product_url,
        price,
        stock,
        has_device,
    })
}

pub fn normalize_http_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if trimmed.starts_with("//") {
        format!("https:{trimmed}")
    } else {
        trimmed.to_string()
    }
}

pub fn component_cache_dir(app: &AppHandle, lcsc_code: &str) -> CommandResult<PathBuf> {
    let base = crate::portable::app_data_dir(app)?;
    Ok(base.join("lcsc-cache").join(lcsc_code))
}

fn is_cache_fresh(path: &PathBuf) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    elapsed.as_secs() < CACHE_TTL_SECS
}

pub fn fetch_component_raw(
    app: &AppHandle,
    lcsc_code: &str,
    force_refresh: bool,
) -> CommandResult<RawComponentBundle> {
    let cache_dir = component_cache_dir(app, lcsc_code)?;
    let bundle_path = cache_dir.join("bundle.json");

    if !force_refresh && bundle_path.is_file() && is_cache_fresh(&bundle_path) {
        if let Ok(raw) = fs::read_to_string(&bundle_path) {
            if let Ok(bundle) = serde_json::from_str::<RawComponentBundle>(&raw) {
                return Ok(bundle);
            }
        }
    }

    let url = format!("{LCEDA_COMPONENT_API}/{lcsc_code}/components?version=6.4.19.5");
    let component_json = get_json_direct_then_proxy(&url).map_err(|e| {
        CommandError::new(
            "LCSC_NETWORK_ERROR",
            format!("Failed to fetch LCSC component {lcsc_code}."),
            e,
        )
    })?;

    let success = component_json
        .get("success")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let result_obj = component_json.get("result");
    if !success || result_obj.is_none() || result_obj.unwrap().is_null() {
        return Err(CommandError::new(
            "LCSC_NO_FOOTPRINT_DATA",
            format!("Component {lcsc_code} has no EasyEDA symbol/footprint data."),
            component_json
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        ));
    }

    let pick_for_code = |mut list: Vec<SearchProductMeta>| {
        list.iter()
            .position(|item| item.lcsc_code.eq_ignore_ascii_case(lcsc_code))
            .map(|idx| list.remove(idx))
    };
    let search_meta = search_pro_lceda(lcsc_code, 5)
        .ok()
        .and_then(pick_for_code)
        .or_else(|| search_pro_lceda_devices(lcsc_code, 5).ok().and_then(pick_for_code));

    let bundle = RawComponentBundle {
        component_json,
        search_meta,
    };

    if fs::create_dir_all(&cache_dir).is_ok() {
        if let Ok(serialized) = serde_json::to_string(&bundle) {
            let _ = fs::write(&bundle_path, serialized);
        }
    }

    Ok(bundle)
}

pub fn ensure_step_model(
    app: &AppHandle,
    lcsc_code: &str,
    step_uuid: &str,
) -> CommandResult<PathBuf> {
    let cache_dir = component_cache_dir(app, lcsc_code)?;
    fs::create_dir_all(&cache_dir).map_err(|e| {
        CommandError::new(
            "LCSC_CACHE_DIR_FAILED",
            "Failed to create LCSC cache directory.",
            e.to_string(),
        )
    })?;
    let step_path = cache_dir.join(format!("{step_uuid}.step"));
    if step_path.is_file() {
        if let Ok(head) = fs::read(&step_path) {
            if head.starts_with(b"ISO-10303-21") {
                return Ok(step_path);
            }
        }
    }

    let url = format!("{LCEDA_STEP_BASE_URL}/{step_uuid}");
    let bytes = get_bytes_direct_then_proxy(&url, "*/*").map_err(|e| {
        CommandError::new(
            "LCSC_STEP_DOWNLOAD_FAILED",
            format!("Failed to download 3D STEP model for {lcsc_code}."),
            e,
        )
    })?;

    if !bytes.starts_with(b"ISO-10303-21") {
        return Err(CommandError::new(
            "LCSC_STEP_INVALID",
            format!("3D model for {lcsc_code} is not a valid STEP (ISO-10303-21) file."),
            String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_string(),
        ));
    }

    fs::write(&step_path, &bytes).map_err(|e| {
        CommandError::new(
            "LCSC_STEP_WRITE_FAILED",
            "Failed to write cached STEP model.",
            e.to_string(),
        )
    })?;
    Ok(step_path)
}

pub fn ensure_obj_model(
    app: &AppHandle,
    lcsc_code: &str,
    model_uuid: &str,
) -> CommandResult<PathBuf> {
    let cache_dir = component_cache_dir(app, lcsc_code)?;
    fs::create_dir_all(&cache_dir).map_err(|e| {
        CommandError::new(
            "LCSC_CACHE_DIR_FAILED",
            "Failed to create LCSC cache directory.",
            e.to_string(),
        )
    })?;
    let obj_path = cache_dir.join(format!("{model_uuid}.obj"));
    if obj_path.is_file() {
        if let Ok(meta) = fs::metadata(&obj_path) {
            if meta.len() > 64 {
                return Ok(obj_path);
            }
        }
    }

    let url = format!("{LCEDA_OBJ_BASE_URL}/{model_uuid}");
    let bytes = get_bytes_direct_then_proxy(&url, "text/plain, */*").map_err(|e| {
        CommandError::new(
            "LCSC_OBJ_DOWNLOAD_FAILED",
            format!("Failed to download 3D OBJ preview mesh for {lcsc_code}."),
            e,
        )
    })?;

    if bytes.len() < 64 || !bytes.windows(2).any(|w| w == b"v ") {
        return Err(CommandError::new(
            "LCSC_OBJ_INVALID",
            format!("3D OBJ response for {lcsc_code} does not contain valid mesh vertices."),
            String::from_utf8_lossy(&bytes[..bytes.len().min(200)]).to_string(),
        ));
    }

    fs::write(&obj_path, &bytes).map_err(|e| {
        CommandError::new(
            "LCSC_OBJ_WRITE_FAILED",
            "Failed to write cached OBJ preview mesh.",
            e.to_string(),
        )
    })?;
    Ok(obj_path)
}

pub fn download_datasheet_pdf_to_path(
    dest_path: &Path,
    lcsc_code: &str,
    datasheet_url: &str,
) -> CommandResult<PathBuf> {
    let trimmed = normalize_http_url(datasheet_url);
    if trimmed.is_empty() {
        return Err(CommandError::new(
            "LCSC_NO_DATASHEET",
            format!("No datasheet URL available for {lcsc_code}."),
            String::new(),
        ));
    }

    if dest_path.is_file() {
        if let Ok(bytes) = fs::read(dest_path) {
            if bytes.starts_with(b"%PDF") {
                return Ok(dest_path.to_path_buf());
            }
        }
    }

    if let Some(parent) = dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| {
            CommandError::new(
                "LCSC_DATASHEET_DIR_FAILED",
                "Failed to create Datasheet directory.",
                e.to_string(),
            )
        })?;
    }

    let bytes = get_bytes_direct_then_proxy(&trimmed, "application/pdf, */*").map_err(|e| {
        CommandError::new(
            "LCSC_DATASHEET_DOWNLOAD_FAILED",
            format!("Failed to download datasheet for {lcsc_code}."),
            e,
        )
    })?;

    if !bytes.starts_with(b"%PDF") {
        return Err(CommandError::new(
            "LCSC_DATASHEET_NOT_PDF",
            "Datasheet URL returned an HTML page instead of a direct PDF.",
            trimmed,
        ));
    }

    fs::write(dest_path, &bytes).map_err(|e| {
        CommandError::new(
            "LCSC_DATASHEET_WRITE_FAILED",
            "Failed to write datasheet PDF.",
            e.to_string(),
        )
    })?;
    Ok(dest_path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_pro_device_library_item_for_unlisted_lcsc_part() {
        let raw = json!({
            "title": "fdmf5820dc",
            "display_title": "FDMF5820DC",
            "description": "类型:MOSFET;连续漏极电流(Id):60A;",
            "product_code": "C891005",
            "images": [],
            "attributes": {
                "LCSC Part Name": "FDMF5820DC",
                "Supplier Part": "C891005",
                "Manufacturer": "onsemi(安森美)",
                "Manufacturer Part": "FDMF5820DC",
                "Supplier Footprint": "PQFN-31(5x5)",
                "Datasheet": "https://item.szlcsc.com/datasheet/FDMF5820DC/956475.html"
            }
        });
        let meta = parse_pro_device_item(&raw).expect("valid device meta");
        assert_eq!(meta.lcsc_code, "C891005");
        assert_eq!(meta.mpn, "FDMF5820DC");
        assert_eq!(meta.manufacturer, "onsemi(安森美)");
        assert_eq!(meta.package_name, "PQFN-31(5x5)");
        assert!(meta.has_device);
        assert!(meta.description.contains("PQFN-31(5x5)"));
        assert!(meta.description.contains("60A"));
    }

    #[test]
    fn rejects_pro_device_item_without_lcsc_code() {
        let raw = json!({
            "display_title": "CUSTOM_PART",
            "product_code": "",
            "attributes": { "Manufacturer Part": "CUSTOM_PART" }
        });
        assert!(parse_pro_device_item(&raw).is_none());
    }

    #[test]
    fn preserves_pro_search_detail_attributes_and_datasheet() {
        let raw = json!({
            "code": "C105579",
            "model": "RC0603FR-0747KL",
            "brandName": "YAGEO(国巨)",
            "name": "厚膜电阻 47kΩ ±1% 100mW",
            "standard": "0603",
            "stockNumber": 45000,
            "priceList": [{ "price": 0.0127 }],
            "pdfFileUrl": "/datasheet/RC0603FR-0747KL.pdf",
            "catalogName": "贴片电阻",
            "hasDevice": true,
            "device_info": {
                "attributes": {
                    "Value": "47kΩ",
                    "Tolerance": "±1%",
                    "Power(Watts)": 0.1,
                    "Empty": "-"
                },
                "description": "阻值:47kΩ;精度:±1%;"
            }
        });
        let detail = parse_pro_search_detail(&raw).expect("valid search detail");
        assert_eq!(detail.meta.lcsc_code, "C105579");
        assert_eq!(detail.meta.mpn, "RC0603FR-0747KL");
        assert_eq!(detail.meta.package_name, "0603");
        assert_eq!(detail.meta.price, Some(0.0127));
        assert_eq!(detail.meta.stock, Some(45000));
        assert_eq!(detail.attributes.get("Value").map(String::as_str), Some("47kΩ"));
        assert_eq!(detail.attributes.get("Tolerance").map(String::as_str), Some("±1%"));
        assert_eq!(detail.attributes.get("Power(Watts)").map(String::as_str), Some("0.1"));
        assert!(!detail.attributes.contains_key("Empty"));
        assert_eq!(detail.device_description, "阻值:47kΩ;精度:±1%;");
        assert_eq!(detail.catalog_name, "贴片电阻");
        assert!(detail
            .pdf_file_url
            .ends_with("/datasheet/RC0603FR-0747KL.pdf"));
    }

    #[test]
    fn parses_device_detail_attributes_from_description() {
        let raw = json!({
            "title": "BZT52C5V1",
            "display_title": "BZT52C5V1",
            "description": "稳压值:5.1V;功率:500mW;空值:-;",
            "product_code": "C114619",
            "attributes": {
                "LCSC Part Name": "BZT52C5V1",
                "Supplier Part": "C114619",
                "Manufacturer": "CJ(江苏长电/长晶)",
                "Manufacturer Part": "BZT52C5V1",
                "Supplier Footprint": "SOD-123",
                "Datasheet": "https://example.invalid/BZT52C5V1.pdf"
            }
        });
        let detail = parse_pro_device_detail(&raw).expect("valid device detail");
        assert_eq!(detail.meta.mpn, "BZT52C5V1");
        assert_eq!(detail.attributes.get("稳压值").map(String::as_str), Some("5.1V"));
        assert_eq!(detail.attributes.get("功率").map(String::as_str), Some("500mW"));
        assert!(!detail.attributes.contains_key("空值"));
        assert_eq!(detail.catalog_name, "BZT52C5V1");
        assert_eq!(detail.pdf_file_url, "https://example.invalid/BZT52C5V1.pdf");
    }
}
