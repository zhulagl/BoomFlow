//! XCross stackup template storage, board capture, preflight preview and apply.

use std::{
    collections::{HashMap, HashSet},
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::AppHandle;
use uuid::Uuid;

use crate::{
    bridge,
    error::{CommandError, CommandResult},
    portable,
    util::{parse_skill_json_ok, run_blocking_command, string_field},
};

const TEMPLATE_SCHEMA_VERSION: u32 = 1;
const MAX_TEMPLATE_NAME_CHARS: usize = 80;
const MAX_IMPORT_BYTES: usize = 4_000_000;
const NUM_TOLERANCE_MIL: f64 = 0.02;

fn default_schema_version() -> u32 {
    TEMPLATE_SCHEMA_VERSION
}

fn default_display_unit() -> String {
    "mil".to_string()
}

fn default_true() -> bool {
    true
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

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 {
        0.0
    } else {
        value
    }
}

fn round6(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}

fn lenient_i64_value(value: Value) -> Result<i64, String> {
    match value {
        Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                return Ok(integer);
            }
            if let Some(unsigned) = number.as_u64() {
                return i64::try_from(unsigned)
                    .map_err(|_| format!("integer out of range: {unsigned}"));
            }
            let Some(float) = number.as_f64() else {
                return Err(format!("expected integer, got {number}"));
            };
            if !float.is_finite()
                || float.fract().abs() > 1e-6
                || float < i64::MIN as f64
                || float > i64::MAX as f64
            {
                return Err(format!("expected integer, got {float}"));
            }
            Ok(float.round() as i64)
        }
        other => Err(format!("expected integer, got {other}")),
    }
}

macro_rules! lenient_int_deserializer {
    ($fn_name:ident, $type:ty) => {
        fn $fn_name<'de, D>(deserializer: D) -> Result<$type, D::Error>
        where
            D: serde::Deserializer<'de>,
        {
            let value = Value::deserialize(deserializer)?;
            let parsed = lenient_i64_value(value).map_err(serde::de::Error::custom)?;
            <$type>::try_from(parsed).map_err(|_| {
                serde::de::Error::custom(format!("integer {parsed} is out of range for {}", stringify!($type)))
            })
        }
    };
}

lenient_int_deserializer!(deserialize_lenient_u32, u32);
lenient_int_deserializer!(deserialize_lenient_i32, i32);
lenient_int_deserializer!(deserialize_lenient_i64, i64);

// ── Data model ───────────────────────────────────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct XCrossLayer {
    #[serde(default, deserialize_with = "deserialize_lenient_u32")]
    pub position: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub layer_type: String,
    #[serde(default)]
    pub layer_function: String,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub thickness_mil: f64,
    #[serde(default)]
    pub tol_plus_mil: f64,
    #[serde(default)]
    pub tol_minus_mil: f64,
    #[serde(default)]
    pub dk: String,
    #[serde(default)]
    pub df: String,
    #[serde(default)]
    pub conductivity: String,
    #[serde(default)]
    pub width_mil: f64,
    #[serde(default)]
    pub diff_spacing_mil: f64,
    #[serde(default)]
    pub diff_coupling_type: String,
    #[serde(default, deserialize_with = "deserialize_lenient_i32")]
    pub etch_factor: i32,
    #[serde(default)]
    pub negative_artwork: bool,
    #[serde(default)]
    pub shield: bool,
    #[serde(default)]
    pub layer_id: String,
    #[serde(default)]
    pub si_ignore: bool,
}

impl Default for XCrossLayer {
    fn default() -> Self {
        Self {
            position: 0,
            name: String::new(),
            layer_type: "CONDUCTOR".to_string(),
            layer_function: String::new(),
            material: String::new(),
            thickness_mil: 0.0,
            tol_plus_mil: 0.0,
            tol_minus_mil: 0.0,
            dk: String::new(),
            df: String::new(),
            conductivity: String::new(),
            width_mil: 0.0,
            diff_spacing_mil: 0.0,
            diff_coupling_type: String::new(),
            etch_factor: 0,
            negative_artwork: false,
            shield: false,
            layer_id: String::new(),
            si_ignore: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct XCrossImpedanceRow {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub signal_layer: String,
    #[serde(default)]
    pub reference_layer: String,
    #[serde(default)]
    pub trace_width_mil: f64,
    #[serde(default)]
    pub spacing_mil: f64,
    #[serde(default)]
    pub target_ohm: f64,
    #[serde(default)]
    pub tolerance_percent: f64,
    #[serde(default)]
    pub coupling_type: String,
    #[serde(default)]
    pub diff_pair_mode: String,
    #[serde(default)]
    pub ground_net: String,
    #[serde(default)]
    pub network_patterns: Vec<String>,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub notes: String,
}

impl Default for XCrossImpedanceRow {
    fn default() -> Self {
        Self {
            id: String::new(),
            enabled: true,
            kind: "single_ended".to_string(),
            signal_layer: String::new(),
            reference_layer: String::new(),
            trace_width_mil: 0.0,
            spacing_mil: 0.0,
            target_ohm: 50.0,
            tolerance_percent: 10.0,
            coupling_type: String::new(),
            diff_pair_mode: String::new(),
            ground_net: String::new(),
            network_patterns: Vec::new(),
            primary: false,
            notes: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct XCrossTemplate {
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
    pub copper_layer_count: u32,
    #[serde(default)]
    pub total_thickness_mil: f64,
    #[serde(default = "default_display_unit")]
    pub display_unit: String,
    #[serde(default)]
    pub layers: Vec<XCrossLayer>,
    #[serde(default)]
    pub impedance_table: Vec<XCrossImpedanceRow>,
    #[serde(default = "default_true")]
    pub auto_pick_primary: bool,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct XCrossTemplateSummary {
    pub id: String,
    pub name: String,
    pub description: String,
    pub source: String,
    pub copper_layer_count: u32,
    pub layer_count: usize,
    pub impedance_count: usize,
    pub total_thickness_mil: f64,
    pub updated_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TemplateIndex {
    #[serde(default = "default_schema_version")]
    schema_version: u32,
    #[serde(default)]
    templates: Vec<XCrossTemplateSummary>,
}

// ── Error helpers ────────────────────────────────────────────────────────

fn template_error(detail: impl Into<String>) -> CommandError {
    CommandError::new(
        "XCROSS_TEMPLATE_INVALID",
        "XCross stackup template is invalid.",
        detail,
    )
}

fn preflight_error(detail: impl Into<String>) -> CommandError {
    CommandError::new(
        "XCROSS_PREFLIGHT_BLOCKED",
        "XCross apply was blocked by preflight checks.",
        detail,
    )
}

// ── Template validation ──────────────────────────────────────────────────

fn normalize_optional_number(value: &str, field: &str, layer_name: &str) -> CommandResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let numeric_token = trimmed.split_whitespace().next().unwrap_or("");
    match numeric_token.parse::<f64>() {
        Ok(parsed) if parsed.is_finite() && parsed >= 0.0 => Ok(numeric_token.to_string()),
        _ => Err(template_error(format!(
            "Layer '{layer_name}' {field} must be a finite non-negative number or empty (got '{value}')."
        ))),
    }
}

fn normalize_board_optional_number(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let numeric_token = trimmed.split_whitespace().next().unwrap_or("");
    match numeric_token.parse::<f64>() {
        Ok(parsed) if parsed.is_finite() => numeric_token.to_string(),
        _ => trimmed.to_string(),
    }
}

fn normalize_board_context_layers(context: &mut XCrossBoardContext) {
    context.layers.sort_by_key(|layer| layer.position);
    for layer in &mut context.layers {
        layer.dk = normalize_board_optional_number(&layer.dk);
        layer.df = normalize_board_optional_number(&layer.df);
        layer.conductivity = normalize_board_optional_number(&layer.conductivity);
    }
}

fn normalize_ascii_upper(value: &str) -> String {
    value.trim().to_ascii_uppercase()
}

fn layer_type_key(layer: &XCrossLayer) -> String {
    let normalized = normalize_ascii_upper(&layer.layer_type);
    if normalized.is_empty() && normalize_ascii_upper(&layer.layer_function) == "SURFACE" {
        "SURFACE".to_string()
    } else {
        normalized
    }
}

fn is_copper_layer_type(layer_type: &str) -> bool {
    matches!(
        layer_type.trim().to_ascii_uppercase().as_str(),
        "CONDUCTOR" | "PLANE"
    )
}

fn validate_template_name(template: &mut XCrossTemplate) -> CommandResult<()> {
    if template.schema_version != TEMPLATE_SCHEMA_VERSION {
        return Err(template_error(format!(
            "Unsupported schemaVersion {}. Only version {} is supported.",
            template.schema_version, TEMPLATE_SCHEMA_VERSION
        )));
    }
    template.name = template.name.trim().to_string();
    if template.name.is_empty() {
        return Err(template_error("Template name cannot be empty."));
    }
    if template.name.chars().count() > MAX_TEMPLATE_NAME_CHARS {
        return Err(template_error(format!(
            "Template name must be at most {} characters.",
            MAX_TEMPLATE_NAME_CHARS
        )));
    }
    if template.name.chars().any(char::is_control) {
        return Err(template_error(
            "Template name contains unsupported control characters.",
        ));
    }
    template.description = template.description.trim().to_string();
    if template.description.chars().count() > 1000 {
        return Err(template_error(
            "Template description must be at most 1000 characters.",
        ));
    }
    template.source = template.source.trim().to_ascii_lowercase();
    if template.source.is_empty() {
        template.source = "custom".to_string();
    }
    if !matches!(template.source.as_str(), "builtin" | "custom" | "captured") {
        return Err(template_error(
            "Template source must be builtin, custom or captured.",
        ));
    }
    template.source_design = template.source_design.trim().to_string();
    if template.source_design.chars().count() > 260 {
        return Err(template_error(
            "Template sourceDesign must be at most 260 characters.",
        ));
    }
    if template.display_unit.trim().eq_ignore_ascii_case("mm") {
        template.display_unit = "mm".to_string();
    } else {
        template.display_unit = "mil".to_string();
    }
    Ok(())
}

fn validate_layers(template: &mut XCrossTemplate) -> CommandResult<()> {
    if template.layers.is_empty() {
        return Err(template_error(
            "Template must contain at least one stackup layer.",
        ));
    }
    if template.layers.len() > 64 {
        return Err(template_error("Template contains too many layers (max 64)."));
    }
    let mut seen_names: HashSet<String> = HashSet::new();
    let mut seen_layer_ids: HashSet<String> = HashSet::new();
    let mut copper_count = 0u32;
    let mut total_thickness = 0.0f64;

    for (index, layer) in template.layers.iter_mut().enumerate() {
        layer.position = index as u32;
        layer.name = layer.name.trim().to_string();
        layer.layer_type = normalize_ascii_upper(&layer.layer_type);
        layer.layer_function = normalize_ascii_upper(&layer.layer_function);
        if layer.layer_type.is_empty() && layer.layer_function == "SURFACE" {
            layer.layer_type = "SURFACE".to_string();
        }
        if layer.layer_type.is_empty()
            || !layer
                .layer_type
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        {
            return Err(template_error(format!(
                "Layer '{}' layerType must be a non-empty ASCII identifier.",
                if layer.name.is_empty() {
                    format!("#{}", index + 1)
                } else {
                    layer.name.clone()
                }
            )));
        }
        if layer.layer_type == "MASK" && layer.layer_function.is_empty() {
            layer.layer_function = "SOLDER_MASK".to_string();
        }
        let name_required = !matches!(layer.layer_type.as_str(), "DIELECTRIC" | "SURFACE");
        if name_required && layer.name.is_empty() {
            return Err(template_error(format!(
                "Layer #{} ({}) name cannot be empty.",
                index + 1,
                layer.layer_type
            )));
        }
        if layer.name.chars().count() > 47
            || layer
                .name
                .chars()
                .any(|ch| ch.is_control() || !ch.is_ascii())
        {
            return Err(template_error(format!(
                "Layer '{}' name must be at most 47 printable ASCII characters.",
                layer.name
            )));
        }
        if !layer.name.is_empty() {
            let name_key = layer.name.to_ascii_uppercase();
            if !seen_names.insert(name_key) {
                return Err(template_error(format!(
                    "Layer name '{}' is duplicated.",
                    layer.name
                )));
            }
        }
        layer.material = layer.material.trim().to_string();
        if layer.material.chars().count() > 250 || layer.material.chars().any(char::is_control) {
            return Err(template_error(format!(
                "Layer '{}' material must be at most 250 printable characters.",
                layer.name
            )));
        }
        layer.dk = normalize_optional_number(&layer.dk, "dk", &layer.name)?;
        layer.df = normalize_optional_number(&layer.df, "df", &layer.name)?;
        layer.conductivity =
            normalize_optional_number(&layer.conductivity, "conductivity", &layer.name)?;

        layer.thickness_mil = normalize_zero(layer.thickness_mil);
        layer.tol_plus_mil = normalize_zero(layer.tol_plus_mil);
        layer.tol_minus_mil = normalize_zero(layer.tol_minus_mil);
        layer.width_mil = normalize_zero(layer.width_mil);
        layer.diff_spacing_mil = normalize_zero(layer.diff_spacing_mil);
        for (field, value) in [
            ("thicknessMil", layer.thickness_mil),
            ("tolPlusMil", layer.tol_plus_mil),
            ("tolMinusMil", layer.tol_minus_mil),
            ("widthMil", layer.width_mil),
            ("diffSpacingMil", layer.diff_spacing_mil),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(template_error(format!(
                    "Layer '{}' {field} must be a finite non-negative number.",
                    layer.name
                )));
            }
        }
        layer.etch_factor = if layer.etch_factor == 0 {
            0
        } else if (45..=135).contains(&layer.etch_factor)
            || (225..=315).contains(&layer.etch_factor)
        {
            layer.etch_factor
        } else {
            return Err(template_error(format!(
                "Layer '{}' etchFactor must be 0 or 45-135 / 225-315 degrees (got {}).",
                layer.name, layer.etch_factor
            )));
        };
        layer.diff_coupling_type = normalize_ascii_upper(&layer.diff_coupling_type);
        if !layer.diff_coupling_type.is_empty() && layer.diff_coupling_type != "EDGE" {
            return Err(template_error(format!(
                "Layer '{}' diffCouplingType supports only EDGE or empty.",
                layer.name
            )));
        }
        layer.layer_id = layer.layer_id.trim().to_string();
        if layer.layer_id.chars().count() > 3
            || layer
                .layer_id
                .chars()
                .any(|ch| ch.is_control() || !ch.is_ascii())
        {
            return Err(template_error(format!(
                "Layer '{}' layerId must be at most 3 printable ASCII characters.",
                layer.name
            )));
        }
        if !layer.layer_id.is_empty() {
            let layer_id_key = layer.layer_id.to_ascii_uppercase();
            if !seen_layer_ids.insert(layer_id_key) {
                return Err(template_error(format!(
                    "Layer '{}' layerId '{}' is duplicated.",
                    layer.name, layer.layer_id
                )));
            }
        }
        if layer.layer_type == "CONDUCTOR" || layer.layer_type == "PLANE" {
            copper_count += 1;
        }
        total_thickness += layer.thickness_mil;
    }
    if copper_count == 0 {
        return Err(template_error(
            "Template must contain at least one CONDUCTOR or PLANE copper layer.",
        ));
    }
    template.copper_layer_count = copper_count;
    template.total_thickness_mil = round6(total_thickness);
    Ok(())
}

fn validate_patterns(patterns: &mut Vec<String>, row_id: &str) -> CommandResult<()> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for raw in patterns.iter() {
        let value = raw.trim();
        if value.is_empty() {
            continue;
        }
        if value.chars().count() > 200 || value.chars().any(char::is_control) {
            return Err(template_error(format!(
                "Impedance row '{row_id}' network pattern must be at most 200 printable characters."
            )));
        }
        let key = value.to_ascii_uppercase();
        if seen.insert(key) {
            out.push(value.to_string());
        }
    }
    if out.len() > 50 {
        return Err(template_error(format!(
            "Impedance row '{row_id}' has too many network patterns (max 50)."
        )));
    }
    *patterns = out;
    Ok(())
}

fn validate_impedance_rows(template: &mut XCrossTemplate) -> CommandResult<()> {
    if template.impedance_table.len() > 500 {
        return Err(template_error(
            "Template contains too many impedance rows (max 500).",
        ));
    }
    let layer_names: HashMap<String, String> = template
        .layers
        .iter()
        .filter(|layer| !layer.name.trim().is_empty())
        .map(|layer| {
            (
                layer.name.to_ascii_uppercase(),
                layer_type_key(layer),
            )
        })
        .collect();
    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut primary_count: HashMap<String, usize> = HashMap::new();

    for (index, row) in template.impedance_table.iter_mut().enumerate() {
        row.id = row.id.trim().to_string();
        if row.id.is_empty() {
            row.id = format!("IMP-{}", index + 1);
        }
        let id_ok = row.id.len() <= 32
            && row
                .id
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_');
        if !id_ok {
            return Err(template_error(format!(
                "Impedance row id '{}' must use 1-32 ASCII letters, digits, '-' or '_'.",
                row.id
            )));
        }
        if !seen_ids.insert(row.id.to_ascii_lowercase()) {
            return Err(template_error(format!(
                "Impedance row id '{}' is duplicated.",
                row.id
            )));
        }
        row.kind = row.kind.trim().to_ascii_lowercase();
        if row.kind.is_empty() {
            row.kind = "single_ended".to_string();
        }
        if !matches!(row.kind.as_str(), "single_ended" | "coplanar" | "differential") {
            return Err(template_error(format!(
                "Impedance row '{}' has unsupported type '{}'.",
                row.id, row.kind
            )));
        }
        row.signal_layer = row.signal_layer.trim().to_string();
        row.reference_layer = row.reference_layer.trim().to_string();
        row.diff_pair_mode = row.diff_pair_mode.trim().to_string();
        row.ground_net = row.ground_net.trim().to_string();
        row.notes = row.notes.trim().to_string();
        if row.notes.chars().count() > 500 {
            return Err(template_error(format!(
                "Impedance row '{}' notes must be at most 500 characters.",
                row.id
            )));
        }
        validate_patterns(&mut row.network_patterns, &row.id)?;

        row.trace_width_mil = normalize_zero(row.trace_width_mil);
        row.spacing_mil = normalize_zero(row.spacing_mil);
        row.target_ohm = normalize_zero(row.target_ohm);
        row.tolerance_percent = normalize_zero(row.tolerance_percent);
        for (field, value) in [
            ("traceWidthMil", row.trace_width_mil),
            ("spacingMil", row.spacing_mil),
            ("targetOhm", row.target_ohm),
            ("tolerancePercent", row.tolerance_percent),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(template_error(format!(
                    "Impedance row '{}' {field} must be a finite non-negative number.",
                    row.id
                )));
            }
        }
        if row.tolerance_percent > 100.0 {
            return Err(template_error(format!(
                "Impedance row '{}' tolerancePercent must be between 0 and 100.",
                row.id
            )));
        }
        row.coupling_type = normalize_ascii_upper(&row.coupling_type);
        if row.kind == "differential" {
            if row.coupling_type.is_empty() {
                row.coupling_type = "EDGE".to_string();
            }
            if row.coupling_type != "EDGE" {
                return Err(template_error(format!(
                    "Impedance row '{}' couplingType supports only EDGE on Allegro 17.4.",
                    row.id
                )));
            }
        } else if !row.coupling_type.is_empty() && row.coupling_type != "EDGE" {
            return Err(template_error(format!(
                "Impedance row '{}' couplingType supports only EDGE or empty.",
                row.id
            )));
        }

        if row.enabled {
            if row.signal_layer.is_empty() {
                return Err(template_error(format!(
                    "Enabled impedance row '{}' requires signalLayer.",
                    row.id
                )));
            }
            let Some(signal_type) = layer_names.get(&row.signal_layer.to_ascii_uppercase()) else {
                return Err(template_error(format!(
                    "Enabled impedance row '{}' signalLayer '{}' is not in the template stackup.",
                    row.id, row.signal_layer
                )));
            };
            if row.reference_layer.is_empty() {
                return Err(template_error(format!(
                    "Enabled impedance row '{}' requires referenceLayer.",
                    row.id
                )));
            }
            let Some(reference_type) =
                layer_names.get(&row.reference_layer.to_ascii_uppercase())
            else {
                return Err(template_error(format!(
                    "Enabled impedance row '{}' referenceLayer '{}' is not in the template stackup.",
                    row.id, row.reference_layer
                )));
            };
            if reference_type != "PLANE" {
                return Err(template_error(format!(
                    "Enabled impedance row '{}' referenceLayer '{}' must be a PLANE layer (found {}).",
                    row.id, row.reference_layer, reference_type
                )));
            }
            if signal_type == "PLANE" && row.kind == "coplanar" {
                return Err(template_error(format!(
                    "Coplanar impedance row '{}' signalLayer '{}' must be a routing layer, not PLANE.",
                    row.id, row.signal_layer
                )));
            }
            if row.trace_width_mil <= 0.0 {
                return Err(template_error(format!(
                    "Enabled impedance row '{}' traceWidthMil must be greater than 0.",
                    row.id
                )));
            }
            if row.target_ohm <= 0.0 {
                return Err(template_error(format!(
                    "Enabled impedance row '{}' targetOhm must be greater than 0.",
                    row.id
                )));
            }
            if (row.kind == "differential" || row.kind == "coplanar") && row.spacing_mil <= 0.0 {
                return Err(template_error(format!(
                    "Enabled {} impedance row '{}' spacingMil must be greater than 0.",
                    row.kind, row.id
                )));
            }
            if row.primary {
                let key = row.signal_layer.to_ascii_uppercase();
                let count = primary_count.entry(key).or_insert(0);
                *count += 1;
                if *count > 1 {
                    return Err(template_error(format!(
                        "Layer '{}' has more than one primary impedance row; at most one primary is allowed per signal layer.",
                        row.signal_layer
                    )));
                }
            }
        }
    }
    Ok(())
}

fn normalize_validate_template(template: &mut XCrossTemplate) -> CommandResult<()> {
    validate_template_name(template)?;
    validate_layers(template)?;
    validate_impedance_rows(template)?;
    Ok(())
}

// ── Template storage ─────────────────────────────────────────────────────

fn template_dir(app: &AppHandle) -> CommandResult<PathBuf> {
    Ok(portable::app_data_dir(app)?
        .join("templates")
        .join("xcross"))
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
            "XCROSS_TEMPLATE_ID_INVALID",
            "XCross template id is invalid.",
            id.to_string(),
        ))
    }
}

fn write_bytes_atomic_with_backup(path: &Path, bytes: &[u8]) -> CommandResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            CommandError::new(
                "XCROSS_DIR_CREATE_FAILED",
                "Failed to create the XCross template directory.",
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
            "XCROSS_TEMPLATE_WRITE_FAILED",
            "Failed to write the XCross template file.",
            format!("{}: {error}", tmp_path.display()),
        )
    })?;
    let had_existing = path.exists();
    if had_existing {
        let bak_path = backup_path(path);
        if let Err(error) = fs::copy(path, &bak_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(CommandError::new(
                "XCROSS_BACKUP_FAILED",
                "Failed to back up the previous XCross template file.",
                format!("{}: {error}", bak_path.display()),
            ));
        }
        if let Err(error) = fs::remove_file(path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(CommandError::new(
                "XCROSS_TEMPLATE_REPLACE_FAILED",
                "Failed to replace the XCross template file.",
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
            "XCROSS_TEMPLATE_WRITE_FAILED",
            "Failed to finalize the XCross template file.",
            format!("{}: {error}", path.display()),
        ));
    }
    Ok(())
}

