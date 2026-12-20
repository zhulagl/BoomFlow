//! Constraint Manager structured templates: storage, board context, preview and apply.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::Deserializer, de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::AppHandle;
use uuid::Uuid;

use crate::{
    bridge,
    error::{CommandError, CommandResult},
    portable,
    util::{parse_skill_json_ok, parse_skill_json_result, run_blocking_command, string_field},
};

const TEMPLATE_SCHEMA_VERSION: u32 = 1;
const CM_SKILL_TOOL: &str = "constraint_manager";
const MAX_TEMPLATE_NAME_CHARS: usize = 80;
const MAX_IMPORT_BYTES: usize = 4_000_000;
const SNAPSHOT_FILE_NAME: &str = "last_snapshot.json";

fn default_schema_version() -> u32 {
    TEMPLATE_SCHEMA_VERSION
}

fn lenient_integer_value(value: &Value) -> Option<i64> {
    match value {
        Value::Number(number) => number
            .as_i64()
            .or_else(|| number.as_u64().and_then(|item| i64::try_from(item).ok()))
            .or_else(|| {
                number
                    .as_f64()
                    .filter(|item| item.is_finite() && item.fract() == 0.0)
                    .map(|item| item.round() as i64)
            }),
        Value::String(text) => {
            let trimmed = text.trim();
            trimmed.parse::<i64>().ok().or_else(|| {
                trimmed
                    .parse::<f64>()
                    .ok()
                    .filter(|item| item.is_finite() && item.fract() == 0.0)
                    .map(|item| item.round() as i64)
            })
        }
        _ => None,
    }
}

fn deserialize_lenient_i64<'de, D>(deserializer: D) -> Result<i64, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    lenient_integer_value(&value)
        .ok_or_else(|| serde::de::Error::custom("expected an integer or integer-formatted number"))
}

fn deserialize_lenient_usize<'de, D>(deserializer: D) -> Result<usize, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    let parsed = lenient_integer_value(&value)
        .and_then(|item| usize::try_from(item).ok())
        .ok_or_else(|| {
            serde::de::Error::custom("expected a non-negative integer or integer-formatted number")
        })?;
    Ok(parsed)
}

fn default_source() -> String {
    "custom".to_string()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn upper_trim(value: &str) -> String {
    value.trim().to_ascii_uppercase()
}

fn eq_ci(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

// ── Data model ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmConstraintValue {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmLayerConstraints {
    pub layer: String,
    pub values: Vec<CmConstraintValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmPhysicalCset {
    pub name: String,
    pub layers: Vec<CmLayerConstraints>,
    pub vias: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmSpacingCset {
    pub name: String,
    pub layers: Vec<CmLayerConstraints>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmElectricalCset {
    pub name: String,
    pub values: Vec<CmConstraintValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmNetClass {
    pub name: String,
    pub domains: Vec<String>,
    pub member_patterns: Vec<String>,
    pub physical_cset: String,
    pub spacing_cset: String,
    pub electrical_cset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmClassClassRule {
    pub class1: String,
    pub class2: String,
    pub spacing_cset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmDiffPairAutoRule {
    pub prefix: String,
    pub pos_suffix: String,
    pub neg_suffix: String,
    pub physical_cset: String,
    pub spacing_cset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmDiffPairExplicit {
    pub name: String,
    pub pos_net: String,
    pub neg_net: String,
    pub physical_cset: String,
    pub spacing_cset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CmTemplate {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub source_design: String,
    #[serde(default)]
    pub net_classes: Vec<CmNetClass>,
    #[serde(default)]
    pub physical_csets: Vec<CmPhysicalCset>,
    #[serde(default)]
    pub spacing_csets: Vec<CmSpacingCset>,
    #[serde(default)]
    pub electrical_csets: Vec<CmElectricalCset>,
    #[serde(default)]
    pub class_class_rules: Vec<CmClassClassRule>,
    #[serde(default)]
    pub diff_pair_auto: Vec<CmDiffPairAutoRule>,
    #[serde(default)]
    pub diff_pair_explicit: Vec<CmDiffPairExplicit>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CmTemplateSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: String,
    pub source_design: String,
    pub net_class_count: usize,
    pub physical_cset_count: usize,
    pub spacing_cset_count: usize,
    pub electrical_cset_count: usize,
    pub class_class_count: usize,
    pub diff_pair_auto_count: usize,
    pub diff_pair_explicit_count: usize,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateIndex {
    schema_version: u32,
    templates: Vec<CmTemplateSummary>,
}

// ── Validation / normalization ───────────────────────────────────────────

fn template_invalid(detail: impl Into<String>) -> CommandError {
    CommandError::new(
        "CM_TEMPLATE_INVALID",
        "Constraint Manager template is invalid.",
        detail.into(),
    )
}

fn preflight_error(detail: impl Into<String>) -> CommandError {
    CommandError::new(
        "CM_PREFLIGHT_BLOCKED",
        "Constraint Manager preflight found blocking issues.",
        detail.into(),
    )
}

fn valid_object_name(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    !chars.is_empty()
        && chars.len() <= 64
        && chars
            .iter()
            .all(|ch| ch.is_ascii_alphanumeric() || *ch == '_' || *ch == '-')
}

fn valid_pattern(value: &str) -> bool {
    let len = value.chars().count();
    len > 0
        && len <= 160
        && value.is_ascii()
        && !value.chars().any(|ch| ch.is_control())
}

fn valid_net_name(value: &str) -> bool {
    let len = value.chars().count();
    len > 0
        && len <= 160
        && value.is_ascii()
        && !value.chars().any(|ch| ch.is_control())
}

fn valid_skill_number(value: &str) -> bool {
    let text = value.trim();
    if text.is_empty() {
        return false;
    }
    let bytes = text.as_bytes();
    let mut index = 0usize;
    if bytes[index] == b'+' || bytes[index] == b'-' {
        index += 1;
    }
    let digits_start = index;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        index += 1;
    }
    if index == digits_start {
        return false;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        let fraction_start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == fraction_start {
            return false;
        }
    }
    if index < bytes.len() && (bytes[index] == b'e' || bytes[index] == b'E') {
        index += 1;
        if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
            index += 1;
        }
        let exponent_start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == exponent_start {
            return false;
        }
    }
    if index != bytes.len() {
        return false;
    }
    text.parse::<f64>().map(|number| number.is_finite()).unwrap_or(false)
}

fn normalize_domains(domains: &mut Vec<String>) -> CommandResult<()> {
    let mut cleaned: Vec<String> = Vec::new();
    for domain in domains.iter() {
        let trimmed = domain.trim();
        if trimmed.is_empty() {
            continue;
        }
        let lower = trimmed.to_ascii_lowercase();
        let canonical = match lower.as_str() {
            "physical" => "physical",
            "spacing" => "spacing",
            "electrical" => "electrical",
            _ => {
                return Err(template_invalid(format!(
                    "Unknown constraint domain '{}'; expected physical, spacing or electrical.",
                    trimmed
                )));
            }
        };
        if !cleaned.iter().any(|item| item == canonical) {
            cleaned.push(canonical.to_string());
        }
    }
    let order = ["physical", "spacing", "electrical"];
    cleaned.sort_by_key(|item| {
        order
            .iter()
            .position(|entry| entry == item)
            .unwrap_or(order.len())
    });
    *domains = cleaned;
    Ok(())
}

fn normalize_constraint_values(values: Vec<CmConstraintValue>) -> Vec<CmConstraintValue> {
    values
        .into_iter()
        .map(|item| CmConstraintValue {
            name: item.name.trim().to_string(),
            value: item.value.trim().to_string(),
        })
        .filter(|item| !item.name.is_empty() || !item.value.is_empty())
        .collect()
}

fn normalize_layers(layers: Vec<CmLayerConstraints>) -> Vec<CmLayerConstraints> {
    layers
        .into_iter()
        .map(|layer| CmLayerConstraints {
            layer: layer.layer.trim().to_string(),
            values: normalize_constraint_values(layer.values),
        })
        .filter(|layer| !layer.layer.is_empty() || !layer.values.is_empty())
        .collect()
}

fn validate_cset_name(name: &str, kind: &str) -> CommandResult<()> {
    if !valid_object_name(name) {
        return Err(template_invalid(format!(
            "{kind} name '{name}' must be 1-64 ASCII letters, digits, '_' or '-'."
        )));
    }
    if name.eq_ignore_ascii_case("DEFAULT") {
        return Err(template_invalid(format!(
            "{kind} name must not be DEFAULT; v1 templates never modify the DEFAULT CSet."
        )));
    }
    Ok(())
}

fn validate_constraint_list(
    values: &[CmConstraintValue],
    context: &str,
    require_numeric: bool,
    seen: &mut HashSet<String>,
) -> CommandResult<()> {
    for item in values {
        if item.name.is_empty() {
            return Err(template_invalid(format!(
                "{context}: constraint name must not be empty."
            )));
        }
        if item.name.chars().count() > 128 || !item.name.is_ascii() {
            return Err(template_invalid(format!(
                "{context}: constraint name '{}' must be 1-128 ASCII characters.",
                item.name
            )));
        }
        if item.name.eq_ignore_ascii_case("vias") {
            return Err(template_invalid(format!(
                "{context}: constraint 'vias' is layer-independent; configure vias through the physical CSet vias list."
            )));
        }
        let key = item.name.to_ascii_uppercase();
        if !seen.insert(key) {
            return Err(template_invalid(format!(
                "{context}: duplicate constraint '{}'.",
                item.name
            )));
        }
        if item.value.is_empty() {
            return Err(template_invalid(format!(
                "{context}: constraint '{}' has an empty value.",
                item.name
            )));
        }
        if item.value.chars().count() > 256 || !item.value.is_ascii() {
            return Err(template_invalid(format!(
                "{context}: value for '{}' must be at most 256 ASCII characters.",
                item.name
            )));
        }
        if require_numeric {
            let numeric = valid_skill_number(&item.value);
            let boolean = matches!(
                item.value.to_ascii_lowercase().as_str(),
                "true" | "false" | "t" | "nil"
            );
            if !numeric && !boolean {
                return Err(template_invalid(format!(
                    "{context}: constraint '{}' expects a finite numeric or boolean value (got '{}').",
                    item.name, item.value
                )));
            }
        }
    }
    Ok(())
}

fn validate_layers(
    layers: &[CmLayerConstraints],
    kind: &str,
    require_numeric: bool,
    require_any: bool,
) -> CommandResult<()> {
    if require_any && layers.is_empty() {
        return Err(template_invalid(format!(
            "{kind}: at least one layer constraint entry is required."
        )));
    }
    let mut seen_layers: HashSet<String> = HashSet::new();
    for layer in layers {
        if layer.layer.is_empty() || layer.layer.chars().count() > 128 || !layer.layer.is_ascii() {
            return Err(template_invalid(format!(
                "{kind}: layer name '{}' must be 1-128 ASCII characters.",
                layer.layer
            )));
        }
        if !seen_layers.insert(layer.layer.to_ascii_uppercase()) {
            return Err(template_invalid(format!(
                "{kind}: duplicate layer '{}'.",
                layer.layer
            )));
        }
        if layer.values.is_empty() {
            return Err(template_invalid(format!(
                "{kind}: layer '{}' has no constraint values.",
                layer.layer
            )));
        }
        let mut seen = HashSet::new();
        validate_constraint_list(
            &layer.values,
            &format!("{kind} layer '{}'", layer.layer),
            require_numeric,
            &mut seen,
        )?;
    }
    Ok(())
}

pub fn normalize_validate_template(template: &mut CmTemplate) -> CommandResult<()> {
    if template.schema_version != TEMPLATE_SCHEMA_VERSION {
        return Err(template_invalid(format!(
            "Unsupported schemaVersion {}; only schemaVersion {} is supported.",
            template.schema_version, TEMPLATE_SCHEMA_VERSION
        )));
    }
    template.name = template.name.trim().to_string();
    template.description = template.description.trim().to_string();
    template.source = template.source.trim().to_string();
    template.source_design = template.source_design.trim().to_string();
    if template.name.is_empty() {
        return Err(template_invalid("Template name is required."));
    }
    if template.name.chars().count() > MAX_TEMPLATE_NAME_CHARS {
        return Err(template_invalid(format!(
            "Template name must be at most {MAX_TEMPLATE_NAME_CHARS} characters."
        )));
    }
    if template.description.chars().count() > 2000 {
        return Err(template_invalid("Template description is too long."));
    }
    if template.name.chars().any(|ch| ch.is_control())
        || template.description.chars().any(|ch| ch.is_control())
    {
        return Err(template_invalid("Template text contains control characters."));
    }

    let mut phys_names: HashSet<String> = HashSet::new();
    if template.physical_csets.len() > 200 {
        return Err(template_invalid("Too many physical CSets."));
    }
    for cset in template.physical_csets.iter_mut() {
        cset.name = upper_trim(&cset.name);
        validate_cset_name(&cset.name, "Physical CSet")?;
        if !phys_names.insert(cset.name.clone()) {
            return Err(template_invalid(format!(
                "Duplicate Physical CSet '{}'.",
                cset.name
            )));
        }
        cset.layers = normalize_layers(std::mem::take(&mut cset.layers));
        validate_layers(&cset.layers, &format!("Physical CSet '{}'", cset.name), true, false)?;
        cset.vias = std::mem::take(&mut cset.vias)
            .into_iter()
            .map(|via| upper_trim(&via))
            .filter(|via| !via.is_empty())
            .fold(Vec::new(), |mut acc, via| {
                if !acc.iter().any(|item| item == &via) {
                    acc.push(via);
                }
                acc
            });
        if cset.vias.len() > 200 {
            return Err(template_invalid(format!(
                "Physical CSet '{}' has too many vias.",
                cset.name
            )));
        }
        for via in &cset.vias {
            if !valid_pattern(via) {
                return Err(template_invalid(format!(
                    "Physical CSet '{}': via name '{}' is invalid.",
                    cset.name, via
                )));
            }
        }
        if cset.layers.is_empty() && cset.vias.is_empty() {
            return Err(template_invalid(format!(
                "Physical CSet '{}' needs layer values or vias.",
                cset.name
            )));
        }
    }

    let mut spacing_names: HashSet<String> = HashSet::new();
    if template.spacing_csets.len() > 200 {
        return Err(template_invalid("Too many spacing CSets."));
    }
    for cset in template.spacing_csets.iter_mut() {
        cset.name = upper_trim(&cset.name);
        validate_cset_name(&cset.name, "Spacing CSet")?;
        if !spacing_names.insert(cset.name.clone()) {
            return Err(template_invalid(format!(
                "Duplicate Spacing CSet '{}'.",
                cset.name
            )));
        }
        cset.layers = normalize_layers(std::mem::take(&mut cset.layers));
        validate_layers(&cset.layers, &format!("Spacing CSet '{}'", cset.name), true, true)?;
    }

    let mut elec_names: HashSet<String> = HashSet::new();
    if template.electrical_csets.len() > 200 {
        return Err(template_invalid("Too many electrical CSets."));
    }
    for cset in template.electrical_csets.iter_mut() {
        cset.name = upper_trim(&cset.name);
        validate_cset_name(&cset.name, "Electrical CSet")?;
        if !elec_names.insert(cset.name.clone()) {
            return Err(template_invalid(format!(
                "Duplicate Electrical CSet '{}'.",
                cset.name
            )));
        }
        cset.values = normalize_constraint_values(std::mem::take(&mut cset.values));
        if cset.values.is_empty() {
            return Err(template_invalid(format!(
                "Electrical CSet '{}' must define at least one constraint value.",
                cset.name
            )));
        }
        let mut seen = HashSet::new();
        validate_constraint_list(
            &cset.values,
            &format!("Electrical CSet '{}'", cset.name),
            false,
            &mut seen,
        )?;
    }

    let mut nc_names: HashSet<String> = HashSet::new();
    if template.net_classes.len() > 200 {
        return Err(template_invalid("Too many NetClasses."));
    }
    for class in template.net_classes.iter_mut() {
        class.name = upper_trim(&class.name);
        if !valid_object_name(&class.name) {
            return Err(template_invalid(format!(
                "NetClass name '{}' is invalid.",
                class.name
            )));
        }
        if !nc_names.insert(class.name.clone()) {
            return Err(template_invalid(format!(
                "Duplicate NetClass '{}'.",
                class.name
            )));
        }
        normalize_domains(&mut class.domains)?;
        if class.domains.is_empty() {
            return Err(template_invalid(format!(
                "NetClass '{}' must select at least one domain (physical/spacing/electrical).",
                class.name
            )));
        }
        class.physical_cset = upper_trim(&class.physical_cset);
        class.spacing_cset = upper_trim(&class.spacing_cset);
        class.electrical_cset = upper_trim(&class.electrical_cset);
        for (label, value) in [
            ("Physical CSet", &class.physical_cset),
            ("Spacing CSet", &class.spacing_cset),
            ("Electrical CSet", &class.electrical_cset),
        ] {
            if !value.is_empty() && !valid_object_name(value) {
                return Err(template_invalid(format!(
                    "NetClass '{}': {label} reference '{}' is invalid.",
                    class.name, value
                )));
            }
            if value.eq_ignore_ascii_case("DEFAULT") {
                return Err(template_invalid(format!(
                    "NetClass '{}': {label} must not reference DEFAULT.",
                    class.name
                )));
            }
        }
        if class.member_patterns.len() > 300 {
            return Err(template_invalid(format!(
                "NetClass '{}' has too many member patterns.",
                class.name
            )));
        }
        let mut patterns: Vec<String> = Vec::new();
        for pattern in class.member_patterns.iter() {
            let trimmed = pattern.trim().to_string();
            if !valid_pattern(&trimmed) {
                return Err(template_invalid(format!(
                    "NetClass '{}': member pattern '{pattern}' is invalid.",
                    class.name
                )));
            }
            if !patterns
                .iter()
                .any(|item| item.eq_ignore_ascii_case(&trimmed))
            {
                patterns.push(trimmed);
            }
        }
        class.member_patterns = patterns;
    }
    if template.net_classes.iter().any(|class| {
        class.physical_cset.eq_ignore_ascii_case("DEFAULT")
            || class.spacing_cset.eq_ignore_ascii_case("DEFAULT")
            || class.electrical_cset.eq_ignore_ascii_case("DEFAULT")
    }) {
        return Err(template_invalid(
            "NetClass references must not use the DEFAULT CSet.",
        ));
    }
    if template.class_class_rules.len() > 500 {
        return Err(template_invalid("Too many Class-Class rules."));
    }
    let mut cc_keys: HashSet<String> = HashSet::new();
    for rule in template.class_class_rules.iter_mut() {
        rule.class1 = upper_trim(&rule.class1);
        rule.class2 = upper_trim(&rule.class2);
        rule.spacing_cset = upper_trim(&rule.spacing_cset);
        if !valid_object_name(&rule.class1) || !valid_object_name(&rule.class2) {
            return Err(template_invalid(format!(
                "Class-Class rule '{} <-> {}' has an invalid NetClass name.",
                rule.class1, rule.class2
            )));
        }
        if rule.class1 == rule.class2 {
            return Err(template_invalid(format!(
                "Class-Class rule '{} <-> {}' must reference two different NetClasses.",
                rule.class1, rule.class2
            )));
        }
        if !valid_object_name(&rule.spacing_cset) || rule.spacing_cset == "DEFAULT" {
            return Err(template_invalid(format!(
                "Class-Class '{} <-> {}' requires a valid non-DEFAULT spacing CSet.",
                rule.class1, rule.class2
            )));
        }
        let (a, b) = if rule.class1 < rule.class2 {
            (&rule.class1, &rule.class2)
        } else {
            (&rule.class2, &rule.class1)
        };
        let key = format!("{a}|{b}");
        if !cc_keys.insert(key) {
            return Err(template_invalid(format!(
                "Duplicate Class-Class rule for '{} <-> {}'.",
                rule.class1, rule.class2
            )));
        }
    }

    if template.diff_pair_auto.len() > 300 {
        return Err(template_invalid("Too many automatic differential pair rules."));
    }
    let mut auto_keys: HashSet<String> = HashSet::new();
    for rule in template.diff_pair_auto.iter_mut() {
        rule.prefix = rule.prefix.trim().to_string();
        rule.pos_suffix = rule.pos_suffix.trim().to_string();
        rule.neg_suffix = rule.neg_suffix.trim().to_string();
        rule.physical_cset = upper_trim(&rule.physical_cset);
        rule.spacing_cset = upper_trim(&rule.spacing_cset);
        if rule.prefix.chars().count() > 80
            || !rule.prefix.is_ascii()
            || rule.prefix.chars().any(|ch| ch.is_control())
        {
            return Err(template_invalid(
                "Differential pair auto prefix is invalid or too long.",
            ));
        }
        for (label, suffix) in [("positive", &rule.pos_suffix), ("negative", &rule.neg_suffix)] {
            if !valid_pattern(suffix) {
                return Err(template_invalid(format!(
                    "Differential pair auto rule: {label} suffix is required."
                )));
            }
        }
        if rule.pos_suffix.eq_ignore_ascii_case(&rule.neg_suffix) {
            return Err(template_invalid(format!(
                "Differential pair auto rule '{}': positive and negative suffixes must differ.",
                rule.pos_suffix
            )));
        }
        for (label, value) in [
            ("Physical CSet", &rule.physical_cset),
            ("Spacing CSet", &rule.spacing_cset),
        ] {
            if !value.is_empty() && (!valid_object_name(value) || value == "DEFAULT") {
                return Err(template_invalid(format!(
                    "Differential pair auto rule: {label} reference '{}' is invalid.",
                    value
                )));
            }
        }
        let key = format!(
            "{}|{}|{}",
            rule.prefix.to_ascii_uppercase(),
            rule.pos_suffix.to_ascii_uppercase(),
            rule.neg_suffix.to_ascii_uppercase()
        );
        if !auto_keys.insert(key) {
            return Err(template_invalid(format!(
                "Duplicate differential pair auto rule for prefix '{}', suffixes '{}'/'{}'.",
                rule.prefix, rule.pos_suffix, rule.neg_suffix
            )));
        }
    }

    if template.diff_pair_explicit.len() > 500 {
        return Err(template_invalid("Too many explicit differential pairs."));
    }
    let mut explicit_names: HashSet<String> = HashSet::new();
    for rule in template.diff_pair_explicit.iter_mut() {
        rule.name = upper_trim(&rule.name);
        rule.pos_net = rule.pos_net.trim().to_string();
        rule.neg_net = rule.neg_net.trim().to_string();
        rule.physical_cset = upper_trim(&rule.physical_cset);
        rule.spacing_cset = upper_trim(&rule.spacing_cset);
        if !valid_object_name(&rule.name) {
            return Err(template_invalid(format!(
                "Differential pair name '{}' is invalid.",
                rule.name
            )));
        }
        if !explicit_names.insert(rule.name.clone()) {
            return Err(template_invalid(format!(
                "Duplicate differential pair '{}'.",
                rule.name
            )));
        }
        if !valid_net_name(&rule.pos_net) || !valid_net_name(&rule.neg_net) {
            return Err(template_invalid(format!(
                "Differential pair '{}': positive and negative nets are required.",
                rule.name
            )));
        }
        if rule.pos_net.eq_ignore_ascii_case(&rule.neg_net) {
            return Err(template_invalid(format!(
                "Differential pair '{}': positive and negative nets must differ.",
                rule.name
            )));
        }
        for (label, value) in [
            ("Physical CSet", &rule.physical_cset),
            ("Spacing CSet", &rule.spacing_cset),
        ] {
            if !value.is_empty() && (!valid_object_name(value) || value == "DEFAULT") {
                return Err(template_invalid(format!(
                    "Differential pair '{}': {label} reference '{}' is invalid.",
                    rule.name, value
                )));
            }
        }
    }
    Ok(())
}

// ── Template storage ─────────────────────────────────────────────────────

fn template_dir(app: &AppHandle) -> CommandResult<PathBuf> {
    Ok(portable::app_data_dir(app)?
        .join("templates")
        .join("cm"))
}

fn index_path(dir: &Path) -> PathBuf {
    dir.join("index.json")
}

fn template_file_path(dir: &Path, id: &str) -> PathBuf {
    dir.join(format!("{id}.json"))
}

fn snapshot_path(dir: &Path) -> PathBuf {
    dir.join(SNAPSHOT_FILE_NAME)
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
            "CM_TEMPLATE_ID_INVALID",
            "Constraint Manager template id is invalid.",
            id.to_string(),
        ))
    }
}

fn write_bytes_atomic_with_backup(path: &Path, bytes: &[u8]) -> CommandResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            CommandError::new(
                "CM_DIR_CREATE_FAILED",
                "Failed to create the Constraint Manager template directory.",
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
            "CM_TEMPLATE_WRITE_FAILED",
            "Failed to write the Constraint Manager template file.",
            format!("{}: {error}", tmp_path.display()),
        )
    })?;
    let had_existing = path.exists();
    if had_existing {
        let bak = backup_path(path);
        if let Err(error) = fs::rename(path, &bak) {
            let _ = fs::remove_file(&tmp_path);
            return Err(CommandError::new(
                "CM_BACKUP_FAILED",
                "Failed to back up the previous Constraint Manager template file.",
                format!("{}: {error}", bak.display()),
            ));
        }
    }
    if let Err(error) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        if had_existing {
            let _ = fs::rename(backup_path(path), path);
        }
        return Err(CommandError::new(
            "CM_TEMPLATE_WRITE_FAILED",
            "Failed to finalize the Constraint Manager template file.",
            format!("{}: {error}", path.display()),
        ));
    }
    Ok(())
}

fn restore_missing_templates(dir: &Path, index: &TemplateIndex) -> bool {
    let mut restored = false;
    for summary in &index.templates {
        let path = template_file_path(dir, &summary.id);
        if path.is_file() {
            continue;
        }
        let bak = backup_path(&path);
        if bak.is_file() && fs::rename(&bak, &path).is_ok() {
            restored = true;
        }
    }
    restored
}

fn write_json_file<T: Serialize>(path: &Path, value: &T) -> CommandResult<()> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| {
        CommandError::new(
            "CM_SERIALIZE_FAILED",
            "Failed to serialize Constraint Manager data.",
            error.to_string(),
        )
    })?;
    bytes.push(b'\n');
    write_bytes_atomic_with_backup(path, &bytes)
}

