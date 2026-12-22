use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

fn default_host() -> String {
    "127.0.0.1".to_string()
}

fn default_port() -> u16 {
    3306
}

fn default_database() -> String {
    "cadencelib".to_string()
}

fn default_charset() -> String {
    "gbk".to_string()
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub user: String,
    #[serde(default = "default_database")]
    pub database: String,
    #[serde(default = "default_charset")]
    pub charset: String,
    #[serde(default = "default_true")]
    pub read_only: bool,
    #[serde(default)]
    pub ssl: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisProfileInfo {
    #[serde(flatten)]
    pub profile: CisProfile,
    pub has_password: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisSaveProfilePayload {
    pub profile: CisProfile,
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisDeleteProfilePayload {
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisProfileRefPayload {
    pub profile_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisTestConnectionPayload {
    pub profile_id: String,
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisConnectionInfo {
    pub server_version: String,
    pub current_user: String,
    pub database: String,
    pub database_charset: String,
    pub sql_mode: String,
    pub grants: Vec<String>,
    pub can_insert: bool,
    pub can_update: bool,
    pub can_delete: bool,
    pub can_all: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisTableInfo {
    pub name: String,
    pub charset: String,
    pub collation: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisClassificationRow {
    pub id: i64,
    pub code_prefix: String,
    pub major_category: String,
    pub minor_category: String,
    pub material_name: String,
    pub database_table: String,
    pub actual_table: Option<String>,
    pub nas_dir: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisClassificationResponse {
    pub rows: Vec<CisClassificationRow>,
    pub tables: Vec<CisTableInfo>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisColumnMeta {
    pub name: String,
    pub column_type: String,
    pub data_type: String,
    pub max_length: Option<u32>,
    pub nullable: bool,
    pub default_value: Option<String>,
    pub extra: String,
    pub column_key: String,
    pub enum_values: Vec<String>,
    pub character_set: Option<String>,
    pub comment: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisTableColumnsPayload {
    pub profile_id: String,
    pub table: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisTableColumnsResponse {
    pub table: String,
    pub charset: String,
    pub columns: Vec<CisColumnMeta>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisQueryTablePayload {
    pub profile_id: String,
    pub table: String,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default)]
    pub page_size: Option<u32>,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub sort_by: Option<String>,
    #[serde(default)]
    pub sort_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisTableQueryResponse {
    pub table: String,
    pub charset: String,
    pub columns: Vec<CisColumnMeta>,
    pub rows: Vec<serde_json::Map<String, serde_json::Value>>,
    pub total: i64,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisExportTablePayload {
    pub profile_id: String,
    pub table: String,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub sort_by: Option<String>,
    #[serde(default)]
    pub sort_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisExportTableResponse {
    pub table: String,
    pub charset: String,
    pub columns: Vec<CisColumnMeta>,
    pub rows: Vec<serde_json::Map<String, serde_json::Value>>,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisRowIssue {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl CisRowIssue {
    pub fn new(
        code: impl Into<String>,
        message: impl Into<String>,
        column: Option<impl Into<String>>,
        detail: Option<impl Into<String>>,
    ) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            column: column.map(Into::into),
            detail: detail.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisParseModelsPayload {
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisParsedModelToken {
    pub index: usize,
    pub raw: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisParseModelsResponse {
    pub tokens: Vec<CisParsedModelToken>,
    pub token_count: usize,
    pub unique_count: usize,
    pub duplicate_count: usize,
    pub limit: usize,
    pub exceeds_limit: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisSuggestMaterialCodesPayload {
    pub profile_id: String,
    pub table: String,
    pub classification_id: i64,
    pub count: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisSuggestMaterialCodesResponse {
    pub table: String,
    pub code_prefix: String,
    pub part_type_default: Option<String>,
    pub schematic_prefix: Option<String>,
    pub warnings: Vec<String>,
    pub codes: Vec<Option<String>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisEntryRowPayload {
    #[serde(default)]
    pub fields: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub skip: bool,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub cleared_fields: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisEntriesPayload {
    pub profile_id: String,
    pub table: String,
    pub classification_id: i64,
    pub rows: Vec<CisEntryRowPayload>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisCheckDuplicatesPayload {
    pub profile_id: String,
    pub table: String,
    pub rows: Vec<CisEntryRowPayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisExistingMatch {
    pub id: i64,
    pub material_code: Option<String>,
    pub mpn: Option<String>,
    pub manufacturer: Option<String>,
    pub schematic_part: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisEntryDuplicateInfo {
    pub mpn_matches: Vec<CisExistingMatch>,
    pub pair_matches: Vec<CisExistingMatch>,
    pub material_code_matches: Vec<CisExistingMatch>,
    pub schematic_part_matches: Vec<CisExistingMatch>,
    pub batch_duplicate_fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisEntryRowResult {
    pub index: usize,
    pub client_id: Option<String>,
    pub skipped: bool,
    pub fields: serde_json::Map<String, serde_json::Value>,
    pub errors: Vec<CisRowIssue>,
    pub warnings: Vec<CisRowIssue>,
    pub duplicates: CisEntryDuplicateInfo,
    pub suggested_skip: bool,
    pub material_code_suggested: bool,
    pub schematic_part_suggested: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub datasheet_plan: Option<CisDatasheetPlan>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisDatasheetPlan {
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_value: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisDatasheetArchiveResult {
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_value: Option<String>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisEntriesPreviewResponse {
    pub table: String,
    pub charset: String,
    pub classification: CisClassificationRow,
    pub row_results: Vec<CisEntryRowResult>,
    pub warnings: Vec<CisRowIssue>,
    pub active_count: usize,
    pub skipped_count: usize,
    pub can_commit: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisCheckDuplicatesRowResult {
    pub index: usize,
    pub client_id: Option<String>,
    pub duplicates: CisEntryDuplicateInfo,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisCheckDuplicatesResponse {
    pub table: String,
    pub rows: Vec<CisCheckDuplicatesRowResult>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisEntryInsertedRow {
    pub index: usize,
    pub client_id: Option<String>,
    pub id: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisEntriesCommitResponse {
    pub table: String,
    pub inserted_count: usize,
    pub skipped_count: usize,
    pub inserted: Vec<CisEntryInsertedRow>,
    #[serde(default)]
    pub datasheet_results: Vec<CisDatasheetArchiveResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisFootprintConfigPayload {
    #[serde(default)]
    pub dra_dirs: Vec<String>,
    #[serde(default)]
    pub psm_dirs: Vec<String>,
    #[serde(default)]
    pub include_subdirs: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisAutofillBatchPayload {
    pub profile_id: String,
    pub table: String,
    pub classification_id: i64,
    pub queries: Vec<String>,
    #[serde(default)]
    pub footprint_config: Option<CisFootprintConfigPayload>,
    #[serde(default)]
    pub run_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisFootprintCandidate {
    pub name: String,
    pub name_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dra_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub psm_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin_count: Option<usize>,
    pub geometry_confirmed: bool,
    pub match_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CisFootprintMatch {
    pub status: String,
    pub requested_name: String,
    pub generated_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expected_pin_count: Option<usize>,
    pub candidates: Vec<CisFootprintCandidate>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CisStorageSettings {
    pub nas_root: String,
    pub dra_dirs: Vec<String>,
    pub psm_dirs: Vec<String>,
    pub include_subdirs: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisStorageSettingsInfo {
    pub settings: CisStorageSettings,
    pub default_nas_root: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisAutofillFieldSource {
    pub field: String,
    pub origin: String,
    pub basis: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    pub requires_datasheet_confirmation: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisAutofillDatasheetSuggestion {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_value: Option<String>,
    pub status: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisAutofillCandidate {
    pub candidate_id: String,
    pub lcsc_code: String,
    pub mpn: String,
    pub manufacturer: String,
    pub name: String,
    pub package_name: String,
    pub description: String,
    pub catalog_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub datasheet_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock: Option<i64>,
    pub exact_match: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub install_method: Option<String>,
    pub fields: BTreeMap<String, String>,
    pub field_sources: BTreeMap<String, CisAutofillFieldSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub datasheet_suggestion: Option<CisAutofillDatasheetSuggestion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footprint_match: Option<CisFootprintMatch>,
    pub warnings: Vec<CisRowIssue>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisAutofillRowResult {
    pub index: usize,
    pub input: String,
    pub kind: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auto_selected_candidate_id: Option<String>,
    pub candidates: Vec<CisAutofillCandidate>,
    pub fields: BTreeMap<String, String>,
    pub field_sources: BTreeMap<String, CisAutofillFieldSource>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub datasheet_suggestion: Option<CisAutofillDatasheetSuggestion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queried_at_unix: Option<u64>,
    pub warnings: Vec<CisRowIssue>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CisAutofillBatchResponse {
    pub table: String,
    pub catalog_version: String,
    pub rows: Vec<CisAutofillRowResult>,
}