fn write_json_file<T: Serialize>(path: &Path, value: &T) -> CommandResult<()> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|error| {
        CommandError::new(
            "XCROSS_TEMPLATE_SERIALIZE_FAILED",
            "Failed to serialize XCross template data.",
            error.to_string(),
        )
    })?;
    bytes.push(b'\n');
    write_bytes_atomic_with_backup(path, &bytes)
}

fn read_json_file<T: DeserializeOwned>(path: &Path) -> CommandResult<T> {
    let bytes = fs::read(path).map_err(|error| {
        CommandError::new(
            "XCROSS_TEMPLATE_READ_FAILED",
            "Failed to read an XCross template file.",
            format!("{}: {error}", path.display()),
        )
    })?;
    serde_json::from_slice(&bytes).map_err(|error| {
        CommandError::new(
            "XCROSS_TEMPLATE_PARSE_FAILED",
            "Failed to parse an XCross template file.",
            format!("{}: {error}", path.display()),
        )
    })
}

fn summary_of(template: &XCrossTemplate) -> XCrossTemplateSummary {
    XCrossTemplateSummary {
        id: template.id.clone(),
        name: template.name.clone(),
        description: template.description.clone(),
        source: template.source.clone(),
        copper_layer_count: template.copper_layer_count,
        layer_count: template.layers.len(),
        impedance_count: template.impedance_table.len(),
        total_thickness_mil: template.total_thickness_mil,
        updated_at: template.updated_at,
    }
}

