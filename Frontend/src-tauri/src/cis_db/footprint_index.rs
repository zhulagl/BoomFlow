use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::footprint_hub::FootprintHubConfig;
use crate::lcsc::fixer;

use super::models::{
    CisFootprintCandidate, CisFootprintConfigPayload, CisFootprintMatch, CisStorageSettings,
};

pub const STATUS_REUSED_EXACT: &str = "reused_exact";
pub const STATUS_REUSED_ALIAS: &str = "reused_alias";
pub const STATUS_NEEDS_CONFIRMATION: &str = "needs_confirmation";
pub const STATUS_NAME_CONFLICT: &str = "name_conflict";
pub const STATUS_NOT_CONFIGURED: &str = "not_configured";
pub const STATUS_NO_MATCH: &str = "no_match";

/// Mirrors `TEMPLATE_ALIASES` in `Frontend/src/features/boomflow/data/package-templates.ts`.
pub const ALIAS_GROUPS: &[&[&str]] = &[
    &["0201", "0603metric"],
    &["0402", "1005metric"],
    &["0603", "1608metric"],
    &["0805", "2012metric"],
    &["1206", "3216metric"],
    &["1210", "3225metric"],
    &["2010", "5025metric"],
    &["2512", "6332metric"],
    &["SOT-23", "sot23", "sot-23"],
    &["SOT-223", "sot223", "sot-223"],
    &["SOD-123", "sod123", "sod-123"],
    &["SOP-8", "sop8", "sop-8", "soic8", "soic-8", "so8", "so-8"],
    &["SOP-16", "sop16", "sop-16", "soic16", "soic-16", "so16", "so-16"],
    &["SSOP-8", "ssop8", "ssop-8"],
    &["TSSOP-8", "tssop8", "tssop-8", "msop8", "msop-8"],
    &["TSSOP-20", "tssop20", "tssop-20"],
    &[
        "LQFP-48",
        "lqfp48",
        "lqfp-48",
        "qfp48",
        "qfp-48",
        "tqfp48",
        "tqfp-48",
    ],
    &[
        "LQFP-64",
        "lqfp64",
        "lqfp-64",
        "qfp64",
        "qfp-64",
        "tqfp64",
        "tqfp-64",
    ],
    &["QFN-16", "qfn16", "qfn-16", "vqfn16", "vqfn-16", "mlf16", "mlf-16"],
    &["QFN-32", "qfn32", "qfn-32", "vqfn32", "vqfn-32", "mlf32", "mlf-32"],
    &["DFN-8", "dfn8", "dfn-8", "son8", "son-8"],
    &["BGA-256", "bga256", "bga-256"],
];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalFootprintEntry {
    pub name: String,
    pub name_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dra_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub psm_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin_count: Option<usize>,
    pub indexed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LocalFootprintLibrary {
    pub configured: bool,
    pub entries: Vec<LocalFootprintEntry>,
    pub warnings: Vec<String>,
}

pub fn normalize_key(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-' && *ch != '_')
        .flat_map(char::to_lowercase)
        .collect()
}

fn variants_for(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let trimmed = value.trim();
    let mut push = |text: &str| {
        let key = normalize_key(text);
        if !key.is_empty() && !out.contains(&key) {
            out.push(key);
        }
    };
    push(trimmed);
    if let Some(idx) = trimmed.find('(') {
        push(&trimmed[..idx]);
    }
    if let Some(idx) = trimmed.find('/') {
        push(&trimmed[..idx]);
    }
    out
}

fn alias_group_for_keys(keys: &[String]) -> Option<String> {
    for group in ALIAS_GROUPS {
        let group_keys: Vec<String> = group.iter().map(|alias| normalize_key(alias)).collect();
        if keys.iter().any(|key| group_keys.iter().any(|gk| gk == key)) {
            return group_keys.into_iter().next();
        }
    }
    None
}

fn entry_variants(entry: &LocalFootprintEntry) -> Vec<String> {
    let mut keys = vec![entry.name_key.clone()];
    for key in variants_for(&entry.name) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    keys
}

pub fn parse_pin_count_text(raw: &str) -> Option<usize> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let digits: String = if let Some((_, tail)) = trimmed
        .split_once('x')
        .or_else(|| trimmed.split_once('X'))
    {
        tail.trim()
            .chars()
            .take_while(|ch| ch.is_ascii_digit())
            .collect()
    } else {
        trimmed
            .chars()
            .skip_while(|ch| !ch.is_ascii_digit())
            .take_while(|ch| ch.is_ascii_digit())
            .collect()
    };
    if digits.is_empty() {
        return None;
    }
    digits.parse::<usize>().ok().filter(|value| *value > 0)
}

