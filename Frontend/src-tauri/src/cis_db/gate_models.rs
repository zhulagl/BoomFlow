use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::footprint_check::{
    FcGeometryObject, FcIssue, FcModel3d, FcPin,
};

use super::models::{
    CisAutofillCandidate, CisAutofillFieldSource, CisFootprintMatch, CisRowIssue,
};

pub const GATE_SCHEMA_VERSION: u32 = 1;
pub const GATE_ENGINE_VERSION: &str = "cis-gate-2026-12-22.1";
pub const GATE_RULE_SET_VERSION: &str = "cis-parameter-rules-2026-12-22.1";
pub const GATE_PROFILES_FILE: &str = "gate-profiles.json";

pub const DRAFT_STATUS_DRAFT: &str = "draft";
pub const DRAFT_STATUS_SOURCE_FETCHING: &str = "source_fetching";
pub const DRAFT_STATUS_CANDIDATE_PREPARED: &str = "candidate_prepared";
pub const DRAFT_STATUS_VALIDATING: &str = "validating";
pub const DRAFT_STATUS_BLOCKED: &str = "blocked";
pub const DRAFT_STATUS_READY: &str = "ready";
pub const DRAFT_STATUS_HUMAN_REVIEW: &str = "human_review";
pub const DRAFT_STATUS_CONFIRMED: &str = "confirmed";
pub const DRAFT_STATUS_COMMITTING: &str = "committing";
pub const DRAFT_STATUS_INSERTED: &str = "inserted";

pub const REPORT_STATUS_READY: &str = "ready";
pub const REPORT_STATUS_BLOCKED: &str = "blocked";
pub const REPORT_STATUS_USED: &str = "used";
pub const REPORT_STATUS_STALE: &str = "stale";