fn sort_summaries(summaries: &mut [XCrossTemplateSummary]) {
    summaries.sort_by(|a, b| {
        b.updated_at
            .cmp(&a.updated_at)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn read_template_file(path: &Path, expected_id: &str) -> CommandResult<XCrossTemplate> {
    let mut template: XCrossTemplate = read_json_file(path)?;
    if template.id.is_empty() {
        template.id = expected_id.to_string();
    }
    if template.id != expected_id {
        return Err(CommandError::new(
            "XCROSS_TEMPLATE_ID_MISMATCH",
            "XCross template file id does not match its file name.",
            format!("{} contains id '{}'", path.display(), template.id),
        ));
    }
    normalize_validate_template(&mut template)?;
    Ok(template)
}

fn validate_index(index: &mut TemplateIndex) -> CommandResult<()> {
    if index.schema_version != TEMPLATE_SCHEMA_VERSION {
        return Err(CommandError::new(
            "XCROSS_INDEX_VERSION_UNSUPPORTED",
            "XCross template index uses an unsupported schema version.",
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
            "XCROSS_DIR_READ_FAILED",
            "Failed to read the XCross template directory.",
            format!("{}: {error}", dir.display()),
        )
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            CommandError::new(
                "XCROSS_DIR_READ_FAILED",
                "Failed to read the XCross template directory.",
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

fn list_templates_in(dir: &Path) -> CommandResult<Vec<XCrossTemplateSummary>> {
    let mut index = load_index(dir)?;
    for summary in &index.templates {
        if !template_file_path(dir, &summary.id).is_file() {
            return Err(CommandError::new(
                "XCROSS_TEMPLATE_MISSING",
                "An XCross template listed in the index is missing.",
                format!("Missing {}", template_file_path(dir, &summary.id).display()),
            ));
        }
    }
    sort_summaries(&mut index.templates);
    Ok(index.templates)
}

fn get_template_in(dir: &Path, id: &str) -> CommandResult<XCrossTemplate> {
    validate_template_id(id)?;
    let path = template_file_path(dir, id);
    if !path.is_file() {
        return Err(CommandError::new(
            "XCROSS_TEMPLATE_NOT_FOUND",
            "XCross template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    read_template_file(&path, id)
}

fn save_template_in(dir: &Path, mut template: XCrossTemplate) -> CommandResult<XCrossTemplate> {
    let existing = if template.id.is_empty() {
        None
    } else {
        validate_template_id(&template.id)?;
        let path = template_file_path(dir, &template.id);
        if path.is_file() {
            Some(read_template_file(&path, &template.id)?)
        } else {
            return Err(CommandError::new(
                "XCROSS_TEMPLATE_NOT_FOUND",
                "XCross template not found.",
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

    write_json_file(&template_file_path(dir, &template.id), &template)?;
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
            "XCROSS_TEMPLATE_NOT_FOUND",
            "XCross template not found.",
            format!("No template with id '{id}'."),
        ));
    }
    let path = template_file_path(dir, id);
    if path.is_file() {
        fs::remove_file(&path).map_err(|error| {
            CommandError::new(
                "XCROSS_TEMPLATE_DELETE_FAILED",
                "Failed to delete the XCross template file.",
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
) -> CommandResult<XCrossTemplate> {
    if content.len() > MAX_IMPORT_BYTES {
        return Err(CommandError::new(
            "XCROSS_IMPORT_TOO_LARGE",
            "XCross template JSON is too large.",
            format!(
                "Input is {} bytes; limit is {} bytes.",
                content.len(),
                MAX_IMPORT_BYTES
            ),
        ));
    }
    let trimmed = content.trim_start_matches('\u{feff}').trim();
    if trimmed.is_empty() {
        return Err(CommandError::new(
            "XCROSS_IMPORT_EMPTY",
            "XCross template JSON is empty.",
            String::new(),
        ));
    }
    let value: Value = serde_json::from_str(trimmed).map_err(|error| {
        CommandError::new(
            "XCROSS_IMPORT_PARSE_FAILED",
            "XCross template JSON is invalid.",
            error.to_string(),
        )
    })?;
    let mut template: XCrossTemplate = serde_json::from_value(value).map_err(|error| {
        CommandError::new(
            "XCROSS_IMPORT_PARSE_FAILED",
            "XCross template JSON has an invalid structure.",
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

// ── Bridge calls / context ───────────────────────────────────────────────

fn execute_skill(
    app: &AppHandle,
    expression: &str,
    command: &str,
    timeout_ms: u64,
) -> CommandResult<Value> {
    let result = bridge::execute_allegro_expression(
        app,
        expression,
        Some("xcross"),
        Some(command),
        false,
        timeout_ms,
    )?;
    parse_skill_json_ok(
        &result,
        "XCROSS_RESULT_INVALID",
        "Allegro returned an invalid XCross response.",
        "XCROSS_COMMAND_FAILED",
        "XCross command failed in Allegro.",
    )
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

fn get_current_internal(app: &AppHandle) -> CommandResult<(Value, XCrossBoardContext)> {
    let mut value = execute_skill(app, "boomflow_XCross_GetCurrent()", "boomflow_XCross_GetCurrent", 30_000)?;
    let (_, _, _) = enrich_context(&mut value);
    let mut context: XCrossBoardContext = serde_json::from_value(value.clone()).map_err(|error| {
        CommandError::new(
            "XCROSS_CONTEXT_INVALID",
            "Allegro returned an incomplete XCross context.",
            error.to_string(),
        )
    })?;
    normalize_board_context_layers(&mut context);
    Ok((value, context))
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct XCrossBoardContext {
    #[serde(default)]
    xsection_api_available: Option<bool>,
    #[serde(default)]
    cns_api_available: Option<bool>,
    #[serde(default)]
    high_speed_available: Option<bool>,
    #[serde(default)]
    design_name: String,
    #[serde(default)]
    design_path: String,
    #[serde(default)]
    design_modified: bool,
    #[serde(default)]
    units: String,
    #[serde(default, deserialize_with = "deserialize_lenient_i64")]
    accuracy: i64,
    #[serde(default)]
    read_only: bool,
    #[serde(default)]
    locked: bool,
    #[serde(default = "default_true")]
    single_stackup: bool,
    #[serde(default, deserialize_with = "deserialize_lenient_u32")]
    stackup_count: u32,
    #[serde(default, deserialize_with = "deserialize_lenient_u32")]
    layer_count: u32,
    #[serde(default, deserialize_with = "deserialize_lenient_u32")]
    copper_layer_count: u32,
    #[serde(default)]
    total_thickness_mil: f64,
    #[serde(default)]
    layers: Vec<XCrossLayer>,
    #[serde(default)]
    materials: Vec<String>,
    #[serde(default)]
    saved: bool,
    #[serde(default)]
    file_read_only: bool,
}

// ── Apply planning / preview ─────────────────────────────────────────────

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanIssue {
    code: String,
    message: String,
}

impl PlanIssue {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct LayerFieldDiff {
    field: String,
    before: String,
    after: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct XCrossLayerPlan {
    position: u32,
    name: String,
    template_name: String,
    layer_type: String,
    status: String,
    diffs: Vec<LayerFieldDiff>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct XCrossImpedanceRowPlan {
    id: String,
    #[serde(rename = "type")]
    kind: String,
    enabled: bool,
    action: String,
    signal_layer: String,
    reference_layer: String,
    trace_width_mil: f64,
    spacing_mil: f64,
    target_ohm: f64,
    tolerance_percent: f64,
    primary_effective: bool,
    warnings: Vec<String>,
    matched_nets: Vec<String>,
    matched_count: usize,
    ground_net_found: Option<bool>,
    ground_net_class: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct XCrossPreview {
    ok: bool,
    can_apply: bool,
    design_name: String,
    design_path: String,
    saved: bool,
    blockers: Vec<PlanIssue>,
    warnings: Vec<String>,
    layers: Vec<XCrossLayerPlan>,
    total_before_mil: f64,
    total_after_mil: f64,
    backup_dir: String,
    impedance_rows: Vec<XCrossImpedanceRowPlan>,
    layer_count: u32,
    copper_layer_count: u32,
    units: String,
    accuracy: i64,
}

#[derive(Debug, Clone)]
struct ResolvedImpedanceRow {
    row: XCrossImpedanceRow,
    signal_board_layer: String,
    reference_board_layer: String,
    ec_name: String,
    pc_name: String,
    sc_name: String,
    nc_name: String,
    ground_nc_name: String,
    rule_value: String,
    primary_effective: bool,
}

struct PreparedPlan {
    preview: XCrossPreview,
    effective_layers: Vec<XCrossLayer>,
    added_flags: Vec<bool>,
    resolved_rows: Vec<ResolvedImpedanceRow>,
    context: XCrossBoardContext,
}

fn format_compact(value: f64) -> String {
    if !value.is_finite() {
        return "0".to_string();
    }
    let text = format!("{:.6}", normalize_zero(value));
    let trimmed = text.trim_end_matches('0').trim_end_matches('.');
    if trimmed.is_empty() || trimmed == "-0" {
        "0".to_string()
    } else {
        trimmed.to_string()
    }
}

fn sanitize_name_token(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "ROW".to_string()
    } else {
        cleaned
    }
}

fn constraint_names(row: &XCrossImpedanceRow, index: usize) -> (String, String, String, String, String, String) {
    let token = sanitize_name_token(&row.id);
    let short: String = token.chars().take(14).collect();
    let base = format!("R{}", index + 1);
    let ec = format!("XC_EC_{base}_{short}");
    let pc = format!("XC_PC_{base}_{short}");
    let sc = format!("XC_SC_{base}_{short}");
    let nc = format!("XC_NC_{base}_{short}");
    let gnd = format!("XC_GND_{base}_{short}");
    let rule = if row.kind == "single_ended" {
        format!(
            "ALL:ALL:{}:{}%",
            format_compact(row.target_ohm),
            format_compact(row.tolerance_percent)
        )
    } else {
        String::new()
    };
    (ec, pc, sc, nc, gnd, rule)
}

fn strings_differ_ci(a: &str, b: &str) -> bool {
    a.trim().to_ascii_uppercase() != b.trim().to_ascii_uppercase()
}

fn numbers_differ(a: f64, b: f64) -> bool {
    (a - b).abs() > NUM_TOLERANCE_MIL
}

fn apply_primary_what_if(out: &mut XCrossLayer, primary: Option<&XCrossImpedanceRow>) {
    if let Some(row) = primary {
        out.width_mil = row.trace_width_mil;
        match row.kind.as_str() {
            "differential" => {
                out.diff_spacing_mil = row.spacing_mil;
                out.diff_coupling_type = "EDGE".to_string();
            }
            _ => {
                out.diff_spacing_mil = 0.0;
                out.diff_coupling_type = String::new();
            }
        }
    }
    out.width_mil = normalize_zero(out.width_mil);
    out.diff_spacing_mil = normalize_zero(out.diff_spacing_mil);
}

fn effective_layer(
    template_layer: &XCrossLayer,
    current: &XCrossLayer,
    primary: Option<&XCrossImpedanceRow>,
    structural_additions: bool,
) -> XCrossLayer {
    let mut out = template_layer.clone();
    out.position = current.position;
    if out.material.trim().is_empty() {
        out.material = current.material.clone();
    }
    if out.dk.trim().is_empty() {
        out.dk = current.dk.clone();
    }
    if out.df.trim().is_empty() {
        out.df = current.df.clone();
    }
    if out.conductivity.trim().is_empty() {
        out.conductivity = current.conductivity.clone();
    }
    if out.layer_id.trim().is_empty() && !structural_additions {
        out.layer_id = current.layer_id.clone();
    } else if out.layer_id.trim().is_empty() {
        out.layer_id = String::new();
    }
    if out.etch_factor <= 0 {
        out.etch_factor = if current.etch_factor > 0 {
            current.etch_factor
        } else if is_copper_layer_type(&layer_type_key(template_layer)) {
            90
        } else {
            0
        };
    }
    apply_primary_what_if(&mut out, primary);
    out
}

fn effective_new_layer(
    template_layer: &XCrossLayer,
    primary: Option<&XCrossImpedanceRow>,
) -> XCrossLayer {
    let mut out = template_layer.clone();
    let layer_type = layer_type_key(template_layer);
    if out.layer_function.trim().is_empty() {
        out.layer_function = match layer_type.as_str() {
            "CONDUCTOR" => "CONDUCTOR".to_string(),
            "PLANE" => "PLANE".to_string(),
            "DIELECTRIC" => "DIELECTRIC".to_string(),
            "MASK" => "SOLDER_MASK".to_string(),
            _ => String::new(),
        };
    }
    if out.material.trim().is_empty() {
        out.material = match layer_type.as_str() {
            "CONDUCTOR" | "PLANE" => "COPPER".to_string(),
            "DIELECTRIC" => "FR-4".to_string(),
            "MASK" => "SOLDERMASK".to_string(),
            _ => String::new(),
        };
    }
    out.layer_type = layer_type;
    out.layer_id = out.layer_id.trim().to_string();
    if out.etch_factor <= 0 && is_copper_layer_type(&out.layer_type) {
        out.etch_factor = 90;
    }
    if !is_copper_layer_type(&out.layer_type) {
        out.etch_factor = 0;
    }
    apply_primary_what_if(&mut out, primary);
    out
}

const DEFAULT_SOLDERMASK_THICKNESS_MIL: f64 = 0.4;

fn is_solder_mask_layer(layer: &XCrossLayer) -> bool {
    layer_type_key(layer) == "MASK"
        || normalize_ascii_upper(&layer.layer_function).contains("SOLDER_MASK")
}

fn copper_layer_span(layers: &[XCrossLayer]) -> Option<(usize, usize)> {
    let first = layers
        .iter()
        .position(|layer| is_copper_layer_type(&layer_type_key(layer)))?;
    let last = layers
        .iter()
        .rposition(|layer| is_copper_layer_type(&layer_type_key(layer)))?;
    Some((first, last))
}

fn outer_solder_mask_index(layers: &[XCrossLayer], top: bool) -> Option<usize> {
    let (first_copper, last_copper) = copper_layer_span(layers)?;
    if top {
        layers[..first_copper]
            .iter()
            .rposition(is_solder_mask_layer)
    } else {
        layers[last_copper + 1..]
            .iter()
            .position(is_solder_mask_layer)
            .map(|index| last_copper + 1 + index)
    }
}

fn core_stackup_layer_count(layers: &[XCrossLayer]) -> usize {
    let Some((first_copper, last_copper)) = copper_layer_span(layers) else {
        return layers.len();
    };
    layers
        .iter()
        .enumerate()
        .filter(|(index, layer)| {
            let outer = *index < first_copper || *index > last_copper;
            !(outer && is_solder_mask_layer(layer))
        })
        .count()
}

fn unique_solder_mask_name(base: &str, used_names: &mut HashSet<String>) -> String {
    if used_names.insert(base.to_string()) {
        return base.to_string();
    }
    for suffix in 2..1000 {
        let candidate = format!("{base}_{suffix}");
        if used_names.insert(candidate.clone()) {
            return candidate;
        }
    }
    base.to_string()
}

fn default_solder_mask_layer(name: &str) -> XCrossLayer {
    XCrossLayer {
        name: name.to_string(),
        layer_type: "MASK".to_string(),
        layer_function: "SOLDER_MASK".to_string(),
        material: "SOLDERMASK".to_string(),
        thickness_mil: DEFAULT_SOLDERMASK_THICKNESS_MIL,
        ..Default::default()
    }
}

fn ensure_solder_mask_layers(
    template: &XCrossTemplate,
    context: &XCrossBoardContext,
    warnings: &mut Vec<String>,
) -> XCrossTemplate {
    let mut augmented = template.clone();
    if augmented.layers.is_empty()
        || core_stackup_layer_count(&augmented.layers)
            < core_stackup_layer_count(&context.layers)
    {
        return augmented;
    }

    let mut used_names: HashSet<String> = context
        .layers
        .iter()
        .chain(augmented.layers.iter())
        .map(|layer| layer.name.trim().to_ascii_uppercase())
        .filter(|name| !name.is_empty())
        .collect();

    if outer_solder_mask_index(&augmented.layers, true).is_none() {
        if let Some((first_copper, _)) = copper_layer_span(&augmented.layers) {
            if let Some(board_index) = outer_solder_mask_index(&context.layers, true) {
                let existing = context.layers[board_index].clone();
                let name = existing.name.clone();
                augmented.layers.insert(first_copper, existing);
                warnings.push(format!(
                    "Template has no top solder mask layer; existing board layer '{}' will be preserved.",
                    if name.is_empty() { "MASK" } else { name.as_str() }
                ));
            } else {
                let name = unique_solder_mask_name("SOLDERMASK_TOP", &mut used_names);
                augmented
                    .layers
                    .insert(first_copper, default_solder_mask_layer(&name));
                warnings.push(format!(
                    "No top solder mask layer was found; added default '{}' (MASK, SOLDERMASK, {} mil).",
                    name,
                    format_compact(DEFAULT_SOLDERMASK_THICKNESS_MIL)
                ));
            }
        }
    }

    if outer_solder_mask_index(&augmented.layers, false).is_none() {
        if let Some((_, last_copper)) = copper_layer_span(&augmented.layers) {
            let insert_at = last_copper + 1;
            if let Some(board_index) = outer_solder_mask_index(&context.layers, false) {
                let existing = context.layers[board_index].clone();
                let name = existing.name.clone();
                augmented.layers.insert(insert_at, existing);
                warnings.push(format!(
                    "Template has no bottom solder mask layer; existing board layer '{}' will be preserved.",
                    if name.is_empty() { "MASK" } else { name.as_str() }
                ));
            } else {
                let name = unique_solder_mask_name("SOLDERMASK_BOTTOM", &mut used_names);
                augmented
                    .layers
                    .insert(insert_at, default_solder_mask_layer(&name));
                warnings.push(format!(
                    "No bottom solder mask layer was found; added default '{}' (MASK, SOLDERMASK, {} mil).",
                    name,
                    format_compact(DEFAULT_SOLDERMASK_THICKNESS_MIL)
                ));
            }
        }
    }

    for (index, layer) in augmented.layers.iter_mut().enumerate() {
        layer.position = index as u32;
    }
    augmented
}

fn align_grow_only(
    board: &[XCrossLayer],
    template_layers: &[XCrossLayer],
) -> Result<Vec<usize>, String> {
    let n = board.len();
    let m = template_layers.len();
    if n == 0 || m <= n {
        return Err(
            "Template must contain more layers than the active board for structural migration."
                .to_string(),
        );
    }
    let mut dp: Vec<Vec<Option<(i64, Vec<usize>)>>> = vec![vec![None; m + 1]; n + 1];
    for j in 0..=m {
        dp[0][j] = Some((0, Vec::new()));
    }
    for i in 0..=n {
        for j in 0..=m {
            let Some((score, path)) = dp[i][j].clone() else {
                continue;
            };
            if j < m {
                let replace = match &dp[i][j + 1] {
                    None => true,
                    Some((best_score, best_path)) => {
                        score > *best_score || (score == *best_score && path < *best_path)
                    }
                };
                if replace {
                    dp[i][j + 1] = Some((score, path.clone()));
                }
            }
            if i < n && j < m {
                let board_layer = &board[i];
                let template_layer = &template_layers[j];
                if layer_type_key(board_layer) == layer_type_key(template_layer) {
                    let mut pair_score = 1i64;
                    let board_name = board_layer.name.trim();
                    let template_name = template_layer.name.trim();
                    if !board_name.is_empty() && board_name.eq_ignore_ascii_case(template_name) {
                        pair_score += 1_000_000;
                    }
                    let board_function = normalize_ascii_upper(&board_layer.layer_function);
                    let template_function = normalize_ascii_upper(&template_layer.layer_function);
                    if !board_function.is_empty() && board_function == template_function {
                        pair_score += 1_000;
                    }
                    pair_score += (m - (j + 1)) as i64;
                    let mut next_path = path.clone();
                    next_path.push(j);
                    let next_score = score + pair_score;
                    let replace = match &dp[i + 1][j + 1] {
                        None => true,
                        Some((best_score, best_path)) => {
                            next_score > *best_score
                                || (next_score == *best_score && next_path < *best_path)
                        }
                    };
                    if replace {
                        dp[i + 1][j + 1] = Some((next_score, next_path));
                    }
                }
            }
        }
    }
    let Some((_, mapping)) = dp[n][m].clone() else {
        return Err(
            "Template must keep every existing board layer in order without deleting or changing layer types."
                .to_string(),
        );
    };
    Ok(mapping)
}

fn push_new_diff(diffs: &mut Vec<LayerFieldDiff>, field: &str, after: String) {
    diffs.push(LayerFieldDiff {
        field: field.to_string(),
        before: String::new(),
        after,
    });
}

fn new_layer_diffs(layer: &XCrossLayer) -> Vec<LayerFieldDiff> {
    let mut diffs = Vec::new();
    if !layer.layer_function.trim().is_empty() {
        push_new_diff(&mut diffs, "layerFunction", layer.layer_function.clone());
    }
    if !layer.material.trim().is_empty() {
        push_new_diff(&mut diffs, "material", layer.material.clone());
    }
    push_new_diff(
        &mut diffs,
        "thicknessMil",
        format_compact(layer.thickness_mil),
    );
    if layer.tol_plus_mil != 0.0 {
        push_new_diff(
            &mut diffs,
            "tolPlusMil",
            format_compact(layer.tol_plus_mil),
        );
    }
    if layer.tol_minus_mil != 0.0 {
        push_new_diff(
            &mut diffs,
            "tolMinusMil",
            format_compact(layer.tol_minus_mil),
        );
    }
    if !layer.dk.trim().is_empty() {
        push_new_diff(&mut diffs, "dk", layer.dk.clone());
    }
    if !layer.df.trim().is_empty() {
        push_new_diff(&mut diffs, "df", layer.df.clone());
    }
    if !layer.conductivity.trim().is_empty() {
        push_new_diff(&mut diffs, "conductivity", layer.conductivity.clone());
    }
    if layer.width_mil != 0.0 {
        push_new_diff(&mut diffs, "widthMil", format_compact(layer.width_mil));
    }
    if layer.diff_spacing_mil != 0.0 {
        push_new_diff(
            &mut diffs,
            "diffSpacingMil",
            format_compact(layer.diff_spacing_mil),
        );
    }
    if !layer.diff_coupling_type.trim().is_empty() {
        push_new_diff(
            &mut diffs,
            "diffCouplingType",
            layer.diff_coupling_type.clone(),
        );
    }
    if layer.etch_factor != 0 {
        push_new_diff(&mut diffs, "etchFactor", layer.etch_factor.to_string());
    }
    if !layer.layer_id.trim().is_empty() {
        push_new_diff(&mut diffs, "layerId", layer.layer_id.clone());
    }
    if layer.negative_artwork {
        push_new_diff(&mut diffs, "negativeArtwork", "true".to_string());
    }
    if layer.shield {
        push_new_diff(&mut diffs, "shield", "true".to_string());
    }
    if layer.si_ignore {
        push_new_diff(&mut diffs, "siIgnore", "true".to_string());
    }
    diffs
}

fn push_str_diff(
    diffs: &mut Vec<LayerFieldDiff>,
    field: &str,
    before: &str,
    after: &str,
) {
    if strings_differ_ci(before, after) {
        diffs.push(LayerFieldDiff {
            field: field.to_string(),
            before: before.to_string(),
            after: after.to_string(),
        });
    }
}

fn push_num_diff(diffs: &mut Vec<LayerFieldDiff>, field: &str, before: f64, after: f64) {
    if numbers_differ(before, after) {
        diffs.push(LayerFieldDiff {
            field: field.to_string(),
            before: format_compact(before),
            after: format_compact(after),
        });
    }
}

fn layer_diff(current: &XCrossLayer, target: &XCrossLayer) -> Vec<LayerFieldDiff> {
    let mut diffs = Vec::new();
    if !target.material.trim().is_empty() {
        push_str_diff(&mut diffs, "material", &current.material, &target.material);
    }
    push_num_diff(
        &mut diffs,
        "thicknessMil",
        current.thickness_mil,
        target.thickness_mil,
    );
    push_num_diff(
        &mut diffs,
        "tolPlusMil",
        current.tol_plus_mil,
        target.tol_plus_mil,
    );
    push_num_diff(
        &mut diffs,
        "tolMinusMil",
        current.tol_minus_mil,
        target.tol_minus_mil,
    );
    push_num_diff(&mut diffs, "widthMil", current.width_mil, target.width_mil);
    push_num_diff(
        &mut diffs,
        "diffSpacingMil",
        current.diff_spacing_mil,
        target.diff_spacing_mil,
    );
    push_str_diff(&mut diffs, "dk", &current.dk, &target.dk);
    push_str_diff(&mut diffs, "df", &current.df, &target.df);
    push_str_diff(
        &mut diffs,
        "conductivity",
        &current.conductivity,
        &target.conductivity,
    );
    push_str_diff(
        &mut diffs,
        "diffCouplingType",
        &current.diff_coupling_type,
        &target.diff_coupling_type,
    );
    if current.etch_factor != target.etch_factor {
        diffs.push(LayerFieldDiff {
            field: "etchFactor".to_string(),
            before: current.etch_factor.to_string(),
            after: target.etch_factor.to_string(),
        });
    }
    if !target.layer_id.trim().is_empty() {
        push_str_diff(&mut diffs, "layerId", &current.layer_id, &target.layer_id);
    }
    for (field, before, after) in [
        (
            "negativeArtwork",
            current.negative_artwork,
            target.negative_artwork,
        ),
        ("shield", current.shield, target.shield),
        ("siIgnore", current.si_ignore, target.si_ignore),
    ] {
        if before != after {
            diffs.push(LayerFieldDiff {
                field: field.to_string(),
                before: before.to_string(),
                after: after.to_string(),
            });
        }
    }
    diffs
}

fn build_prepared_plan(
    template: &XCrossTemplate,
    context: &XCrossBoardContext,
) -> PreparedPlan {
    let mut blockers: Vec<PlanIssue> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let augmented_template = ensure_solder_mask_layers(template, context, &mut warnings);
    let template = &augmented_template;

    if context.xsection_api_available == Some(false) {
        blockers.push(PlanIssue::new(
            "XSECTION_API_UNAVAILABLE",
            "Allegro XSection API is unavailable in this environment.",
        ));
    }
    if context.read_only {
        blockers.push(PlanIssue::new(
            "DESIGN_READONLY",
            "The active Allegro design is read-only.",
        ));
    }
    if context.file_read_only {
        blockers.push(PlanIssue::new(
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
        blockers.push(PlanIssue::new(
            "DESIGN_NOT_SAVED",
            "Save the design as a .brd file before applying; automatic backup requires a saved design path.",
        ));
    }
    if context.design_modified {
        blockers.push(PlanIssue::new(
            "DESIGN_MODIFIED_UNSAVED",
            "The active design has unsaved edits. Save it before applying so the pre-apply backup matches the current routed board.",
        ));
    }
    if context.locked {
        blockers.push(PlanIssue::new(
            "XSECTION_LOCKED",
            "The Allegro cross section is locked; unlock it before applying a template.",
        ));
    }
    if !context.single_stackup || context.stackup_count > 1 {
        blockers.push(PlanIssue::new(
            "MULTI_STACKUP_UNSUPPORTED",
            "Only single-stackup designs are supported; multi-stackup / rigid-flex designs are out of scope.",
        ));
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

    let template_layer_count = template.layers.len();
    let board_layer_count = context.layers.len();
    let counts_match = template_layer_count == board_layer_count;
    let mut board_to_template: Vec<usize> = Vec::new();
    let mut template_to_board: Vec<Option<usize>> = Vec::new();
    let mut structural_additions = false;

    if template_layer_count < board_layer_count {
        blockers.push(PlanIssue::new(
            "LAYER_COUNT_MISMATCH",
            format!(
                "Template has {} layers but the active board has {}; removing existing layers is not supported.",
                template_layer_count, board_layer_count
            ),
        ));
    } else if counts_match {
        board_to_template = (0..board_layer_count).collect();
        template_to_board = (0..board_layer_count).map(Some).collect();
        for (index, (tmpl, cur)) in template.layers.iter().zip(context.layers.iter()).enumerate() {
            let tmpl_type = layer_type_key(tmpl);
            let cur_type = layer_type_key(cur);
            if tmpl_type != cur_type {
                blockers.push(PlanIssue::new(
                    "LAYER_TYPE_MISMATCH",
                    format!(
                        "Layer type mismatch at position {}: template '{}' ({}) vs board '{}' ({}).",
                        index, tmpl.name, tmpl_type, cur.name, cur_type
                    ),
                ));
            }
        }
        if template.copper_layer_count != context.copper_layer_count {
            blockers.push(PlanIssue::new(
                "COPPER_LAYER_COUNT_MISMATCH",
                format!(
                    "Template has {} copper layers but the active board has {}.",
                    template.copper_layer_count, context.copper_layer_count
                ),
            ));
        }
    } else {
        match align_grow_only(&context.layers, &template.layers) {
            Ok(mapping) => {
                board_to_template = mapping;
                template_to_board = vec![None; template_layer_count];
                for (board_index, template_index) in board_to_template.iter().enumerate() {
                    if let Some(slot) = template_to_board.get_mut(*template_index) {
                        *slot = Some(board_index);
                    }
                }
                structural_additions = template_to_board.iter().any(|slot| slot.is_none());
            }
            Err(message) => {
                blockers.push(PlanIssue::new("STRUCTURAL_LAYER_MISMATCH", message));
            }
        }
    }

    if !board_to_template.is_empty() {
        for (board_index, template_index) in board_to_template.iter().enumerate() {
            let Some(tmpl) = template.layers.get(*template_index) else {
                continue;
            };
            let Some(cur) = context.layers.get(board_index) else {
                continue;
            };
            if !tmpl.name.trim().is_empty() && strings_differ_ci(&tmpl.name, &cur.name) {
                warnings.push(format!(
                    "Layer at position {} keeps board name '{}' (template name '{}').",
                    template_index, cur.name, tmpl.name
                ));
            }
        }
    }

    if structural_additions && !template_to_board.is_empty() {
        let top_board_index = context
            .layers
            .iter()
            .position(|layer| {
                is_copper_layer_type(&layer_type_key(layer))
                    && layer.name.trim().eq_ignore_ascii_case("TOP")
            })
            .or_else(|| {
                context
                    .layers
                    .iter()
                    .position(|layer| is_copper_layer_type(&layer_type_key(layer)))
            });
        let bottom_board_index = context
            .layers
            .iter()
            .rposition(|layer| {
                is_copper_layer_type(&layer_type_key(layer))
                    && layer.name.trim().eq_ignore_ascii_case("BOTTOM")
            })
            .or_else(|| {
                context
                    .layers
                    .iter()
                    .rposition(|layer| is_copper_layer_type(&layer_type_key(layer)))
            });
        let top_target_index =
            top_board_index.and_then(|index| board_to_template.get(index).copied());
        let bottom_target_index =
            bottom_board_index.and_then(|index| board_to_template.get(index).copied());
        let existing_board_names: HashSet<String> = context
            .layers
            .iter()
            .map(|layer| layer.name.trim().to_ascii_uppercase())
            .filter(|name| !name.is_empty())
            .collect();
        let mut added_count = 0usize;
        for (target_index, tmpl) in template.layers.iter().enumerate() {
            if template_to_board
                .get(target_index)
                .copied()
                .flatten()
                .is_some()
            {
                continue;
            }
            added_count += 1;
            let layer_type = layer_type_key(tmpl);
            let layer_name = tmpl.name.trim();
            if !matches!(
                layer_type.as_str(),
                "CONDUCTOR" | "PLANE" | "DIELECTRIC" | "MASK"
            ) {
                blockers.push(PlanIssue::new(
                    "STRUCTURAL_LAYER_TYPE_UNSUPPORTED",
                    format!(
                        "Template layer #{} '{}' has type '{}'; structural additions support only CONDUCTOR, PLANE, DIELECTRIC and MASK.",
                        target_index + 1,
                        layer_name,
                        layer_type
                    ),
                ));
                continue;
            }
            if matches!(layer_type.as_str(), "CONDUCTOR" | "PLANE" | "MASK")
                && layer_name.is_empty()
            {
                blockers.push(PlanIssue::new(
                    "ADDED_LAYER_NAME_REQUIRED",
                    format!(
                        "New {} layer at position {} requires a name.",
                        layer_type,
                        target_index + 1
                    ),
                ));
            }
            if !layer_name.is_empty()
                && existing_board_names.contains(&layer_name.to_ascii_uppercase())
            {
                blockers.push(PlanIssue::new(
                    "ADDED_LAYER_NAME_CONFLICT",
                    format!(
                        "New layer name '{}' at position {} conflicts with an existing board layer name.",
                        layer_name,
                        target_index + 1
                    ),
                ));
            }
            if let Some(top_index) = top_target_index {
                if target_index < top_index
                    && !matches!(layer_type.as_str(), "MASK" | "DIELECTRIC")
                {
                    blockers.push(PlanIssue::new(
                        "STRUCTURAL_LAYER_POSITION_UNSUPPORTED",
                        format!(
                            "Layer '{}' ({}) cannot be added above TOP; only MASK or DIELECTRIC layers are allowed there.",
                            if layer_name.is_empty() {
                                format!("#{}", target_index + 1)
                            } else {
                                layer_name.to_string()
                            },
                            layer_type
                        ),
                    ));
                }
            }
            if let Some(bottom_index) = bottom_target_index {
                if target_index > bottom_index
                    && !matches!(layer_type.as_str(), "MASK" | "DIELECTRIC")
                {
                    blockers.push(PlanIssue::new(
                        "STRUCTURAL_LAYER_POSITION_UNSUPPORTED",
                        format!(
                            "Layer '{}' ({}) cannot be added below BOTTOM; only MASK or DIELECTRIC layers are allowed there.",
                            if layer_name.is_empty() {
                                format!("#{}", target_index + 1)
                            } else {
                                layer_name.to_string()
                            },
                            layer_type
                        ),
                    ));
                }
            }
            if layer_type == "MASK" {
                if let (Some(top_index), Some(bottom_index)) =
                    (top_target_index, bottom_target_index)
                {
                    if target_index > top_index && target_index < bottom_index {
                        blockers.push(PlanIssue::new(
                            "STRUCTURAL_LAYER_POSITION_UNSUPPORTED",
                            format!(
                                "Mask layer '{}' cannot be added inside the copper stackup; place it above TOP or below BOTTOM.",
                                layer_name
                            ),
                        ));
                    }
                }
            }
            if layer_type == "DIELECTRIC" && !layer_name.is_empty() {
                warnings.push(format!(
                    "Added dielectric layer at position {} will be created unnamed; template name '{}' is ignored.",
                    target_index + 1,
                    layer_name
                ));
            }
        }
        if added_count > 0 {
            warnings.push(format!(
                "Applying this template will add {} new layer(s) to the active board (grow-only). Existing board layers, their names, and routed objects are preserved.",
                added_count
            ));
        }
    }

    let material_set: HashSet<String> = context
        .materials
        .iter()
        .map(|name| name.trim().to_ascii_uppercase())
        .filter(|name| !name.is_empty())
        .collect();
    if material_set.is_empty() {
        warnings.push(
            "Allegro material library list is unavailable; unknown material checks were skipped."
                .to_string(),
        );
    } else {
        for layer in &template.layers {
            let material = layer.material.trim();
            if !material.is_empty() && !material_set.contains(&material.to_ascii_uppercase()) {
                warnings.push(format!(
                    "Unknown material '{}' on template layer '{}'; Allegro may reject it or skip material-derived defaults.",
                    material, layer.name
                ));
            }
        }
    }

    let template_index_by_name: HashMap<String, usize> = template
        .layers
        .iter()
        .enumerate()
        .map(|(index, layer)| (layer.name.to_ascii_uppercase(), index))
        .collect();

    // Resolve primary row per template layer.
    let mut primary_row_by_layer: HashMap<String, Option<XCrossImpedanceRow>> = HashMap::new();
    let mut primary_row_marked: HashMap<String, bool> = HashMap::new();
    for layer in &template.layers {
        let layer_key = layer.name.to_ascii_uppercase();
        let candidates: Vec<&XCrossImpedanceRow> = template
            .impedance_table
            .iter()
            .filter(|row| {
                row.enabled
                    && row
                        .signal_layer
                        .trim()
                        .eq_ignore_ascii_case(layer.name.trim())
            })
            .collect();
        let marked: Vec<&&XCrossImpedanceRow> = candidates.iter().filter(|row| row.primary).collect();
        if marked.len() > 1 {
            blockers.push(PlanIssue::new(
                "MULTIPLE_PRIMARY_ROWS",
                format!(
                    "Layer '{}' has more than one enabled primary impedance row.",
                    layer.name
                ),
            ));
            primary_row_by_layer.insert(layer_key, None);
            primary_row_marked.insert(layer.name.to_ascii_uppercase(), false);
        } else if marked.len() == 1 {
            primary_row_by_layer.insert(layer_key.clone(), Some((*marked[0]).clone()));
            primary_row_marked.insert(layer_key, true);
        } else if !candidates.is_empty() && template.auto_pick_primary {
            let first = candidates[0].clone();
            warnings.push(format!(
                "No primary impedance row is marked for layer '{}'; auto-picked row '{}' for XSection what-if fields.",
                layer.name, first.id
            ));
            primary_row_by_layer.insert(layer_key.clone(), Some(first.clone()));
            primary_row_marked.insert(layer_key, false);
        } else {
            if !candidates.is_empty() {
                warnings.push(format!(
                    "No primary impedance row is marked for layer '{}' and auto-pick is disabled; stored layer what-if fields were kept and no row supplied XSection what-if values.",
                    layer.name
                ));
            }
            primary_row_by_layer.insert(layer_key.clone(), None);
            primary_row_marked.insert(layer_key, false);
        }
    }

    let known_kinds: HashSet<&str> = ["single_ended", "coplanar", "differential"].into_iter().collect();
    let has_cns_rows = template.impedance_table.iter().any(|row| {
        row.enabled && known_kinds.contains(row.kind.as_str()) && row.kind != "differential"
    });
    if has_cns_rows {
        if context.cns_api_available == Some(false) {
            blockers.push(PlanIssue::new(
                "CNS_API_UNAVAILABLE",
                "Constraint Manager SKILL APIs (High Speed option) are unavailable; single-ended/coplanar rows require them.",
            ));
        }
        if context.high_speed_available == Some(false) {
            blockers.push(PlanIssue::new(
                "HIGH_SPEED_UNAVAILABLE",
                "Allegro High Speed ECSet APIs are unavailable; single-ended impedance rules require High Speed.",
            ));
        }
    }

    // Effective layers and diffs.
    let mut layer_plans = Vec::new();
    let mut effective_layers = Vec::new();
    let mut added_flags = Vec::new();
    let mut total_after = 0.0f64;
    if !template_to_board.is_empty() {
        for (target_index, tmpl) in template.layers.iter().enumerate() {
            let layer_key = tmpl.name.trim().to_ascii_uppercase();
            let primary_opt = primary_row_by_layer
                .get(&layer_key)
                .and_then(|item| item.as_ref());
            if let Some(board_index) = template_to_board.get(target_index).copied().flatten() {
                let cur = &context.layers[board_index];
                let tmpl_type = layer_type_key(tmpl);
                let cur_type = layer_type_key(cur);
                let mut effective = if tmpl_type == "SURFACE" && cur_type == "SURFACE" {
                    let mut surface = cur.clone();
                    surface.layer_type = "SURFACE".to_string();
                    surface
                } else {
                    effective_layer(tmpl, cur, primary_opt, structural_additions)
                };
                effective.position = target_index as u32;
                total_after += effective.thickness_mil;
                let diffs = if tmpl_type == cur_type && cur_type != "SURFACE" {
                    layer_diff(cur, &effective)
                } else {
                    Vec::new()
                };
                layer_plans.push(XCrossLayerPlan {
                    position: target_index as u32,
                    name: cur.name.clone(),
                    template_name: tmpl.name.clone(),
                    layer_type: if cur_type.is_empty() {
                        tmpl_type
                    } else {
                        cur_type
                    },
                    status: if diffs.is_empty() {
                        "unchanged".to_string()
                    } else {
                        "updated".to_string()
                    },
                    diffs,
                });
                effective_layers.push(effective);
                added_flags.push(false);
            } else {
                let mut effective = effective_new_layer(tmpl, primary_opt);
                effective.position = target_index as u32;
                total_after += effective.thickness_mil;
                let diffs = new_layer_diffs(&effective);
                layer_plans.push(XCrossLayerPlan {
                    position: target_index as u32,
                    name: tmpl.name.clone(),
                    template_name: tmpl.name.clone(),
                    layer_type: effective.layer_type.clone(),
                    status: "added".to_string(),
                    diffs,
                });
                effective_layers.push(effective);
                added_flags.push(true);
            }
        }
    } else {
        total_after = context.total_thickness_mil;
    }
    if layer_plans.is_empty() {
        total_after = context.total_thickness_mil;
    }
    let mut target_layer_ids: HashMap<String, usize> = HashMap::new();
    for (index, layer) in effective_layers.iter().enumerate() {
        let layer_id = layer.layer_id.trim();
        if layer_id.is_empty() {
            continue;
        }
        let key = layer_id.to_ascii_uppercase();
        if let Some(previous) = target_layer_ids.insert(key, index) {
            blockers.push(PlanIssue::new(
                "LAYER_ID_CONFLICT",
                format!(
                    "Target layers #{} and #{} both use layerId '{}'. layerId values must be unique across the resulting stackup.",
                    previous + 1,
                    index + 1,
                    layer_id
                ),
            ));
        }
    }

    // Resolve impedance rows and validate against board.
    let mut resolved_rows = Vec::new();
    let mut row_plans = Vec::new();
    for (index, row) in template.impedance_table.iter().enumerate() {
        let (ec_name, pc_name, sc_name, nc_name, ground_nc_name, rule_value) =
            constraint_names(row, index);
        let mut row_warnings: Vec<String> = Vec::new();

        if !row.enabled {
            let mut plan = XCrossImpedanceRowPlan {
                id: row.id.clone(),
                kind: row.kind.clone(),
                enabled: false,
                action: "skipped".to_string(),
                signal_layer: row.signal_layer.clone(),
                reference_layer: row.reference_layer.clone(),
                trace_width_mil: row.trace_width_mil,
                spacing_mil: row.spacing_mil,
                target_ohm: row.target_ohm,
                tolerance_percent: row.tolerance_percent,
                primary_effective: false,
                warnings: vec!["Impedance row is disabled and will be skipped.".to_string()],
                matched_nets: Vec::new(),
                matched_count: 0,
                ground_net_found: None,
                ground_net_class: String::new(),
            };
            if row.signal_layer.trim().is_empty() {
                plan.signal_layer = row.signal_layer.clone();
            }
            row_plans.push(plan);
            continue;
        }

        if !known_kinds.contains(row.kind.as_str()) {
            blockers.push(PlanIssue::new(
                "IMPEDANCE_TYPE_INVALID",
                format!("Impedance row '{}' has unsupported type '{}'.", row.id, row.kind),
            ));
            continue;
        }
        if row.trace_width_mil <= 0.0 {
            blockers.push(PlanIssue::new(
                "IMPEDANCE_WIDTH_INVALID",
                format!("Impedance row '{}' traceWidthMil must be greater than 0.", row.id),
            ));
        }
        if row.target_ohm <= 0.0 {
            blockers.push(PlanIssue::new(
                "IMPEDANCE_TARGET_INVALID",
                format!("Impedance row '{}' targetOhm must be greater than 0.", row.id),
            ));
        }
        if row.tolerance_percent < 0.0 || row.tolerance_percent > 100.0 {
            blockers.push(PlanIssue::new(
                "IMPEDANCE_TOLERANCE_INVALID",
                format!(
                    "Impedance row '{}' tolerancePercent must be between 0 and 100.",
                    row.id
                ),
            ));
        }
        if (row.kind == "differential" || row.kind == "coplanar") && row.spacing_mil <= 0.0 {
            blockers.push(PlanIssue::new(
                "IMPEDANCE_SPACING_INVALID",
                format!(
                    "Impedance row '{}' spacingMil must be greater than 0 for {}.",
                    row.id, row.kind
                ),
            ));
        }

        let signal_tmpl_index = template_index_by_name
            .get(&row.signal_layer.trim().to_ascii_uppercase())
            .copied();
        let reference_tmpl_index = template_index_by_name
            .get(&row.reference_layer.trim().to_ascii_uppercase())
            .copied();
        let Some(signal_idx) = signal_tmpl_index else {
            blockers.push(PlanIssue::new(
                "SIGNAL_LAYER_MISSING",
                format!(
                    "Impedance row '{}' signalLayer '{}' does not exist in the template stackup.",
                    row.id, row.signal_layer
                ),
            ));
            continue;
        };
        let Some(reference_idx) = reference_tmpl_index else {
            blockers.push(PlanIssue::new(
                "REFERENCE_LAYER_MISSING",
                format!(
                    "Impedance row '{}' referenceLayer '{}' does not exist in the template stackup.",
                    row.id, row.reference_layer
                ),
            ));
            continue;
        };
        let template_reference = &template.layers[reference_idx];
        if layer_type_key(template_reference) != "PLANE" {
            blockers.push(PlanIssue::new(
                "REFERENCE_LAYER_NOT_PLANE",
                format!(
                    "Impedance row '{}' referenceLayer '{}' is {} in the template; it must be a PLANE layer.",
                    row.id,
                    row.reference_layer,
                    layer_type_key(template_reference)
                ),
            ));
        }
        if row.kind == "coplanar" && layer_type_key(&template.layers[signal_idx]) == "PLANE" {
            blockers.push(PlanIssue::new(
                "COPLANAR_SIGNAL_LAYER_INVALID",
                format!(
                    "Coplanar row '{}' signalLayer '{}' is a PLANE layer; choose a routing layer.",
                    row.id, row.signal_layer
                ),
            ));
        }

        let target_board_name = |template_index: usize| -> String {
            if let Some(board_index) = template_to_board
                .get(template_index)
                .copied()
                .flatten()
            {
                let board_name = context
                    .layers
                    .get(board_index)
                    .map(|layer| layer.name.trim().to_string())
                    .unwrap_or_default();
                if !board_name.is_empty() {
                    return board_name;
                }
            }
            template
                .layers
                .get(template_index)
                .map(|layer| layer.name.trim().to_string())
                .unwrap_or_default()
        };
        let signal_board_layer = {
            let resolved = target_board_name(signal_idx);
            if resolved.is_empty() {
                row.signal_layer.clone()
            } else {
                resolved
            }
        };
        let reference_board_layer = {
            let resolved = target_board_name(reference_idx);
            if resolved.is_empty() {
                row.reference_layer.clone()
            } else {
                resolved
            }
        };
        if let Some(board_ref_index) = template_to_board
            .get(reference_idx)
            .copied()
            .flatten()
        {
            if let Some(board_ref) = context.layers.get(board_ref_index) {
                let board_ref_type = layer_type_key(board_ref);
                if !board_ref_type.eq_ignore_ascii_case("PLANE") {
                    blockers.push(PlanIssue::new(
                        "REFERENCE_LAYER_NOT_PLANE",
                        format!(
                            "Impedance row '{}' reference layer '{}' is {} on the active board; it must be a PLANE layer.",
                            row.id, board_ref.name, board_ref_type
                        ),
                    ));
                }
            }
        }

        let primary_opt = primary_row_by_layer
            .get(&template.layers[signal_idx].name.to_ascii_uppercase())
            .and_then(|item| item.as_ref());
        let is_primary_effective = primary_opt
            .map(|primary| primary.id == row.id)
            .unwrap_or(false);
        let was_marked = primary_row_marked
            .get(&template.layers[signal_idx].name.to_ascii_uppercase())
            .copied()
            .unwrap_or(true);
        if is_primary_effective && !was_marked {
            row_warnings.push(
                "Auto-picked as primary for this signal layer (no primary was marked); its W/S will populate XSection what-if fields."
                    .to_string(),
            );
        }

        if row.kind == "differential" && !row.coupling_type.is_empty() && row.coupling_type != "EDGE" {
            blockers.push(PlanIssue::new(
                "DIFF_COUPLING_UNSUPPORTED",
                format!(
                    "Differential row '{}' couplingType '{}' is unsupported; only EDGE is supported.",
                    row.id, row.coupling_type
                ),
            ));
        }

        let action = match row.kind.as_str() {
            "single_ended" => {
                if row.network_patterns.is_empty() {
                    row_warnings.push(
                        "No networkPatterns: ECSet will be created/updated but not bound to any net."
                            .to_string(),
                    );
                }
                "physical_width_ecset"
            }
            "coplanar" => {
                if row.network_patterns.is_empty() {
                    row_warnings.push(
                        "No networkPatterns: Physical/Spacing CSets will be created but CPW NetClass and Class-Class cannot be bound."
                            .to_string(),
                    );
                }
                if row.ground_net.trim().is_empty() {
                    row_warnings.push(
                        "groundNet is empty: CPW Class-Class spacing link will be skipped."
                            .to_string(),
                    );
                }
                "coplanar_physical_spacing"
            }
            _ => {
                if is_primary_effective {
                    "xsection_what_if"
                } else {
                    "stored_only"
                }
            }
        };
        row_plans.push(XCrossImpedanceRowPlan {
            id: row.id.clone(),
            kind: row.kind.clone(),
            enabled: true,
            action: action.to_string(),
            signal_layer: signal_board_layer.clone(),
            reference_layer: reference_board_layer.clone(),
            trace_width_mil: row.trace_width_mil,
            spacing_mil: row.spacing_mil,
            target_ohm: row.target_ohm,
            tolerance_percent: row.tolerance_percent,
            primary_effective: is_primary_effective,
            warnings: row_warnings.clone(),
            matched_nets: Vec::new(),
            matched_count: 0,
            ground_net_found: None,
            ground_net_class: String::new(),
        });
        resolved_rows.push(ResolvedImpedanceRow {
            row: row.clone(),
            signal_board_layer,
            reference_board_layer,
            ec_name,
            pc_name,
            sc_name,
            nc_name,
            ground_nc_name,
            rule_value,
            primary_effective: is_primary_effective,
        });
    }

    let can_apply = blockers.is_empty();
    let preview = XCrossPreview {
        ok: true,
        can_apply,
        design_name: context.design_name.clone(),
        design_path: context.design_path.clone(),
        saved: context.saved,
        blockers,
        warnings,
        layers: layer_plans,
        total_before_mil: context.total_thickness_mil,
        total_after_mil: round6(total_after),
        backup_dir,
        impedance_rows: row_plans,
        layer_count: context.layer_count,
        copper_layer_count: context.copper_layer_count,
        units: context.units.clone(),
        accuracy: context.accuracy,
    };
    PreparedPlan {
        preview,
        effective_layers,
        added_flags,
        resolved_rows,
        context: context.clone(),
    }
}

// ── SKILL serialization ──────────────────────────────────────────────────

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
            ch if ch.is_ascii() => out.push(ch),
            _ => out.push('?'),
        }
    }
    out.push('"');
    out
}

fn skill_number_literal(value: f64) -> String {
    if !value.is_finite() {
        return "0.0".to_string();
    }
    let normalized = normalize_zero(value);
    let text = format!("{normalized}");
    if text.contains('.') || text.contains('e') || text.contains('E') {
        text
    } else {
        format!("{text}.0")
    }
}

fn bool_literal(value: bool) -> &'static str {
    if value {
        "t"
    } else {
        "nil"
    }
}

fn build_skill_layer_list(layers: &[XCrossLayer], added_flags: &[bool]) -> String {
    if layers.is_empty() {
        return "nil".to_string();
    }
    let items: Vec<String> = layers
        .iter()
        .enumerate()
        .map(|(index, layer)| {
            let is_new = added_flags.get(index).copied().unwrap_or(false);
            format!(
                "(list {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {})",
                layer.position,
                layer.position,
                skill_string_literal(&layer.name),
                skill_string_literal(&layer.layer_type),
                skill_string_literal(&layer.layer_function),
                skill_string_literal(&layer.material),
                skill_number_literal(layer.thickness_mil),
                skill_number_literal(layer.tol_plus_mil),
                skill_number_literal(layer.tol_minus_mil),
                skill_string_literal(&layer.dk),
                skill_string_literal(&layer.df),
                skill_string_literal(&layer.conductivity),
                skill_number_literal(layer.width_mil),
                skill_number_literal(layer.diff_spacing_mil),
                skill_string_literal(&layer.diff_coupling_type),
                layer.etch_factor,
                bool_literal(layer.negative_artwork),
                bool_literal(layer.shield),
                skill_string_literal(&layer.layer_id),
                bool_literal(layer.si_ignore),
                bool_literal(is_new),
            )
        })
        .collect();
    format!("(list {})", items.join(" "))
}

fn build_skill_patterns_list(patterns: &[String]) -> String {
    if patterns.is_empty() {
        return "nil".to_string();
    }
    let items: Vec<String> = patterns
        .iter()
        .map(|pattern| skill_string_literal(pattern))
        .collect();
    format!("(list {})", items.join(" "))
}

fn build_skill_row_list(rows: &[ResolvedImpedanceRow]) -> String {
    if rows.is_empty() {
        return "nil".to_string();
    }
    let items: Vec<String> = rows
        .iter()
        .map(|resolved| {
            format!(
                "(list {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {})",
                skill_string_literal(&resolved.row.id),
                skill_string_literal(&resolved.row.kind),
                skill_string_literal(&resolved.signal_board_layer),
                skill_string_literal(&resolved.reference_board_layer),
                skill_number_literal(resolved.row.trace_width_mil),
                skill_number_literal(resolved.row.spacing_mil),
                skill_number_literal(resolved.row.target_ohm),
                skill_number_literal(resolved.row.tolerance_percent),
                skill_string_literal(&resolved.row.coupling_type),
                skill_string_literal(&resolved.row.ground_net),
                build_skill_patterns_list(&resolved.row.network_patterns),
                skill_string_literal(&resolved.ec_name),
                skill_string_literal(&resolved.pc_name),
                skill_string_literal(&resolved.sc_name),
                skill_string_literal(&resolved.nc_name),
                skill_string_literal(&resolved.ground_nc_name),
                skill_string_literal(&resolved.rule_value),
                bool_literal(resolved.primary_effective),
            )
        })
        .collect();
    format!("(list {})", items.join(" "))
}

fn build_match_rows_list(prepared: &PreparedPlan) -> String {
    if prepared.resolved_rows.is_empty() {
        return "nil".to_string();
    }
    let items: Vec<String> = prepared
        .resolved_rows
        .iter()
        .map(|resolved| {
            format!(
                "(list {} {} {})",
                skill_string_literal(&resolved.row.id),
                build_skill_patterns_list(&resolved.row.network_patterns),
                skill_string_literal(&resolved.row.ground_net),
            )
        })
        .collect();
    format!("(list {})", items.join(" "))
}

// ── Backup ───────────────────────────────────────────────────────────────

fn create_backup(design_path: &str) -> CommandResult<PathBuf> {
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
            "XCROSS_BACKUP_DIR_FAILED",
            "Failed to create the .boomflow_backup directory.",
            format!("{}: {error}", backup_dir.display()),
        )
    })?;
    let stem = source
        .file_stem()
        .and_then(OsStr::to_str)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or("design");
    let backup_path = backup_dir.join(format!("{stem}_pre_xcross_{}.brd", now_ms()));
    let copied = fs::copy(source, &backup_path).map_err(|error| {
        CommandError::new(
            "XCROSS_BACKUP_FAILED",
            "Failed to back up the active .brd design before applying the XCross template.",
            format!("{} -> {}: {error}", source.display(), backup_path.display()),
        )
    })?;
    let source_len = fs::metadata(source).map(|meta| meta.len()).unwrap_or(0);
    if copied == 0 && source_len > 0 {
        let _ = fs::remove_file(&backup_path);
        return Err(CommandError::new(
            "XCROSS_BACKUP_EMPTY",
            "The automatic .brd backup file is empty.",
            backup_path.display().to_string(),
        ));
    }
    if copied < source_len {
        let _ = fs::remove_file(&backup_path);
        return Err(CommandError::new(
            "XCROSS_BACKUP_INCOMPLETE",
            "The automatic .brd backup was incomplete.",
            format!("copied {copied} of {source_len} bytes"),
        ));
    }
    Ok(backup_path)
}

// ── Capture ──────────────────────────────────────────────────────────────

fn capture_template(context: &XCrossBoardContext) -> CommandResult<XCrossTemplate> {
    let plane_indices: Vec<usize> = context
        .layers
        .iter()
        .enumerate()
        .filter(|(_, layer)| layer_type_key(layer) == "PLANE")
        .map(|(index, _)| index)
        .collect();
    let mut impedance_table = Vec::new();
    for (index, layer) in context.layers.iter().enumerate() {
        let has_whatif = layer.width_mil > 0.0
            || layer.diff_spacing_mil > 0.0
            || !layer.diff_coupling_type.trim().is_empty();
        if !has_whatif {
            continue;
        }
        let is_diff = layer.diff_coupling_type.eq_ignore_ascii_case("EDGE")
            || layer.diff_spacing_mil > 0.0;
        let reference = plane_indices
            .iter()
            .copied()
            .filter(|plane_index| *plane_index > index)
            .min()
            .or_else(|| plane_indices.first().copied());
        let reference_name = reference
            .and_then(|plane_index| context.layers.get(plane_index))
            .map(|plane| plane.name.clone())
            .unwrap_or_default();
        let enabled = !reference_name.is_empty() && layer.width_mil > 0.0 && (!is_diff || layer.diff_spacing_mil > 0.0);
        impedance_table.push(XCrossImpedanceRow {
            id: format!("IMP-{}", index + 1),
            enabled,
            kind: if is_diff {
                "differential".to_string()
            } else {
                "single_ended".to_string()
            },
            signal_layer: layer.name.clone(),
            reference_layer: reference_name,
            trace_width_mil: layer.width_mil,
            spacing_mil: if is_diff { layer.diff_spacing_mil } else { 0.0 },
            target_ohm: 50.0,
            tolerance_percent: 10.0,
            coupling_type: if is_diff { "EDGE".to_string() } else { String::new() },
            diff_pair_mode: String::new(),
            ground_net: String::new(),
            network_patterns: Vec::new(),
            primary: true,
            notes: "Captured from board width/diffSpacing/diffCouplingType what-if fields; review type, reference layer, target and tolerance before applying.".to_string(),
        });
    }
    let design_label = {
        let path = Path::new(context.design_path.trim());
        let stem = path
            .file_stem()
            .and_then(OsStr::to_str)
            .filter(|value| !value.trim().is_empty());
        stem.unwrap_or(if context.design_name.trim().is_empty() {
            "Board"
        } else {
            context.design_name.trim()
        })
        .to_string()
    };
    let mut template = XCrossTemplate {
        schema_version: TEMPLATE_SCHEMA_VERSION,
        id: String::new(),
        name: format!("Captured {design_label}"),
        description: "Captured from the active Allegro cross section and what-if fields.".to_string(),
        source: "captured".to_string(),
        source_design: context.design_name.clone(),
        copper_layer_count: context.copper_layer_count,
        total_thickness_mil: context.total_thickness_mil,
        display_unit: "mil".to_string(),
        layers: context.layers.clone(),
        impedance_table,
        auto_pick_primary: true,
        created_at: 0,
        updated_at: 0,
    };
    normalize_validate_template(&mut template)?;
    Ok(template)
}

// ── Tauri commands ───────────────────────────────────────────────────────

#[tauri::command]
pub async fn xcross_list_templates(
    app: AppHandle,
) -> CommandResult<Vec<XCrossTemplateSummary>> {
    run_blocking_command(move || {
        let dir = template_dir(&app)?;
        list_templates_in(&dir)
    })
    .await
}

#[tauri::command]
pub async fn xcross_get_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<XCrossTemplate> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        get_template_in(&dir, &id)
    })
    .await
}

#[tauri::command]
pub async fn xcross_save_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<XCrossTemplate> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            CommandError::new(
                "XCROSS_TEMPLATE_MISSING",
                "No XCross template was provided.",
                "Expected payload.template.",
            )
        })?;
        let template: XCrossTemplate =
            serde_json::from_value(template_value).map_err(|error| {
                CommandError::new(
                    "XCROSS_TEMPLATE_INVALID",
                    "XCross template is invalid.",
                    error.to_string(),
                )
            })?;
        let dir = template_dir(&app)?;
        save_template_in(&dir, template)
    })
    .await
}

#[tauri::command]
pub async fn xcross_delete_template(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let id = string_field(&payload, "id", "");
        let dir = template_dir(&app)?;
        delete_template_in(&dir, &id)?;
        Ok(json!({ "deleted": id }))
    })
    .await
}

#[tauri::command]
pub async fn xcross_import_template(
    app: AppHandle,
    payload: Value,
) -> CommandResult<XCrossTemplate> {
    run_blocking_command(move || {
        let content = payload
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or("");
        if content.is_empty() {
            return Err(CommandError::new(
                "XCROSS_IMPORT_EMPTY",
                "XCross template JSON is empty.",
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
pub async fn xcross_get_current(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let (value, _) = get_current_internal(&app)?;
        Ok(value)
    })
    .await
}

#[tauri::command]
pub async fn xcross_capture_template(app: AppHandle) -> CommandResult<Value> {
    run_blocking_command(move || {
        let (_, context) = get_current_internal(&app)?;
        let template = capture_template(&context)?;
        Ok(json!({ "ok": true, "template": template }))
    })
    .await
}

#[tauri::command]
pub async fn xcross_preview_apply(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            CommandError::new(
                "XCROSS_TEMPLATE_MISSING",
                "No XCross template was provided.",
                "Expected payload.template.",
            )
        })?;
        let mut template: XCrossTemplate =
            serde_json::from_value(template_value).map_err(|error| {
                CommandError::new(
                    "XCROSS_TEMPLATE_INVALID",
                    "XCross template is invalid.",
                    error.to_string(),
                )
            })?;
        normalize_validate_template(&mut template)?;
        let (_, context) = get_current_internal(&app)?;
        let prepared = build_prepared_plan(&template, &context);
        let match_expression = if prepared.resolved_rows.is_empty() {
            None
        } else {
            Some(format!(
                "boomflow_XCross_MatchRows({})",
                build_match_rows_list(&prepared)
            ))
        };
        let mut preview = prepared.preview;

        if let Some(expression) = match_expression {
            match execute_skill(
                &app,
                &expression,
                "boomflow_XCross_MatchRows",
                20_000,
            ) {
                Ok(result) => {
                    let pattern_map: HashMap<String, bool> = prepared
                        .resolved_rows
                        .iter()
                        .map(|row| (row.row.id.clone(), !row.row.network_patterns.is_empty()))
                        .collect();
                    let ground_map: HashMap<String, bool> = prepared
                        .resolved_rows
                        .iter()
                        .map(|row| (row.row.id.clone(), !row.row.ground_net.trim().is_empty()))
                        .collect();
                    merge_match_rows_with_maps(
                        &mut preview,
                        &result,
                        &pattern_map,
                        &ground_map,
                    );
                }
                Err(error) => {
                    preview.warnings.push(format!(
                        "Network match preview was unavailable: {}",
                        error.detail.trim()
                    ));
                }
            }
        }
        Ok(serde_json::to_value(preview).map_err(|error| {
            CommandError::new(
                "XCROSS_PREVIEW_SERIALIZE_FAILED",
                "Failed to serialize the XCross preview.",
                error.to_string(),
            )
        })?)
    })
    .await
}

fn merge_match_rows_with_maps(
    preview: &mut XCrossPreview,
    match_result: &Value,
    pattern_map: &HashMap<String, bool>,
    ground_map: &HashMap<String, bool>,
) {
    let Some(rows) = match_result.get("rows").and_then(Value::as_array) else {
        return;
    };
    let by_id: HashMap<String, &Value> = rows
        .iter()
        .filter_map(|row| {
            row.get("id")
                .and_then(Value::as_str)
                .map(|id| (id.to_string(), row))
        })
        .collect();
    for row_plan in preview.impedance_rows.iter_mut() {
        if !row_plan.enabled {
            continue;
        }
        let Some(match_row) = by_id.get(&row_plan.id) else {
            continue;
        };
        let matched_nets: Vec<String> = match_row
            .get("matchedNets")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let matched_count = matched_nets.len();
        row_plan.matched_count = matched_count;
        row_plan.matched_nets = matched_nets;
        let ground_found = match_row.get("groundNetFound").and_then(Value::as_bool);
        row_plan.ground_net_found = ground_found;
        row_plan.ground_net_class = match_row
            .get("groundNetclassName")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let patterns_present = pattern_map.get(&row_plan.id).copied().unwrap_or(false);
        if patterns_present && matched_count == 0 {
            row_plan.warnings.push(if row_plan.kind == "differential" {
                "No design networks matched networkPatterns (stored in report only).".to_string()
            } else {
                "No design networks matched networkPatterns (0 matches).".to_string()
            });
        }
        if row_plan.kind == "coplanar"
            && ground_found == Some(false)
            && ground_map.get(&row_plan.id).copied().unwrap_or(false)
        {
            row_plan.warnings.push(
                "groundNet was not found on the active board; CPW Class-Class spacing link will be skipped."
                    .to_string(),
            );
        }
    }
}

#[tauri::command]
pub async fn xcross_apply(app: AppHandle, payload: Value) -> CommandResult<Value> {
    run_blocking_command(move || {
        let template_value = payload.get("template").cloned().ok_or_else(|| {
            CommandError::new(
                "XCROSS_TEMPLATE_MISSING",
                "No XCross template was provided.",
                "Expected payload.template.",
            )
        })?;
        let mut template: XCrossTemplate =
            serde_json::from_value(template_value).map_err(|error| {
                CommandError::new(
                    "XCROSS_TEMPLATE_INVALID",
                    "XCross template is invalid.",
                    error.to_string(),
                )
            })?;
        normalize_validate_template(&mut template)?;
        let refresh_drc = payload
            .get("refreshDrc")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let (_, context) = get_current_internal(&app)?;
        let prepared = build_prepared_plan(&template, &context);
        if !prepared.preview.blockers.is_empty() {
            let detail = prepared
                .preview
                .blockers
                .iter()
                .map(|issue| format!("[{}] {}", issue.code, issue.message))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(preflight_error(detail));
        }
        let backup_path = create_backup(prepared.context.design_path.trim())?;

        let expression = format!(
            "boomflow_XCross_Apply({}, {}, {})",
            build_skill_layer_list(&prepared.effective_layers, &prepared.added_flags),
            build_skill_row_list(&prepared.resolved_rows),
            bool_literal(refresh_drc),
        );
        let mut parsed = execute_skill(
            &app,
            &expression,
            "boomflow_XCross_Apply",
            240_000,
        )?;
        let backup_string = backup_path.to_string_lossy().to_string();
        let plan_warnings = prepared.preview.warnings.clone();
        let plan_rows = prepared.preview.impedance_rows.clone();

        // Merge plan row warnings/matching and add disabled rows to the report.
        if let Some(object) = parsed.as_object_mut() {
            object.insert("backupPath".to_string(), Value::String(backup_string));
            object.insert("preflightWarnings".to_string(), json!(plan_warnings));
            if let Some(rows) = object.get_mut("impedanceRows").and_then(Value::as_array_mut) {
                let plan_by_id: HashMap<String, &XCrossImpedanceRowPlan> =
                    plan_rows.iter().map(|row| (row.id.clone(), row)).collect();
                let mut seen: HashSet<String> = HashSet::new();
                for row in rows.iter_mut() {
                    let Some(id) = row.get("id").and_then(Value::as_str).map(str::to_string) else {
                        continue;
                    };
                    seen.insert(id.clone());
                    if let Some(plan) = plan_by_id.get(&id) {
                        if let Some(row_obj) = row.as_object_mut() {
                            let mut combined: Vec<String> = plan.warnings.clone();
                            if let Some(existing) =
                                row_obj.get("warnings").and_then(Value::as_array)
                            {
                                for item in existing.iter().filter_map(Value::as_str) {
                                    if !combined.iter().any(|entry| entry == item) {
                                        combined.push(item.to_string());
                                    }
                                }
                            }
                            row_obj.insert("warnings".to_string(), json!(combined));
                        }
                    }
                }
                for plan in plan_rows.iter().filter(|row| !row.enabled && !seen.contains(&row.id)) {
                    rows.push(json!({
                        "id": plan.id,
                        "type": plan.kind,
                        "enabled": false,
                        "status": "skipped",
                        "action": "skipped",
                        "signalLayer": plan.signal_layer,
                        "referenceLayer": plan.reference_layer,
                        "traceWidthMil": plan.trace_width_mil,
                        "spacingMil": plan.spacing_mil,
                        "targetOhm": plan.target_ohm,
                        "tolerancePercent": plan.tolerance_percent,
                        "primaryEffective": false,
                        "matchedNets": [],
                        "matchedCount": 0,
                        "boundNets": [],
                        "moved": [],
                        "warnings": plan.warnings,
                        "errors": [],
                        "notes": [],
                        "error": ""
                    }));
                }
            }
        }
        Ok(parsed)
    })
    .await
}

// ── Tests ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_template() -> XCrossTemplate {
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "id": "",
            "name": "4L Test",
            "description": "test",
            "source": "custom",
            "sourceDesign": "",
            "displayUnit": "mil",
            "layers": [
                {"name": "TOP", "layerType": "CONDUCTOR", "material": "1OZ_COPPER", "thicknessMil": 1.4},
                {"name": "GND", "layerType": "PLANE", "material": "1OZ_COPPER", "thicknessMil": 1.4},
                {"name": "L3", "layerType": "PLANE", "material": "1OZ_COPPER", "thicknessMil": 1.4},
                {"name": "BOTTOM", "layerType": "CONDUCTOR", "material": "1OZ_COPPER", "thicknessMil": 1.4}
            ],
            "impedanceTable": [
                {
                    "id": "IMP-1",
                    "enabled": true,
                    "type": "single_ended",
                    "signalLayer": "TOP",
                    "referenceLayer": "GND",
                    "traceWidthMil": 6.0,
                    "spacingMil": 0.0,
                    "targetOhm": 50.0,
                    "tolerancePercent": 10.0,
                    "networkPatterns": ["CLK*", "DATA?"]
                }
            ]
        }))
        .expect("sample template")
    }

    #[test]
    fn validates_and_normalizes_template() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).expect("valid");
        assert_eq!(template.total_thickness_mil, 5.6);
        assert_eq!(template.copper_layer_count, 4);
        assert_eq!(template.layers[0].position, 0);
        assert_eq!(template.impedance_table[0].coupling_type, "");
    }

    #[test]
    fn rejects_duplicate_primary_rows_on_same_layer() {
        let mut template = sample_template();
        let mut second = template.impedance_table[0].clone();
        second.id = "IMP-2".to_string();
        second.primary = true;
        template.impedance_table[0].primary = true;
        template.impedance_table.push(second);
        let err = normalize_validate_template(&mut template).expect_err("duplicate primary");
        assert_eq!(err.code, "XCROSS_TEMPLATE_INVALID");
    }

    #[test]
    fn rejects_non_plane_reference_layer() {
        let mut template = sample_template();
        template.impedance_table[0].reference_layer = "TOP".to_string();
        let err = normalize_validate_template(&mut template).expect_err("not plane");
        assert_eq!(err.code, "XCROSS_TEMPLATE_INVALID");
    }

    #[test]
    fn formats_impedance_rule() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).expect("valid");
        let (_, _, _, _, _, rule) = constraint_names(&template.impedance_table[0], 0);
        assert_eq!(rule, "ALL:ALL:50:10%");
    }

    #[test]
    fn captures_template_from_what_if_fields() {
        let context = XCrossBoardContext {
            xsection_api_available: Some(true),
            cns_api_available: Some(true),
            high_speed_available: Some(true),
            design_name: "demo.brd".to_string(),
            design_path: "C:/boards/demo.brd".to_string(),
            units: "mils".to_string(),
            accuracy: 2,
            read_only: false,
            locked: false,
            single_stackup: true,
            stackup_count: 1,
            layer_count: 2,
            copper_layer_count: 2,
            total_thickness_mil: 8.0,
            layers: vec![
                XCrossLayer {
                    position: 0,
                    name: "TOP".to_string(),
                    layer_type: "CONDUCTOR".to_string(),
                    material: "1OZ_COPPER".to_string(),
                    thickness_mil: 1.4,
                    width_mil: 5.0,
                    ..Default::default()
                },
                XCrossLayer {
                    position: 1,
                    name: "GND".to_string(),
                    layer_type: "PLANE".to_string(),
                    material: "1OZ_COPPER".to_string(),
                    thickness_mil: 1.4,
                    ..Default::default()
                },
            ],
            materials: vec!["1OZ_COPPER".to_string()],
            saved: true,
            file_read_only: false,
            design_modified: false,
        };
        let template = capture_template(&context).expect("capture");
        assert_eq!(template.source, "captured");
        assert_eq!(template.impedance_table.len(), 1);
        let row = &template.impedance_table[0];
        assert_eq!(row.kind, "single_ended");
        assert_eq!(row.signal_layer, "TOP");
        assert_eq!(row.reference_layer, "GND");
        assert_eq!(row.trace_width_mil, 5.0);
        assert!(row.enabled);
    }

    #[test]
    fn plan_blocks_unsaved_design() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).expect("valid");
        let context = XCrossBoardContext {
            xsection_api_available: Some(true),
            cns_api_available: Some(true),
            high_speed_available: Some(true),
            design_name: "unnamed.brd".to_string(),
            design_path: String::new(),
            units: "mils".to_string(),
            accuracy: 2,
            read_only: false,
            locked: false,
            single_stackup: true,
            stackup_count: 1,
            layer_count: 4,
            copper_layer_count: 4,
            total_thickness_mil: 5.6,
            layers: template.layers.clone(),
            materials: vec!["1OZ_COPPER".to_string()],
            saved: false,
            file_read_only: false,
            design_modified: false,
        };
        let plan = build_prepared_plan(&template, &context);
        assert!(!plan.preview.can_apply);
        assert!(plan
            .preview
            .blockers
            .iter()
            .any(|issue| issue.code == "DESIGN_NOT_SAVED"));
    }

    #[test]
    fn plan_applies_primary_what_if_and_reports_unbound_warning() {
        let mut template = sample_template();
        normalize_validate_template(&mut template).expect("valid");
        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_plan_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("demo.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let context = XCrossBoardContext {
            xsection_api_available: Some(true),
            cns_api_available: Some(true),
            high_speed_available: Some(true),
            design_name: "demo.brd".to_string(),
            design_path: design_path.to_string_lossy().to_string(),
            units: "mils".to_string(),
            accuracy: 2,
            read_only: false,
            locked: false,
            single_stackup: true,
            stackup_count: 1,
            layer_count: 4,
            copper_layer_count: 4,
            total_thickness_mil: 5.6,
            layers: template.layers.clone(),
            materials: vec!["1OZ_COPPER".to_string()],
            saved: true,
            file_read_only: false,
            design_modified: false,
        };
        let plan = build_prepared_plan(&template, &context);
        assert!(plan.preview.can_apply, "blockers: {:?}", plan.preview.blockers);
        let _ = fs::remove_dir_all(&temp_dir);
        assert_eq!(plan.effective_layers.len(), 6);
        let top_layer = plan
            .effective_layers
            .iter()
            .find(|layer| layer.name == "TOP")
            .expect("TOP layer");
        assert_eq!(top_layer.width_mil, 6.0);
        assert_eq!(top_layer.diff_spacing_mil, 0.0);
        assert_eq!(plan.added_flags.iter().filter(|flag| **flag).count(), 2);
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("No top solder mask layer was found")));
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("No bottom solder mask layer was found")));
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("auto-picked")));
        assert_eq!(plan.preview.impedance_rows[0].action, "physical_width_ecset");
    }

    #[test]
    fn skill_literals_are_safe() {
        assert_eq!(skill_string_literal("A\"B\\C"), "\"A\\\"B\\\\C\"");
        assert_eq!(skill_number_literal(10.0), "10.0");
        assert_eq!(bool_literal(true), "t");
        assert_eq!(bool_literal(false), "nil");
    }

    #[test]
    fn template_storage_roundtrip() {
        let dir = std::env::temp_dir().join(format!("boomflow_xcross_test_{}", Uuid::new_v4()));
        fs::create_dir_all(&dir).expect("dir");
        let mut template = sample_template();
        let saved = save_template_in(&dir, template.clone()).expect("save");
        assert!(!saved.id.is_empty());
        template = saved;
        let list = list_templates_in(&dir).expect("list");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "4L Test");
        let loaded = get_template_in(&dir, &template.id).expect("get");
        assert_eq!(loaded.layers.len(), 4);
        assert!(dir.join(format!("{}.json", template.id)).is_file());
        assert!(dir.join("index.json").is_file());
        delete_template_in(&dir, &template.id).expect("delete");
        assert!(list_templates_in(&dir).expect("list2").is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    fn prototype_six_layer_template() -> XCrossTemplate {
        serde_json::from_value(json!({
            "schemaVersion": 1,
            "name": "6L + Soldermask",
            "description": "structural growth test",
            "source": "custom",
            "layers": [
                {"name": "", "layerType": "SURFACE", "layerFunction": "SURFACE", "material": "AIR", "thicknessMil": 0.0},
                {"name": "SOLDERMASK_TOP", "layerType": "MASK", "layerFunction": "SOLDER_MASK", "material": "SOLDERMASK", "thicknessMil": 0.4},
                {"name": "TOP", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "1"},
                {"name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 8.0, "dk": "4.500000", "df": "0.035", "conductivity": "0 mho/cm"},
                {"name": "L2", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "2"},
                {"name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.500000", "df": "0.035", "conductivity": "0 mho/cm"},
                {"name": "L3", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "3"},
                {"name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.500000", "df": "0.035", "conductivity": "0 mho/cm"},
                {"name": "L4", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "4"},
                {"name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.500000", "df": "0.035", "conductivity": "0 mho/cm"},
                {"name": "L5", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "5"},
                {"name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.500000", "df": "0.035", "conductivity": "0 mho/cm"},
                {"name": "BOTTOM", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "6"},
                {"name": "SOLDERMASK_BOTTOM", "layerType": "MASK", "layerFunction": "SOLDER_MASK", "material": "SOLDERMASK", "thicknessMil": 0.4},
                {"name": "", "layerType": "SURFACE", "layerFunction": "SURFACE", "material": "AIR", "thicknessMil": 0.0}
            ],
            "impedanceTable": []
        }))
        .expect("prototype template")
    }

    fn two_layer_board_context(design_path: &Path) -> XCrossBoardContext {
        XCrossBoardContext {
            xsection_api_available: Some(true),
            cns_api_available: Some(true),
            high_speed_available: Some(true),
            design_name: "demo.brd".to_string(),
            design_path: design_path.to_string_lossy().to_string(),
            units: "mils".to_string(),
            accuracy: 1,
            read_only: false,
            locked: false,
            single_stackup: true,
            stackup_count: 1,
            layer_count: 5,
            copper_layer_count: 2,
            total_thickness_mil: 10.4,
            layers: vec![
                XCrossLayer {
                    name: String::new(),
                    layer_type: String::new(),
                    layer_function: "SURFACE".to_string(),
                    material: "AIR".to_string(),
                    dk: "1.000000".to_string(),
                    df: "0".to_string(),
                    conductivity: "0 mho/cm".to_string(),
                    ..Default::default()
                },
                XCrossLayer {
                    name: "TOP".to_string(),
                    layer_type: "CONDUCTOR".to_string(),
                    layer_function: "CONDUCTOR".to_string(),
                    material: "COPPER".to_string(),
                    thickness_mil: 1.2,
                    width_mil: 5.0,
                    conductivity: "596000 mho/cm".to_string(),
                    dk: "1.000000".to_string(),
                    df: "0".to_string(),
                    etch_factor: 90,
                    layer_id: "1".to_string(),
                    ..Default::default()
                },
                XCrossLayer {
                    name: String::new(),
                    layer_type: "DIELECTRIC".to_string(),
                    layer_function: "DIELECTRIC".to_string(),
                    material: "FR-4".to_string(),
                    thickness_mil: 8.0,
                    conductivity: "0 mho/cm".to_string(),
                    dk: "4.500000".to_string(),
                    df: "0.035".to_string(),
                    ..Default::default()
                },
                XCrossLayer {
                    name: "BOTTOM".to_string(),
                    layer_type: "CONDUCTOR".to_string(),
                    layer_function: "CONDUCTOR".to_string(),
                    material: "COPPER".to_string(),
                    thickness_mil: 1.2,
                    width_mil: 5.0,
                    conductivity: "596000 mho/cm".to_string(),
                    dk: "1.000000".to_string(),
                    df: "0".to_string(),
                    etch_factor: 90,
                    layer_id: "2".to_string(),
                    ..Default::default()
                },
                XCrossLayer {
                    name: String::new(),
                    layer_type: String::new(),
                    layer_function: "SURFACE".to_string(),
                    material: "AIR".to_string(),
                    dk: "1.000000".to_string(),
                    df: "0".to_string(),
                    conductivity: "0 mho/cm".to_string(),
                    ..Default::default()
                },
            ],
            materials: vec![
                "COPPER".to_string(),
                "FR-4".to_string(),
                "AIR".to_string(),
                "SOLDERMASK".to_string(),
            ],
            saved: true,
            file_read_only: false,
            design_modified: false,
        }
    }

    #[test]
    fn validates_unnamed_dielectric_surface_and_mask_defaults() {
        let mut template: XCrossTemplate = serde_json::from_value(json!({
            "schemaVersion": 1,
            "name": "Masks + unnamed",
            "layers": [
                {"name": "", "layerType": "", "layerFunction": "SURFACE", "material": "AIR"},
                {"name": "SM_TOP", "layerType": "MASK", "material": "SOLDERMASK", "thicknessMil": 0.4},
                {"name": "TOP", "layerType": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2},
                {"name": "", "layerType": "DIELECTRIC", "material": "FR-4", "thicknessMil": 8.0},
                {"name": "BOTTOM", "layerType": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2}
            ]
        }))
        .expect("template");
        normalize_validate_template(&mut template).expect("valid unnamed layers");
        assert_eq!(template.layers[0].layer_type, "SURFACE");
        assert_eq!(template.layers[1].layer_function, "SOLDER_MASK");
        assert_eq!(template.copper_layer_count, 2);
        assert_eq!(template.total_thickness_mil, 10.8);
    }

    #[test]
    fn rejects_named_type_layers_without_name() {
        let mut template = sample_template();
        template.layers[0].name = String::new();
        let err = normalize_validate_template(&mut template).expect_err("blank copper name");
        assert_eq!(err.code, "XCROSS_TEMPLATE_INVALID");

        let mut mask_template = prototype_six_layer_template();
        mask_template.layers[1].name = String::new();
        let err = normalize_validate_template(&mut mask_template).expect_err("blank mask name");
        assert_eq!(err.code, "XCROSS_TEMPLATE_INVALID");
    }

    #[test]
    fn plans_grow_only_six_layer_and_soldermask_migration() {
        let mut template = prototype_six_layer_template();
        normalize_validate_template(&mut template).expect("valid");
        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_grow_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("demo.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let context = two_layer_board_context(&design_path);

        let plan = build_prepared_plan(&template, &context);
        assert!(
            plan.preview.can_apply,
            "blockers: {:?}",
            plan.preview.blockers
        );
        assert_eq!(plan.effective_layers.len(), 15);
        assert_eq!(plan.added_flags.iter().filter(|flag| **flag).count(), 10);
        assert_eq!(
            plan.preview
                .layers
                .iter()
                .filter(|layer| layer.status == "added")
                .count(),
            10
        );
        assert_eq!(plan.preview.layers[0].layer_type, "SURFACE");
        assert_eq!(plan.preview.layers[1].status, "added");
        assert_eq!(plan.preview.layers[1].layer_type, "MASK");
        assert_eq!(plan.preview.layers[2].name, "TOP");
        assert_eq!(plan.preview.layers[3].name, "");
        assert_eq!(plan.preview.layers[12].name, "BOTTOM");
        assert_eq!(plan.preview.layers[14].layer_type, "SURFACE");
        assert_eq!(plan.effective_layers[1].material, "SOLDERMASK");
        assert_eq!(plan.effective_layers[4].name, "L2");
        assert_eq!(plan.effective_layers[4].etch_factor, 90);
        assert_eq!(plan.effective_layers[12].layer_id, "6");
        assert_eq!(plan.preview.total_after_mil, 32.0);
        let skill_list = build_skill_layer_list(&plan.effective_layers, &plan.added_flags);
        assert!(skill_list.contains("\"L2\""));
        assert!(skill_list.contains(" nil) (list "));
        assert!(skill_list.contains(" t)"));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn auto_adds_missing_top_and_bottom_solder_mask_layers() {
        let mut template = prototype_six_layer_template();
        template.layers.remove(13);
        template.layers.remove(1);
        normalize_validate_template(&mut template).expect("valid template without masks");
        assert_eq!(template.layers.len(), 13);

        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_sm_auto_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("demo.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let context = two_layer_board_context(&design_path);

        let plan = build_prepared_plan(&template, &context);
        assert!(
            plan.preview.can_apply,
            "blockers: {:?}",
            plan.preview.blockers
        );
        assert_eq!(plan.effective_layers.len(), 15);
        assert_eq!(plan.added_flags.iter().filter(|flag| **flag).count(), 10);
        assert_eq!(plan.preview.layers[1].name, "SOLDERMASK_TOP");
        assert_eq!(plan.preview.layers[1].layer_type, "MASK");
        assert_eq!(plan.preview.layers[1].status, "added");
        assert_eq!(plan.preview.layers[13].name, "SOLDERMASK_BOTTOM");
        assert_eq!(plan.preview.layers[13].layer_type, "MASK");
        assert_eq!(plan.preview.layers[13].status, "added");
        assert_eq!(plan.effective_layers[1].layer_function, "SOLDER_MASK");
        assert_eq!(plan.effective_layers[1].material, "SOLDERMASK");
        assert_eq!(plan.effective_layers[1].thickness_mil, 0.4);
        assert_eq!(plan.effective_layers[13].layer_function, "SOLDER_MASK");
        assert_eq!(plan.effective_layers[13].material, "SOLDERMASK");
        assert_eq!(plan.effective_layers[13].thickness_mil, 0.4);
        assert_eq!(plan.preview.total_after_mil, 32.0);
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("No top solder mask layer was found")));
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("No bottom solder mask layer was found")));
        let skill_list = build_skill_layer_list(&plan.effective_layers, &plan.added_flags);
        assert!(skill_list.contains("\"SOLDERMASK_TOP\""));
        assert!(skill_list.contains("\"SOLDERMASK_BOTTOM\""));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn preserves_existing_board_solder_mask_layers_when_template_omits_them() {
        let mut template: XCrossTemplate = serde_json::from_value(json!({
            "schemaVersion": 1,
            "name": "2L without masks",
            "layers": [
                {"name": "", "layerType": "SURFACE", "layerFunction": "SURFACE", "material": "AIR"},
                {"name": "TOP", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "1"},
                {"name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 8.0, "dk": "4.500000", "df": "0.035", "conductivity": "0 mho/cm"},
                {"name": "BOTTOM", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "2"},
                {"name": "", "layerType": "SURFACE", "layerFunction": "SURFACE", "material": "AIR"}
            ]
        }))
        .expect("2L template");
        normalize_validate_template(&mut template).expect("valid template");

        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_sm_keep_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("demo.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let mut context = two_layer_board_context(&design_path);
        context.layers.insert(
            1,
            XCrossLayer {
                name: "BOARD_SM_TOP".to_string(),
                layer_type: "MASK".to_string(),
                layer_function: "SOLDER_MASK".to_string(),
                material: "SOLDERMASK".to_string(),
                thickness_mil: 0.5,
                ..Default::default()
            },
        );
        context.layers.insert(
            context.layers.len() - 1,
            XCrossLayer {
                name: "BOARD_SM_BOTTOM".to_string(),
                layer_type: "MASK".to_string(),
                layer_function: "SOLDER_MASK".to_string(),
                material: "SOLDERMASK".to_string(),
                thickness_mil: 0.6,
                ..Default::default()
            },
        );
        for (index, layer) in context.layers.iter_mut().enumerate() {
            layer.position = index as u32;
        }
        context.layer_count = 7;
        context.total_thickness_mil = 11.5;

        let plan = build_prepared_plan(&template, &context);
        assert!(
            plan.preview.can_apply,
            "blockers: {:?}",
            plan.preview.blockers
        );
        assert_eq!(plan.effective_layers.len(), 7);
        assert_eq!(plan.added_flags.iter().filter(|flag| **flag).count(), 0);
        assert_eq!(plan.preview.layers[1].name, "BOARD_SM_TOP");
        assert_eq!(plan.preview.layers[1].status, "unchanged");
        assert_eq!(plan.preview.layers[5].name, "BOARD_SM_BOTTOM");
        assert_eq!(plan.preview.layers[5].status, "unchanged");
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("existing board layer 'BOARD_SM_TOP' will be preserved")));
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("existing board layer 'BOARD_SM_BOTTOM' will be preserved")));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn auto_adds_only_the_missing_solder_mask_side() {
        let mut template = prototype_six_layer_template();
        template.layers.remove(13);
        normalize_validate_template(&mut template).expect("valid template with top mask only");

        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_sm_one_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("demo.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let context = two_layer_board_context(&design_path);

        let plan = build_prepared_plan(&template, &context);
        assert!(
            plan.preview.can_apply,
            "blockers: {:?}",
            plan.preview.blockers
        );
        assert_eq!(plan.effective_layers.len(), 15);
        let mask_names: Vec<&str> = plan
            .preview
            .layers
            .iter()
            .filter(|layer| layer.layer_type == "MASK")
            .map(|layer| layer.name.as_str())
            .collect();
        assert_eq!(mask_names, vec!["SOLDERMASK_TOP", "SOLDERMASK_BOTTOM"]);
        assert!(!plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("No top solder mask layer was found")));
        assert!(plan
            .preview
            .warnings
            .iter()
            .any(|warning| warning.contains("No bottom solder mask layer was found")));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn blocks_structural_removal_or_invalid_addition_positions() {
        let mut template = prototype_six_layer_template();
        normalize_validate_template(&mut template).expect("valid");
        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_block_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("demo.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let context = two_layer_board_context(&design_path);

        let mut fewer = sample_template();
        normalize_validate_template(&mut fewer).expect("valid sample");
        let plan = build_prepared_plan(&fewer, &context);
        assert!(plan
            .preview
            .blockers
            .iter()
            .any(|issue| issue.code == "LAYER_COUNT_MISMATCH"));

        let mut bad_top = prototype_six_layer_template();
        bad_top.layers.insert(
            1,
            XCrossLayer {
                name: "EXTRA_TOP".to_string(),
                layer_type: "CONDUCTOR".to_string(),
                layer_function: "CONDUCTOR".to_string(),
                material: "COPPER".to_string(),
                thickness_mil: 1.0,
                ..Default::default()
            },
        );
        normalize_validate_template(&mut bad_top).expect("valid insert");
        let plan = build_prepared_plan(&bad_top, &context);
        assert!(plan
            .preview
            .blockers
            .iter()
            .any(|issue| issue.code == "STRUCTURAL_LAYER_POSITION_UNSUPPORTED"));

        let mut boundary = prototype_six_layer_template();
        boundary.layers.remove(0);
        normalize_validate_template(&mut boundary).expect("valid without top surface");
        let plan = build_prepared_plan(&boundary, &context);
        assert!(plan
            .preview
            .blockers
            .iter()
            .any(|issue| issue.code == "STRUCTURAL_LAYER_MISMATCH"));

        let mut inner_mask = prototype_six_layer_template();
        inner_mask.layers.insert(
            4,
            XCrossLayer {
                name: "INNER_MASK".to_string(),
                layer_type: "MASK".to_string(),
                material: "SOLDERMASK".to_string(),
                thickness_mil: 0.4,
                ..Default::default()
            },
        );
        normalize_validate_template(&mut inner_mask).expect("valid inner mask template");
        let plan = build_prepared_plan(&inner_mask, &context);
        assert!(plan
            .preview
            .blockers
            .iter()
            .any(|issue| issue.code == "STRUCTURAL_LAYER_POSITION_UNSUPPORTED"));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn captures_six_layer_board_with_masks_and_unnamed_dielectrics() {
        let mut template = prototype_six_layer_template();
        normalize_validate_template(&mut template).expect("valid");
        for (index, layer) in template.layers.iter_mut().enumerate() {
            layer.position = index as u32;
            layer.layer_type = layer_type_key(layer);
        }
        let context = XCrossBoardContext {
            xsection_api_available: Some(true),
            cns_api_available: Some(true),
            high_speed_available: Some(true),
            design_name: "demo.brd".to_string(),
            design_path: "C:/boards/demo.brd".to_string(),
            units: "mils".to_string(),
            accuracy: 1,
            read_only: false,
            locked: false,
            single_stackup: true,
            stackup_count: 1,
            layer_count: 15,
            copper_layer_count: 6,
            total_thickness_mil: 32.0,
            layers: template.layers,
            materials: vec!["COPPER".to_string(), "FR-4".to_string(), "SOLDERMASK".to_string()],
            saved: true,
            file_read_only: false,
            design_modified: false,
        };
        let captured = capture_template(&context).expect("capture");
        assert_eq!(captured.layers.len(), 15);
        assert_eq!(captured.layers[0].layer_type, "SURFACE");
        assert_eq!(captured.layers[1].name, "SOLDERMASK_TOP");
        assert_eq!(captured.layers[1].layer_type, "MASK");
        assert_eq!(captured.layers[3].name, "");
        assert_eq!(captured.layers[13].name, "SOLDERMASK_BOTTOM");
        assert_eq!(captured.layers[14].layer_type, "SURFACE");
    }

    #[test]
    fn deserializes_float_formatted_live_context_and_normalizes_optional_numbers() {
        let value = json!({
            "ok": true,
            "accuracy": 1.000000,
            "stackupCount": 1.000000,
            "layerCount": 1.000000,
            "copperLayerCount": 1.000000,
            "layers": [{
                "position": 0.000000,
                "name": "TOP",
                "layerType": "CONDUCTOR",
                "layerFunction": "CONDUCTOR",
                "material": "COPPER",
                "thicknessMil": 1.200000,
                "dk": "1.000000",
                "df": "0",
                "conductivity": "596000 mho/cm",
                "etchFactor": 90.000000
            }]
        });
        let mut context: XCrossBoardContext =
            serde_json::from_value(value).expect("live float context");
        assert_eq!(context.accuracy, 1);
        assert_eq!(context.stackup_count, 1);
        assert_eq!(context.layer_count, 1);
        assert_eq!(context.copper_layer_count, 1);
        assert_eq!(context.layers[0].position, 0);
        assert_eq!(context.layers[0].etch_factor, 90);
        normalize_board_context_layers(&mut context);
        assert_eq!(context.layers[0].dk, "1.000000");
        assert_eq!(context.layers[0].df, "0");
        assert_eq!(context.layers[0].conductivity, "596000");
    }

    #[test]
    fn plan_blocks_modified_design_and_rejects_unsafe_layer_metadata() {
        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_mod_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("demo.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let mut context = two_layer_board_context(&design_path);
        context.design_modified = true;
        let template = prototype_six_layer_template();
        let plan = build_prepared_plan(&template, &context);
        assert!(!plan.preview.can_apply);
        assert!(plan
            .preview
            .blockers
            .iter()
            .any(|issue| issue.code == "DESIGN_MODIFIED_UNSAVED"));

        let mut non_ascii = prototype_six_layer_template();
        non_ascii.layers[2].name = "顶层".to_string();
        let err = normalize_validate_template(&mut non_ascii).expect_err("non-ascii name");
        assert_eq!(err.code, "XCROSS_TEMPLATE_INVALID");

        let mut duplicate_id = prototype_six_layer_template();
        duplicate_id.layers[4].layer_id = "1".to_string();
        let err = normalize_validate_template(&mut duplicate_id).expect_err("duplicate id");
        assert_eq!(err.code, "XCROSS_TEMPLATE_INVALID");
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn plans_four_layer_routed_board_growth_without_dropping_existing_layers() {
        let mut template: XCrossTemplate = serde_json::from_value(json!({
            "schemaVersion": 1,
            "name": "4L to 6L routed board",
            "layers": [
                {"name": "", "layerType": "SURFACE", "layerFunction": "SURFACE", "material": "AIR"},
                {"name": "SOLDERMASK_TOP", "layerType": "MASK", "material": "SOLDERMASK", "thicknessMil": 0.4},
                {"name": "TOP", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.4, "widthMil": 5.0, "etchFactor": 90, "layerId": "1"},
                {"name": "", "layerType": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"name": "L2", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "2"},
                {"name": "", "layerType": "DIELECTRIC", "material": "FR-4", "thicknessMil": 8.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"name": "IN1", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.0, "widthMil": 5.0, "etchFactor": 90, "layerId": "3"},
                {"name": "", "layerType": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"name": "L3", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.2, "widthMil": 5.0, "etchFactor": 90, "layerId": "4"},
                {"name": "", "layerType": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"name": "IN2", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.0, "widthMil": 5.0, "etchFactor": 90, "layerId": "5"},
                {"name": "", "layerType": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"name": "BOTTOM", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.4, "widthMil": 5.0, "etchFactor": 90, "layerId": "6"},
                {"name": "SOLDERMASK_BOTTOM", "layerType": "MASK", "material": "SOLDERMASK", "thicknessMil": 0.4},
                {"name": "", "layerType": "SURFACE", "layerFunction": "SURFACE", "material": "AIR"}
            ]
        }))
        .expect("template");
        normalize_validate_template(&mut template).expect("valid template");
        let temp_dir = std::env::temp_dir().join(format!("boomflow_xcross_4to6_{}", Uuid::new_v4()));
        fs::create_dir_all(&temp_dir).expect("temp dir");
        let design_path = temp_dir.join("routed4.brd");
        fs::write(&design_path, b"brd").expect("temp brd");
        let context: XCrossBoardContext = serde_json::from_value(json!({
            "xsectionApiAvailable": true,
            "cnsApiAvailable": true,
            "highSpeedAvailable": true,
            "designName": "routed4.brd",
            "designPath": design_path.to_string_lossy(),
            "units": "mils",
            "accuracy": 1,
            "readOnly": false,
            "designModified": false,
            "locked": false,
            "singleStackup": true,
            "stackupCount": 1,
            "layerCount": 9,
            "copperLayerCount": 4,
            "totalThicknessMil": 21.6,
            "saved": true,
            "fileReadOnly": false,
            "materials": ["COPPER", "FR-4", "AIR", "SOLDERMASK"],
            "layers": [
                {"position": 0, "name": "", "layerType": "", "layerFunction": "SURFACE", "material": "AIR", "dk": "1.0", "df": "0", "conductivity": "0"},
                {"position": 1, "name": "TOP", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.4, "widthMil": 5.0, "etchFactor": 90, "layerId": "1", "dk": "1.0", "df": "0", "conductivity": "596000"},
                {"position": 2, "name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 8.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"position": 3, "name": "IN1", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.0, "widthMil": 5.0, "etchFactor": 90, "layerId": "2", "dk": "1.0", "df": "0", "conductivity": "596000"},
                {"position": 4, "name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"position": 5, "name": "IN2", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.0, "widthMil": 5.0, "etchFactor": 90, "layerId": "3", "dk": "1.0", "df": "0", "conductivity": "596000"},
                {"position": 6, "name": "", "layerType": "DIELECTRIC", "layerFunction": "DIELECTRIC", "material": "FR-4", "thicknessMil": 4.0, "dk": "4.5", "df": "0.035", "conductivity": "0"},
                {"position": 7, "name": "BOTTOM", "layerType": "CONDUCTOR", "layerFunction": "CONDUCTOR", "material": "COPPER", "thicknessMil": 1.4, "widthMil": 5.0, "etchFactor": 90, "layerId": "4", "dk": "1.0", "df": "0", "conductivity": "596000"},
                {"position": 8, "name": "", "layerType": "", "layerFunction": "SURFACE", "material": "AIR", "dk": "1.0", "df": "0", "conductivity": "0"}
            ]
        }))
        .expect("4-layer context");
        let plan = build_prepared_plan(&template, &context);
        assert!(plan.preview.can_apply, "blockers: {:?}", plan.preview.blockers);
        assert_eq!(plan.preview.layers.len(), 15);
        assert_eq!(plan.added_flags.iter().filter(|flag| **flag).count(), 6);
        let kept_names: Vec<&str> = plan
            .preview
            .layers
            .iter()
            .filter(|layer| layer.status != "added")
            .map(|layer| layer.name.as_str())
            .collect();
        assert_eq!(kept_names, vec!["", "TOP", "", "IN1", "", "IN2", "", "BOTTOM", ""]);
        let added_types: Vec<&str> = plan
            .preview
            .layers
            .iter()
            .filter(|layer| layer.status == "added")
            .map(|layer| layer.layer_type.as_str())
            .collect();
        assert_eq!(
            added_types,
            vec!["MASK", "CONDUCTOR", "DIELECTRIC", "CONDUCTOR", "DIELECTRIC", "MASK"]
        );
        assert_eq!(plan.preview.layers[2].name, "TOP");
        assert_eq!(plan.preview.layers[2].status, "unchanged");
        assert_eq!(plan.preview.layers[6].name, "IN1");
        assert_eq!(plan.preview.layers[10].name, "IN2");
        assert_eq!(plan.preview.layers[12].name, "BOTTOM");
        assert!(plan.preview.layers[4].status == "added");
        assert!(plan.preview.layers[8].status == "added");
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