fn read_json_file<T: DeserializeOwned>(path: &Path) -> CommandResult<T> {
    let bytes = fs::read(path).map_err(|error| {
        CommandError::new(
            "CM_READ_FAILED",
            "Failed to read a Constraint Manager file.",
            format!("{}: {error}", path.display()),
        )
    })?;
    serde_json::from_slice(&bytes).map_err(|error| {
        CommandError::new(
            "CM_PARSE_FAILED",
            "Failed to parse a Constraint Manager file.",
            format!("{}: {error}", path.display()),
        )
    })
}

fn summary_of(template: &CmTemplate) -> CmTemplateSummary {
    CmTemplateSummary {
        id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        source: template.source.clone(),
        source_design: template.source_design.clone(),
        net_class_count: template.net_classes.len(),
        physical_cset_count: template.physical_csets.len(),
        spacing_cset_count: template.spacing_csets.len(),
        electrical_cset_count: template.electrical_csets.len(),
        class_class_count: template.class_class_rules.len(),
        diff_pair_auto_count: template.diff_pair_auto.len(),
        diff_pair_explicit_count: template.diff_pair_explicit.len(),
        updated_at: template.updated_at,
    }
}

fn sort_summaries(summaries: &mut [CmTemplateSummary]) {
    summaries.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn read_template_file(path: &Path, expected_id: &str) -> CommandResult<CmTemplate> {
    let mut template: CmTemplate = read_json_file(path)?;
    if template.id.is_empty() {
        template.id = expected_id.to_string();
    }
    if template.id != expected_id {
        return Err(CommandError::new(
            "CM_TEMPLATE_ID_MISMATCH",
            "Constraint Manager template file id does not match its file name.",
            format!("{} contains id '{}'", path.display(), template.id),
        ));
    }
    normalize_validate_template(&mut template)?;
    Ok(template)
}

fn validate_index(index: &mut TemplateIndex) -> CommandResult<()> {
    if index.schema_version != TEMPLATE_SCHEMA_VERSION {
        return Err(CommandError::new(
            "CM_INDEX_VERSION_UNSUPPORTED",
            "Constraint Manager template index uses an unsupported schema version.",
            format!(
                "Found schemaVersion {}, expected {}.",
                index.schema_version, TEMPLATE_SCHEMA_VERSION
            ),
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
            "CM_DIR_READ_FAILED",
            "Failed to read the Constraint Manager template directory.",
            format!("{}: {error}", dir.display()),
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            CommandError::new(
                "CM_DIR_READ_FAILED",
                "Failed to read the Constraint Manager template directory.",
                error.to_string(),
            )
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path.file_name().and_then(OsStr::to_str);
        if name == Some("index.json") || name == Some(SNAPSHOT_FILE_NAME) {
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
        restore_missing_templates(dir, &index);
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

fn list_templates_in(dir: &Path) -> CommandResult<Vec<CmTemplateSummary>> {
    let mut index = load_index(dir)?;
    if index
        .templates
        .iter()
        .any(|summary| !template_file_path(dir, &summary.id).is_file())
    {
        index = rebuild_index(dir)?;
    }
    sort_summaries(&mut index.templates);
    Ok(index.templates)
}

fn get_template_in(dir: &Path, id: &str) -> CommandResult<CmTemplate> {
    validate_template_id(id)?;
    let path = template_file_path(dir, id);
    if !path.is_file() {
        return Err(CommandError::new(
            "CM_TEMPLATE_NOT_FOUND",
            "Constraint Manager template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    read_template_file(&path, id)
}

fn save_template_in(dir: &Path, mut template: CmTemplate) -> CommandResult<CmTemplate> {
    let existing = if template.id.is_empty() {
        None
    } else {
        validate_template_id(&template.id)?;
        let path = template_file_path(dir, &template.id);
        if path.is_file() {
            Some(read_template_file(&path, &template.id)?)
        } else {
            return Err(CommandError::new(
                "CM_TEMPLATE_NOT_FOUND",
                "Constraint Manager template not found.",
                format!("No template with id '{}'.", template.id),
            ));
        }
    };
    let now = now_ms();
    if template.id.is_empty() {
        template.id = Uuid::new_v4().to_string();
    }
    template.created_at = existing.as_ref().map(|item| item.created_at).unwrap_or(now);
    template.updated_at = now;
    normalize_validate_template(&mut template)?;

    let mut index = load_index(dir)?;
    index.schema_version = TEMPLATE_SCHEMA_VERSION;
    index.templates.retain(|summary| summary.id != template.id);
    index.templates.push(summary_of(&template));
    sort_summaries(&mut index.templates);

    let template_path = template_file_path(dir, &template.id);
    let template_existed = template_path.is_file();
    write_json_file(&template_path, &template)?;
    if let Err(error) = write_json_file(&index_path(dir), &index) {
        if let Some(old) = existing.as_ref() {
            let _ = write_json_file(&template_path, old);
        } else if !template_existed {
            let _ = fs::remove_file(&template_path);
            let _ = fs::remove_file(backup_path(&template_path));
        }
        return Err(error);
    }
    Ok(template)
}

fn delete_template_in(dir: &Path, id: &str) -> CommandResult<()> {
    validate_template_id(id)?;
    let mut index = load_index(dir)?;
    let before = index.templates.len();
    index.templates.retain(|summary| summary.id != id);
    if index.templates.len() == before {
        return Err(CommandError::new(
            "CM_TEMPLATE_NOT_FOUND",
            "Constraint Manager template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    let path = template_file_path(dir, id);
    let staged_path = dir.join(format!(".{id}.{}.deleting.tmp", Uuid::new_v4()));
    let staged = path.is_file();
    if staged {
        fs::rename(&path, &staged_path).map_err(|error| {
            CommandError::new(
                "CM_TEMPLATE_DELETE_FAILED",
                "Failed to stage the Constraint Manager template file for deletion.",
                format!("{}: {error}", path.display()),
            )
        })?;
    }
    if let Err(error) = write_json_file(&index_path(dir), &index) {
        if staged {
            let _ = fs::rename(&staged_path, &path);
        }
        return Err(error);
    }
    if staged {
        let _ = fs::remove_file(&staged_path);
    }
    Ok(())
}

fn parse_imported_template(content: &str, name_override: Option<&str>) -> CommandResult<CmTemplate> {
    if content.len() > MAX_IMPORT_BYTES {
        return Err(CommandError::new(
            "CM_IMPORT_TOO_LARGE",
            "Constraint Manager template JSON is too large.",
            format!("Input is {} bytes; limit is {} bytes.", content.len(), MAX_IMPORT_BYTES),
        ));
    }
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(CommandError::new(
            "CM_IMPORT_EMPTY",
            "Constraint Manager template JSON is empty.",
            String::new(),
        ));
    }
    let value: Value = serde_json::from_str(trimmed).map_err(|error| {
        CommandError::new(
            "CM_IMPORT_PARSE_FAILED",
            "Constraint Manager template JSON is invalid.",
            error.to_string(),
        )
    })?;
    let mut template: CmTemplate = serde_json::from_value(value).map_err(|error| {
        CommandError::new(
            "CM_IMPORT_PARSE_FAILED",
            "Constraint Manager template JSON has an invalid structure.",
            error.to_string(),
        )
    })?;
    template.id.clear();
    template.created_at = 0;
    template.updated_at = 0;
    if let Some(name) = name_override.map(str::trim).filter(|value| !value.is_empty()) {
        template.name = name.to_string();
    }
    normalize_validate_template(&mut template)?;
    Ok(template)
}

// ── Board context ────────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CmCapabilities {
    physical_api: bool,
    spacing_api: bool,
    electrical_api: bool,
    net_class_api: bool,
    class_table_api: bool,
    diff_pair_api: bool,
    cns_map_api: bool,
    high_speed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CmNetClassInfo {
    name: String,
    physical: bool,
    spacing: bool,
    electrical: bool,
    domains: Vec<String>,
    members: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_lenient_usize")]
    non_net_member_count: usize,
    physical_cset: String,
    spacing_cset: String,
    electrical_cset: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CmClassTableInfo {
    class1: String,
    class2: String,
    spacing_cset: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CmDiffPairInfo {
    name: String,
    pos_net: String,
    neg_net: String,
    user_defined: bool,
    physical_cset: String,
    spacing_cset: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CmBoardContext {
    design_name: String,
    design_path: String,
    units: String,
    #[serde(default, deserialize_with = "deserialize_lenient_i64")]
    accuracy: i64,
    read_only: bool,
    design_modified: bool,
    saved: bool,
    file_read_only: bool,
    capabilities: CmCapabilities,
    physical_constraints: Vec<String>,
    spacing_constraints: Vec<String>,
    electrical_constraints: Vec<String>,
    layers: Vec<String>,
    physical_csets: Vec<CmPhysicalCset>,
    spacing_csets: Vec<CmSpacingCset>,
    electrical_csets: Vec<CmElectricalCset>,
    net_classes: Vec<CmNetClassInfo>,
    class_tables: Vec<CmClassTableInfo>,
    diff_pairs: Vec<CmDiffPairInfo>,
    #[serde(default, deserialize_with = "deserialize_lenient_usize")]
    diff_pair_count: usize,
    #[serde(default, deserialize_with = "deserialize_lenient_usize")]
    net_count: usize,
    #[serde(default, deserialize_with = "deserialize_lenient_usize")]
    net_with_props_count: usize,
    #[serde(default, deserialize_with = "deserialize_lenient_usize")]
    ignored_class_table_count: usize,
    locked_domains: Vec<String>,
    locked_physical_csets: Vec<String>,
    locked_spacing_csets: Vec<String>,
    locked_electrical_csets: Vec<String>,
    drc_out_of_date: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CmMatchPatternResult {
    pattern: String,
    #[serde(default, deserialize_with = "deserialize_lenient_usize")]
    count: usize,
    matched_nets: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct CmMatchResponse {
    patterns: Vec<CmMatchPatternResult>,
    #[allow(dead_code)]
    matched_nets: Vec<String>,
    #[allow(dead_code)]
    #[serde(default, deserialize_with = "deserialize_lenient_usize")]
    count: usize,
}

fn execute_skill(
    app: &AppHandle,
    expression: &str,
    command: &str,
    timeout_ms: u64,
) -> CommandResult<Value> {
    let result = bridge::execute_allegro_expression(
        app,
        expression,
        Some(CM_SKILL_TOOL),
        Some(command),
        false,
        timeout_ms,
    )?;
    parse_skill_json_ok(
        &result,
        "CM_RESULT_INVALID",
        "Allegro returned an invalid Constraint Manager response.",
        "CM_COMMAND_FAILED",
        "Constraint Manager command failed in Allegro.",
    )
}

/// Report-mode parse for apply/rollback: `ok:false` with per-item results is a
/// valid report, not a transport failure. Only fatal payloads (no `results`
/// array, or a top-level `error` without results) become command errors.
fn execute_skill_report(
    app: &AppHandle,
    expression: &str,
    command: &str,
    timeout_ms: u64,
) -> CommandResult<Value> {
    let result = bridge::execute_allegro_expression(
        app,
        expression,
        Some(CM_SKILL_TOOL),
        Some(command),
        false,
        timeout_ms,
    )?;
    let parsed = parse_skill_json_result(&result).map_err(|detail| {
        CommandError::new(
            "CM_RESULT_INVALID",
            "Allegro returned an invalid Constraint Manager response.",
            detail,
        )
    })?;
    validate_skill_report_payload(parsed)
}

fn validate_skill_report_payload(parsed: Value) -> CommandResult<Value> {
    let has_results = parsed.get("results").and_then(Value::as_array).is_some();
    if !has_results {
        let message = parsed
            .get("error")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("Constraint Manager command failed in Allegro.")
            .to_string();
        return Err(CommandError::new("CM_COMMAND_FAILED", message.clone(), message));
    }
    Ok(parsed)
}

fn enrich_context(parsed: &mut Value) -> (String, bool, bool) {
    let design_path = parsed
        .get("designPath")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let path_ref = Path::new(&design_path);
    let saved = !design_path.is_empty()
        && path_ref.is_file()
        && path_ref
            .extension()
            .and_then(OsStr::to_str)
            .map(|ext| ext.eq_ignore_ascii_case("brd"))
            .unwrap_or(false);
    let file_read_only = if path_ref.is_file() {
        fs::metadata(path_ref)
            .map(|meta| meta.permissions().readonly())
            .unwrap_or(false)
    } else {
        false
    };
    if let Some(object) = parsed.as_object_mut() {
        object.insert("saved".to_string(), Value::Bool(saved));
        object.insert("fileReadOnly".to_string(), Value::Bool(file_read_only));
    }
    (design_path, saved, file_read_only)
}

fn get_current_internal(app: &AppHandle) -> CommandResult<(Value, CmBoardContext)> {
    let mut value = execute_skill(
        app,
        "boomflow_CM_GetCurrent()",
        "boomflow_CM_GetCurrent",
        30_000,
    )?;
    enrich_context(&mut value);
    let context: CmBoardContext = serde_json::from_value(value.clone()).map_err(|error| {
        CommandError::new(
            "CM_CONTEXT_INVALID",
            "Allegro returned an incomplete Constraint Manager context.",
            error.to_string(),
        )
    })?;
    Ok((value, context))
}

fn collect_preview_patterns(template: &CmTemplate) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |value: &str| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return;
        }
        let key = trimmed.to_ascii_uppercase();
        if !out.iter().any(|item| item.to_ascii_uppercase() == key) {
            out.push(trimmed.to_string());
        }
    };
    for class in &template.net_classes {
        for pattern in &class.member_patterns {
            push(pattern);
        }
    }
    for rule in &template.diff_pair_explicit {
        push(&rule.pos_net);
        push(&rule.neg_net);
    }
    if !template.diff_pair_auto.is_empty() {
        push("*");
    }
    out
}

fn fetch_pattern_matches(
    app: &AppHandle,
    patterns: &[String],
) -> Result<Option<HashMap<String, CmMatchPatternResult>>, String> {
    if patterns.is_empty() {
        return Ok(None);
    }
    for pattern in patterns {
        ensure_skill_ascii("Network pattern", pattern).map_err(|error| {
            let detail = error.detail.trim();
            if detail.is_empty() {
                error.message
            } else {
                format!("{} ({detail})", error.message)
            }
        })?;
    }
    let items: Vec<String> = patterns
        .iter()
        .map(|pattern| skill_string_literal(pattern))
        .collect();
    let expression = format!("boomflow_CM_MatchPatterns((list {}))", items.join(" "));
    let value = execute_skill(app, &expression, "boomflow_CM_MatchPatterns", 20_000)
        .map_err(|error| error.detail.trim().to_string())?;
    let response: CmMatchResponse = serde_json::from_value(value).map_err(|error| {
        format!("Network matcher returned an invalid response: {error}")
    })?;
    let mut map: HashMap<String, CmMatchPatternResult> = HashMap::new();
    for item in response.patterns {
        map.insert(item.pattern.trim().to_ascii_uppercase(), item);
    }
    Ok(Some(map))
}

// ── Preview / planning ───────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
struct CmIssue {
    code: String,
    message: String,
}

impl CmIssue {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct CmFieldChange {
    pub field: String,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
struct CmPatternMatch {
    pattern: String,
    count: usize,
    matched_nets: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CmCsetPlan {
    category: String,
    name: String,
    action: String,
    status: String,
    reason: String,
    fields: Vec<CmFieldChange>,
    warnings: Vec<String>,
    notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CmNetClassPlan {
    category: String,
    name: String,
    action: String,
    status: String,
    reason: String,
    domains: Vec<String>,
    existing_domains: Vec<String>,
    pattern_matches: Vec<CmPatternMatch>,
    matched_nets: Vec<String>,
    matched_count: usize,
    member_sync: bool,
    physical_cset: String,
    spacing_cset: String,
    electrical_cset: String,
    fields: Vec<CmFieldChange>,
    added_nets: Vec<String>,
    moved_nets: Vec<String>,
    removed_nets: Vec<String>,
    warnings: Vec<String>,
    notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CmClassClassPlan {
    category: String,
    name: String,
    class1: String,
    class2: String,
    spacing_cset: String,
    action: String,
    status: String,
    reason: String,
    fields: Vec<CmFieldChange>,
    warnings: Vec<String>,
    notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
struct CmDiffPairMatch {
    name: String,
    pos_net: String,
    neg_net: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CmDiffPairAutoPlan {
    category: String,
    name: String,
    prefix: String,
    pos_suffix: String,
    neg_suffix: String,
    physical_cset: String,
    spacing_cset: String,
    matched_pairs: Vec<CmDiffPairMatch>,
    matched_count: usize,
    action: String,
    status: String,
    reason: String,
    fields: Vec<CmFieldChange>,
    warnings: Vec<String>,
    notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CmDiffPairExplicitPlan {
    category: String,
    name: String,
    pos_net: String,
    neg_net: String,
    physical_cset: String,
    spacing_cset: String,
    action: String,
    status: String,
    reason: String,
    fields: Vec<CmFieldChange>,
    warnings: Vec<String>,
    notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CmPreviewSummary {
    total_items: usize,
    physical_csets: usize,
    spacing_csets: usize,
    electrical_csets: usize,
    net_classes: usize,
    class_classes: usize,
    diff_pair_auto: usize,
    diff_pair_explicit: usize,
    planned: usize,
    reused: usize,
    skipped: usize,
    conflicts: usize,
    warnings: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct CmPreview {
    ok: bool,
    template_id: String,
    template_name: String,
    design_name: String,
    design_path: String,
    units: String,
    accuracy: i64,
    read_only: bool,
    file_read_only: bool,
    saved: bool,
    design_modified: bool,
    drc_out_of_date: bool,
    backup_dir: String,
    blockers: Vec<CmIssue>,
    warnings: Vec<String>,
    notes: Vec<String>,
    physical_csets: Vec<CmCsetPlan>,
    spacing_csets: Vec<CmCsetPlan>,
    electrical_csets: Vec<CmCsetPlan>,
    net_classes: Vec<CmNetClassPlan>,
    class_classes: Vec<CmClassClassPlan>,
    diff_pair_auto: Vec<CmDiffPairAutoPlan>,
    diff_pair_explicit: Vec<CmDiffPairExplicitPlan>,
    summary: CmPreviewSummary,
}

#[derive(Debug, Clone, Default)]
struct CmApplyLists {
    physical: Vec<CmPhysicalCset>,
    spacing: Vec<CmSpacingCset>,
    electrical: Vec<CmElectricalCset>,
    net_classes: Vec<CmNetClassApplyItem>,
    class_classes: Vec<CmClassClassRule>,
    diff_pair_auto: Vec<CmDiffPairAutoRule>,
    diff_pair_explicit: Vec<CmDiffPairExplicit>,
}

#[derive(Debug, Clone, Default)]
struct CmNetClassApplyItem {
    name: String,
    domains: Vec<String>,
    physical_cset: String,
    spacing_cset: String,
    electrical_cset: String,
    matched_nets: Vec<String>,
    member_sync: bool,
}

struct CmPlanBuild {
    preview: CmPreview,
    apply: CmApplyLists,
}

fn cm_values_equal(a: &str, b: &str) -> bool {
    cm_values_equal_depth(a, b, 0)
}

fn canonical_bool_alias(text: &str) -> Option<&'static str> {
    match text.trim().to_ascii_lowercase().as_str() {
        "t" | "true" => Some("true"),
        "nil" | "false" => Some("false"),
        _ => None,
    }
}

fn normalized_unit_key(unit: &str) -> String {
    let lower = unit.trim().to_ascii_lowercase();
    match lower.as_str() {
        "mils" => "mil".to_string(),
        "inches" => "inch".to_string(),
        "microns" => "micron".to_string(),
        "ohms" => "ohm".to_string(),
        "meters" => "meter".to_string(),
        _ => lower,
    }
}

fn length_unit_factor(unit: &str) -> Option<f64> {
    match unit.trim().to_ascii_lowercase().as_str() {
        "mil" => Some(0.0000254),
        "mm" => Some(0.001),
        "micron" | "um" => Some(0.000001),
        "inch" | "in" => Some(0.0254),
        "cm" => Some(0.01),
        "meter" | "m" => Some(1.0),
        _ => None,
    }
}

fn parse_leading_scalar(value: &str) -> Option<(f64, &str)> {
    let text = value.trim();
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut index = 0usize;
    if index < len && (bytes[index] == b'+' || bytes[index] == b'-') {
        index += 1;
    }
    let int_start = index;
    while index < len && bytes[index].is_ascii_digit() {
        index += 1;
    }
    let has_int = index > int_start;
    let mut has_frac = false;
    if index < len && bytes[index] == b'.' {
        let dot_index = index;
        index += 1;
        let frac_start = index;
        while index < len && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index > frac_start {
            has_frac = true;
        } else {
            index = dot_index;
        }
    }
    if !has_int && !has_frac {
        return None;
    }
    if index < len && (bytes[index] == b'e' || bytes[index] == b'E') {
        let save_index = index;
        index += 1;
        if index < len && (bytes[index] == b'+' || bytes[index] == b'-') {
            index += 1;
        }
        let exp_start = index;
        while index < len && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == exp_start {
            index = save_index;
        }
    }
    let number = text[..index].parse::<f64>().ok()?;
    if !number.is_finite() {
        return None;
    }
    Some((number, text[index..].trim()))
}

fn scalar_parts_equal(a: &str, b: &str) -> bool {
    let ta = a.trim();
    let tb = b.trim();
    if ta.eq_ignore_ascii_case(tb) {
        return true;
    }
    if let (Some(ba), Some(bb)) = (canonical_bool_alias(ta), canonical_bool_alias(tb)) {
        return ba == bb;
    }
    let (na, ua) = match parse_leading_scalar(ta) {
        Some(parts) => parts,
        None => return false,
    };
    let (nb, ub) = match parse_leading_scalar(tb) {
        Some(parts) => parts,
        None => return false,
    };
    let key_a = normalized_unit_key(ua);
    let key_b = normalized_unit_key(ub);
    if key_a == key_b {
        return (na - nb).abs() < 0.0001000001;
    }
    match (length_unit_factor(&key_a), length_unit_factor(&key_b)) {
        (Some(fa), Some(fb)) => {
            let ma = na * fa;
            let mb = nb * fb;
            let scale = ma.abs().max(mb.abs()).max(0.000000000001);
            (ma - mb).abs() <= 0.0001 * scale
        }
        _ => false,
    }
}

fn cm_values_equal_depth(a: &str, b: &str, depth: usize) -> bool {
    let ta = a.trim();
    let tb = b.trim();
    if ta.eq_ignore_ascii_case(tb) {
        return true;
    }
    if scalar_parts_equal(ta, tb) {
        return true;
    }
    if depth < 3 && ta.contains(':') && tb.contains(':') {
        let pa: Vec<&str> = ta.split(':').map(str::trim).collect();
        let pb: Vec<&str> = tb.split(':').map(str::trim).collect();
        return pa.len() == pb.len()
            && pa
                .iter()
                .zip(pb.iter())
                .all(|(left, right)| cm_values_equal_depth(left, right, depth + 1));
    }
    false
}

fn layer_values_map(cset: Option<&CmPhysicalCset>, layer_name: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(cset) = cset {
        if let Some(layer) = cset
            .layers
            .iter()
            .find(|layer| eq_ci(&layer.layer, layer_name))
        {
            for item in &layer.values {
                map.insert(upper_trim(&item.name), item.value.trim().to_string());
            }
        }
    }
    map
}

fn spacing_layer_values_map(
    cset: Option<&CmSpacingCset>,
    layer_name: &str,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(cset) = cset {
        if let Some(layer) = cset
            .layers
            .iter()
            .find(|layer| eq_ci(&layer.layer, layer_name))
        {
            for item in &layer.values {
                map.insert(upper_trim(&item.name), item.value.trim().to_string());
            }
        }
    }
    map
}

fn electrical_values_map(cset: Option<&CmElectricalCset>) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Some(cset) = cset {
        for item in &cset.values {
            map.insert(upper_trim(&item.name), item.value.trim().to_string());
        }
    }
    map
}

fn domain_locked(context: &CmBoardContext, domain: &str) -> bool {
    context
        .locked_domains
        .iter()
        .any(|item| item.eq_ignore_ascii_case(domain))
}

fn cset_locked(list: &[String], name: &str) -> bool {
    list.iter().any(|item| eq_ci(item, name))
}

fn list_contains_ci(list: &[String], value: &str) -> bool {
    list.iter().any(|item| eq_ci(item, value))
}

fn unsupported_constraint_names(template: &CmLayerConstraints, runtime: &[String]) -> Vec<String> {
    if runtime.is_empty() {
        return Vec::new();
    }
    let runtime_upper: HashSet<String> = runtime.iter().map(|item| upper_trim(item)).collect();
    let mut out = Vec::new();
    for item in &template.values {
        let key = upper_trim(&item.name);
        if !runtime_upper.contains(&key) {
            out.push(item.name.clone());
        }
    }
    out
}

fn electrical_supported(name: &str, runtime: &[String]) -> bool {
    if runtime.is_empty() {
        return true;
    }
    let target = upper_trim(name);
    for item in runtime {
        let upper = upper_trim(item);
        if upper == target {
            return true;
        }
        if (target == "IMPEDANCE_RULE" || target == "IMPEDANCE")
            && (upper == "IMPEDANCE" || upper == "IMPEDANCE_RULE")
        {
            return true;
        }
    }
    false
}

fn electrical_name_key(name: &str) -> String {
    let upper = upper_trim(name);
    if upper == "IMPEDANCE" || upper == "IMPEDANCE_RULE" {
        "IMPEDANCE_RULE".to_string()
    } else {
        upper
    }
}

fn append_unlisted_layer_fields(
    fields: &mut Vec<CmFieldChange>,
    existing_map: &HashMap<String, String>,
    template_layer: &CmLayerConstraints,
    default_map: Option<&HashMap<String, String>>,
    zero_fields: &[&str],
) {
    let targets: HashSet<String> = template_layer
        .values
        .iter()
        .map(|value| upper_trim(&value.name))
        .collect();
    let mut names: Vec<&String> = existing_map
        .keys()
        .filter(|key| !targets.contains(*key) && !key.eq_ignore_ascii_case("vias"))
        .collect();
    names.sort();
    for key in names {
        let before = existing_map.get(key).map(String::as_str).unwrap_or("");
        let lower = key.to_ascii_lowercase();
        if zero_fields.iter().any(|field| *field == lower) {
            if !cm_values_equal(before, "0") {
                fields.push(CmFieldChange {
                    field: format!("{}/{}", template_layer.layer, key),
                    before: before.to_string(),
                    after: "0".to_string(),
                });
            }
        } else if let Some(defaults) = default_map {
            if let Some(after) = defaults.get(key) {
                if !cm_values_equal(before, after) {
                    fields.push(CmFieldChange {
                        field: format!("{}/{}", template_layer.layer, key),
                        before: before.to_string(),
                        after: after.clone(),
                    });
                }
            }
        }
    }
}

fn class_table_key(a: &str, b: &str) -> String {
    let ua = upper_trim(a);
    let ub = upper_trim(b);
    if ua < ub {
        format!("{ua}|{ub}")
    } else {
        format!("{ub}|{ua}")
    }
}

fn push_field(fields: &mut Vec<CmFieldChange>, field: &str, before: &str, after: &str) {
    if !cm_values_equal(before, after) {
        fields.push(CmFieldChange {
            field: field.to_string(),
            before: before.to_string(),
            after: after.to_string(),
        });
    }
}

fn cset_layer_exists(context: &CmBoardContext, layer_name: &str) -> bool {
    context.layers.is_empty() || list_contains_ci(&context.layers, layer_name)
}

fn plan_physical_csets(
    template: &CmTemplate,
    context: &CmBoardContext,
) -> (Vec<CmCsetPlan>, Vec<String>) {
    let mut plans = Vec::new();
    let mut warnings = Vec::new();
    if !template.physical_csets.is_empty() && context.physical_constraints.is_empty() {
        warnings.push(
            "Runtime physical constraint symbols were unavailable; constraint names are validated by Allegro during apply."
                .to_string(),
        );
    }
    for item in &template.physical_csets {
        let existing = context
            .physical_csets
            .iter()
            .find(|cset| eq_ci(&cset.name, &item.name));
        let mut fields = Vec::new();
        let mut item_warnings = Vec::new();
        let mut item_notes = Vec::new();
        let mut action = if existing.is_some() { "update" } else { "create" }.to_string();
        let mut status = "planned".to_string();
        let mut reason = String::new();

        for layer in &item.layers {
            let current = layer_values_map(existing, &layer.layer);
            for value in &layer.values {
                let before = current
                    .get(&upper_trim(&value.name))
                    .cloned()
                    .unwrap_or_default();
                if existing.is_none() || !cm_values_equal(&before, &value.value) {
                    fields.push(CmFieldChange {
                        field: format!("{}/{}", layer.layer, value.name),
                        before,
                        after: value.value.clone(),
                    });
                }
            }
        }
        if let Some(existing_cset) = existing {
            let default_cset = context
                .physical_csets
                .iter()
                .find(|cset| eq_ci(&cset.name, "DEFAULT"));
            for layer in &item.layers {
                let current = layer_values_map(Some(existing_cset), &layer.layer);
                let defaults = default_cset.map(|cset| layer_values_map(Some(cset), &layer.layer));
                append_unlisted_layer_fields(
                    &mut fields,
                    &current,
                    layer,
                    defaults.as_ref(),
                    &["width_max", "dp_neck_gap", "dp_primary_gap", "necklength_max"],
                );
            }
        }
        let before_vias: Vec<String> = existing
            .map(|cset| cset.vias.iter().map(|via| upper_trim(via)).collect())
            .unwrap_or_default();
        let after_vias: Vec<String> = item.vias.iter().map(|via| upper_trim(via)).collect();
        let before_via_set: HashSet<String> = before_vias.iter().cloned().collect();
        let after_via_set: HashSet<String> = after_vias.iter().cloned().collect();
        if existing.is_none() || before_via_set != after_via_set {
            fields.push(CmFieldChange {
                field: "vias".to_string(),
                before: if before_vias.is_empty() {
                    "(none)".to_string()
                } else {
                    before_vias.join(", ")
                },
                after: if after_vias.is_empty() {
                    "(none)".to_string()
                } else {
                    after_vias.join(", ")
                },
            });
        }

        if domain_locked(context, "physical")
            || cset_locked(&context.locked_physical_csets, &item.name)
        {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = format!(
                "Physical constraint domain or CSet '{}' is locked.",
                item.name
            );
        } else {
            let missing_layers: Vec<String> = item
                .layers
                .iter()
                .filter(|layer| !cset_layer_exists(context, &layer.layer))
                .map(|layer| layer.layer.clone())
                .collect();
            if !missing_layers.is_empty() {
                action = "skip".to_string();
                status = "conflict".to_string();
                reason = format!(
                    "Layer(s) {} do not exist on the active design.",
                    missing_layers.join(", ")
                );
            } else {
                for layer in &item.layers {
                    let unsupported = unsupported_constraint_names(layer, &context.physical_constraints);
                    if !unsupported.is_empty() {
                        item_warnings.push(format!(
                            "Layer '{}': unsupported physical constraint name(s): {}.",
                            layer.layer,
                            unsupported.join(", ")
                        ));
                    }
                }
                if item_warnings.iter().any(|entry| entry.contains("unsupported physical")) {
                    action = "skip".to_string();
                    status = "conflict".to_string();
                    reason = "Template contains physical constraint names not recognized by this Allegro runtime."
                        .to_string();
                }
            }
        }
        if status == "planned" && existing.is_some() {
            if fields.is_empty() {
                action = "reuse".to_string();
                status = "reuse".to_string();
                item_notes.push(
                    "Existing Physical CSet already matches the template values and vias.".to_string(),
                );
            } else {
                item_notes.push(
                    "Existing CSet is updated in place; unlisted constraints on template layers are reset/cleared where Allegro allows."
                        .to_string(),
                );
            }
        }
        plans.push(CmCsetPlan {
            category: "physical_cset".to_string(),
            name: item.name.clone(),
            action,
            status,
            reason,
            fields,
            warnings: item_warnings,
            notes: item_notes,
        });
    }
    (plans, warnings)
}

fn plan_spacing_csets(
    template: &CmTemplate,
    context: &CmBoardContext,
) -> (Vec<CmCsetPlan>, Vec<String>) {
    let mut plans = Vec::new();
    let mut warnings = Vec::new();
    if !template.spacing_csets.is_empty() && context.spacing_constraints.is_empty() {
        warnings.push(
            "Runtime spacing constraint symbols were unavailable; constraint names are validated by Allegro during apply."
                .to_string(),
        );
    }
    for item in &template.spacing_csets {
        let existing = context
            .spacing_csets
            .iter()
            .find(|cset| eq_ci(&cset.name, &item.name));
        let mut fields = Vec::new();
        let mut item_warnings = Vec::new();
        let mut item_notes = Vec::new();
        let mut action = if existing.is_some() { "update" } else { "create" }.to_string();
        let mut status = "planned".to_string();
        let mut reason = String::new();

        for layer in &item.layers {
            let current = spacing_layer_values_map(existing, &layer.layer);
            for value in &layer.values {
                let before = current
                    .get(&upper_trim(&value.name))
                    .cloned()
                    .unwrap_or_default();
                if existing.is_none() || !cm_values_equal(&before, &value.value) {
                    fields.push(CmFieldChange {
                        field: format!("{}/{}", layer.layer, value.name),
                        before,
                        after: value.value.clone(),
                    });
                }
            }
        }
        if let Some(existing_cset) = existing {
            let default_cset = context
                .spacing_csets
                .iter()
                .find(|cset| eq_ci(&cset.name, "DEFAULT"));
            for layer in &item.layers {
                let current = spacing_layer_values_map(Some(existing_cset), &layer.layer);
                let defaults =
                    default_cset.map(|cset| spacing_layer_values_map(Some(cset), &layer.layer));
                append_unlisted_layer_fields(&mut fields, &current, layer, defaults.as_ref(), &[]);
            }
        }
        if domain_locked(context, "spacing")
            || cset_locked(&context.locked_spacing_csets, &item.name)
        {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = format!(
                "Spacing constraint domain or CSet '{}' is locked.",
                item.name
            );
        } else {
            let missing_layers: Vec<String> = item
                .layers
                .iter()
                .filter(|layer| !cset_layer_exists(context, &layer.layer))
                .map(|layer| layer.layer.clone())
                .collect();
            if !missing_layers.is_empty() {
                action = "skip".to_string();
                status = "conflict".to_string();
                reason = format!(
                    "Layer(s) {} do not exist on the active design.",
                    missing_layers.join(", ")
                );
            } else {
                for layer in &item.layers {
                    let unsupported = unsupported_constraint_names(layer, &context.spacing_constraints);
                    if !unsupported.is_empty() {
                        item_warnings.push(format!(
                            "Layer '{}': unsupported spacing constraint name(s): {}.",
                            layer.layer,
                            unsupported.join(", ")
                        ));
                    }
                }
                if item_warnings.iter().any(|entry| entry.contains("unsupported spacing")) {
                    action = "skip".to_string();
                    status = "conflict".to_string();
                    reason = "Template contains spacing constraint names not recognized by this Allegro runtime."
                        .to_string();
                }
            }
        }
        if status == "planned" && existing.is_some() {
            if fields.is_empty() {
                action = "reuse".to_string();
                status = "reuse".to_string();
                item_notes.push(
                    "Existing Spacing CSet already matches the template values.".to_string(),
                );
            } else {
                item_notes.push(
                    "Existing CSet is updated in place; unlisted constraints on template layers are reset to DEFAULT where possible."
                        .to_string(),
                );
            }
        }
        plans.push(CmCsetPlan {
            category: "spacing_cset".to_string(),
            name: item.name.clone(),
            action,
            status,
            reason,
            fields,
            warnings: item_warnings,
            notes: item_notes,
        });
    }
    (plans, warnings)
}

fn plan_electrical_csets(
    template: &CmTemplate,
    context: &CmBoardContext,
) -> (Vec<CmCsetPlan>, Vec<String>) {
    let mut plans = Vec::new();
    let mut warnings = Vec::new();
    if !template.electrical_csets.is_empty() && context.electrical_constraints.is_empty() {
        warnings.push(
            "Runtime electrical constraint symbols were unavailable; constraint names are validated by Allegro during apply."
                .to_string(),
        );
    }
    for item in &template.electrical_csets {
        let existing = context
            .electrical_csets
            .iter()
            .find(|cset| eq_ci(&cset.name, &item.name));
        let current = electrical_values_map(existing);
        let mut fields = Vec::new();
        let mut item_warnings = Vec::new();
        let mut action = if existing.is_some() { "update" } else { "create" }.to_string();
        let mut status = "planned".to_string();
        let mut reason = String::new();
        let mut unsupported = Vec::new();
        for value in &item.values {
            let before = current
                .get(&upper_trim(&value.name))
                .cloned()
                .unwrap_or_default();
            if existing.is_none() || !cm_values_equal(&before, &value.value) {
                fields.push(CmFieldChange {
                    field: value.name.clone(),
                    before,
                    after: value.value.clone(),
                });
            }
            if !electrical_supported(&value.name, &context.electrical_constraints) {
                unsupported.push(value.name.clone());
            }
        }
        if existing.is_some() {
            let targets: HashSet<String> = item
                .values
                .iter()
                .map(|value| electrical_name_key(&value.name))
                .collect();
            let mut unlisted: Vec<&String> = current
                .keys()
                .filter(|key| !targets.contains(&electrical_name_key(key)))
                .collect();
            unlisted.sort();
            for key in unlisted {
                let before = current.get(key).map(String::as_str).unwrap_or("");
                if !before.trim().is_empty() {
                    fields.push(CmFieldChange {
                        field: key.clone(),
                        before: before.to_string(),
                        after: String::new(),
                    });
                }
            }
        }
        if !unsupported.is_empty() {
            item_warnings.push(format!(
                "Unsupported electrical constraint name(s): {}.",
                unsupported.join(", ")
            ));
        }
        if domain_locked(context, "electrical")
            || cset_locked(&context.locked_electrical_csets, &item.name)
        {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = format!(
                "Electrical constraint domain or CSet '{}' is locked.",
                item.name
            );
        } else if !unsupported.is_empty() {
            action = "skip".to_string();
            status = "conflict".to_string();
            reason = "Template contains electrical constraint names not recognized by this Allegro runtime."
                .to_string();
        }
        let mut notes = Vec::new();
        if status == "planned" && existing.is_some() {
            if fields.is_empty() {
                action = "reuse".to_string();
                status = "reuse".to_string();
                notes.push(
                    "Existing Electrical CSet already matches the template values.".to_string(),
                );
            } else {
                notes.push(
                    "Existing ECSet is updated in place; constraints not listed in the template are cleared."
                        .to_string(),
                );
            }
        }
        plans.push(CmCsetPlan {
            category: "electrical_cset".to_string(),
            name: item.name.clone(),
            action,
            status,
            reason,
            fields,
            warnings: item_warnings,
            notes,
        });
    }
    (plans, warnings)
}

fn available_names_from_plans(
    existing: &[String],
    plans: &[CmCsetPlan],
) -> HashSet<String> {
    let mut set: HashSet<String> = existing.iter().map(|name| upper_trim(name)).collect();
    for plan in plans {
        if plan.status == "planned" || plan.status == "reuse" {
            set.insert(upper_trim(&plan.name));
        }
    }
    set
}

fn existing_cset_names<'a, I>(items: I) -> Vec<String>
where
    I: Iterator<Item = &'a str>,
{
    items.map(upper_trim).filter(|name| !name.is_empty()).collect()
}

fn plan_net_classes(
    template: &CmTemplate,
    context: &CmBoardContext,
    matches: Option<&HashMap<String, CmMatchPatternResult>>,
    match_error: Option<&str>,
    phys_available: &HashSet<String>,
    spacing_available: &HashSet<String>,
    elec_available: &HashSet<String>,
) -> (Vec<CmNetClassPlan>, Vec<String>) {
    let mut plans = Vec::new();
    let mut warnings = Vec::new();
    let known_net_names: Option<HashSet<String>> = matches.map(|map| {
        map.values()
            .flat_map(|item| item.matched_nets.iter())
            .map(|name| upper_trim(name))
            .collect()
    });
    let template_matched: Vec<HashSet<String>> = template
        .net_classes
        .iter()
        .map(|class| {
            let mut set = HashSet::new();
            if let Some(map) = matches {
                for pattern in &class.member_patterns {
                    if let Some(result) = map.get(&upper_trim(pattern)) {
                        for net in &result.matched_nets {
                            set.insert(upper_trim(net));
                        }
                    }
                }
            }
            set
        })
        .collect();
    let template_domains: Vec<Vec<String>> = template
        .net_classes
        .iter()
        .map(|class| {
            let mut domains = class.domains.clone();
            let _ = normalize_domains(&mut domains);
            domains
        })
        .collect();
    let _ = &known_net_names;
    for (class_index, class) in template.net_classes.iter().enumerate() {
        let existing = context
            .net_classes
            .iter()
            .find(|item| eq_ci(&item.name, &class.name));
        let existing_domains: Vec<String> = existing
            .map(|info| {
                let mut domains = info.domains.clone();
                let _ = normalize_domains(&mut domains);
                domains
            })
            .unwrap_or_default();
        let mut domains = class.domains.clone();
        let _ = normalize_domains(&mut domains);

        let mut pattern_matches = Vec::new();
        let mut matched_nets: Vec<String> = Vec::new();
        let mut matched_seen: HashSet<String> = HashSet::new();
        let mut item_warnings = Vec::new();
        let mut item_notes = Vec::new();
        for pattern in &class.member_patterns {
            let key = upper_trim(pattern);
            let result = matches.and_then(|map| map.get(&key));
            let nets: Vec<String> = result
                .map(|item| item.matched_nets.clone())
                .unwrap_or_default();
            let count = result.map(|item| item.count).unwrap_or(nets.len());
            if matches.is_some() && count == 0 {
                item_warnings.push(format!("Pattern '{pattern}' matched no networks."));
            }
            for net in &nets {
                let net_key = upper_trim(net);
                if matched_seen.insert(net_key) {
                    matched_nets.push(net.clone());
                }
            }
            pattern_matches.push(CmPatternMatch {
                pattern: pattern.clone(),
                count,
                matched_nets: nets,
            });
        }
        if let Some(error) = match_error {
            item_warnings.push(format!("Network match preview was unavailable: {error}"));
        }
        let mut member_sync = !class.member_patterns.is_empty() && !matched_nets.is_empty();
        if class.member_patterns.is_empty() {
            item_notes.push("No member patterns defined; member synchronization is skipped.".to_string());
        } else if match_error.is_none() && matched_nets.is_empty() {
            item_warnings.push(
                "No networks matched the member patterns; member synchronization is skipped."
                    .to_string(),
            );
        }
        if let Some(known) = known_net_names.as_ref() {
            let _ = known;
        }
        if matches.is_some() && !matched_nets.is_empty() {
            for (other_index, other_class) in template.net_classes.iter().enumerate() {
                if other_index == class_index {
                    continue;
                }
                let shares_domain = template_domains[class_index]
                    .iter()
                    .any(|domain| template_domains[other_index].contains(domain));
                if !shares_domain {
                    continue;
                }
                let overlap: Vec<String> = matched_nets
                    .iter()
                    .filter(|net| template_matched[other_index].contains(&upper_trim(net)))
                    .cloned()
                    .collect();
                if overlap.is_empty() {
                    continue;
                }
                let shown = overlap
                    .iter()
                    .take(10)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                let extra = overlap.len().saturating_sub(10);
                let suffix = if extra > 0 {
                    format!(" (+{extra} more)")
                } else {
                    String::new()
                };
                item_warnings.push(format!(
                    "Network(s) {shown}{suffix} are also matched by NetClass '{}' in the same constraint domain; apply order determines final membership.",
                    other_class.name
                ));
            }
        }

        let mut added_nets = Vec::new();
        let mut moved_nets = Vec::new();
        let mut removed_nets = Vec::new();
        if member_sync {
            let target_upper: HashSet<String> =
                matched_nets.iter().map(|net| upper_trim(net)).collect();
            let existing_upper: HashSet<String> = existing
                .map(|info| info.members.iter().map(|member| upper_trim(member)).collect())
                .unwrap_or_default();
            if let Some(info) = existing {
                for member in &info.members {
                    if !target_upper.contains(&upper_trim(member)) {
                        removed_nets.push(member.clone());
                    }
                }
            }
            for net in &matched_nets {
                let net_key = upper_trim(net);
                if existing_upper.contains(&net_key) {
                    continue;
                }
                let mut other_class_found = false;
                for other in &context.net_classes {
                    if eq_ci(&other.name, &class.name) {
                        continue;
                    }
                    let shares_domain = other
                        .domains
                        .iter()
                        .map(|domain| domain.to_ascii_lowercase())
                        .any(|domain| domains.iter().any(|item| item == &domain));
                    if shares_domain
                        && other.members.iter().any(|member| upper_trim(member) == net_key)
                    {
                        other_class_found = true;
                        break;
                    }
                }
                if other_class_found {
                    moved_nets.push(net.clone());
                } else {
                    added_nets.push(net.clone());
                }
            }
        } else {
            member_sync = false;
        }

        let mut fields = Vec::new();
        let resolved_phys = class.physical_cset.clone();
        let resolved_spacing = class.spacing_cset.clone();
        let resolved_elec = class.electrical_cset.clone();
        if existing.is_none() {
            fields.push(CmFieldChange {
                field: "domains".to_string(),
                before: String::new(),
                after: domains.join(", "),
            });
            if !resolved_phys.is_empty() {
                fields.push(CmFieldChange {
                    field: "PHYSICAL_CONSTRAINT_SET".to_string(),
                    before: String::new(),
                    after: resolved_phys.clone(),
                });
            }
            if !resolved_spacing.is_empty() {
                fields.push(CmFieldChange {
                    field: "SPACING_CONSTRAINT_SET".to_string(),
                    before: String::new(),
                    after: resolved_spacing.clone(),
                });
            }
            if !resolved_elec.is_empty() {
                fields.push(CmFieldChange {
                    field: "ELECTRICAL_CONSTRAINT_SET".to_string(),
                    before: String::new(),
                    after: resolved_elec.clone(),
                });
            }
        } else if let Some(info) = existing {
            push_field(
                &mut fields,
                "PHYSICAL_CONSTRAINT_SET",
                &info.physical_cset,
                &resolved_phys,
            );
            push_field(
                &mut fields,
                "SPACING_CONSTRAINT_SET",
                &info.spacing_cset,
                &resolved_spacing,
            );
            push_field(
                &mut fields,
                "ELECTRICAL_CONSTRAINT_SET",
                &info.electrical_cset,
                &resolved_elec,
            );
        }

        let domain_conflict = existing.is_some() && existing_domains != domains;
        let mut missing_refs = Vec::new();
        if !resolved_phys.is_empty() && !phys_available.contains(&upper_trim(&resolved_phys)) {
            missing_refs.push(format!("Physical CSet '{}'", resolved_phys));
        }
        if !resolved_spacing.is_empty() && !spacing_available.contains(&upper_trim(&resolved_spacing)) {
            missing_refs.push(format!("Spacing CSet '{}'", resolved_spacing));
        }
        if !resolved_elec.is_empty() && !elec_available.contains(&upper_trim(&resolved_elec)) {
            missing_refs.push(format!("Electrical CSet '{}'", resolved_elec));
        }

        let has_changes = existing.is_none()
            || !fields.is_empty()
            || !added_nets.is_empty()
            || !moved_nets.is_empty()
            || !removed_nets.is_empty();
        let mut action = if existing.is_some() { "update" } else { "create" }.to_string();
        let mut status = "planned".to_string();
        let mut reason = String::new();
        let locked = domains.iter().any(|domain| domain_locked(context, domain));
        if domain_conflict {
            action = "skip".to_string();
            status = "conflict".to_string();
            reason = format!(
                "Existing NetClass '{}' domains ({}) differ from template domains ({}); 17.4 cannot change NetClass domains.",
                class.name,
                existing_domains.join(", "),
                domains.join(", ")
            );
        } else if !missing_refs.is_empty() {
            action = "skip".to_string();
            status = "conflict".to_string();
            reason = format!(
                "Referenced {} does not exist in the template or on the active design.",
                missing_refs.join(", ")
            );
        } else if existing.is_some() && !has_changes {
            action = "reuse".to_string();
            status = "reuse".to_string();
            item_notes.push("Existing NetClass already matches domains, CSet references and members.".to_string());
        } else if existing.is_none()
            && !class.member_patterns.is_empty()
            && matched_nets.is_empty()
            && match_error.is_none()
        {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason =
                "No networks matched the member patterns; new NetClass creation was skipped."
                    .to_string();
        } else if locked {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = "One or more requested constraint domains are locked.".to_string();
        }
        if status == "planned" && (!member_sync || match_error.is_some()) {
            member_sync = false;
        } else if status != "planned" {
            member_sync = false;
        }
        if !item_warnings.is_empty() {
            warnings.extend(item_warnings.clone());
        }
        plans.push(CmNetClassPlan {
            category: "netclass".to_string(),
            name: class.name.clone(),
            action,
            status,
            reason,
            domains,
            existing_domains,
            pattern_matches,
            matched_count: matched_nets.len(),
            matched_nets,
            member_sync,
            physical_cset: resolved_phys,
            spacing_cset: resolved_spacing,
            electrical_cset: resolved_elec,
            fields,
            added_nets,
            moved_nets,
            removed_nets,
            warnings: item_warnings,
            notes: item_notes,
        });
    }
    (plans, warnings)
}

fn plan_class_classes(
    template: &CmTemplate,
    context: &CmBoardContext,
    class_available: &HashSet<String>,
    spacing_available: &HashSet<String>,
) -> Vec<CmClassClassPlan> {
    let mut plans = Vec::new();
    for rule in &template.class_class_rules {
        let name = format!("{} <-> {}", rule.class1, rule.class2);
        let mut fields = Vec::new();
        let mut item_warnings = Vec::new();
        let mut item_notes = Vec::new();
        let existing = context.class_tables.iter().find(|entry| {
            class_table_key(&entry.class1, &entry.class2) == class_table_key(&rule.class1, &rule.class2)
        });
        let mut action = if existing.is_some() { "update" } else { "create" }.to_string();
        let mut status = "planned".to_string();
        let mut reason = String::new();
        let before = existing
            .map(|entry| entry.spacing_cset.trim().to_string())
            .unwrap_or_default();
        if existing.is_none() {
            fields.push(CmFieldChange {
                field: "spacing".to_string(),
                before: String::new(),
                after: rule.spacing_cset.clone(),
            });
        } else {
            push_field(&mut fields, "spacing", &before, &rule.spacing_cset);
        }
        if domain_locked(context, "spacing") {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = "Spacing constraint domain is locked.".to_string();
        } else if !class_available.contains(&rule.class1)
            || !class_available.contains(&rule.class2)
        {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = "Referenced NetClass does not exist in the template or on the active design."
                .to_string();
        } else if !spacing_available.contains(&rule.spacing_cset) {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = format!(
                "Spacing CSet '{}' does not exist; Class-Class rule skipped to avoid auto-creating a CSet.",
                rule.spacing_cset
            );
        } else if existing.is_some() && fields.is_empty() {
            action = "reuse".to_string();
            status = "reuse".to_string();
            item_notes.push("Existing Class-Class entry already uses this spacing CSet.".to_string());
        } else if existing.is_some() {
            item_notes.push("Existing Class-Class entry is updated via axlCnsClassTableCreate upsert.".to_string());
        }
        plans.push(CmClassClassPlan {
            category: "class_class".to_string(),
            name,
            class1: rule.class1.clone(),
            class2: rule.class2.clone(),
            spacing_cset: rule.spacing_cset.clone(),
            action,
            status,
            reason,
            fields,
            warnings: std::mem::take(&mut item_warnings),
            notes: item_notes,
        });
    }
    plans
}

fn split_bus_bit(net: &str) -> (&str, &str) {
    if let Some(stripped) = net.strip_suffix('>') {
        if let Some(index) = stripped.rfind('<') {
            let bit = &stripped[index + 1..];
            if !bit.is_empty() && bit.chars().all(|ch| ch.is_ascii_digit()) {
                return (&stripped[..index], bit);
            }
        }
    }
    (net, "")
}

fn strip_suffix_ci<'a>(value: &'a str, suffix: &str) -> Option<&'a str> {
    if suffix.is_empty() || value.len() < suffix.len() || !value.is_char_boundary(value.len() - suffix.len()) {
        return None;
    }
    let (head, tail) = value.split_at(value.len() - suffix.len());
    if tail.eq_ignore_ascii_case(suffix) {
        Some(head)
    } else {
        None
    }
}

fn collect_all_board_nets(
    matches: Option<&HashMap<String, CmMatchPatternResult>>,
) -> Option<Vec<String>> {
    let map = matches?;
    let full = map.get("*")?;
    let mut seen: HashSet<String> = HashSet::new();
    let mut nets: Vec<String> = Vec::new();
    for item in &full.matched_nets {
        let trimmed = item.trim();
        if !trimmed.is_empty() && seen.insert(upper_trim(trimmed)) {
            nets.push(trimmed.to_string());
        }
    }
    nets.sort_by(|a, b| {
        a.to_ascii_uppercase()
            .cmp(&b.to_ascii_uppercase())
            .then_with(|| a.cmp(b))
    });
    Some(nets)
}

fn match_diff_pair_auto_nets(
    nets: &[String],
    prefix: &str,
    pos_suffix: &str,
    neg_suffix: &str,
) -> Vec<CmDiffPairMatch> {
    use std::collections::BTreeMap;

    let mut positive: BTreeMap<String, (String, String)> = BTreeMap::new();
    let mut negative: BTreeMap<String, String> = BTreeMap::new();
    for net in nets {
        let (base, bit) = split_bus_bit(net);
        if let Some(stem) = strip_suffix_ci(base, pos_suffix) {
            let key = format!("{}{}", stem, bit).to_ascii_uppercase();
            positive
                .entry(key)
                .or_insert_with(|| (net.clone(), format!("{}{}", stem, bit)));
        } else if let Some(stem) = strip_suffix_ci(base, neg_suffix) {
            let key = format!("{}{}", stem, bit).to_ascii_uppercase();
            negative.entry(key).or_insert_with(|| net.clone());
        }
    }
    let mut pairs = Vec::new();
    for (key, (pos_net, suffix_stem)) in positive {
        if let Some(neg_net) = negative.get(&key) {
            pairs.push(CmDiffPairMatch {
                name: format!("{prefix}{suffix_stem}"),
                pos_net,
                neg_net: neg_net.clone(),
            });
        }
    }
    pairs
}

fn plan_diff_pair_auto(
    template: &CmTemplate,
    matches: Option<&HashMap<String, CmMatchPatternResult>>,
    phys_available: &HashSet<String>,
    spacing_available: &HashSet<String>,
) -> Vec<CmDiffPairAutoPlan> {
    let board_nets = collect_all_board_nets(matches);
    let mut plans = Vec::new();
    for rule in &template.diff_pair_auto {
        let label = format!("AUTO:{}{}/{}", rule.prefix, rule.pos_suffix, rule.neg_suffix);
        let mut warnings = Vec::new();
        let mut notes = Vec::new();
        let mut phys = rule.physical_cset.clone();
        let mut spacing = rule.spacing_cset.clone();
        if !phys.is_empty() && !phys_available.contains(&upper_trim(&phys)) {
            warnings.push(format!(
                "Physical CSet '{}' does not exist; binding will be skipped.",
                phys
            ));
            phys.clear();
        }
        if !spacing.is_empty() && !spacing_available.contains(&upper_trim(&spacing)) {
            warnings.push(format!(
                "Spacing CSet '{}' does not exist; binding will be skipped.",
                spacing
            ));
            spacing.clear();
        }
        if phys.is_empty() && spacing.is_empty() && (!rule.physical_cset.is_empty() || !rule.spacing_cset.is_empty()) {
            notes.push("All requested CSet bindings were skipped; pairs are still created without CSet references.".to_string());
        }
        let mut matched_pairs = Vec::new();
        let mut matched_count = 0usize;
        let mut action = "bind".to_string();
        let mut status = "planned".to_string();
        let mut reason = String::new();
        if let Some(nets) = board_nets.as_ref() {
            matched_pairs = match_diff_pair_auto_nets(
                nets,
                &rule.prefix,
                &rule.pos_suffix,
                &rule.neg_suffix,
            );
            matched_count = matched_pairs.len();
            if matched_count == 0 {
                action = "skip".to_string();
                status = "skipped".to_string();
                reason = "No networks matched this differential pair auto rule.".to_string();
                warnings.push("No nets matched this differential pair auto rule.".to_string());
            }
        }
        plans.push(CmDiffPairAutoPlan {
            category: "diff_pair_auto".to_string(),
            name: label,
            prefix: rule.prefix.clone(),
            pos_suffix: rule.pos_suffix.clone(),
            neg_suffix: rule.neg_suffix.clone(),
            physical_cset: phys,
            spacing_cset: spacing,
            matched_pairs,
            matched_count,
            action,
            status,
            reason,
            fields: Vec::new(),
            warnings,
            notes,
        });
    }
    plans
}

fn plan_diff_pair_explicit(
    template: &CmTemplate,
    context: &CmBoardContext,
    matches: Option<&HashMap<String, CmMatchPatternResult>>,
    match_error: Option<&str>,
    phys_available: &HashSet<String>,
    spacing_available: &HashSet<String>,
) -> Vec<CmDiffPairExplicitPlan> {
    let mut plans = Vec::new();
    for rule in &template.diff_pair_explicit {
        let existing = context
            .diff_pairs
            .iter()
            .find(|pair| eq_ci(&pair.name, &rule.name));
        let mut fields = Vec::new();
        let mut warnings = Vec::new();
        let mut notes = Vec::new();
        let mut action = if existing.is_some() { "update" } else { "create" }.to_string();
        let mut status = "planned".to_string();
        let mut reason = String::new();
        let mut phys = rule.physical_cset.clone();
        let mut spacing = rule.spacing_cset.clone();
        if !phys.is_empty() && !phys_available.contains(&upper_trim(&phys)) {
            warnings.push(format!(
                "Physical CSet '{}' does not exist; binding will be skipped.",
                phys
            ));
            phys.clear();
        }
        if !spacing.is_empty() && !spacing_available.contains(&upper_trim(&spacing)) {
            warnings.push(format!(
                "Spacing CSet '{}' does not exist; binding will be skipped.",
                spacing
            ));
            spacing.clear();
        }

        let pos_found = matches
            .and_then(|map| map.get(&upper_trim(&rule.pos_net)))
            .map(|item| item.count > 0)
            .unwrap_or(false);
        let neg_found = matches
            .and_then(|map| map.get(&upper_trim(&rule.neg_net)))
            .map(|item| item.count > 0)
            .unwrap_or(false);

        if let Some(error) = match_error {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = format!("Network matcher was unavailable: {error}");
        } else if !pos_found || !neg_found {
            let missing = if !pos_found {
                rule.pos_net.as_str()
            } else {
                rule.neg_net.as_str()
            };
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = format!("Net '{missing}' was not found on the active design.");
        } else if existing.is_some_and(|pair| !pair.user_defined) {
            action = "skip".to_string();
            status = "skipped".to_string();
            reason = format!(
                "Existing differential pair '{}' was not user-defined and cannot be modified.",
                rule.name
            );
        } else {
            if existing.is_none() {
                fields.push(CmFieldChange {
                    field: "posNet".to_string(),
                    before: String::new(),
                    after: rule.pos_net.clone(),
                });
                fields.push(CmFieldChange {
                    field: "negNet".to_string(),
                    before: String::new(),
                    after: rule.neg_net.clone(),
                });
                if !phys.is_empty() {
                    fields.push(CmFieldChange {
                        field: "PHYSICAL_CONSTRAINT_SET".to_string(),
                        before: String::new(),
                        after: phys.clone(),
                    });
                }
                if !spacing.is_empty() {
                    fields.push(CmFieldChange {
                        field: "SPACING_CONSTRAINT_SET".to_string(),
                        before: String::new(),
                        after: spacing.clone(),
                    });
                }
            } else if let Some(pair) = existing {
                push_field(&mut fields, "posNet", &pair.pos_net, &rule.pos_net);
                push_field(&mut fields, "negNet", &pair.neg_net, &rule.neg_net);
                if !phys.is_empty() {
                    push_field(&mut fields, "PHYSICAL_CONSTRAINT_SET", &pair.physical_cset, &phys);
                }
                if !spacing.is_empty() {
                    push_field(&mut fields, "SPACING_CONSTRAINT_SET", &pair.spacing_cset, &spacing);
                }
                if fields.is_empty() {
                    action = "reuse".to_string();
                    status = "reuse".to_string();
                    notes.push("Existing differential pair already matches this rule.".to_string());
                }
            }
        }
        plans.push(CmDiffPairExplicitPlan {
            category: "diff_pair_explicit".to_string(),
            name: rule.name.clone(),
            pos_net: rule.pos_net.clone(),
            neg_net: rule.neg_net.clone(),
            physical_cset: phys,
            spacing_cset: spacing,
            action,
            status,
            reason,
            fields,
            warnings,
            notes,
        });
    }
    plans
}

fn build_plan(
    template: &CmTemplate,
    context: &CmBoardContext,
    matches: Option<&HashMap<String, CmMatchPatternResult>>,
    match_error: Option<&str>,
) -> CmPlanBuild {
    let mut blockers: Vec<CmIssue> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    if context.read_only {
        blockers.push(CmIssue::new(
            "DESIGN_READONLY",
            "The active Allegro design is read-only.",
        ));
    }
    if context.file_read_only {
        blockers.push(CmIssue::new(
            "DESIGN_FILE_READONLY",
            "The active .brd file is read-only on disk.",
        ));
    }
    let design_path = context.design_path.trim();
    let path_ref = Path::new(design_path);
    if !context.saved
        || design_path.is_empty()
        || !path_ref.is_file()
        || !path_ref
            .extension()
            .and_then(OsStr::to_str)
            .map(|ext| ext.eq_ignore_ascii_case("brd"))
            .unwrap_or(false)
    {
        blockers.push(CmIssue::new(
            "DESIGN_NOT_SAVED",
            "Save the design as a .brd file before applying; automatic backup requires a saved design path.",
        ));
    }
    if !template.physical_csets.is_empty()
        || template.net_classes.iter().any(|c| !c.physical_cset.is_empty())
        || template.diff_pair_auto.iter().any(|c| !c.physical_cset.is_empty())
        || template.diff_pair_explicit.iter().any(|c| !c.physical_cset.is_empty())
    {
        if !context.capabilities.physical_api {
            blockers.push(CmIssue::new(
                "PHYSICAL_API_UNAVAILABLE",
                "Allegro Physical constraint API is unavailable.",
            ));
        }
    }
    if !template.spacing_csets.is_empty()
        || !template.class_class_rules.is_empty()
        || template.net_classes.iter().any(|c| !c.spacing_cset.is_empty())
        || template.diff_pair_auto.iter().any(|c| !c.spacing_cset.is_empty())
        || template.diff_pair_explicit.iter().any(|c| !c.spacing_cset.is_empty())
    {
        if !context.capabilities.spacing_api {
            blockers.push(CmIssue::new(
                "SPACING_API_UNAVAILABLE",
                "Allegro Spacing constraint API is unavailable.",
            ));
        }
    }
    if !template.electrical_csets.is_empty()
        || template.net_classes.iter().any(|c| !c.electrical_cset.is_empty())
    {
        if !context.capabilities.electrical_api {
            blockers.push(CmIssue::new(
                "ELECTRICAL_API_UNAVAILABLE",
                "Allegro Electrical constraint (High Speed) API is unavailable.",
            ));
        }
    }
    if !template.net_classes.is_empty() && !context.capabilities.net_class_api {
        blockers.push(CmIssue::new(
            "NETCLASS_API_UNAVAILABLE",
            "Allegro NetClass API is unavailable.",
        ));
    }
    if !template.class_class_rules.is_empty() && !context.capabilities.class_table_api {
        blockers.push(CmIssue::new(
            "CLASS_TABLE_API_UNAVAILABLE",
            "Allegro Class-Class table API is unavailable.",
        ));
    }
    if (!template.diff_pair_auto.is_empty() || !template.diff_pair_explicit.is_empty())
        && !context.capabilities.diff_pair_api
    {
        blockers.push(CmIssue::new(
            "DIFF_PAIR_API_UNAVAILABLE",
            "Allegro differential pair API is unavailable.",
        ));
    }
        if !context.capabilities.high_speed {
            warnings.push(
                "High Speed electrical constraint mode APIs are unavailable; electrical checks may be limited.".to_string(),
            );
        }
    if !context.capabilities.cns_map_api {
        warnings.push(
            "axlCNSMapClear/Update is unavailable; Allegro will apply changes without explicit map refresh."
                .to_string(),
        );
    }
    warnings.push(
        "Constraint overrides on nets, NetClasses or ClassTable entries are not modified or restored by Constraint Manager templates and may still take precedence over applied CSets."
            .to_string(),
    );
    let needs_patterns = !collect_preview_patterns(template).is_empty();
    if needs_patterns && match_error.is_some() {
        blockers.push(CmIssue::new(
            "NETWORK_MATCH_UNAVAILABLE",
            "Network matching failed; cannot resolve NetClass members or explicit diff-pair nets.",
        ));
        if let Some(error) = match_error {
            warnings.push(format!("Network match error: {error}"));
        }
    }

    let (physical_csets, phys_warnings) = plan_physical_csets(template, context);
    let (spacing_csets, spacing_warnings) = plan_spacing_csets(template, context);
    let (electrical_csets, elec_warnings) = plan_electrical_csets(template, context);
    warnings.extend(phys_warnings);
    warnings.extend(spacing_warnings);
    warnings.extend(elec_warnings);

    let existing_phys = existing_cset_names(context.physical_csets.iter().map(|item| item.name.as_str()));
    let existing_spacing = existing_cset_names(context.spacing_csets.iter().map(|item| item.name.as_str()));
    let existing_elec = existing_cset_names(context.electrical_csets.iter().map(|item| item.name.as_str()));
    let phys_available = available_names_from_plans(&existing_phys, &physical_csets);
    let spacing_available = available_names_from_plans(&existing_spacing, &spacing_csets);
    let elec_available = available_names_from_plans(&existing_elec, &electrical_csets);

    let (net_classes, nc_warnings) = plan_net_classes(
        template,
        context,
        matches,
        match_error,
        &phys_available,
        &spacing_available,
        &elec_available,
    );
    warnings.extend(nc_warnings);

    let mut class_available: HashSet<String> = context
        .net_classes
        .iter()
        .map(|item| upper_trim(&item.name))
        .collect();
    for plan in &net_classes {
        if plan.status == "planned" || plan.status == "reuse" {
            class_available.insert(upper_trim(&plan.name));
        }
    }
    let class_classes = plan_class_classes(template, context, &class_available, &spacing_available);
    let diff_pair_auto = plan_diff_pair_auto(template, matches, &phys_available, &spacing_available);
    for plan in &diff_pair_auto {
        warnings.extend(plan.warnings.iter().cloned());
    }
    let diff_pair_explicit = plan_diff_pair_explicit(
        template,
        context,
        matches,
        match_error,
        &phys_available,
        &spacing_available,
    );

    if context.drc_out_of_date {
        notes.push("Design DRC is currently out of date before applying this template.".to_string());
    }
    let backup_dir = if !design_path.is_empty() {
        path_ref
            .parent()
            .map(|parent| parent.join(".boomflow_backup"))
            .map(|path| path.to_string_lossy().to_string())
            .unwrap_or_default()
    } else {
        String::new()
    };

    let mut summary = CmPreviewSummary::default();
    let mut count_plan = |status: &str| {
        if status == "planned" {
            summary.planned += 1;
        } else if status == "reuse" {
            summary.reused += 1;
        } else if status == "skipped" {
            summary.skipped += 1;
        } else if status == "conflict" {
            summary.conflicts += 1;
        }
    };
    summary.physical_csets = physical_csets.len();
    summary.spacing_csets = spacing_csets.len();
    summary.electrical_csets = electrical_csets.len();
    summary.net_classes = net_classes.len();
    summary.class_classes = class_classes.len();
    summary.diff_pair_auto = diff_pair_auto.len();
    summary.diff_pair_explicit = diff_pair_explicit.len();
    for plan in physical_csets
        .iter()
        .chain(spacing_csets.iter())
        .chain(electrical_csets.iter())
    {
        count_plan(&plan.status);
    }
    for plan in &net_classes {
        count_plan(&plan.status);
    }
    for plan in &class_classes {
        count_plan(&plan.status);
    }
    for plan in &diff_pair_auto {
        count_plan(&plan.status);
    }
    for plan in &diff_pair_explicit {
        count_plan(&plan.status);
    }
    summary.total_items = summary.physical_csets
        + summary.spacing_csets
        + summary.electrical_csets
        + summary.net_classes
        + summary.class_classes
        + summary.diff_pair_auto
        + summary.diff_pair_explicit;
    summary.warnings = warnings.len();

    let preview = CmPreview {
        ok: true,
        template_id: template.id.clone(),
        template_name: template.name.clone(),
        design_name: context.design_name.clone(),
        design_path: context.design_path.clone(),
        units: context.units.clone(),
        accuracy: context.accuracy,
        read_only: context.read_only,
        file_read_only: context.file_read_only,
        saved: context.saved,
        design_modified: context.design_modified,
        drc_out_of_date: context.drc_out_of_date,
        backup_dir,
        blockers,
        warnings,
        notes,
        physical_csets,
        spacing_csets,
        electrical_csets,
        net_classes,
        class_classes,
        diff_pair_auto,
        diff_pair_explicit,
        summary,
    };

    let planned_phys: HashSet<String> = preview
        .physical_csets
        .iter()
        .filter(|plan| plan.status == "planned")
        .map(|plan| upper_trim(&plan.name))
        .collect();
    let planned_spacing: HashSet<String> = preview
        .spacing_csets
        .iter()
        .filter(|plan| plan.status == "planned")
        .map(|plan| upper_trim(&plan.name))
        .collect();
    let planned_elec: HashSet<String> = preview
        .electrical_csets
        .iter()
        .filter(|plan| plan.status == "planned")
        .map(|plan| upper_trim(&plan.name))
        .collect();
    let apply = CmApplyLists {
        physical: template
            .physical_csets
            .iter()
            .filter(|item| planned_phys.contains(&upper_trim(&item.name)))
            .cloned()
            .collect(),
        spacing: template
            .spacing_csets
            .iter()
            .filter(|item| planned_spacing.contains(&upper_trim(&item.name)))
            .cloned()
            .collect(),
        electrical: template
            .electrical_csets
            .iter()
            .filter(|item| planned_elec.contains(&upper_trim(&item.name)))
            .cloned()
            .collect(),
        net_classes: preview
            .net_classes
            .iter()
            .filter(|plan| plan.status == "planned")
            .map(|plan| CmNetClassApplyItem {
                name: plan.name.clone(),
                domains: plan.domains.clone(),
                physical_cset: plan.physical_cset.clone(),
                spacing_cset: plan.spacing_cset.clone(),
                electrical_cset: plan.electrical_cset.clone(),
                matched_nets: plan.matched_nets.clone(),
                member_sync: plan.member_sync,
            })
            .collect(),
        class_classes: preview
            .class_classes
            .iter()
            .filter(|plan| plan.status == "planned")
            .map(|plan| CmClassClassRule {
                class1: plan.class1.clone(),
                class2: plan.class2.clone(),
                spacing_cset: plan.spacing_cset.clone(),
            })
            .collect(),
        diff_pair_auto: preview
            .diff_pair_auto
            .iter()
            .filter(|plan| plan.status == "planned")
            .map(|plan| CmDiffPairAutoRule {
                prefix: plan.prefix.clone(),
                pos_suffix: plan.pos_suffix.clone(),
                neg_suffix: plan.neg_suffix.clone(),
                physical_cset: plan.physical_cset.clone(),
                spacing_cset: plan.spacing_cset.clone(),
            })
            .collect(),
        diff_pair_explicit: preview
            .diff_pair_explicit
            .iter()
            .filter(|plan| plan.status == "planned")
            .map(|plan| CmDiffPairExplicit {
                name: plan.name.clone(),
                pos_net: plan.pos_net.clone(),
                neg_net: plan.neg_net.clone(),
                physical_cset: plan.physical_cset.clone(),
                spacing_cset: plan.spacing_cset.clone(),
            })
            .collect(),
    };
    CmPlanBuild { preview, apply }
}

fn apply_has_work(apply: &CmApplyLists) -> bool {
    !apply.physical.is_empty()
        || !apply.spacing.is_empty()
        || !apply.electrical.is_empty()
        || !apply.net_classes.is_empty()
        || !apply.class_classes.is_empty()
        || !apply.diff_pair_auto.is_empty()
        || !apply.diff_pair_explicit.is_empty()
}

// ── SKILL literal builders ───────────────────────────────────────────────

fn ensure_skill_ascii(context: &str, value: &str) -> CommandResult<()> {
    if value.is_ascii() {
        Ok(())
    } else {
        Err(CommandError::new(
            "CM_SKILL_TEXT_UNSUPPORTED",
            "Constraint Manager cannot send non-ASCII text to Allegro SKILL.",
            format!("{context} contains non-ASCII characters: '{}'.", value),
        ))
    }
}

fn validate_apply_text(apply: &CmApplyLists) -> CommandResult<()> {
    for item in &apply.physical {
        ensure_skill_ascii("Physical CSet name", &item.name)?;
        for layer in &item.layers {
            ensure_skill_ascii("Physical CSet layer name", &layer.layer)?;
            for value in &layer.values {
                ensure_skill_ascii("Physical constraint name", &value.name)?;
                ensure_skill_ascii("Physical constraint value", &value.value)?;
            }
        }
        for via in &item.vias {
            ensure_skill_ascii("Physical CSet via name", via)?;
        }
    }
    for item in &apply.spacing {
        ensure_skill_ascii("Spacing CSet name", &item.name)?;
        for layer in &item.layers {
            ensure_skill_ascii("Spacing CSet layer name", &layer.layer)?;
            for value in &layer.values {
                ensure_skill_ascii("Spacing constraint name", &value.name)?;
                ensure_skill_ascii("Spacing constraint value", &value.value)?;
            }
        }
    }
    for item in &apply.electrical {
        ensure_skill_ascii("Electrical CSet name", &item.name)?;
        for value in &item.values {
            ensure_skill_ascii("Electrical constraint name", &value.name)?;
            ensure_skill_ascii("Electrical constraint value", &value.value)?;
        }
    }
    for item in &apply.net_classes {
        ensure_skill_ascii("NetClass name", &item.name)?;
        ensure_skill_ascii("NetClass Physical CSet", &item.physical_cset)?;
        ensure_skill_ascii("NetClass Spacing CSet", &item.spacing_cset)?;
        ensure_skill_ascii("NetClass Electrical CSet", &item.electrical_cset)?;
        for domain in &item.domains {
            ensure_skill_ascii("NetClass domain", domain)?;
        }
        for net in &item.matched_nets {
            ensure_skill_ascii("Matched net name", net)?;
        }
    }
    for rule in &apply.class_classes {
        ensure_skill_ascii("Class-Class first NetClass", &rule.class1)?;
        ensure_skill_ascii("Class-Class second NetClass", &rule.class2)?;
        ensure_skill_ascii("Class-Class spacing CSet", &rule.spacing_cset)?;
    }
    for rule in &apply.diff_pair_auto {
        ensure_skill_ascii("Differential pair auto prefix", &rule.prefix)?;
        ensure_skill_ascii("Differential pair auto positive suffix", &rule.pos_suffix)?;
        ensure_skill_ascii("Differential pair auto negative suffix", &rule.neg_suffix)?;
        ensure_skill_ascii("Differential pair auto Physical CSet", &rule.physical_cset)?;
        ensure_skill_ascii("Differential pair auto Spacing CSet", &rule.spacing_cset)?;
    }
    for rule in &apply.diff_pair_explicit {
        ensure_skill_ascii("Differential pair name", &rule.name)?;
        ensure_skill_ascii("Differential pair positive net", &rule.pos_net)?;
        ensure_skill_ascii("Differential pair negative net", &rule.neg_net)?;
        ensure_skill_ascii("Differential pair Physical CSet", &rule.physical_cset)?;
        ensure_skill_ascii("Differential pair Spacing CSet", &rule.spacing_cset)?;
    }
    Ok(())
}

fn validate_snapshot_text(
    snapshot: &CmSnapshot,
    created: Option<&CmCreatedObjects>,
) -> CommandResult<()> {
    for item in &snapshot.physical_csets {
        ensure_skill_ascii("Snapshot Physical CSet name", &item.name)?;
        for layer in &item.layers {
            ensure_skill_ascii("Snapshot Physical CSet layer name", &layer.layer)?;
            for value in &layer.values {
                ensure_skill_ascii("Snapshot Physical constraint name", &value.name)?;
                ensure_skill_ascii("Snapshot Physical constraint value", &value.value)?;
            }
        }
        for via in &item.vias {
            ensure_skill_ascii("Snapshot Physical CSet via name", via)?;
        }
    }
    for item in &snapshot.spacing_csets {
        ensure_skill_ascii("Snapshot Spacing CSet name", &item.name)?;
        for layer in &item.layers {
            ensure_skill_ascii("Snapshot Spacing CSet layer name", &layer.layer)?;
            for value in &layer.values {
                ensure_skill_ascii("Snapshot Spacing constraint name", &value.name)?;
                ensure_skill_ascii("Snapshot Spacing constraint value", &value.value)?;
            }
        }
    }
    for item in &snapshot.electrical_csets {
        ensure_skill_ascii("Snapshot Electrical CSet name", &item.name)?;
        for value in &item.values {
            ensure_skill_ascii("Snapshot Electrical constraint name", &value.name)?;
            ensure_skill_ascii("Snapshot Electrical constraint value", &value.value)?;
        }
    }
    for item in &snapshot.net_classes {
        ensure_skill_ascii("Snapshot NetClass name", &item.name)?;
        ensure_skill_ascii("Snapshot NetClass Physical CSet", &item.physical_cset)?;
        ensure_skill_ascii("Snapshot NetClass Spacing CSet", &item.spacing_cset)?;
        ensure_skill_ascii("Snapshot NetClass Electrical CSet", &item.electrical_cset)?;
        for domain in &item.domains {
            ensure_skill_ascii("Snapshot NetClass domain", domain)?;
        }
        for member in &item.members {
            ensure_skill_ascii("Snapshot NetClass member", member)?;
        }
    }
    for rule in &snapshot.class_tables {
        ensure_skill_ascii("Snapshot Class-Class first NetClass", &rule.class1)?;
        ensure_skill_ascii("Snapshot Class-Class second NetClass", &rule.class2)?;
        ensure_skill_ascii("Snapshot Class-Class spacing CSet", &rule.spacing_cset)?;
    }
    for pair in &snapshot.diff_pairs {
        ensure_skill_ascii("Snapshot differential pair name", pair)?;
    }
    for item in &snapshot.nets {
        ensure_skill_ascii("Snapshot net name", &item.name)?;
        ensure_skill_ascii("Snapshot net Physical CSet", &item.physical_cset)?;
        ensure_skill_ascii("Snapshot net Spacing CSet", &item.spacing_cset)?;
        ensure_skill_ascii("Snapshot net Electrical CSet", &item.electrical_cset)?;
    }
    if let Some(created) = created {
        for (context, values) in [
            ("Created physical CSet name", &created.physical_csets),
            ("Created spacing CSet name", &created.spacing_csets),
            ("Created electrical CSet name", &created.electrical_csets),
            ("Created NetClass name", &created.net_classes),
            ("Created Class-Class name", &created.class_tables),
            ("Created differential pair name", &created.diff_pairs),
        ] {
            for value in values {
                ensure_skill_ascii(context, value)?;
            }
        }
    }
    Ok(())
}

fn skill_string_literal(value: &str) -> String {
    assert!(
        value.is_ascii(),
        "non-ASCII text reached skill_string_literal without validation"
    );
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
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn bool_literal(value: bool) -> &'static str {
    if value {
        "t"
    } else {
        "nil"
    }
}

fn skill_string_list(items: &[String]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items.iter().map(|item| skill_string_literal(item)).collect();
    format!("(list {})", parts.join(" "))
}

fn skill_layers_list(layers: &[CmLayerConstraints]) -> String {
    if layers.is_empty() {
        return "nil".to_string();
    }
    let items: Vec<String> = layers
        .iter()
        .map(|layer| {
            let values: Vec<String> = layer
                .values
                .iter()
                .map(|value| {
                    format!(
                        "(list {} {})",
                        skill_string_literal(&value.name),
                        skill_string_literal(&value.value)
                    )
                })
                .collect();
            let values_list = if values.is_empty() {
                "nil".to_string()
            } else {
                format!("(list {})", values.join(" "))
            };
            format!(
                "(list {} {})",
                skill_string_literal(&layer.layer),
                values_list
            )
        })
        .collect();
    format!("(list {})", items.join(" "))
}

fn build_skill_physical_list(items: &[CmPhysicalCset]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {} {})",
                skill_string_literal(&item.name),
                skill_layers_list(&item.layers),
                skill_string_list(&item.vias)
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_skill_spacing_list(items: &[CmSpacingCset]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {})",
                skill_string_literal(&item.name),
                skill_layers_list(&item.layers)
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_skill_electrical_list(items: &[CmElectricalCset]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            let values: Vec<String> = item
                .values
                .iter()
                .map(|value| {
                    format!(
                        "(list {} {})",
                        skill_string_literal(&value.name),
                        skill_string_literal(&value.value)
                    )
                })
                .collect();
            let values_list = if values.is_empty() {
                "nil".to_string()
            } else {
                format!("(list {})", values.join(" "))
            };
            format!(
                "(list {} {})",
                skill_string_literal(&item.name),
                values_list
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_skill_netclass_list(items: &[CmNetClassApplyItem]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {} {} {} {} {} {})",
                skill_string_literal(&item.name),
                skill_string_list(&item.domains),
                skill_string_literal(&item.physical_cset),
                skill_string_literal(&item.spacing_cset),
                skill_string_literal(&item.electrical_cset),
                skill_string_list(&item.matched_nets),
                bool_literal(item.member_sync),
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_skill_classclass_list(items: &[CmClassClassRule]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {} {})",
                skill_string_literal(&item.class1),
                skill_string_literal(&item.class2),
                skill_string_literal(&item.spacing_cset)
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_skill_auto_list(items: &[CmDiffPairAutoRule]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {} {} {} {})",
                skill_string_literal(&item.prefix),
                skill_string_literal(&item.pos_suffix),
                skill_string_literal(&item.neg_suffix),
                skill_string_literal(&item.physical_cset),
                skill_string_literal(&item.spacing_cset)
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_skill_explicit_list(items: &[CmDiffPairExplicit]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {} {} {} {})",
                skill_string_literal(&item.name),
                skill_string_literal(&item.pos_net),
                skill_string_literal(&item.neg_net),
                skill_string_literal(&item.physical_cset),
                skill_string_literal(&item.spacing_cset)
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_apply_expression(apply: &CmApplyLists, refresh_drc: bool) -> CommandResult<String> {
    validate_apply_text(apply)?;
    Ok(format!(
        "boomflow_CM_Apply({} {} {} {} {} {} {} {})",
        build_skill_physical_list(&apply.physical),
        build_skill_spacing_list(&apply.spacing),
        build_skill_electrical_list(&apply.electrical),
        build_skill_netclass_list(&apply.net_classes),
        build_skill_classclass_list(&apply.class_classes),
        build_skill_auto_list(&apply.diff_pair_auto),
        build_skill_explicit_list(&apply.diff_pair_explicit),
        bool_literal(refresh_drc),
    ))
}

// ── Snapshot capture / rollback ──────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmNetClassSnapshot {
    pub name: String,
    pub domains: Vec<String>,
    pub members: Vec<String>,
    pub physical_cset: String,
    pub spacing_cset: String,
    pub electrical_cset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmNetPropSnapshot {
    pub name: String,
    pub physical_cset: String,
    pub spacing_cset: String,
    pub electrical_cset: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmSnapshot {
    pub physical_csets: Vec<CmPhysicalCset>,
    pub spacing_csets: Vec<CmSpacingCset>,
    pub electrical_csets: Vec<CmElectricalCset>,
    pub net_classes: Vec<CmNetClassSnapshot>,
    pub class_tables: Vec<CmClassClassRule>,
    pub diff_pairs: Vec<String>,
    pub nets: Vec<CmNetPropSnapshot>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CmCreatedObjects {
    pub physical_csets: Vec<String>,
    pub spacing_csets: Vec<String>,
    pub electrical_csets: Vec<String>,
    pub net_classes: Vec<String>,
    pub class_tables: Vec<String>,
    pub diff_pairs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CmSnapshotFile {
    pub schema_version: u32,
    pub saved_at: u64,
    #[serde(default)]
    pub template_id: String,
    #[serde(default)]
    pub template_name: String,
    #[serde(default)]
    pub design_name: String,
    #[serde(default)]
    pub design_path: String,
    #[serde(default)]
    pub backup_path: String,
    pub snapshot: CmSnapshot,
    #[serde(default)]
    pub created: Option<CmCreatedObjects>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CmSnapshotInfo {
    pub saved_at: u64,
    pub template_id: String,
    pub template_name: String,
    pub design_name: String,
    pub design_path: String,
    pub backup_path: String,
    pub physical_cset_count: usize,
    pub spacing_cset_count: usize,
    pub electrical_cset_count: usize,
    pub net_class_count: usize,
    pub class_table_count: usize,
    pub diff_pair_count: usize,
    pub net_property_count: usize,
    pub warnings: Vec<String>,
}

fn snapshot_info(file: &CmSnapshotFile) -> CmSnapshotInfo {
    CmSnapshotInfo {
        saved_at: file.saved_at,
        template_id: file.template_id.clone(),
        template_name: file.template_name.clone(),
        design_name: file.design_name.clone(),
        design_path: file.design_path.clone(),
        backup_path: file.backup_path.clone(),
        physical_cset_count: file.snapshot.physical_csets.len(),
        spacing_cset_count: file.snapshot.spacing_csets.len(),
        electrical_cset_count: file.snapshot.electrical_csets.len(),
        net_class_count: file.snapshot.net_classes.len(),
        class_table_count: file.snapshot.class_tables.len(),
        diff_pair_count: file.snapshot.diff_pairs.len(),
        net_property_count: file.snapshot.nets.len(),
        warnings: file.snapshot.warnings.clone(),
    }
}

fn load_snapshot_file(dir: &Path) -> CommandResult<CmSnapshotFile> {
    let path = snapshot_path(dir);
    if !path.is_file() {
        return Err(CommandError::new(
            "CM_SNAPSHOT_MISSING",
            "No last-apply snapshot is available for rollback.",
            path.display().to_string(),
        ));
    }
    let file: CmSnapshotFile = read_json_file(&path)?;
    if file.schema_version != TEMPLATE_SCHEMA_VERSION {
        return Err(CommandError::new(
            "CM_SNAPSHOT_VERSION_UNSUPPORTED",
            "The last-apply snapshot uses an unsupported schema version.",
            format!(
                "Found schemaVersion {}, expected {}.",
                file.schema_version, TEMPLATE_SCHEMA_VERSION
            ),
        ));
    }
    Ok(file)
}

fn capture_snapshot(app: &AppHandle) -> CommandResult<CmSnapshot> {
    let value = execute_skill(
        app,
        "boomflow_CM_CaptureSnapshot()",
        "boomflow_CM_CaptureSnapshot",
        30_000,
    )?;
    let snapshot: CmSnapshot = serde_json::from_value(value).map_err(|error| {
        CommandError::new(
            "CM_SNAPSHOT_INVALID",
            "Allegro returned an invalid Constraint Manager snapshot.",
            error.to_string(),
        )
    })?;
    Ok(snapshot)
}

fn record_post_apply_created(
    app: &AppHandle,
    dir: &Path,
    snapshot_file: &mut CmSnapshotFile,
) -> Result<CmCreatedObjects, String> {
    let post = capture_snapshot(app).map_err(|error| error.message)?;
    let created = compute_created_objects(&snapshot_file.snapshot, &post);
    snapshot_file.created = Some(created.clone());
    write_json_file(&snapshot_path(dir), snapshot_file).map_err(|error| {
        let detail = error.detail.trim();
        if detail.is_empty() {
            error.message
        } else {
            format!("{} ({detail})", error.message)
        }
    })?;
    Ok(created)
}

fn build_rollback_netclass_list(items: &[CmNetClassSnapshot]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {} {} {} {} {})",
                skill_string_literal(&item.name),
                skill_string_list(&item.domains),
                skill_string_literal(&item.physical_cset),
                skill_string_literal(&item.spacing_cset),
                skill_string_literal(&item.electrical_cset),
                skill_string_list(&item.members)
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn build_rollback_net_snap_list(items: &[CmNetPropSnapshot]) -> String {
    if items.is_empty() {
        return "nil".to_string();
    }
    let parts: Vec<String> = items
        .iter()
        .map(|item| {
            format!(
                "(list {} {} {} {})",
                skill_string_literal(&item.name),
                skill_string_literal(&item.physical_cset),
                skill_string_literal(&item.spacing_cset),
                skill_string_literal(&item.electrical_cset)
            )
        })
        .collect();
    format!("(list {})", parts.join(" "))
}

fn diff_created_names(before: &[String], after: &[String]) -> Vec<String> {
    let mut created: Vec<String> = Vec::new();
    for name in after {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let already_present = before.iter().any(|item| eq_ci(item.trim(), trimmed));
        let already_created = created.iter().any(|item| eq_ci(item, trimmed));
        if !already_present && !already_created {
            created.push(trimmed.to_ascii_uppercase());
        }
    }
    created
}

fn cm_classclass_pair_key(rule: &CmClassClassRule) -> String {
    let mut first = rule.class1.trim().to_ascii_uppercase();
    let mut second = rule.class2.trim().to_ascii_uppercase();
    if second < first {
        std::mem::swap(&mut first, &mut second);
    }
    format!("{first}|{second}")
}

fn cm_classclass_key(rule: &CmClassClassRule) -> String {
    format!(
        "{}|{}",
        cm_classclass_pair_key(rule),
        rule.spacing_cset.trim().to_ascii_uppercase()
    )
}

fn compute_created_objects(before: &CmSnapshot, after: &CmSnapshot) -> CmCreatedObjects {
    let net_class_names = |snapshot: &CmSnapshot| -> Vec<String> {
        snapshot
            .net_classes
            .iter()
            .map(|item| item.name.clone())
            .collect()
    };
    let physical_names = |snapshot: &CmSnapshot| -> Vec<String> {
        snapshot
            .physical_csets
            .iter()
            .map(|item| item.name.clone())
            .collect()
    };
    let spacing_names = |snapshot: &CmSnapshot| -> Vec<String> {
        snapshot
            .spacing_csets
            .iter()
            .map(|item| item.name.clone())
            .collect()
    };
    let electrical_names = |snapshot: &CmSnapshot| -> Vec<String> {
        snapshot
            .electrical_csets
            .iter()
            .map(|item| item.name.clone())
            .collect()
    };
    let existing_classclass_pairs: Vec<String> = before
        .class_tables
        .iter()
        .map(cm_classclass_pair_key)
        .collect();
    let mut created_class_tables: Vec<String> = Vec::new();
    for rule in &after.class_tables {
        let pair_key = cm_classclass_pair_key(rule);
        if pair_key.is_empty() || existing_classclass_pairs.iter().any(|item| *item == pair_key) {
            continue;
        }
        let entry_key = cm_classclass_key(rule);
        if !created_class_tables.iter().any(|item| *item == entry_key) {
            created_class_tables.push(entry_key);
        }
    }
    CmCreatedObjects {
        physical_csets: diff_created_names(&physical_names(before), &physical_names(after)),
        spacing_csets: diff_created_names(&spacing_names(before), &spacing_names(after)),
        electrical_csets: diff_created_names(&electrical_names(before), &electrical_names(after)),
        net_classes: diff_created_names(&net_class_names(before), &net_class_names(after)),
        class_tables: created_class_tables,
        diff_pairs: diff_created_names(&before.diff_pairs, &after.diff_pairs),
    }
}

fn build_rollback_expression(
    snapshot: &CmSnapshot,
    created: Option<&CmCreatedObjects>,
    refresh_drc: bool,
) -> CommandResult<String> {
    validate_snapshot_text(snapshot, created)?;
    let empty: Vec<String> = Vec::new();
    let physical = created.map(|item| &item.physical_csets).unwrap_or(&empty);
    let spacing = created.map(|item| &item.spacing_csets).unwrap_or(&empty);
    let electrical = created.map(|item| &item.electrical_csets).unwrap_or(&empty);
    let net_classes = created.map(|item| &item.net_classes).unwrap_or(&empty);
    let class_tables = created.map(|item| &item.class_tables).unwrap_or(&empty);
    let diff_pairs = created.map(|item| &item.diff_pairs).unwrap_or(&empty);
    Ok(format!(
        "boomflow_CM_Rollback({} {} {} {} {} {} {} {} {} {} {} {} {} {})",
        build_skill_physical_list(&snapshot.physical_csets),
        build_skill_spacing_list(&snapshot.spacing_csets),
        build_skill_electrical_list(&snapshot.electrical_csets),
        build_rollback_netclass_list(&snapshot.net_classes),
        build_skill_classclass_list(&snapshot.class_tables),
        skill_string_list(&snapshot.diff_pairs),
        build_rollback_net_snap_list(&snapshot.nets),
        skill_string_list(physical),
        skill_string_list(spacing),
        skill_string_list(electrical),
        skill_string_list(net_classes),
        skill_string_list(class_tables),
        skill_string_list(diff_pairs),
        bool_literal(refresh_drc),
    ))
}

// ── Backup ───────────────────────────────────────────────────────────────

fn create_backup(design_path: &str, tag: &str) -> CommandResult<PathBuf> {
    let source = Path::new(design_path);
    if design_path.trim().is_empty() || !source.is_file() {
        return Err(preflight_error(
            "Cannot create a backup because the saved .brd design path is unavailable.",
        ));
    }
    let parent = source.parent().ok_or_else(|| {
        preflight_error("Cannot determine the design directory for automatic backup.")
    })?;
    let backup_dir = parent.join(".boomflow_backup");
    fs::create_dir_all(&backup_dir).map_err(|error| {
        CommandError::new(
            "CM_BACKUP_DIR_FAILED",
            "Failed to create the .boomflow_backup directory.",
            format!("{}: {error}", backup_dir.display()),
        )
    })?;
    let stem = source
        .file_stem()
        .and_then(OsStr::to_str)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("design");
    let backup_path = backup_dir.join(format!("{stem}_{tag}_{}.brd", now_ms()));
    let copied = fs::copy(source, &backup_path).map_err(|error| {
        CommandError::new(
            "CM_BACKUP_FAILED",
            "Failed to back up the active .brd design before modifying constraints.",
            format!("{} -> {}: {error}", source.display(), backup_path.display()),
        )
    })?;
    let source_len = fs::metadata(source).map(|meta| meta.len()).unwrap_or(0);
    if copied == 0 && source_len > 0 {
        let _ = fs::remove_file(&backup_path);
        return Err(CommandError::new(
            "CM_BACKUP_EMPTY",
            "The automatic .brd backup file is empty.",
            backup_path.display().to_string(),
        ));
    }
    if copied < source_len {
        let _ = fs::remove_file(&backup_path);
        return Err(CommandError::new(
            "CM_BACKUP_INCOMPLETE",
            "The automatic .brd backup was incomplete.",
            format!("copied {copied} of {source_len} bytes"),
        ));
    }
    Ok(backup_path)
}

// ── Result merging / summary ──────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct CmApplySummary {
    total: usize,
    applied: usize,
    partial: usize,
    failed: usize,
    skipped: usize,
    conflict: usize,
    reused: usize,
    changed: bool,
    warnings: usize,
    notes: usize,
}

#[derive(Debug, Clone, Default)]
struct CmResultSeed {
    category: String,
    name: String,
    action: String,
    status: String,
    reason: String,
    fields: Vec<CmFieldChange>,
    warnings: Vec<String>,
    notes: Vec<String>,
    matched_count: usize,
}

fn merge_strings(target: &mut Vec<String>, incoming: &[String]) {
    for item in incoming {
        if !target.iter().any(|existing| existing == item) {
            target.push(item.clone());
        }
    }
}

fn value_string_array(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn result_has_changes(value: &Value) -> bool {
    let status = value.get("status").and_then(Value::as_str).unwrap_or("");
    if status != "applied" && status != "partial" && status != "failed" {
        return false;
    }
    if status != "failed" {
        let action = value.get("action").and_then(Value::as_str).unwrap_or("");
        if action == "delete" || action == "create" {
            return true;
        }
        if value.get("category").and_then(Value::as_str) == Some("net_props") && status == "applied" {
            return true;
        }
    }
    if value.get("created").and_then(Value::as_bool).unwrap_or(false) {
        return true;
    }
    for key in [
        "fields",
        "cleared",
        "addedNets",
        "movedNets",
        "removedNets",
    ] {
        if value
            .get(key)
            .and_then(Value::as_array)
            .map(|items| !items.is_empty())
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

fn summarize_results(results: &[Value]) -> CmApplySummary {
    let mut summary = CmApplySummary {
        total: results.len(),
        ..Default::default()
    };
    for item in results {
        match item.get("status").and_then(Value::as_str).unwrap_or("") {
            "applied" => {
                if item.get("action").and_then(Value::as_str) == Some("reuse") {
                    summary.reused += 1;
                } else {
                    summary.applied += 1;
                }
            }
            "partial" => summary.partial += 1,
            "failed" => summary.failed += 1,
            "skipped" => summary.skipped += 1,
            "conflict" => summary.conflict += 1,
            _ => {}
        }
        summary.warnings += value_string_array(item, "warnings").len();
        summary.notes += value_string_array(item, "notes").len();
        if result_has_changes(item) {
            summary.changed = true;
        }
    }
    summary
}

fn synthetic_result(seed: &CmResultSeed, status: &str, action: &str, error: &str) -> Value {
    let reuse = action == "reuse";
    json!({
        "category": seed.category,
        "name": seed.name,
        "status": status,
        "action": action,
        "created": false,
        "error": error,
        "warnings": if reuse { seed.warnings.clone() } else { seed.warnings.clone() },
        "notes": seed.notes,
        "fields": if reuse { Vec::<Value>::new() } else { Vec::<Value>::new() },
        "mismatches": [],
        "cleared": [],
        "addedNets": [],
        "movedNets": [],
        "removedNets": [],
        "matchedCount": seed.matched_count,
        "count": 0
    })
}

fn preview_result_seeds(preview: &CmPreview) -> Vec<CmResultSeed> {
    let mut seeds = Vec::new();
    for plan in preview
        .physical_csets
        .iter()
        .chain(preview.spacing_csets.iter())
        .chain(preview.electrical_csets.iter())
    {
        seeds.push(CmResultSeed {
            category: plan.category.clone(),
            name: plan.name.clone(),
            action: plan.action.clone(),
            status: plan.status.clone(),
            reason: plan.reason.clone(),
            fields: plan.fields.clone(),
            warnings: plan.warnings.clone(),
            notes: plan.notes.clone(),
            ..Default::default()
        });
    }
    for plan in &preview.net_classes {
        seeds.push(CmResultSeed {
            category: plan.category.clone(),
            name: plan.name.clone(),
            action: plan.action.clone(),
            status: plan.status.clone(),
            reason: plan.reason.clone(),
            fields: plan.fields.clone(),
            warnings: plan.warnings.clone(),
            notes: plan.notes.clone(),
            matched_count: plan.matched_count,
        });
    }
    for plan in &preview.class_classes {
        seeds.push(CmResultSeed {
            category: plan.category.clone(),
            name: plan.name.clone(),
            action: plan.action.clone(),
            status: plan.status.clone(),
            reason: plan.reason.clone(),
            fields: plan.fields.clone(),
            warnings: plan.warnings.clone(),
            notes: plan.notes.clone(),
            ..Default::default()
        });
    }
    for plan in &preview.diff_pair_auto {
        seeds.push(CmResultSeed {
            category: plan.category.clone(),
            name: plan.name.clone(),
            action: plan.action.clone(),
            status: plan.status.clone(),
            reason: plan.reason.clone(),
            fields: plan.fields.clone(),
            warnings: plan.warnings.clone(),
            notes: plan.notes.clone(),
            ..Default::default()
        });
    }
    for plan in &preview.diff_pair_explicit {
        seeds.push(CmResultSeed {
            category: plan.category.clone(),
            name: plan.name.clone(),
            action: plan.action.clone(),
            status: plan.status.clone(),
            reason: plan.reason.clone(),
            fields: plan.fields.clone(),
            warnings: plan.warnings.clone(),
            notes: plan.notes.clone(),
            ..Default::default()
        });
    }
    seeds
}

fn merge_plan_result(seed: &CmResultSeed, mut skill: Value) -> Value {
    let status = skill
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if status == "applied" || status == "partial" {
        let mut warnings = value_string_array(&skill, "warnings");
        merge_strings(&mut warnings, &seed.warnings);
        let mut notes = value_string_array(&skill, "notes");
        merge_strings(&mut notes, &seed.notes);
        let mut fields: Vec<Value> = skill
            .get("fields")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if !seed.fields.is_empty() {
            let existing_names: HashSet<String> = fields
                .iter()
                .filter_map(|item| item.get("field").and_then(Value::as_str))
                .map(str::to_string)
                .collect();
            for change in &seed.fields {
                if !existing_names.contains(&change.field) {
                    fields.push(json!({
                        "field": change.field,
                        "before": change.before,
                        "after": change.after
                    }));
                }
            }
        }
        if let Some(object) = skill.as_object_mut() {
            object.insert("warnings".to_string(), json!(warnings));
            object.insert("notes".to_string(), json!(notes));
            object.insert("fields".to_string(), Value::Array(fields));
        }
    }
    skill
}

fn merge_apply_results(parsed: &mut Value, preview: &CmPreview, initial_modified: bool) {
    let skill_results: Vec<Value> = parsed
        .get("results")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut skill_iter = skill_results.into_iter();
    let seeds = preview_result_seeds(preview);
    let mut merged: Vec<Value> = Vec::new();
    for seed in &seeds {
        match seed.status.as_str() {
            "planned" => {
                let skill = skill_iter.next().unwrap_or_else(|| {
                    synthetic_result(
                        seed,
                        "failed",
                        &seed.action,
                        "Allegro did not return a result for this item.",
                    )
                });
                merged.push(merge_plan_result(seed, skill));
            }
            "reuse" => merged.push(synthetic_result(seed, "applied", "reuse", "")),
            "skipped" => merged.push(synthetic_result(
                seed,
                "skipped",
                "skip",
                &seed.reason,
            )),
            "conflict" => merged.push(synthetic_result(
                seed,
                "conflict",
                "skip",
                &seed.reason,
            )),
            _ => merged.push(synthetic_result(seed, "failed", &seed.action, &seed.reason)),
        }
    }
    for leftover in skill_iter {
        merged.push(leftover);
    }
    let summary = summarize_results(&merged);
    let ok = summary.failed == 0 && summary.partial == 0 && summary.conflict == 0;
    if let Some(object) = parsed.as_object_mut() {
        object.insert("ok".to_string(), Value::Bool(ok));
        object.insert("results".to_string(), Value::Array(merged));
        object.insert("summary".to_string(), serde_json::to_value(&summary).unwrap_or(Value::Null));
        object.insert("changed".to_string(), Value::Bool(summary.changed));
        object.insert(
            "designModified".to_string(),
            Value::Bool(initial_modified || summary.changed),
        );
    }
}

fn apply_summary_from_preview(parsed: &mut Value, preview: &CmPreview, initial_modified: bool) {
    let seeds = preview_result_seeds(preview);
    let mut results: Vec<Value> = Vec::new();
    for seed in &seeds {
        match seed.status.as_str() {
            "reuse" => results.push(synthetic_result(seed, "applied", "reuse", "")),
            "skipped" => results.push(synthetic_result(seed, "skipped", "skip", &seed.reason)),
            "conflict" => {
                results.push(synthetic_result(seed, "conflict", "skip", &seed.reason))
            }
            _ => results.push(synthetic_result(
                seed,
                "failed",
                &seed.action,
                "No executable plan item was produced.",
            )),
        }
    }
    let summary = summarize_results(&results);
    let ok = summary.failed == 0 && summary.partial == 0 && summary.conflict == 0;
    if let Some(object) = parsed.as_object_mut() {
        object.insert("ok".to_string(), Value::Bool(ok));
        object.insert("results".to_string(), Value::Array(results));
        object.insert("summary".to_string(), serde_json::to_value(&summary).unwrap_or(Value::Null));
        object.insert("changed".to_string(), Value::Bool(summary.changed));
        object.insert(
            "designModified".to_string(),
            Value::Bool(initial_modified || summary.changed),
        );
    }
}

// ── Capture template from board ──────────────────────────────────────────

fn clean_constraint_values(values: &[CmConstraintValue]) -> Vec<CmConstraintValue> {
    values
        .iter()
        .filter_map(|item| {
            let name = item.name.trim();
            let value = item.value.trim();
            if name.is_empty() || value.is_empty() {
                None
            } else {
                Some(CmConstraintValue {
                    name: name.to_string(),
                    value: value.to_string(),
                })
            }
        })
        .collect()
}

fn clean_layer_constraints(layers: &[CmLayerConstraints]) -> Vec<CmLayerConstraints> {
    layers
        .iter()
        .filter_map(|layer| {
            let values: Vec<CmConstraintValue> = clean_constraint_values(&layer.values)
                .into_iter()
                .filter(|item| !item.name.eq_ignore_ascii_case("vias"))
                .collect();
            if values.is_empty() {
                None
            } else {
                Some(CmLayerConstraints {
                    layer: layer.layer.trim().to_string(),
                    values,
                })
            }
        })
        .collect()
}

fn capture_template_from_context(context: &CmBoardContext) -> (CmTemplate, Vec<String>) {
    let mut warnings: Vec<String> = Vec::new();
    let physical_csets: Vec<CmPhysicalCset> = context
        .physical_csets
        .iter()
        .filter_map(|item| {
            if eq_ci(&item.name, "DEFAULT") {
                return None;
            }
            let layers = clean_layer_constraints(&item.layers);
            let mut vias: Vec<String> = Vec::new();
            for via in &item.vias {
                let cleaned = via.trim();
                if !cleaned.is_empty() && !vias.iter().any(|existing| eq_ci(existing, cleaned)) {
                    vias.push(cleaned.to_string());
                }
            }
            if layers.is_empty() && vias.is_empty() {
                None
            } else {
                Some(CmPhysicalCset {
                    name: upper_trim(&item.name),
                    layers,
                    vias,
                })
            }
        })
        .collect();
    let spacing_csets: Vec<CmSpacingCset> = context
        .spacing_csets
        .iter()
        .filter_map(|item| {
            if eq_ci(&item.name, "DEFAULT") {
                return None;
            }
            let layers = clean_layer_constraints(&item.layers);
            if layers.is_empty() {
                None
            } else {
                Some(CmSpacingCset {
                    name: upper_trim(&item.name),
                    layers,
                })
            }
        })
        .collect();
    let electrical_csets: Vec<CmElectricalCset> = context
        .electrical_csets
        .iter()
        .filter_map(|item| {
            if eq_ci(&item.name, "DEFAULT") {
                return None;
            }
            let values = clean_constraint_values(&item.values);
            if values.is_empty() {
                None
            } else {
                Some(CmElectricalCset {
                    name: upper_trim(&item.name),
                    values,
                })
            }
        })
        .collect();
    let net_classes: Vec<CmNetClass> = context
        .net_classes
        .iter()
        .map(|info| CmNetClass {
            name: upper_trim(&info.name),
            domains: info.domains.clone(),
            member_patterns: info.members.iter().map(|item| item.trim().to_string()).filter(|item| !item.is_empty()).collect(),
            physical_cset: upper_trim(&info.physical_cset),
            spacing_cset: upper_trim(&info.spacing_cset),
            electrical_cset: upper_trim(&info.electrical_cset),
        })
        .collect();
    let non_net_netclass_members: usize = context
        .net_classes
        .iter()
        .map(|info| info.non_net_member_count)
        .sum();
    if non_net_netclass_members > 0 {
        warnings.push(format!(
            "{non_net_netclass_members} non-net NetClass member reference(s) (bus/differential-pair/group) were not captured; only plain net members are synchronized and snapshotted."
        ));
    }
    let mut skipped_empty_class_tables = 0usize;
    let class_class_rules: Vec<CmClassClassRule> = context
        .class_tables
        .iter()
        .filter_map(|entry| {
            if entry.class1.trim().is_empty() || entry.class2.trim().is_empty() {
                return None;
            }
            if entry.spacing_cset.trim().is_empty() {
                skipped_empty_class_tables += 1;
                return None;
            }
            Some(CmClassClassRule {
                class1: upper_trim(&entry.class1),
                class2: upper_trim(&entry.class2),
                spacing_cset: upper_trim(&entry.spacing_cset),
            })
        })
        .collect();
    if skipped_empty_class_tables > 0 {
        warnings.push(format!(
            "{skipped_empty_class_tables} Class-Class entry(ies) without a spacing CSet were not captured."
        ));
    }
    let mut diff_pair_explicit = Vec::new();
    let mut skipped_non_user_defined = 0usize;
    let mut skipped_unknown_nets = 0usize;
    for pair in &context.diff_pairs {
        if !pair.user_defined {
            skipped_non_user_defined += 1;
            continue;
        }
        if pair.pos_net.trim().is_empty()
            || pair.neg_net.trim().is_empty()
            || eq_ci(&pair.pos_net, &pair.neg_net)
        {
            skipped_unknown_nets += 1;
            continue;
        }
        diff_pair_explicit.push(CmDiffPairExplicit {
            name: upper_trim(&pair.name),
            pos_net: pair.pos_net.trim().to_string(),
            neg_net: pair.neg_net.trim().to_string(),
            physical_cset: upper_trim(&pair.physical_cset),
            spacing_cset: upper_trim(&pair.spacing_cset),
        });
    }
    if skipped_non_user_defined > 0 {
        warnings.push(format!(
            "{skipped_non_user_defined} model-created differential pair(s) were not captured because they cannot be modified by templates."
        ));
    }
    if skipped_unknown_nets > 0 {
        warnings.push(format!(
            "{skipped_unknown_nets} differential pair(s) had undetermined positive/negative nets and were not captured."
        ));
    }
    if context.ignored_class_table_count > 0 {
        warnings.push(format!(
            "{} region-based ClassTable entry(ies) were not captured; region rules are outside the v1 managed subset.",
            context.ignored_class_table_count
        ));
    }
    warnings.push(
        "Overrides, Region, Match Group, Pin Pair, design-level DRC mode/values and custom properties are not captured or modified by Constraint Manager templates."
            .to_string(),
    );
    warnings.push(
        "Differential pair auto-generation rules cannot be reverse-engineered; captured differential pairs use explicit positive/negative net names."
            .to_string(),
    );
    let label = {
        let path = Path::new(context.design_path.trim());
        path.file_stem()
            .and_then(OsStr::to_str)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| {
                if context.design_name.trim().is_empty() {
                    "Board".to_string()
                } else {
                    context.design_name.trim().to_string()
                }
            })
    };
    let full_name = format!("Captured {label} CM");
    let template_name = if full_name.chars().count() > MAX_TEMPLATE_NAME_CHARS {
        let suffix = " CM";
        let prefix = "Captured ";
        let budget = MAX_TEMPLATE_NAME_CHARS
            .saturating_sub(prefix.chars().count() + suffix.chars().count());
        let short_label: String = label.chars().take(budget).collect();
        format!("{prefix}{short_label}{suffix}")
    } else {
        full_name
    };
    let mut template = CmTemplate {
        schema_version: TEMPLATE_SCHEMA_VERSION,
        id: String::new(),
        name: template_name,
        description: String::new(),
        source: "captured".to_string(),
        source_design: context.design_name.clone(),
        net_classes,
        physical_csets,
        spacing_csets,
        electrical_csets,
        class_class_rules,
        diff_pair_auto: Vec::new(),
        diff_pair_explicit,
        created_at: 0,
        updated_at: 0,
    };
    // Best-effort normalization: odd board names remain editable in the UI instead of blocking capture.
    if let Err(error) = normalize_validate_template(&mut template) {
        let detail = if error.detail.trim().is_empty() {
            error.message
        } else {
            error.detail.trim().to_string()
        };
        warnings.push(format!(
            "Captured template requires review before saving or applying: {detail}"
        ));
    }
    (template, warnings)
}

// ── Tauri commands ───────────────────────────────────────────────────────

#[tauri::command]
pub async fn cm_list_templates(app: AppHandle) -> CommandResult<Vec<CmTemplateSummary>> {
    run_blocking_command(move || {
        let dir = template_dir(&app)?;
        list_templates_in(&dir)
    })
    .await
}

#[tauri::command]
pub async fn cm_get_template(app: AppHandle, payload: Value) -> CommandResult<CmTemplate> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        get_template_in(&dir, &id)
    })
    .await
}

#[tauri::command]
pub async fn cm_save_template(app: AppHandle, payload: Value) -> CommandResult<CmTemplate> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            CommandError::new(
                "CM_TEMPLATE_MISSING",
                "No Constraint Manager template was provided.",
                "Expected payload.template.",
            )
        })?;
        let template: CmTemplate = serde_json::from_value(template_value).map_err(|error| {
            CommandError::new(
                "CM_TEMPLATE_INVALID",
                "Constraint Manager template is invalid.",
                error.to_string(),
            )
        })?;
        let dir = template_dir(&app)?;
        save_template_in(&dir, template)
    })
    .await
}

#[tauri::command]
pub async fn cm_delete_template(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        delete_template_in(&dir, &id)?;
        Ok(json!({ "deleted": id }))
    })
    .await
}

#[tauri::command]
pub async fn cm_import_template(app: AppHandle, payload: Value) -> CommandResult<CmTemplate> {
    run_blocking_command(move || {
        let content = payload.get("content").and_then(Value::as_str).unwrap_or("");
        if content.is_empty() {
            return Err(CommandError::new(
                "CM_IMPORT_EMPTY",
                "Constraint Manager template JSON is empty.",
                String::new(),
            ));
        }
        let name_override = payload.get("name").and_then(Value::as_str);
        let template = parse_imported_template(content, name_override)?;
        let dir = template_dir(&app)?;
        save_template_in(&dir, template)
    })
    .await
}

#[tauri::command]
pub async fn cm_get_current(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let (value, _) = get_current_internal(&app)?;
        Ok(value)
    })
    .await
}

#[tauri::command]
pub async fn cm_match_patterns(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let patterns: Vec<String> = payload
            .get("patterns")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if patterns.is_empty() {
            return Ok(json!({
                "ok": true,
                "patterns": [],
                "matchedNets": [],
                "count": 0
            }));
        }
        for pattern in &patterns {
            ensure_skill_ascii("Network pattern", pattern)?;
        }
        let items: Vec<String> = patterns.iter().map(|pattern| skill_string_literal(pattern)).collect();
        let expression = format!("boomflow_CM_MatchPatterns((list {}))", items.join(" "));
        execute_skill(&app, &expression, "boomflow_CM_MatchPatterns", 20_000)
    })
    .await
}

#[tauri::command]
pub async fn cm_capture_template(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let (_, context) = get_current_internal(&app)?;
        let (template, warnings) = capture_template_from_context(&context);
        Ok(json!({ "ok": true, "template": template, "warnings": warnings }))
    })
    .await
}

#[tauri::command]
pub async fn cm_preview_apply(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            CommandError::new(
                "CM_TEMPLATE_MISSING",
                "No Constraint Manager template was provided.",
                "Expected payload.template.",
            )
        })?;
        let mut template: CmTemplate = serde_json::from_value(template_value).map_err(|error| {
            CommandError::new(
                "CM_TEMPLATE_INVALID",
                "Constraint Manager template is invalid.",
                error.to_string(),
            )
        })?;
        normalize_validate_template(&mut template)?;
        let (_, context) = get_current_internal(&app)?;
        let patterns = collect_preview_patterns(&template);
        let (matches, match_error) = match fetch_pattern_matches(&app, &patterns) {
            Ok(map) => (map, None),
            Err(error) => (None, Some(error)),
        };
        let build = build_plan(&template, &context, matches.as_ref(), match_error.as_deref());
        serde_json::to_value(&build.preview).map_err(|error| {
            CommandError::new(
                "CM_PREVIEW_SERIALIZE_FAILED",
                "Failed to serialize the Constraint Manager preview.",
                error.to_string(),
            )
        })
    })
    .await
}

#[tauri::command]
pub async fn cm_apply(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            CommandError::new(
                "CM_TEMPLATE_MISSING",
                "No Constraint Manager template was provided.",
                "Expected payload.template.",
            )
        })?;
        let mut template: CmTemplate = serde_json::from_value(template_value).map_err(|error| {
            CommandError::new(
                "CM_TEMPLATE_INVALID",
                "Constraint Manager template is invalid.",
                error.to_string(),
            )
        })?;
        normalize_validate_template(&mut template)?;
        let refresh_drc = payload
            .get("refreshDrc")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let (_, context) = get_current_internal(&app)?;
        let patterns = collect_preview_patterns(&template);
        let (matches, match_error) = match fetch_pattern_matches(&app, &patterns) {
            Ok(map) => (map, None),
            Err(error) => (None, Some(error)),
        };
        let build = build_plan(&template, &context, matches.as_ref(), match_error.as_deref());
        let preview = build.preview;
        if !preview.blockers.is_empty() {
            let detail = preview
                .blockers
                .iter()
                .map(|issue| format!("[{}] {}", issue.code, issue.message))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(preflight_error(detail));
        }

        if !apply_has_work(&build.apply) {
            let mut parsed = json!({
                "ok": true,
                "designName": context.design_name,
                "designPath": context.design_path,
                "results": [],
                "notes": [],
                "changed": false,
                "designModified": context.design_modified,
                "drcOutOfDate": context.drc_out_of_date,
                "drcRefresh": {
                    "attempted": false,
                    "ok": false,
                    "errorCount": 0
                }
            });
            apply_summary_from_preview(&mut parsed, &preview, context.design_modified);
            let summary = parsed.get("summary").cloned().unwrap_or(Value::Null);
            if let Some(object) = parsed.as_object_mut() {
                object.insert("templateId".to_string(), json!(template.id));
                object.insert("templateName".to_string(), json!(template.name));
                object.insert("backupPath".to_string(), json!(""));
                object.insert("snapshotSavedAt".to_string(), json!(0));
                object.insert("snapshotWarnings".to_string(), json!(Vec::<String>::new()));
                object.insert("preflightWarnings".to_string(), json!(preview.warnings));
                object.insert("warnings".to_string(), json!(Vec::<String>::new()));
                object.insert("notes".to_string(), json!(preview.notes));
                object.insert("summary".to_string(), summary);
                object.insert("changed".to_string(), Value::Bool(false));
            }
            return Ok(parsed);
        }

        let expression = build_apply_expression(&build.apply, refresh_drc)?;
        let backup_path = create_backup(context.design_path.trim(), "pre_cm")?;
        let backup_string = backup_path.to_string_lossy().to_string();
        let snapshot = capture_snapshot(&app)?;
        let dir = template_dir(&app)?;
        let saved_at = now_ms();
        let mut snapshot_file = CmSnapshotFile {
            schema_version: TEMPLATE_SCHEMA_VERSION,
            saved_at,
            template_id: template.id.clone(),
            template_name: template.name.clone(),
            design_name: context.design_name.clone(),
            design_path: context.design_path.clone(),
            backup_path: backup_string.clone(),
            snapshot,
            created: None,
        };
        write_json_file(&snapshot_path(&dir), &snapshot_file)?;

        let mut parsed = match execute_skill_report(&app, &expression, "boomflow_CM_Apply", 240_000) {
            Ok(value) => value,
            Err(error) => {
                let created_note = match record_post_apply_created(&app, &dir, &mut snapshot_file) {
                    Ok(_) => "post-apply state captured so rollback can clean up newly created objects"
                        .to_string(),
                    Err(detail) => format!(
                        "post-apply state could not be recorded for rollback cleanup: {detail}"
                    ),
                };
                return Err(CommandError::new(
                    error.code,
                    error.message,
                    format!(
                        "{} (backup: {}; snapshot saved at {} for rollback; {})",
                        error.detail.trim(),
                        backup_string,
                        saved_at,
                        created_note
                    ),
                ));
            }
        };
        let mut snapshot_warnings = snapshot_file.snapshot.warnings.clone();
        if let Err(detail) = record_post_apply_created(&app, &dir, &mut snapshot_file) {
            snapshot_warnings.push(format!(
                "Apply finished, but objects created by this apply could not be fully recorded in the rollback snapshot: {detail}. Rollback will restore snapshot values but will not delete newly created objects."
            ));
        }
        merge_apply_results(&mut parsed, &preview, context.design_modified);
        let summary = parsed.get("summary").cloned().unwrap_or(Value::Null);
        let mut runtime_warnings = value_string_array(&parsed, "warnings");
        runtime_warnings.retain(|warning| {
            !preview.warnings.iter().any(|item| item == warning)
                && !snapshot_warnings.iter().any(|item| item == warning)
        });
        if let Some(object) = parsed.as_object_mut() {
            object.insert("templateId".to_string(), json!(template.id));
            object.insert("templateName".to_string(), json!(template.name));
            object.insert("backupPath".to_string(), json!(backup_string));
            object.insert("snapshotSavedAt".to_string(), json!(saved_at));
            object.insert("snapshotWarnings".to_string(), json!(snapshot_warnings));
            object.insert("preflightWarnings".to_string(), json!(preview.warnings));
            object.insert("warnings".to_string(), json!(runtime_warnings));
            object.insert("previewNotes".to_string(), json!(preview.notes));
            object.insert("summary".to_string(), summary);
        }
        Ok(parsed)
    })
    .await
}

#[tauri::command]
pub async fn cm_snapshot_info(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let dir = template_dir(&app)?;
        let path = snapshot_path(&dir);
        if !path.is_file() {
            return Ok(json!({ "ok": true, "hasSnapshot": false, "snapshot": null }));
        }
        let file = load_snapshot_file(&dir)?;
        Ok(json!({
            "ok": true,
            "hasSnapshot": true,
            "snapshot": snapshot_info(&file)
        }))
    })
    .await
}

