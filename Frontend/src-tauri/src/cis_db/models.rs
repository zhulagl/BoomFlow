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