fn disambiguate_name(
    generated: &str,
    library: &LocalFootprintLibrary,
    expected_pin_count: Option<usize>,
    lcsc_code: &str,
) -> String {
    let base = generated.trim();
    let fallback = if base.is_empty() { "PKG" } else { base };
    let primary_suffix = if let Some(pin) = expected_pin_count {
        format!("{pin}P")
    } else {
        let code = lcsc_code.trim();
        if code.is_empty() {
            "NEW".to_string()
        } else {
            code.to_ascii_uppercase()
        }
    };
    let mut suffixes = vec![primary_suffix, "NEW".to_string()];
    for index in 2..10 {
        suffixes.push(format!("NEW{index}"));
    }
    for suffix in suffixes {
        let candidate_raw = format!("{fallback}_{suffix}");
        let candidate = fixer::sanitize_cadence_identifier(&candidate_raw, 64, fallback);
        let lower = candidate.to_ascii_lowercase();
        if !library
            .entries
            .iter()
            .any(|entry| entry.name.to_ascii_lowercase() == lower)
        {
            return candidate;
        }
    }
    fixer::sanitize_cadence_identifier(&format!("{fallback}_ALT"), 64, fallback)
}

fn make_candidate(
    entry: &LocalFootprintEntry,
    match_kind: &str,
    expected_pin_count: Option<usize>,
) -> CisFootprintCandidate {
    let actual = entry.pin_count.filter(|value| *value > 0);
    let geometry_confirmed = matches!(
        (expected_pin_count, actual),
        (Some(expected), Some(actual)) if expected == actual
    );
    CisFootprintCandidate {
        name: entry.name.clone(),
        name_key: entry.name_key.clone(),
        dra_path: entry.dra_path.clone(),
        psm_path: entry.psm_path.clone(),
        pin_count: actual,
        geometry_confirmed,
        match_kind: match_kind.to_string(),
    }
}

fn candidate_evidence(candidate: &CisFootprintCandidate) -> String {
    match (candidate.dra_path.as_deref(), candidate.psm_path.as_deref()) {
        (Some(dra), Some(psm)) => format!("{dra} | {psm}"),
        (Some(dra), None) => dra.to_string(),
        (None, Some(psm)) => psm.to_string(),
        (None, None) => candidate.name.clone(),
    }
}

pub fn footprint_evidence(matched: &CisFootprintMatch, name: &str) -> Option<String> {
    matched
        .candidates
        .iter()
        .find(|candidate| candidate.name.eq_ignore_ascii_case(name))
        .map(candidate_evidence)
}