fn default_star() -> String {
    "*".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateProfile {
    pub id: String,
    pub name: String,
    pub table: String,
    pub classification_id: Option<i64>,
    pub datasheet_required: bool,
    pub require_archive_path: bool,
    pub footprint_check_required: bool,
    pub footprint_template_required: bool,
    pub allow_non_critical_exception: bool,
    pub allow_datasheet_archive_exception: bool,
    pub required_check_keys: Vec<String>,
    pub version: u32,
}

impl Default for CisGateProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            table: default_star(),
            classification_id: None,
            datasheet_required: true,
            require_archive_path: true,
            footprint_check_required: true,
            footprint_template_required: true,
            allow_non_critical_exception: false,
            allow_datasheet_archive_exception: false,
            required_check_keys: Vec::new(),
            version: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateProfilesResponse {
    pub builtin: Vec<CisGateProfile>,
    pub overrides: Vec<CisGateProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateClassification {
    pub id: i64,
    pub table: String,
    pub code_prefix: String,
    pub major_category: String,
    pub minor_category: String,
    pub material_name: String,
    pub nas_dir: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisDraftInput {
    pub mpn: String,
    pub manufacturer: Option<String>,
    pub lcsc_code: Option<String>,
    /// "lcsc" | "manual"
    pub source: String,
    pub selected_candidate_id: Option<String>,
    pub manual_datasheet_path: Option<String>,
    pub preferred_footprint_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateFieldSource {
    pub field: String,
    pub origin: String,
    pub basis: String,
    pub label: String,
    pub evidence: Option<String>,
    pub requires_datasheet_confirmation: bool,
}

impl From<&CisAutofillFieldSource> for CisGateFieldSource {
    fn from(value: &CisAutofillFieldSource) -> Self {
        Self {
            field: value.field.clone(),
            origin: value.origin.clone(),
            basis: value.basis.clone(),
            label: value.label.clone(),
            evidence: value.evidence.clone(),
            requires_datasheet_confirmation: value.requires_datasheet_confirmation,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateIssue {
    pub code: String,
    pub message: String,
    pub column: Option<String>,
    pub detail: Option<String>,
}

impl From<&CisRowIssue> for CisGateIssue {
    fn from(value: &CisRowIssue) -> Self {
        Self {
            code: value.code.clone(),
            message: value.message.clone(),
            column: value.column.clone(),
            detail: value.detail.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateFootprintCandidate {
    pub name: String,
    pub name_key: String,
    pub dra_path: Option<String>,
    pub psm_path: Option<String>,
    pub pin_count: Option<usize>,
    pub geometry_confirmed: bool,
    pub match_kind: String,
}

impl From<&super::models::CisFootprintCandidate> for CisGateFootprintCandidate {
    fn from(value: &super::models::CisFootprintCandidate) -> Self {
        Self {
            name: value.name.clone(),
            name_key: value.name_key.clone(),
            dra_path: value.dra_path.clone(),
            psm_path: value.psm_path.clone(),
            pin_count: value.pin_count,
            geometry_confirmed: value.geometry_confirmed,
            match_kind: value.match_kind.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateFootprintMatch {
    pub status: String,
    pub requested_name: String,
    pub generated_name: String,
    pub selected_name: Option<String>,
    pub expected_pin_count: Option<usize>,
    pub candidates: Vec<CisGateFootprintCandidate>,
    pub message: String,
}

impl From<&CisFootprintMatch> for CisGateFootprintMatch {
    fn from(value: &CisFootprintMatch) -> Self {
        Self {
            status: value.status.clone(),
            requested_name: value.requested_name.clone(),
            generated_name: value.generated_name.clone(),
            selected_name: value.selected_name.clone(),
            expected_pin_count: value.expected_pin_count,
            candidates: value.candidates.iter().map(Into::into).collect(),
            message: value.message.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateDatasheetSuggestion {
    pub field_value: Option<String>,
    pub status: String,
    pub message: String,
    pub length: Option<usize>,
    pub max_length: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateCandidate {
    pub candidate_id: String,
    pub lcsc_code: String,
    pub mpn: String,
    pub manufacturer: String,
    pub name: String,
    pub package_name: String,
    pub description: String,
    pub catalog_name: String,
    pub datasheet_url: Option<String>,
    pub product_url: Option<String>,
    pub price: Option<f64>,
    pub stock: Option<i64>,
    pub exact_match: bool,
    pub install_method: Option<String>,
    pub fields: BTreeMap<String, String>,
    pub field_sources: BTreeMap<String, CisGateFieldSource>,
    pub datasheet_suggestion: Option<CisGateDatasheetSuggestion>,
    pub footprint_match: Option<CisGateFootprintMatch>,
    pub warnings: Vec<CisGateIssue>,
}

impl From<&CisAutofillCandidate> for CisGateCandidate {
    fn from(value: &CisAutofillCandidate) -> Self {
        Self {
            candidate_id: value.candidate_id.clone(),
            lcsc_code: value.lcsc_code.clone(),
            mpn: value.mpn.clone(),
            manufacturer: value.manufacturer.clone(),
            name: value.name.clone(),
            package_name: value.package_name.clone(),
            description: value.description.clone(),
            catalog_name: value.catalog_name.clone(),
            datasheet_url: value.datasheet_url.clone(),
            product_url: value.product_url.clone(),
            price: value.price,
            stock: value.stock,
            exact_match: value.exact_match,
            install_method: value.install_method.clone(),
            fields: value.fields.clone(),
            field_sources: value
                .field_sources
                .iter()
                .map(|(key, source)| (key.clone(), source.into()))
                .collect(),
            datasheet_suggestion: value.datasheet_suggestion.as_ref().map(|item| {
                CisGateDatasheetSuggestion {
                    field_value: item.field_value.clone(),
                    status: item.status.clone(),
                    message: item.message.clone(),
                    length: item.length,
                    max_length: item.max_length,
                }
            }),
            footprint_match: value.footprint_match.as_ref().map(Into::into),
            warnings: value.warnings.iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateExistingMatch {
    pub id: i64,
    pub material_code: Option<String>,
    pub mpn: Option<String>,
    pub manufacturer: Option<String>,
    pub schematic_part: Option<String>,
}

impl From<&super::models::CisExistingMatch> for CisGateExistingMatch {
    fn from(value: &super::models::CisExistingMatch) -> Self {
        Self {
            id: value.id,
            material_code: value.material_code.clone(),
            mpn: value.mpn.clone(),
            manufacturer: value.manufacturer.clone(),
            schematic_part: value.schematic_part.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateDuplicateInfo {
    pub mpn_matches: Vec<CisGateExistingMatch>,
    pub pair_matches: Vec<CisGateExistingMatch>,
    pub material_code_matches: Vec<CisGateExistingMatch>,
    pub schematic_part_matches: Vec<CisGateExistingMatch>,
    pub batch_duplicate_fields: Vec<String>,
}

impl From<&super::models::CisEntryDuplicateInfo> for CisGateDuplicateInfo {
    fn from(value: &super::models::CisEntryDuplicateInfo) -> Self {
        Self {
            mpn_matches: value.mpn_matches.iter().map(Into::into).collect(),
            pair_matches: value.pair_matches.iter().map(Into::into).collect(),
            material_code_matches: value.material_code_matches.iter().map(Into::into).collect(),
            schematic_part_matches: value
                .schematic_part_matches
                .iter()
                .map(Into::into)
                .collect(),
            batch_duplicate_fields: value.batch_duplicate_fields.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisDraftDatasheet {
    pub status: String,
    pub url: Option<String>,
    pub lcsc_code: Option<String>,
    pub staged_path: Option<String>,
    pub local_path: Option<String>,
    pub relative_path: Option<String>,
    pub field_value: Option<String>,
    pub message: String,
    pub detail: Option<String>,
    pub sha256: Option<String>,
    pub size_bytes: Option<u64>,
    pub plan_status: Option<String>,
    pub archive_status: Option<String>,
    pub archive_target: Option<String>,
    pub archive_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CisDraftFootprintFile {
    pub path: String,
    pub relative_path: String,
    pub kind: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub promote: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct CisDraftGeometrySummary {
    pub source: String,
    pub basis_message: String,
    pub pin_count: usize,
    pub pad_count: usize,
    pub hole_count: usize,
    pub graphic_count: usize,
    pub silk_object_count: usize,
    pub assembly_object_count: usize,
    pub place_bound_object_count: usize,
    pub model3d_present: bool,
    pub total_width_mm: f64,
    pub total_height_mm: f64,
    pub geometry_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisDraftFootprint {
    pub requested_name: String,
    pub generated_name: String,
    pub selected_name: Option<String>,
    pub pin_count_expected: Option<usize>,
    /// "exact_reused" | "alias_reused" | "needs_confirmation" | "name_conflict"
    /// | "not_configured" | "no_match" | "generated" | "generation_failed"
    /// | "manual"
    pub match_status: String,
    /// "lsc_ir_generated" | "local_reused" | "local_ir_basis" | "none"
    pub source: String,
    pub match_message: String,
    pub candidates: Vec<CisGateFootprintCandidate>,
    pub staging_dir: Option<String>,
    pub files: Vec<CisDraftFootprintFile>,
    /// "not_requested" | "generated" | "reused_local" | "skipped_no_allegro" | "failed"
    pub generation_status: String,
    pub generation_message: Option<String>,
    pub cadence_version: Option<String>,
    pub needs_promotion: bool,
    pub geometry: CisDraftGeometrySummary,
    pub ir_snapshot_path: Option<String>,
    pub geometry_snapshot_path: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateTemplateCandidate {
    pub id: String,
    pub name: String,
    pub footprint_name: String,
    pub updated_at: u64,
    pub parameter_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisDraftTemplateBinding {
    /// "matched" | "multiple" | "missing" | "manual"
    pub status: String,
    pub template_id: Option<String>,
    pub template_name: Option<String>,
    pub template_updated_at: Option<u64>,
    pub template_fingerprint: Option<String>,
    pub candidates: Vec<CisGateTemplateCandidate>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisManualConfirmation {
    pub key: String,
    pub reason: String,
    pub confirmed_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateArchiveResult {
    pub status: String,
    pub field_value: Option<String>,
    pub target_path: Option<String>,
    pub message: String,
    pub detail: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGatePromotionResult {
    pub status: String,
    pub promoted_files: Vec<String>,
    pub rolled_back_files: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateCommitItemResult {
    pub draft_id: String,
    pub mpn: String,
    /// "inserted" | "committed_promotion_failed" | "failed"
    pub status: String,
    pub inserted_id: Option<i64>,
    pub table: String,
    pub datasheet_archive: Option<CisGateArchiveResult>,
    pub promotion: Option<CisGatePromotionResult>,
    pub audit_path: Option<String>,
    pub severe_warnings: Vec<String>,
    pub committed_at: u64,
    pub input_fingerprint: String,
    pub template_id: Option<String>,
    pub template_fingerprint: Option<String>,
    pub manual_confirmations: Vec<CisManualConfirmation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisEntryDraft {
    pub schema_version: u32,
    pub draft_id: String,
    pub batch_id: Option<String>,
    pub created_at: u64,
    pub updated_at: u64,
    pub status: String,
    pub profile_id: String,
    pub table: String,
    pub classification_id: i64,
    pub classification: CisGateClassification,
    pub input: CisDraftInput,
    pub fields: BTreeMap<String, Option<String>>,
    pub field_sources: BTreeMap<String, CisGateFieldSource>,
    pub cleared_fields: Vec<String>,
    pub candidates: Vec<CisGateCandidate>,
    pub search_status: String,
    pub search_message: Option<String>,
    pub warnings: Vec<CisGateIssue>,
    pub preview_errors: Vec<CisGateIssue>,
    pub duplicates: CisGateDuplicateInfo,
    pub datasheet: CisDraftDatasheet,
    pub footprint: CisDraftFootprint,
    pub template_binding: CisDraftTemplateBinding,
    pub gate_profile: CisGateProfile,
    pub validation_report_id: Option<String>,
    pub validation_fingerprint: Option<String>,
    pub blockers: Vec<String>,
    pub commit_result: Option<CisGateCommitItemResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateCreateDraftsPayload {
    pub profile_id: String,
    pub table: String,
    pub classification_id: i64,
    pub models: Vec<String>,
    pub mpn: Option<String>,
    /// "lcsc" (default) | "manual"
    pub source_type: Option<String>,
    pub lcsc_code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateCreateDraftsResponse {
    pub batch_id: String,
    pub drafts: Vec<CisEntryDraft>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateUpdateDraftPayload {
    pub draft_id: String,
    pub fields: Option<BTreeMap<String, Option<String>>>,
    pub selected_candidate_id: Option<String>,
    pub source_type: Option<String>,
    pub lcsc_code: Option<String>,
    pub manual_datasheet_path: Option<String>,
    pub clear_manual_datasheet: bool,
    pub template_id: Option<String>,
    pub selected_footprint_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGatePreparePayload {
    pub draft_id: String,
    pub force_refresh: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateRunValidationPayload {
    pub draft_id: String,
    pub template_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateManualConfirmationInput {
    pub key: String,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateConfirmCommitPayload {
    pub draft_id: Option<String>,
    pub draft_ids: Vec<String>,
    pub manual_confirmations: Vec<CisGateManualConfirmationInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateDraftRefPayload {
    pub draft_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateReportRefPayload {
    pub draft_id: String,
    pub report_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateSaveProfilePayload {
    pub profile: CisGateProfile,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateConfirmCommitResponse {
    pub table: String,
    pub inserted_count: usize,
    pub results: Vec<CisGateCommitItemResult>,
    pub severe_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateBlocker {
    pub key: String,
    pub category: String,
    pub label: String,
    pub status: String,
    pub message: String,
    pub reason_code: String,
    pub criticality: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateRequiredConfirmation {
    pub key: String,
    pub category: String,
    pub label: String,
    pub status: String,
    pub reason_code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisGateSummary {
    pub overall_status: String,
    pub total: usize,
    pub pass: usize,
    pub fail: usize,
    pub review: usize,
    pub unable: usize,
    pub not_checked: usize,
    pub not_applicable: usize,
    pub critical_failures: usize,
    pub blockers: Vec<CisGateBlocker>,
    pub required_confirmations: Vec<CisGateRequiredConfirmation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisFootprintPreview {
    pub footprint_name: String,
    pub mount_type: String,
    pub pin_count: usize,
    pub pads: Vec<FcPin>,
    pub package_geometry: Vec<FcGeometryObject>,
    pub model3d: FcModel3d,
    pub diagnostics: Vec<FcIssue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisCheckItem {
    pub key: String,
    /// "schema" | "parameter" | "footprint" | "cross_source"
    pub group: String,
    pub category: String,
    pub label: String,
    /// "database" | "datasheet" | "design_spec" | "lcsc" | "manual" | "policy" | "template"
    pub source: String,
    pub object: String,
    pub expected: Option<String>,
    pub actual: Option<String>,
    pub tolerance: Option<f64>,
    pub unit: String,
    /// "pass" | "fail" | "review" | "unable" | "not_checked" | "not_applicable"
    pub status: String,
    /// "critical" | "non_critical"
    pub criticality: String,
    pub required: bool,
    pub reason_code: String,
    pub reason_detail: String,
    pub message: String,
    pub evidence: Option<String>,
    pub column: Option<String>,
    pub template_id: Option<String>,
    pub template_parameter_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CisValidationReport {
    pub schema_version: u32,
    pub report_id: String,
    pub draft_id: String,
    pub created_at: u64,
    pub engine_version: String,
    pub rule_set_version: String,
    pub gate_profile: CisGateProfile,
    pub table: String,
    pub classification_id: i64,
    pub input_fingerprint: String,
    pub schema_hash: String,
    pub geometry_hash: Option<String>,
    pub template_id: Option<String>,
    pub template_name: Option<String>,
    pub template_updated_at: Option<u64>,
    pub template_fingerprint: Option<String>,
    pub schema_checks: Vec<CisCheckItem>,
    pub parameter_checks: Vec<CisCheckItem>,
    pub footprint_checks: Vec<CisCheckItem>,
    pub cross_source_checks: Vec<CisCheckItem>,
    pub summary: CisGateSummary,
    pub manual_confirmations: Vec<CisManualConfirmation>,
    pub status: String,
    pub geometry_preview: Option<CisFootprintPreview>,
}

impl CisValidationReport {
    pub fn all_checks(&self) -> impl Iterator<Item = &CisCheckItem> {
        self.schema_checks
            .iter()
            .chain(self.parameter_checks.iter())
            .chain(self.footprint_checks.iter())
            .chain(self.cross_source_checks.iter())
    }
}