fn rollback_report_ok(
    skill_ok: bool,
    summary: &CmApplySummary,
    skill_warnings: &[String],
) -> bool {
    skill_ok
        && skill_warnings.is_empty()
        && summary.failed == 0
        && summary.partial == 0
        && summary.conflict == 0
        && summary.skipped == 0
}

fn snapshot_matches_design(file: &CmSnapshotFile, context: &CmBoardContext) -> bool {
    let current_path = context.design_path.trim();
    let snap_path = file.design_path.trim();
    if !current_path.is_empty() && !snap_path.is_empty() {
        return eq_ci(current_path, snap_path);
    }
    let current_name = context.design_name.trim();
    let snap_name = file.design_name.trim();
    !current_name.is_empty() && !snap_name.is_empty() && eq_ci(current_name, snap_name)
}

#[tauri::command]
pub async fn cm_rollback(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let refresh_drc = payload
            .get("refreshDrc")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let dir = template_dir(&app)?;
        let file = load_snapshot_file(&dir)?;
        let (_, context) = get_current_internal(&app)?;
        if !snapshot_matches_design(&file, &context) {
            return Err(CommandError::new(
                "CM_SNAPSHOT_DESIGN_MISMATCH",
                "The last-apply snapshot belongs to a different design.",
                format!(
                    "Snapshot: {} ({}); active design: {} ({})",
                    file.design_name, file.design_path, context.design_name, context.design_path
                ),
            ));
        }
        let expression = build_rollback_expression(&file.snapshot, file.created.as_ref(), refresh_drc)?;
        let backup_path = create_backup(context.design_path.trim(), "pre_cm_rollback")?;
        let backup_string = backup_path.to_string_lossy().to_string();
        let mut parsed =
            match execute_skill_report(&app, &expression, "boomflow_CM_Rollback", 240_000) {
            Ok(value) => value,
            Err(error) => {
                return Err(CommandError::new(
                    error.code,
                    error.message,
                    format!(
                        "{} (backup: {}; snapshot saved at {})",
                        error.detail.trim(),
                        backup_string,
                        file.saved_at
                    ),
                ));
            }
        };
        let results: Vec<Value> = parsed
            .get("results")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let summary = summarize_results(&results);
        let skill_ok = parsed.get("ok").and_then(Value::as_bool).unwrap_or(false);
        let skill_warnings = value_string_array(&parsed, "warnings");
        let skill_notes = value_string_array(&parsed, "notes");
        let ok = rollback_report_ok(skill_ok, &summary, &skill_warnings);
        let mut warnings: Vec<String> = vec![
            "Rollback is best-effort and is not Allegro native Undo; overrides, Region, Match Group, Pin Pair and custom properties are not restored."
                .to_string(),
            "Rollback cleanup matches objects recorded as newly created by the last apply by name and only when still unreferenced; if one of those objects was deleted and recreated with the same name after apply, it may be affected."
                .to_string(),
        ];
        if file.created.is_none() {
            warnings.push(
                "This snapshot has no record of objects created by the last apply; rollback will restore snapshot values but will not delete newly created objects."
                    .to_string(),
            );
        }
        merge_strings(&mut warnings, &skill_warnings);
        merge_strings(&mut warnings, &file.snapshot.warnings);
        if ok {
            if let Err(error) = fs::remove_file(snapshot_path(&dir)) {
                if error.kind() != std::io::ErrorKind::NotFound {
                    warnings.push(format!(
                        "Rollback completed but the consumed last-apply snapshot could not be removed: {error}"
                    ));
                }
            }
        } else {
            warnings.push(
                "Rollback reported issues; the last-apply snapshot was kept so rollback can be reviewed or retried."
                    .to_string(),
            );
        }
        if let Some(object) = parsed.as_object_mut() {
            object.insert("ok".to_string(), Value::Bool(ok));
            object.insert("summary".to_string(), serde_json::to_value(&summary).unwrap_or(Value::Null));
            object.insert("changed".to_string(), Value::Bool(summary.changed));
            object.insert(
                "designModified".to_string(),
                Value::Bool(context.design_modified || summary.changed),
            );
            object.insert("warnings".to_string(), json!(warnings));
            object.insert("notes".to_string(), json!(skill_notes));
            object.insert("backupPath".to_string(), json!(backup_string));
            object.insert("templateId".to_string(), json!(file.template_id));
            object.insert("templateName".to_string(), json!(file.template_name));
            object.insert("snapshotSavedAt".to_string(), json!(file.saved_at));
            object.insert("snapshotDesignName".to_string(), json!(file.design_name));
            object.insert("snapshotDesignPath".to_string(), json!(file.design_path));
        }
        Ok(parsed)
    })
    .await
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_template() -> CmTemplate {
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "id": "",
            "name": "Sample CM",
            "description": "test template",
            "source": "custom",
            "sourceDesign": "",
            "netClasses": [{
                "name": "hs",
                "domains": ["electrical", "physical"],
                "memberPatterns": ["USB_*", "usb_*"],
                "physicalCset": "pcs",
                "spacingCset": "",
                "electricalCset": "ecs"
            }],
            "physicalCsets": [{
                "name": "pcs",
                "layers": [{"layer": "TOP", "values": [{"name": "width_min", "value": "5"}]}],
                "vias": ["via8"]
            }],
            "spacingCsets": [{
                "name": "scs",
                "layers": [{"layer": "TOP", "values": [{"name": "line_line", "value": "5"}]}]
            }],
            "electricalCsets": [{
                "name": "ecs",
                "values": [{"name": "IMPEDANCE_RULE", "value": "ALL:ALL:50:10%"}]
            }],
            "classClassRules": [{"class1": "hs", "class2": "power", "spacingCset": "scs"}],
            "diffPairAuto": [{"prefix": "USB_", "posSuffix": "+", "negSuffix": "-", "physicalCset": "pcs", "spacingCset": ""}],
            "diffPairExplicit": [{"name": "CLK_DP", "posNet": "CLK+", "negNet": "CLK-", "physicalCset": "", "spacingCset": "scs"}]
        }))
        .unwrap()
    }

    #[test]
    fn normalize_template_sorts_domains_and_dedupes_patterns() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).unwrap();
        assert_eq!(template.net_classes[0].name, "HS");
        assert_eq!(
            template.net_classes[0].domains,
            vec!["physical".to_string(), "electrical".to_string()]
        );
        assert_eq!(template.net_classes[0].member_patterns.len(), 1);
        assert_eq!(template.physical_csets[0].vias, vec!["VIA8".to_string()]);
        assert_eq!(template.diff_pair_explicit[0].name, "CLK_DP");
    }

    #[test]
    fn validation_rejects_duplicate_and_default_csets() {
        let mut template = sample_template();
        template.physical_csets.push(CmPhysicalCset {
            name: "DEFAULT".to_string(),
            layers: vec![CmLayerConstraints {
                layer: "TOP".to_string(),
                values: vec![CmConstraintValue {
                    name: "width_min".to_string(),
                    value: "5".to_string(),
                }],
            }],
            vias: Vec::new(),
        });
        assert!(normalize_validate_template(&mut template).is_err());

        let mut template = sample_template();
        template.diff_pair_auto[0].neg_suffix = "+".to_string();
        assert!(normalize_validate_template(&mut template).is_err());
    }

    #[test]
    fn template_storage_roundtrip_and_import() {
        let dir = std::env::temp_dir().join(format!("boomflow-cm-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let mut template = sample_template();
        normalize_validate_template(&mut template).unwrap();
        let saved = save_template_in(&dir, template).unwrap();
        assert!(!saved.id.is_empty());
        let loaded = get_template_in(&dir, &saved.id).unwrap();
        assert_eq!(loaded.name, saved.name);
        let summaries = list_templates_in(&dir).unwrap();
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].physical_cset_count, 1);
        delete_template_in(&dir, &saved.id).unwrap();
        assert!(get_template_in(&dir, &saved.id).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn imported_template_resets_identity_and_validates() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).unwrap();
        template.id = "old-id".to_string();
        let text = serde_json::to_string(&template).unwrap();
        let parsed = parse_imported_template(&text, Some("Imported CM")).unwrap();
        assert!(parsed.id.is_empty());
        assert_eq!(parsed.name, "Imported CM");
        assert_eq!(parsed.created_at, 0);
    }

    #[test]
    fn values_equal_handles_numeric_tolerance_and_case() {
        assert!(cm_values_equal("5", "5.0000"));
        assert!(cm_values_equal("TOP", " top "));
        assert!(!cm_values_equal("5", "5.01"));
        assert!(cm_values_equal(".5", "0.5"));
        assert!(!cm_values_equal("ALL:ALL:50:10%", "ALL:ALL:50:5%"));
    }

    #[test]
    fn values_equal_canonicalizes_booleans_units_and_colon_fields() {
        assert!(cm_values_equal("t", "true"));
        assert!(cm_values_equal("nil", "FALSE"));
        assert!(!cm_values_equal("t", "nil"));
        assert!(cm_values_equal("10 mils", "0.254 mm"));
        assert!(cm_values_equal("0.2540 mm", "0.254 mm"));
        assert!(!cm_values_equal("10 mils", "10 mm"));
        assert!(cm_values_equal("ALL:ALL:50:10%", "ALL:ALL:50.0:10%"));
        assert!(!cm_values_equal("ALL:ALL:50:10%", "ALL:ALL:60:10%"));
        assert!(!cm_values_equal("ALL:ALL:50", "ALL:ALL:50:10%"));
    }

    #[test]
    fn validation_rejects_non_ascii_diff_prefix_and_vias_layer_constraint() {
        let mut template = sample_template();
        template.diff_pair_auto[0].prefix = "差分_".to_string();
        let error = normalize_validate_template(&mut template).unwrap_err();
        assert!(error.detail.contains("prefix"));

        let mut template = sample_template();
        template.physical_csets[0].layers[0]
            .values
            .push(CmConstraintValue {
                name: "VIAS".to_string(),
                value: "VIA8".to_string(),
            });
        let error = normalize_validate_template(&mut template).unwrap_err();
        assert!(error.detail.contains("layer-independent"));

        let mut template = sample_template();
        template.spacing_csets[0].layers[0]
            .values
            .push(CmConstraintValue {
                name: "vias".to_string(),
                value: "0".to_string(),
            });
        let error = normalize_validate_template(&mut template).unwrap_err();
        assert!(error.detail.contains("layer-independent"));
    }

    #[test]
    fn apply_and_rollback_reject_non_ascii_text_before_building_skill() {
        let mut apply = CmApplyLists::default();
        apply.net_classes.push(CmNetClassApplyItem {
            name: "HS".to_string(),
            domains: vec!["electrical".to_string()],
            matched_nets: vec!["电源_1".to_string()],
            ..Default::default()
        });
        let error = build_apply_expression(&apply, false).unwrap_err();
        assert_eq!(error.code, "CM_SKILL_TEXT_UNSUPPORTED");
        assert!(error.detail.contains("Matched net name"));
        assert!(error.detail.contains("电源_1"));

        let mut snapshot = CmSnapshot::default();
        snapshot.net_classes.push(CmNetClassSnapshot {
            name: "HS".to_string(),
            members: vec!["网络".to_string()],
            ..Default::default()
        });
        let error = build_rollback_expression(&snapshot, None, false).unwrap_err();
        assert_eq!(error.code, "CM_SKILL_TEXT_UNSUPPORTED");
        assert!(error.detail.contains("Snapshot NetClass member"));
    }

    #[test]
    fn unlisted_layer_fields_ignore_layer_independent_vias() {
        let mut existing = HashMap::new();
        existing.insert("VIAS".to_string(), "VIA8".to_string());
        existing.insert("WIDTH_MAX".to_string(), "12".to_string());
        let template_layer = CmLayerConstraints {
            layer: "TOP".to_string(),
            values: vec![CmConstraintValue {
                name: "width_min".to_string(),
                value: "5".to_string(),
            }],
        };
        let mut fields = Vec::new();
        append_unlisted_layer_fields(&mut fields, &existing, &template_layer, None, &["width_max"]);
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].field, "TOP/WIDTH_MAX");
        assert_eq!(fields[0].after, "0");
    }

    #[test]
    fn failed_results_only_count_changes_that_may_have_mutated_board() {
        let failed_with_fields = json!({
            "status": "failed",
            "action": "update",
            "fields": [{"field": "TOP/width_min"}]
        });
        assert!(result_has_changes(&failed_with_fields));
        let failed_action_only = json!({
            "status": "failed",
            "action": "create",
            "created": false,
            "fields": []
        });
        assert!(!result_has_changes(&failed_action_only));
        let applied_create = json!({"status": "applied", "action": "create"});
        assert!(result_has_changes(&applied_create));
    }

    #[test]
    fn skill_result_json_calls_use_sixteen_arguments() {
        let source = include_str!("../../../Cadence/allegro/tools/constraint_manager.il");
        let bytes = source.as_bytes();
        let mut chars: Vec<u8> = Vec::with_capacity(bytes.len());
        let mut index = 0usize;
        let mut in_string = false;
        let mut in_comment = false;
        while index < bytes.len() {
            let ch = bytes[index];
            if in_comment {
                in_comment = ch != b'\n';
                if !in_comment {
                    chars.push(b'\n');
                }
                index += 1;
                continue;
            }
            if in_string {
                if ch == b'\\' && index + 1 < bytes.len() {
                    index += 2;
                    continue;
                }
                if ch == b'"' {
                    in_string = false;
                }
                index += 1;
                continue;
            }
            if ch == b';' {
                in_comment = true;
                index += 1;
                continue;
            }
            if ch == b'"' {
                in_string = true;
                chars.push(b'x');
                index += 1;
                continue;
            }
            chars.push(ch);
            index += 1;
        }
        let text = String::from_utf8(chars).unwrap();
        let needle = "boomflow_cm_result_json";
        let mut search_from = 0usize;
        let mut calls = 0usize;
        while let Some(offset) = text[search_from..].find(needle) {
            let start = search_from + offset;
            search_from = start + needle.len();
            let before = text[..start].chars().next_back().unwrap_or(' ');
            if before.is_ascii_alphanumeric() || before == '_' {
                continue;
            }
            let mut cursor = search_from;
            let trimmed = text[cursor..].trim_start();
            cursor += text[cursor..].len() - trimmed.len();
            if !text[cursor..].starts_with('(') {
                continue;
            }
            cursor += 1;
            let mut depth = 1usize;
            let mut args = 1usize;
            let mut has_token = false;
            for ch in text[cursor..].chars() {
                if depth == 1 && !ch.is_whitespace() {
                    has_token = true;
                }
                match ch {
                    '(' => depth += 1,
                    ')' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    ' ' | '\t' | '\n' | '\r' => {
                        if depth == 1 && has_token {
                            args += 1;
                            has_token = false;
                        }
                    }
                    _ => {}
                }
            }
            assert_eq!(
                depth, 0,
                "boomflow_cm_result_json call at byte {start} is not closed"
            );
            assert_eq!(
                args, 16,
                "boomflow_cm_result_json call at byte {start} passed {args} arguments"
            );
            calls += 1;
        }
        assert!(calls >= 20, "expected many result JSON calls, found {calls}");
    }

    #[test]
    fn validation_rejects_non_ascii_unknown_domains_and_bad_numbers() {
        let mut template = sample_template();
        template.net_classes[0].member_patterns = vec!["电源_*".to_string()];
        let error = normalize_validate_template(&mut template).unwrap_err();
        assert!(error.detail.contains("member pattern"));

        for bad in [".5", "5.", "NaN", "inf", "1e999"] {
            let mut template = sample_template();
            template.physical_csets[0].layers[0].values[0].value = bad.to_string();
            assert!(
                normalize_validate_template(&mut template).is_err(),
                "expected numeric validation to reject {bad}"
            );
        }

        let mut template = sample_template();
        template.net_classes[0].domains = vec!["physical".to_string(), "sameNet".to_string()];
        let error = normalize_validate_template(&mut template).unwrap_err();
        assert!(error.detail.contains("Unknown constraint domain"));

        let mut template = sample_template();
        template.electrical_csets[0].values[0].value = "电源".to_string();
        assert!(normalize_validate_template(&mut template).is_err());

        let mut template = sample_template();
        template.physical_csets[0].layers[0].layer = "顶层".to_string();
        assert!(normalize_validate_template(&mut template).is_err());
    }

    #[test]
    fn plans_unlisted_constraint_resets_and_clears_instead_of_reuse() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).unwrap();
        let mut context = CmBoardContext::default();
        context.physical_csets = vec![
            CmPhysicalCset {
                name: "PCS".to_string(),
                layers: vec![CmLayerConstraints {
                    layer: "TOP".to_string(),
                    values: vec![
                        CmConstraintValue {
                            name: "width_min".to_string(),
                            value: "5".to_string(),
                        },
                        CmConstraintValue {
                            name: "width_max".to_string(),
                            value: "10".to_string(),
                        },
                    ],
                }],
                vias: vec!["VIA8".to_string()],
            },
            CmPhysicalCset {
                name: "DEFAULT".to_string(),
                layers: vec![CmLayerConstraints {
                    layer: "TOP".to_string(),
                    values: vec![
                        CmConstraintValue {
                            name: "width_min".to_string(),
                            value: "5".to_string(),
                        },
                        CmConstraintValue {
                            name: "width_max".to_string(),
                            value: "0".to_string(),
                        },
                    ],
                }],
                vias: Vec::new(),
            },
        ];
        context.spacing_csets = vec![
            CmSpacingCset {
                name: "SCS".to_string(),
                layers: vec![CmLayerConstraints {
                    layer: "TOP".to_string(),
                    values: vec![
                        CmConstraintValue {
                            name: "line_line".to_string(),
                            value: "5".to_string(),
                        },
                        CmConstraintValue {
                            name: "line_width".to_string(),
                            value: "5".to_string(),
                        },
                    ],
                }],
            },
            CmSpacingCset {
                name: "DEFAULT".to_string(),
                layers: vec![CmLayerConstraints {
                    layer: "TOP".to_string(),
                    values: vec![
                        CmConstraintValue {
                            name: "line_line".to_string(),
                            value: "5".to_string(),
                        },
                        CmConstraintValue {
                            name: "line_width".to_string(),
                            value: "6".to_string(),
                        },
                    ],
                }],
            },
        ];
        context.electrical_csets = vec![CmElectricalCset {
            name: "ECS".to_string(),
            values: vec![
                CmConstraintValue {
                    name: "IMPEDANCE_RULE".to_string(),
                    value: "ALL:ALL:50:10%".to_string(),
                },
                CmConstraintValue {
                    name: "PROPAGATION_DELAY".to_string(),
                    value: "1000".to_string(),
                },
            ],
        }];

        let (physical, _) = plan_physical_csets(&template, &context);
        assert_eq!(physical[0].status, "planned");
        assert_eq!(physical[0].action, "update");
        assert!(physical[0]
            .fields
            .iter()
            .any(|field| field.field == "TOP/WIDTH_MAX" && field.before == "10" && field.after == "0"));

        let (spacing, _) = plan_spacing_csets(&template, &context);
        assert_eq!(spacing[0].status, "planned");
        assert_eq!(spacing[0].action, "update");
        assert!(spacing[0]
            .fields
            .iter()
            .any(|field| field.field == "TOP/LINE_WIDTH" && field.before == "5" && field.after == "6"));

        let (electrical, _) = plan_electrical_csets(&template, &context);
        assert_eq!(electrical[0].status, "planned");
        assert_eq!(electrical[0].action, "update");
        assert!(electrical[0]
            .fields
            .iter()
            .any(|field| field.field == "PROPAGATION_DELAY"
                && field.before == "1000"
                && field.after.is_empty()));
    }

    #[test]
    fn preview_classifies_moves_for_new_netclass_and_warns_overlapping_template_classes() {
        let mut template = sample_template();
        template.net_classes = vec![
            CmNetClass {
                name: "HS".to_string(),
                domains: vec!["spacing".to_string()],
                member_patterns: vec!["USB_*".to_string()],
                physical_cset: String::new(),
                spacing_cset: String::new(),
                electrical_cset: String::new(),
            },
            CmNetClass {
                name: "OTHER".to_string(),
                domains: vec!["spacing".to_string()],
                member_patterns: vec!["USB_DP".to_string()],
                physical_cset: String::new(),
                spacing_cset: String::new(),
                electrical_cset: String::new(),
            },
        ];
        normalize_validate_template(&mut template).unwrap();
        let mut context = CmBoardContext::default();
        context.net_classes = vec![CmNetClassInfo {
            name: "OLD".to_string(),
            domains: vec!["spacing".to_string()],
            members: vec!["USB_DP".to_string(), "USB_DM".to_string()],
            ..Default::default()
        }];
        let mut matches = HashMap::new();
        matches.insert(
            "USB_*".to_string(),
            CmMatchPatternResult {
                pattern: "USB_*".to_string(),
                count: 2,
                matched_nets: vec!["USB_DP".to_string(), "USB_DM".to_string()],
            },
        );
        matches.insert(
            "USB_DP".to_string(),
            CmMatchPatternResult {
                pattern: "USB_DP".to_string(),
                count: 1,
                matched_nets: vec!["USB_DP".to_string()],
            },
        );
        let (plans, warnings) = plan_net_classes(
            &template,
            &context,
            Some(&matches),
            None,
            &HashSet::new(),
            &HashSet::new(),
            &HashSet::new(),
        );
        assert_eq!(plans[0].status, "planned");
        assert_eq!(plans[0].action, "create");
        assert!(plans[0].added_nets.is_empty());
        assert_eq!(
            plans[0].moved_nets,
            vec!["USB_DP".to_string(), "USB_DM".to_string()]
        );
        assert!(plans[0]
            .warnings
            .iter()
            .any(|item| item.contains("also matched by NetClass 'OTHER'")));
        assert!(plans[1]
            .warnings
            .iter()
            .any(|item| item.contains("also matched by NetClass 'HS'")));
        assert!(warnings.iter().any(|item| item.contains("also matched by NetClass")));
    }

    #[test]
    fn auto_diff_pair_preview_matches_suffix_bus_pairs_and_skips_zero_matches() {
        let mut template = sample_template();
        template.diff_pair_auto = vec![
            CmDiffPairAutoRule {
                prefix: "USB_".to_string(),
                pos_suffix: "+".to_string(),
                neg_suffix: "-".to_string(),
                physical_cset: String::new(),
                spacing_cset: String::new(),
            },
            CmDiffPairAutoRule {
                prefix: "DP_".to_string(),
                pos_suffix: "_P".to_string(),
                neg_suffix: "_N".to_string(),
                physical_cset: String::new(),
                spacing_cset: String::new(),
            },
            CmDiffPairAutoRule {
                prefix: "CLK_".to_string(),
                pos_suffix: "+".to_string(),
                neg_suffix: "-".to_string(),
                physical_cset: String::new(),
                spacing_cset: String::new(),
            },
            CmDiffPairAutoRule {
                prefix: "NOPE_".to_string(),
                pos_suffix: "_POS".to_string(),
                neg_suffix: "_NEG".to_string(),
                physical_cset: String::new(),
                spacing_cset: String::new(),
            },
        ];
        normalize_validate_template(&mut template).unwrap();
        assert!(collect_preview_patterns(&template).iter().any(|item| item == "*"));

        let mut matches = HashMap::new();
        matches.insert(
            "*".to_string(),
            CmMatchPatternResult {
                pattern: "*".to_string(),
                count: 9,
                matched_nets: vec![
                    "USB_D+".to_string(),
                    "USB_D-".to_string(),
                    "DATA_P<1>".to_string(),
                    "DATA_N<1>".to_string(),
                    "CLK+".to_string(),
                    "CLK-".to_string(),
                    "GND".to_string(),
                    "BAT".to_string(),
                    "X_P<1>".to_string(),
                ],
            },
        );
        let plans = plan_diff_pair_auto(
            &template,
            Some(&matches),
            &HashSet::new(),
            &HashSet::new(),
        );
        assert_eq!(plans.len(), 4);
        assert_eq!(plans[0].status, "planned");
        assert_eq!(plans[0].matched_count, 2);
        assert_eq!(plans[0].matched_pairs[0].name, "USB_CLK");
        assert_eq!(plans[0].matched_pairs[0].pos_net, "CLK+");
        assert_eq!(plans[0].matched_pairs[0].neg_net, "CLK-");
        assert_eq!(plans[0].matched_pairs[1].name, "USB_USB_D");
        assert_eq!(plans[0].matched_pairs[1].pos_net, "USB_D+");
        assert_eq!(plans[0].matched_pairs[1].neg_net, "USB_D-");
        assert_eq!(plans[1].status, "planned");
        assert_eq!(plans[1].matched_count, 1);
        assert_eq!(plans[1].matched_pairs[0].name, "DP_DATA1");
        assert_eq!(plans[1].matched_pairs[0].pos_net, "DATA_P<1>");
        assert_eq!(plans[1].matched_pairs[0].neg_net, "DATA_N<1>");
        assert_eq!(plans[2].status, "planned");
        assert_eq!(plans[2].matched_count, 2);
        assert_eq!(plans[2].matched_pairs[0].name, "CLK_CLK");
        assert_eq!(plans[3].status, "skipped");
        assert_eq!(plans[3].action, "skip");
        assert_eq!(plans[3].matched_count, 0);
        assert!(plans[3].reason.contains("No networks matched"));
        assert!(plans[3].warnings.iter().any(|item| item.contains("No nets matched")));
    }

    #[test]
    fn report_parser_accepts_ok_false_results_and_rejects_fatal_errors() {
        let report = json!({
            "ok": false,
            "results": [{"category":"physical_cset","name":"P","status":"partial"}],
            "warnings": []
        });
        let parsed = validate_skill_report_payload(report).unwrap();
        assert_eq!(parsed["ok"], false);
        assert_eq!(parsed["results"].as_array().unwrap().len(), 1);

        let fatal = json!({ "ok": false, "error": "No design is open." });
        let error = validate_skill_report_payload(fatal).unwrap_err();
        assert_eq!(error.code, "CM_COMMAND_FAILED");
        assert!(error.message.contains("No design is open"));

        let missing = json!({ "ok": true });
        assert!(validate_skill_report_payload(missing).is_err());
    }

    #[test]
    fn rollback_ok_requires_clean_results_and_no_skill_warnings() {
        let mut summary = CmApplySummary::default();
        assert!(rollback_report_ok(true, &summary, &[]));
        assert!(!rollback_report_ok(false, &summary, &[]));
        assert!(!rollback_report_ok(
            true,
            &summary,
            &["Skipped deleting NetClass 'X' created by the last apply because it is still referenced.".to_string()]
        ));
        summary.skipped = 1;
        assert!(!rollback_report_ok(true, &summary, &[]));
    }

    #[test]
    fn storage_recovers_a_missing_template_file_from_backup() {
        let dir = std::env::temp_dir().join(format!("boomflow-cm-recover-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let mut template = sample_template();
        normalize_validate_template(&mut template).unwrap();
        let saved = save_template_in(&dir, template.clone()).unwrap();
        template.id = saved.id.clone();
        template.name = "Updated CM".to_string();
        let updated = save_template_in(&dir, template).unwrap();
        let path = template_file_path(&dir, &updated.id);
        assert!(backup_path(&path).is_file());
        fs::remove_file(&path).unwrap();
        let listed = list_templates_in(&dir).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, updated.id);
        assert!(path.is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn snapshot_file_roundtrip_info() {
        let file = CmSnapshotFile {
            schema_version: 1,
            saved_at: 42,
            template_id: "t".to_string(),
            template_name: "T".to_string(),
            design_name: "board".to_string(),
            design_path: "C:/x/board.brd".to_string(),
            backup_path: "C:/x/.boomflow_backup/board_pre_cm_1.brd".to_string(),
            snapshot: CmSnapshot {
                physical_csets: vec![CmPhysicalCset {
                    name: "P".to_string(),
                    layers: Vec::new(),
                    vias: vec!["V".to_string()],
                }],
                spacing_csets: Vec::new(),
                electrical_csets: Vec::new(),
                net_classes: vec![CmNetClassSnapshot {
                    name: "N".to_string(),
                    domains: vec!["spacing".to_string()],
                    members: vec!["NET1".to_string()],
                    ..Default::default()
                }],
                class_tables: Vec::new(),
                diff_pairs: vec!["DP".to_string()],
                nets: Vec::new(),
                warnings: vec!["w".to_string()],
            },
            created: Some(CmCreatedObjects {
                physical_csets: vec!["P".to_string()],
                spacing_csets: Vec::new(),
                electrical_csets: Vec::new(),
                net_classes: vec!["N".to_string()],
                class_tables: Vec::new(),
                diff_pairs: vec!["DP2".to_string()],
            }),
        };
        let text = serde_json::to_string(&file).unwrap();
        let parsed: CmSnapshotFile = serde_json::from_str(&text).unwrap();
        let info = snapshot_info(&parsed);
        assert_eq!(info.physical_cset_count, 1);
        assert_eq!(info.net_class_count, 1);
        assert_eq!(info.diff_pair_count, 1);
        assert_eq!(info.warnings, vec!["w".to_string()]);
        assert_eq!(
            parsed.created.as_ref().map(|item| item.physical_csets.clone()),
            Some(vec!["P".to_string()])
        );
    }

    #[test]
    fn summary_counts_reuse_and_changes() {
        let results = vec![
            json!({"category":"physical_cset","name":"P","status":"applied","action":"update","created":false,"fields":[{"field":"TOP/width_min","before":"4","after":"5"}],"warnings":[],"notes":[]}),
            json!({"category":"netclass","name":"NC","status":"applied","action":"reuse","created":false,"fields":[],"warnings":[],"notes":[]}),
            json!({"category":"class_class","name":"A <-> B","status":"conflict","action":"skip","created":false,"fields":[],"warnings":[],"notes":[]}),
        ];
        let summary = summarize_results(&results);
        assert_eq!(summary.total, 3);
        assert_eq!(summary.applied, 1);
        assert_eq!(summary.reused, 1);
        assert_eq!(summary.conflict, 1);
        assert!(summary.changed);
    }

    #[test]
    fn cm_skill_tool_matches_bridge_tool_file() {
        assert_eq!(CM_SKILL_TOOL, "constraint_manager");
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("Cadence")
            .join("allegro")
            .join("tools")
            .join("constraint_manager.il");
        assert!(path.is_file(), "missing {}", path.display());
        let source = fs::read(&path).unwrap();
        assert!(
            source.iter().all(|byte| byte.is_ascii()),
            "constraint_manager.il must stay pure ASCII"
        );
        let text = String::from_utf8(source).unwrap();
        assert!(text.contains("procedure( boomflow_CM_Apply("));
        assert!(text.contains("procedure( boomflow_CM_CaptureSnapshot("));
        assert!(text.contains("procedure( boomflow_CM_Rollback("));
        assert!(text.contains("createdPhys createdSpace createdElec createdNc createdCc createdDp"));
    }

    #[test]
    fn deserializes_float_formatted_integers_in_context_and_matches() {
        let context: CmBoardContext = serde_json::from_value(json!({
            "designName": "board",
            "accuracy": 1.000000,
            "diffPairCount": 3.000000,
            "netCount": 156.000000,
            "netWithPropsCount": 0.000000,
            "ignoredClassTableCount": 2.000000,
            "netClasses": [{
                "name": "HS",
                "members": ["NET1"],
                "nonNetMemberCount": 3.000000
            }]
        }))
        .unwrap();
        assert_eq!(context.accuracy, 1);
        assert_eq!(context.diff_pair_count, 3);
        assert_eq!(context.net_count, 156);
        assert_eq!(context.net_with_props_count, 0);
        assert_eq!(context.ignored_class_table_count, 2);
        assert_eq!(context.net_classes[0].non_net_member_count, 3);

        let matches: CmMatchResponse = serde_json::from_value(json!({
            "patterns": [{
                "pattern": "USB_*",
                "count": 2.000000,
                "matchedNets": ["USB_D+", "USB_D-"]
            }],
            "matchedNets": ["USB_D+", "USB_D-"],
            "count": 2.000000
        }))
        .unwrap();
        assert_eq!(matches.patterns[0].count, 2);
        assert_eq!(matches.patterns[0].matched_nets.len(), 2);
    }

    #[test]
    fn rejects_unsupported_schema_version_everywhere() {
        let mut template = sample_template();
        template.schema_version = 2;
        let error = normalize_validate_template(&mut template).unwrap_err();
        assert!(error.detail.contains("Unsupported schemaVersion 2"));

        let text = serde_json::to_string(&sample_template())
            .unwrap()
            .replace("\"schemaVersion\":1", "\"schemaVersion\":2");
        assert!(parse_imported_template(&text, None).is_err());

        let dir = std::env::temp_dir().join(format!("boomflow-cm-schema-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let mut bad = sample_template();
        bad.schema_version = 99;
        assert!(save_template_in(&dir, bad).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn plan_skips_new_netclass_with_zero_network_matches_and_warns() {
        let mut template = sample_template();
        template.net_classes = vec![CmNetClass {
            name: "ORPHAN".to_string(),
            domains: vec!["electrical".to_string()],
            member_patterns: vec!["NO_SUCH_*".to_string()],
            physical_cset: String::new(),
            spacing_cset: String::new(),
            electrical_cset: String::new(),
        }];
        template.physical_csets.clear();
        template.class_class_rules.clear();
        template.diff_pair_auto.clear();
        template.diff_pair_explicit.clear();
        normalize_validate_template(&mut template).unwrap();
        let mut matches = std::collections::HashMap::new();
        matches.insert(
            "NO_SUCH_*".to_string(),
            CmMatchPatternResult {
                pattern: "NO_SUCH_*".to_string(),
                count: 0,
                matched_nets: Vec::new(),
            },
        );
        let context = CmBoardContext::default();
        let (plans, warnings) = plan_net_classes(
            &template,
            &context,
            Some(&matches),
            None,
            &HashSet::new(),
            &HashSet::new(),
            &HashSet::new(),
        );
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].status, "skipped");
        assert_eq!(plans[0].action, "skip");
        assert!(plans[0].reason.contains("No networks matched"));
        assert!(plans[0].warnings.iter().any(|item| item.contains("matched no networks")));
        assert!(warnings.iter().any(|item| item.contains("matched no networks")));
    }

    #[test]
    fn capture_sanitizes_board_objects_and_reports_uncaptured_scope() {
        let mut context = CmBoardContext::default();
        context.design_name = "test-board".to_string();
        context.physical_csets = vec![
            CmPhysicalCset {
                name: "DEFAULT".to_string(),
                ..Default::default()
            },
            CmPhysicalCset {
                name: " p1 ".to_string(),
                layers: vec![CmLayerConstraints {
                    layer: " TOP ".to_string(),
                    values: vec![
                        CmConstraintValue {
                            name: " ".to_string(),
                            value: "5".to_string(),
                        },
                        CmConstraintValue {
                            name: " width_min ".to_string(),
                            value: " 5 ".to_string(),
                        },
                    ],
                }],
                vias: vec![" via8 ".to_string(), "VIA8".to_string(), "".to_string()],
            },
            CmPhysicalCset {
                name: "empty".to_string(),
                layers: vec![CmLayerConstraints {
                    layer: "TOP".to_string(),
                    values: vec![CmConstraintValue {
                        name: "width_min".to_string(),
                        value: "".to_string(),
                    }],
                }],
                vias: vec!["".to_string()],
            },
        ];
        context.spacing_csets = vec![
            CmSpacingCset {
                name: "DEFAULT".to_string(),
                ..Default::default()
            },
            CmSpacingCset {
                name: " scs ".to_string(),
                layers: vec![CmLayerConstraints {
                    layer: "BOTTOM".to_string(),
                    values: vec![CmConstraintValue {
                        name: " line_line ".to_string(),
                        value: " 6 ".to_string(),
                    }],
                }],
            },
            CmSpacingCset {
                name: "empty".to_string(),
                layers: Vec::new(),
            },
        ];
        context.electrical_csets = vec![
            CmElectricalCset {
                name: "ecs".to_string(),
                values: vec![CmConstraintValue {
                    name: " IMPEDANCE_RULE ".to_string(),
                    value: " ALL:ALL:50:10% ".to_string(),
                }],
            },
            CmElectricalCset {
                name: "empty".to_string(),
                values: Vec::new(),
            },
        ];
        context.net_classes = vec![CmNetClassInfo {
            name: " hs ".to_string(),
            domains: vec!["ELECTRICAL".to_string()],
            members: vec![" usb_* ".to_string(), "".to_string()],
            non_net_member_count: 2,
            ..Default::default()
        }];
        context.class_tables = vec![
            CmClassTableInfo {
                class1: "hs".to_string(),
                class2: "power".to_string(),
                spacing_cset: "".to_string(),
            },
            CmClassTableInfo {
                class1: "hs".to_string(),
                class2: "power".to_string(),
                spacing_cset: " scs ".to_string(),
            },
        ];
        context.ignored_class_table_count = 2;

        let (template, warnings) = capture_template_from_context(&context);
        assert_eq!(template.physical_csets.len(), 1);
        assert_eq!(template.physical_csets[0].name, "P1");
        assert_eq!(template.physical_csets[0].layers[0].layer, "TOP");
        assert_eq!(template.physical_csets[0].layers[0].values.len(), 1);
        assert_eq!(template.physical_csets[0].layers[0].values[0].name, "width_min");
        assert_eq!(template.physical_csets[0].layers[0].values[0].value, "5");
        assert_eq!(template.physical_csets[0].vias, vec!["VIA8".to_string()]);
        assert_eq!(template.spacing_csets.len(), 1);
        assert_eq!(template.spacing_csets[0].name, "SCS");
        assert_eq!(template.electrical_csets.len(), 1);
        assert_eq!(template.electrical_csets[0].name, "ECS");
        assert_eq!(template.electrical_csets[0].values[0].value, "ALL:ALL:50:10%");
        assert_eq!(template.net_classes.len(), 1);
        assert_eq!(template.net_classes[0].name, "HS");
        assert_eq!(template.net_classes[0].domains, vec!["electrical".to_string()]);
        assert_eq!(template.net_classes[0].member_patterns, vec!["usb_*".to_string()]);
        assert_eq!(template.class_class_rules.len(), 1);
        assert_eq!(template.class_class_rules[0].spacing_cset, "SCS");
        assert!(template.description.is_empty());
        assert!(warnings.iter().any(|item| item.contains("without a spacing CSet")));
        assert!(warnings.iter().any(|item| item.contains("region-based")));
        assert!(warnings.iter().any(|item| item.contains("Overrides")));
        assert!(warnings.iter().any(|item| item.contains("non-net NetClass member")));
    }

    #[test]
    fn capture_notes_validation_issues_before_saving() {
        let mut context = CmBoardContext::default();
        context.design_name = "board".to_string();
        context.net_classes = vec![CmNetClassInfo {
            name: "bad name".to_string(),
            domains: vec!["physical".to_string()],
            members: vec!["*".to_string()],
            ..Default::default()
        }];
        let (template, warnings) = capture_template_from_context(&context);
        assert!(template.description.is_empty());
        assert!(warnings
            .iter()
            .any(|item| item.contains("requires review before saving or applying")));
        assert_eq!(template.net_classes[0].name, "BAD NAME");
        assert!(normalize_validate_template(&mut template.clone()).is_err());
    }

    #[test]
    fn merge_apply_results_tracks_ok_changed_and_design_modified() {
        let mut preview = CmPreview::default();
        preview.net_classes = vec![CmNetClassPlan {
            category: "netclass".to_string(),
            name: "HS".to_string(),
            action: "update".to_string(),
            status: "planned".to_string(),
            ..Default::default()
        }];
        let mut parsed = json!({
            "ok": true,
            "results": [{
                "category": "netclass",
                "name": "HS",
                "status": "applied",
                "action": "update",
                "created": false,
                "fields": [{"field": "PHYSICAL_CONSTRAINT_SET", "before": "", "after": "PCS"}],
                "warnings": [],
                "notes": []
            }],
            "changed": false,
            "designModified": false
        });
        merge_apply_results(&mut parsed, &preview, false);
        assert_eq!(parsed["ok"], true);
        assert_eq!(parsed["changed"], true);
        assert_eq!(parsed["designModified"], true);
        assert_eq!(parsed["summary"]["applied"], 1);

        let mut reuse_preview = CmPreview::default();
        reuse_preview.net_classes = vec![CmNetClassPlan {
            category: "netclass".to_string(),
            name: "HS".to_string(),
            action: "reuse".to_string(),
            status: "reuse".to_string(),
            ..Default::default()
        }];
        let mut reuse_parsed = json!({ "results": [] });
        merge_apply_results(&mut reuse_parsed, &reuse_preview, false);
        assert_eq!(reuse_parsed["ok"], true);
        assert_eq!(reuse_parsed["changed"], false);
        assert_eq!(reuse_parsed["designModified"], false);
        assert_eq!(reuse_parsed["summary"]["reused"], 1);

        let mut fail_preview = CmPreview::default();
        fail_preview.physical_csets = vec![CmCsetPlan {
            category: "physical_cset".to_string(),
            name: "PCS".to_string(),
            action: "create".to_string(),
            status: "planned".to_string(),
            ..Default::default()
        }];
        let mut fail_parsed = json!({ "results": [] });
        merge_apply_results(&mut fail_parsed, &fail_preview, true);
        assert_eq!(fail_parsed["ok"], false);
        assert_eq!(fail_parsed["changed"], false);
        assert_eq!(fail_parsed["designModified"], true);
        assert_eq!(fail_parsed["summary"]["failed"], 1);

        let mut no_work_parsed = json!({});
        apply_summary_from_preview(&mut no_work_parsed, &reuse_preview, true);
        assert_eq!(no_work_parsed["ok"], true);
        assert_eq!(no_work_parsed["changed"], false);
        assert_eq!(no_work_parsed["designModified"], true);
        assert_eq!(no_work_parsed["summary"]["reused"], 1);
    }

    #[test]
    fn computes_only_newly_created_objects_for_rollback() {
        let mut before = CmSnapshot::default();
        before.physical_csets = vec![CmPhysicalCset {
            name: "P1".to_string(),
            ..Default::default()
        }];
        before.spacing_csets = vec![CmSpacingCset {
            name: "S1".to_string(),
            ..Default::default()
        }];
        before.electrical_csets = vec![CmElectricalCset {
            name: "E1".to_string(),
            ..Default::default()
        }];
        before.net_classes = vec![CmNetClassSnapshot {
            name: "NC1".to_string(),
            ..Default::default()
        }];
        before.class_tables = vec![CmClassClassRule {
            class1: "A".to_string(),
            class2: "B".to_string(),
            spacing_cset: "S1".to_string(),
        }];
        before.diff_pairs = vec!["DP1".to_string()];

        let mut after = before.clone();
        after.physical_csets.push(CmPhysicalCset {
            name: "p2".to_string(),
            ..Default::default()
        });
        after.spacing_csets.push(CmSpacingCset {
            name: "s2".to_string(),
            ..Default::default()
        });
        after.electrical_csets.push(CmElectricalCset {
            name: "e2".to_string(),
            ..Default::default()
        });
        after.net_classes.push(CmNetClassSnapshot {
            name: "nc2".to_string(),
            ..Default::default()
        });
        after.class_tables.push(CmClassClassRule {
            class1: "b".to_string(),
            class2: "a".to_string(),
            spacing_cset: "s2".to_string(),
        });
        after.class_tables.push(CmClassClassRule {
            class1: "c".to_string(),
            class2: "d".to_string(),
            spacing_cset: "s2".to_string(),
        });
        after.diff_pairs.push("dp2".to_string());

        let created = compute_created_objects(&before, &after);
        assert_eq!(created.physical_csets, vec!["P2".to_string()]);
        assert_eq!(created.spacing_csets, vec!["S2".to_string()]);
        assert_eq!(created.electrical_csets, vec!["E2".to_string()]);
        assert_eq!(created.net_classes, vec!["NC2".to_string()]);
        assert_eq!(created.class_tables, vec!["C|D|S2".to_string()]);
        assert_eq!(created.diff_pairs, vec!["DP2".to_string()]);
    }

    #[test]
    fn plans_reuse_existing_matching_csets_instead_of_updating() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).unwrap();
        let mut context = CmBoardContext::default();
        context.physical_csets = vec![CmPhysicalCset {
            name: "PCS".to_string(),
            layers: vec![CmLayerConstraints {
                layer: "TOP".to_string(),
                values: vec![CmConstraintValue {
                    name: "width_min".to_string(),
                    value: "5".to_string(),
                }],
            }],
            vias: vec!["VIA8".to_string()],
        }];
        context.spacing_csets = vec![CmSpacingCset {
            name: "SCS".to_string(),
            layers: vec![CmLayerConstraints {
                layer: "TOP".to_string(),
                values: vec![CmConstraintValue {
                    name: "line_line".to_string(),
                    value: "5".to_string(),
                }],
            }],
        }];
        context.electrical_csets = vec![CmElectricalCset {
            name: "ECS".to_string(),
            values: vec![CmConstraintValue {
                name: "IMPEDANCE_RULE".to_string(),
                value: "ALL:ALL:50:10%".to_string(),
            }],
        }];
        let (physical, _) = plan_physical_csets(&template, &context);
        let (spacing, _) = plan_spacing_csets(&template, &context);
        let (electrical, _) = plan_electrical_csets(&template, &context);
        for plan in [&physical[0], &spacing[0], &electrical[0]] {
            assert_eq!(plan.status, "reuse", "{}", plan.name);
            assert_eq!(plan.action, "reuse", "{}", plan.name);
            assert!(plan.fields.is_empty(), "{}", plan.name);
        }

        context.physical_csets[0].layers[0].values[0].value = "6".to_string();
        let (physical, _) = plan_physical_csets(&template, &context);
        assert_eq!(physical[0].status, "planned");
        assert_eq!(physical[0].action, "update");
        assert_eq!(physical[0].fields.len(), 1);
    }

    #[test]
    fn rollback_expression_passes_created_filters_and_handles_missing_marker() {
        let snapshot = CmSnapshot::default();
        let mut created = CmCreatedObjects::default();
        created.physical_csets = vec!["P".to_string()];
        created.class_tables = vec!["A|B|SCS".to_string()];
        created.diff_pairs = vec!["DP".to_string()];
        let expression = build_rollback_expression(&snapshot, Some(&created), false)
            .expect("rollback expression");
        assert_eq!(
            expression,
            "boomflow_CM_Rollback(nil nil nil nil nil nil nil (list \"P\") nil nil nil (list \"A|B|SCS\") (list \"DP\") nil)"
        );
        let legacy =
            build_rollback_expression(&snapshot, None, true).expect("legacy rollback expression");
        assert_eq!(
            legacy,
            "boomflow_CM_Rollback(nil nil nil nil nil nil nil nil nil nil nil nil nil t)"
        );
    }
}