/// Pure local-footprint matching:
/// 1. exact same name wins unless cached pin count contradicts the channel;
/// 2. normalized alias match auto-reuses only when cached pin count confirms geometry;
/// 3. ambiguous or unconfirmed alias candidates require explicit user confirmation;
/// 4. same-name conflicts never overwrite/reuse and receive a distinct name.
pub fn match_footprint(
    library: &LocalFootprintLibrary,
    requested_raw: &str,
    generated_name: &str,
    lcsc_code: &str,
    expected_pin_count: Option<usize>,
) -> CisFootprintMatch {
    let requested_name = requested_raw.trim().to_string();
    let generated_name = generated_name.trim().to_string();
    if !library.configured {
        return CisFootprintMatch {
            status: STATUS_NOT_CONFIGURED.to_string(),
            requested_name,
            generated_name: generated_name.clone(),
            selected_name: Some(generated_name),
            expected_pin_count,
            candidates: Vec::new(),
            message: "未配置本地封装库，无法校验已有封装，仅给出 BoomFlow 生成建议值。".to_string(),
        };
    }

    let exact_entries: Vec<&LocalFootprintEntry> = library
        .entries
        .iter()
        .filter(|entry| entry.name.trim() == requested_name && !requested_name.is_empty())
        .collect();
    if !exact_entries.is_empty() {
        let candidates: Vec<CisFootprintCandidate> = exact_entries
            .iter()
            .map(|entry| make_candidate(entry, "exact", expected_pin_count))
            .collect();
        if candidates.len() > 1 {
            return CisFootprintMatch {
                status: STATUS_NEEDS_CONFIRMATION.to_string(),
                requested_name,
                generated_name: generated_name.clone(),
                selected_name: Some(generated_name),
                expected_pin_count,
                candidates,
                message: "本地封装库存在多个同名候选，请人工确认后复用；当前先使用 BoomFlow 生成名。"
                    .to_string(),
            };
        }
        let candidate = &candidates[0];
        let candidate_name = candidate.name.clone();
        let candidate_pin_count = candidate.pin_count;
        let known_mismatch = matches!(
            (expected_pin_count, candidate_pin_count),
            (Some(expected), Some(actual)) if expected != actual
        );
        if known_mismatch {
            let distinct = disambiguate_name(&generated_name, library, expected_pin_count, lcsc_code);
            return CisFootprintMatch {
                status: STATUS_NAME_CONFLICT.to_string(),
                requested_name,
                generated_name,
                selected_name: Some(distinct.clone()),
                expected_pin_count,
                candidates,
                message: format!(
                    "本地封装库已有同名封装 `{candidate_name}`，但引脚数与渠道参数不一致，禁止覆盖或复用；已改用区分名称 `{distinct}`，请人工确认。",
                ),
            };
        }
        return CisFootprintMatch {
            status: STATUS_REUSED_EXACT.to_string(),
            requested_name,
            generated_name,
            selected_name: Some(candidate_name.clone()),
            expected_pin_count,
            candidates,
            message: format!("复用本地封装库已有封装 `{candidate_name}`（精确同名）。"),
        };
    }

    let requested_variants = variants_for(&requested_name);
    let requested_group = alias_group_for_keys(&requested_variants);
    let alias_entries: Vec<&LocalFootprintEntry> = if requested_variants.is_empty() {
        Vec::new()
    } else {
        library
            .entries
            .iter()
            .filter(|entry| {
                let keys = entry_variants(entry);
                let intersects = keys
                    .iter()
                    .any(|key| requested_variants.iter().any(|variant| variant == key));
                if intersects {
                    return true;
                }
                match (&requested_group, alias_group_for_keys(&keys)) {
                    (Some(left), Some(right)) => left == &right,
                    _ => false,
                }
            })
            .collect()
    };

    if alias_entries.is_empty() {
        return CisFootprintMatch {
            status: STATUS_NO_MATCH.to_string(),
            requested_name,
            generated_name: generated_name.clone(),
            selected_name: Some(generated_name),
            expected_pin_count,
            candidates: Vec::new(),
            message: "本地封装库未找到匹配封装，使用 BoomFlow 生成建议值。".to_string(),
        };
    }

    let candidates: Vec<CisFootprintCandidate> = alias_entries
        .iter()
        .map(|entry| make_candidate(entry, "alias", expected_pin_count))
        .collect();
    if candidates.len() > 1 {
        return CisFootprintMatch {
            status: STATUS_NEEDS_CONFIRMATION.to_string(),
            requested_name,
            generated_name: generated_name.clone(),
            selected_name: Some(generated_name),
            expected_pin_count,
            candidates,
            message: "本地封装库命中多个别名候选，请人工确认后复用；当前先使用 BoomFlow 生成名。"
                .to_string(),
        };
    }
    let candidate = &candidates[0];
    let candidate_name = candidate.name.clone();
    let candidate_pin_count = candidate.pin_count;
    let geometry_confirmed = candidate.geometry_confirmed;
    let known_mismatch = matches!(
        (expected_pin_count, candidate_pin_count),
        (Some(expected), Some(actual)) if expected != actual
    );
    if known_mismatch {
        let distinct = disambiguate_name(&generated_name, library, expected_pin_count, lcsc_code);
        return CisFootprintMatch {
            status: STATUS_NAME_CONFLICT.to_string(),
            requested_name,
            generated_name,
            selected_name: Some(distinct.clone()),
            expected_pin_count,
            candidates,
            message: format!(
                "本地封装库别名候选 `{candidate_name}` 的引脚数与渠道参数不一致，未复用；已改用区分名称 `{distinct}`，请人工确认。",
            ),
        };
    }
    if geometry_confirmed {
        return CisFootprintMatch {
            status: STATUS_REUSED_ALIAS.to_string(),
            requested_name,
            generated_name,
            selected_name: Some(candidate_name.clone()),
            expected_pin_count,
            candidates,
            message: format!(
                "复用本地封装库已有封装 `{candidate_name}`（规范化别名匹配且引脚数校验一致）。",
            ),
        };
    }
    CisFootprintMatch {
        status: STATUS_NEEDS_CONFIRMATION.to_string(),
        requested_name,
        generated_name: generated_name.clone(),
        selected_name: Some(generated_name),
        expected_pin_count,
        candidates,
        message: format!(
            "本地封装库命中别名候选 `{candidate_name}`，但无法确认几何/引脚数是否一致，请人工确认；当前先使用 BoomFlow 生成名。",
        ),
    }
}

fn dir_count(entries: &[String]) -> usize {
    entries
        .iter()
        .map(|dir| dir.trim())
        .filter(|dir| !dir.is_empty() && Path::new(dir).is_dir())
        .count()
}

pub fn load_local_footprint_library(
    app: &AppHandle,
    saved: &CisStorageSettings,
    payload_config: Option<&CisFootprintConfigPayload>,
) -> LocalFootprintLibrary {
    let saved_has_dirs = !saved.dra_dirs.is_empty() || !saved.psm_dirs.is_empty();
    let payload_has_dirs = payload_config
        .map(|config| !config.dra_dirs.is_empty() || !config.psm_dirs.is_empty())
        .unwrap_or(false);

    let mut warnings = Vec::new();
    let config = if saved_has_dirs {
        FootprintHubConfig {
            dra_dirs: saved.dra_dirs.clone(),
            psm_dirs: saved.psm_dirs.clone(),
            pad_dirs: Vec::new(),
            psm_output_dir: String::new(),
            include_subdirs: saved.include_subdirs,
            encrypted_env_mode: false,
        }
    } else if payload_has_dirs {
        let payload = payload_config.expect("payload_has_dirs checked");
        FootprintHubConfig {
            dra_dirs: payload.dra_dirs.clone(),
            psm_dirs: payload.psm_dirs.clone(),
            pad_dirs: Vec::new(),
            psm_output_dir: String::new(),
            include_subdirs: payload.include_subdirs,
            encrypted_env_mode: false,
        }
    } else {
        crate::footprint_hub::detect_library_config_for_cis(app)
    };

    let dra_dirs: Vec<String> = config
        .dra_dirs
        .iter()
        .map(|dir| dir.trim().to_string())
        .filter(|dir| !dir.is_empty())
        .collect();
    let psm_dirs: Vec<String> = config
        .psm_dirs
        .iter()
        .map(|dir| dir.trim().to_string())
        .filter(|dir| !dir.is_empty())
        .collect();
    if dra_dirs.is_empty() && psm_dirs.is_empty() {
        return LocalFootprintLibrary {
            configured: false,
            entries: Vec::new(),
            warnings,
        };
    }
    if dir_count(&dra_dirs) == 0 && dir_count(&psm_dirs) == 0 {
        warnings.push("本地封装库目录不存在或不可访问，无法校验已有封装。".to_string());
        return LocalFootprintLibrary {
            configured: false,
            entries: Vec::new(),
            warnings,
        };
    }

    match crate::footprint_hub::scan_library_for_cis(app, &config) {
        Ok(found) => {
            let entries = found
                .into_iter()
                .map(|item| {
                    let name_key = normalize_key(&item.name);
                    LocalFootprintEntry {
                        name: item.name,
                        name_key,
                        dra_path: item.dra_path,
                        psm_path: item.psm_path,
                        pin_count: (item.pin_count > 0).then_some(item.pin_count),
                        indexed: item.indexed,
                    }
                })
                .collect();
            LocalFootprintLibrary {
                configured: true,
                entries,
                warnings,
            }
        }
        Err(err) => {
            warnings.push(format!(
                "读取本地封装库索引失败，无法校验已有封装：{}",
                err.message
            ));
            LocalFootprintLibrary {
                configured: false,
                entries: Vec::new(),
                warnings,
            }
        }
    }
}

impl LocalFootprintLibrary {
    #[cfg(test)]
    pub fn entries_for_tests(entries: Vec<LocalFootprintEntry>) -> Self {
        Self {
            configured: true,
            entries,
            warnings: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, pin_count: Option<usize>) -> LocalFootprintEntry {
        LocalFootprintEntry {
            name: name.to_string(),
            name_key: normalize_key(name),
            dra_path: Some(format!(r"C:\pcb\dra\{name}.dra")),
            psm_path: Some(format!(r"C:\pcb\psm\{name}.psm")),
            pin_count,
            indexed: pin_count.is_some(),
        }
    }

    #[test]
    fn exact_name_is_reused_without_geometry_requirement() {
        let library = LocalFootprintLibrary::entries_for_tests(vec![entry("SOD-123", None)]);
        let matched = match_footprint(&library, "SOD-123", "SOD-123", "C1", None);
        assert_eq!(matched.status, STATUS_REUSED_EXACT);
        assert_eq!(matched.selected_name.as_deref(), Some("SOD-123"));
        assert_eq!(matched.candidates[0].match_kind, "exact");
    }

    #[test]
    fn alias_requires_pin_confirmation_or_confirmed_pin_match() {
        let library = LocalFootprintLibrary::entries_for_tests(vec![entry("SOD123", None)]);
        let pending = match_footprint(&library, "SOD-123", "SOD-123", "C1", Some(2));
        assert_eq!(pending.status, STATUS_NEEDS_CONFIRMATION);
        assert_eq!(pending.candidates[0].name, "SOD123");
        assert_eq!(pending.selected_name.as_deref(), Some("SOD-123"));

        let confirmed_library =
            LocalFootprintLibrary::entries_for_tests(vec![entry("SOIC8", Some(8))]);
        let confirmed = match_footprint(&confirmed_library, "SOP-8", "SOP-8", "C2", Some(8));
        assert_eq!(confirmed.status, STATUS_REUSED_ALIAS);
        assert_eq!(confirmed.selected_name.as_deref(), Some("SOIC8"));
        assert!(confirmed.candidates[0].geometry_confirmed);
    }

    #[test]
    fn exact_name_with_wrong_pin_count_gets_distinct_new_name() {
        let library = LocalFootprintLibrary::entries_for_tests(vec![entry("SOT-23", Some(5))]);
        let conflict = match_footprint(&library, "SOT-23", "SOT-23", "C3", Some(3));
        assert_eq!(conflict.status, STATUS_NAME_CONFLICT);
        assert_eq!(conflict.selected_name.as_deref(), Some("SOT-23_3P"));
        assert_ne!(conflict.selected_name.as_deref(), Some("SOT-23"));
        assert!(conflict.message.contains("禁止覆盖"));
    }

    #[test]
    fn multiple_alias_candidates_need_confirmation_and_unconfigured_is_explicit() {
        let library = LocalFootprintLibrary::entries_for_tests(vec![
            entry("SOD123", Some(2)),
            entry("SOD-123", Some(2)),
        ]);
        let matched = match_footprint(&library, "SOD-123", "SOD-123", "C4", Some(2));
        // Exact match wins even when an alias candidate also exists.
        assert_eq!(matched.status, STATUS_REUSED_EXACT);

        let multi = LocalFootprintLibrary::entries_for_tests(vec![
            entry("SOIC8", Some(8)),
            entry("SOP8", Some(8)),
        ]);
        let ambiguous = match_footprint(&multi, "SOP-8", "SOP-8", "C5", Some(8));
        assert_eq!(ambiguous.status, STATUS_NEEDS_CONFIRMATION);
        assert_eq!(ambiguous.candidates.len(), 2);

        let unconfigured = match_footprint(
            &LocalFootprintLibrary::default(),
            "SOD-123",
            "SOD-123",
            "C6",
            None,
        );
        assert_eq!(unconfigured.status, STATUS_NOT_CONFIGURED);
        assert!(unconfigured.message.contains("未配置本地封装库"));
    }

    #[test]
    fn normalizes_case_dash_underscore_and_metric_parentheses() {
        assert_eq!(normalize_key(" SOD_123 "), "sod123");
        assert_eq!(normalize_key("Sot-23"), "sot23");
        let library = LocalFootprintLibrary::entries_for_tests(vec![entry("0603", Some(2))]);
        let matched = match_footprint(
            &library,
            "0603 (1608 Metric)",
            "0603",
            "C7",
            Some(2),
        );
        assert_eq!(matched.status, STATUS_REUSED_ALIAS);
        assert_eq!(matched.selected_name.as_deref(), Some("0603"));
    }

    #[test]
    fn parses_pin_count_text_from_channel_attributes() {
        assert_eq!(parse_pin_count_text("4P"), Some(4));
        assert_eq!(parse_pin_count_text("16"), Some(16));
        assert_eq!(parse_pin_count_text("Number of Pins: 8"), Some(8));
        assert_eq!(parse_pin_count_text("1x4P"), Some(4));
        assert_eq!(parse_pin_count_text("2X5"), Some(5));
        assert_eq!(parse_pin_count_text("0P"), None);
        assert_eq!(parse_pin_count_text("-"), None);
    }
}
