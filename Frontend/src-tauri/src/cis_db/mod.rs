mod autofill;
mod autofill_catalog;
mod browse;
mod classification;
mod datasheet;
mod db;
mod dpapi;
mod encoding;
mod entry;
mod fields;
mod footprint_index;
mod material_code;
mod model_input;
mod models;
mod profiles;
mod schema;
mod settings;

use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use tauri::AppHandle;

use crate::error::{CommandError, CommandResult};
use crate::util::run_blocking_command;

use models::{
    CisAutofillBatchPayload, CisAutofillBatchResponse, CisCheckDuplicatesPayload,
    CisCheckDuplicatesResponse, CisClassificationResponse, CisConnectionInfo,
    CisDeleteProfilePayload, CisEntriesCommitResponse, CisEntriesPayload,
    CisEntriesPreviewResponse, CisExportTablePayload, CisExportTableResponse,
    CisParseModelsPayload, CisParseModelsResponse, CisProfileInfo,
    CisProfileRefPayload, CisQueryTablePayload, CisSaveProfilePayload, CisStorageSettings,
    CisStorageSettingsInfo, CisSuggestMaterialCodesPayload, CisSuggestMaterialCodesResponse,
    CisTableColumnsPayload, CisTableColumnsResponse, CisTableQueryResponse,
    CisTestConnectionPayload,
};

fn parse_payload<T: DeserializeOwned>(payload: Value) -> CommandResult<T> {
    serde_json::from_value(payload).map_err(|err| {
        CommandError::new(
            "CIS_DB_PAYLOAD_INVALID",
            "请求参数格式不正确。",
            err.to_string(),
        )
    })
}

#[tauri::command]
pub async fn cis_db_list_profiles(app: AppHandle) -> CommandResult<Vec<CisProfileInfo>> {
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        profiles::list_profiles(&base)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_save_profile(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisProfileInfo> {
    let payload: CisSaveProfilePayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        profiles::save_profile(&base, payload)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_delete_profile(app: AppHandle, payload: Value) -> CommandResult<Value> {
    let payload: CisDeleteProfilePayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        profiles::delete_profile(&base, &payload.id)?;
        Ok(json!({ "deleted": payload.id }))
    })
    .await
}

#[tauri::command]
pub async fn cis_db_test_connection(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisConnectionInfo> {
    let payload: CisTestConnectionPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, payload.password.as_deref())?;
        db::test_connection(&profile, &password)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_get_classification_tree(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisClassificationResponse> {
    let payload: CisProfileRefPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        classification::load_classification_tree(&profile, &password)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_list_table_columns(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisTableColumnsResponse> {
    let payload: CisTableColumnsPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        browse::list_table_columns(&profile, &password, &payload.table)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_query_table(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisTableQueryResponse> {
    let payload: CisQueryTablePayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        browse::query_table(&profile, &password, payload)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_export_table(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisExportTableResponse> {
    let payload: CisExportTablePayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        browse::export_table(&profile, &password, payload)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_parse_model_input(payload: Value) -> CommandResult<CisParseModelsResponse> {
    let payload: CisParseModelsPayload = parse_payload(payload)?;
    Ok(model_input::parse_payload(payload))
}

#[tauri::command]
pub async fn cis_db_suggest_material_codes(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisSuggestMaterialCodesResponse> {
    let payload: CisSuggestMaterialCodesPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        entry::suggest_material_codes(&profile, &password, payload)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_check_duplicates(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisCheckDuplicatesResponse> {
    let payload: CisCheckDuplicatesPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        entry::check_duplicates(&profile, &password, payload)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_preview_entries(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisEntriesPreviewResponse> {
    let payload: CisEntriesPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        entry::preview_entries(&profile, &password, payload)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_commit_entries(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisEntriesCommitResponse> {
    let payload: CisEntriesPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        let storage = settings::load_settings(&base);
        let temp_root = base
            .join("tmp")
            .join("datasheet")
            .join(uuid::Uuid::new_v4().to_string());
        let archiver =
            datasheet::RealDatasheetArchiver::new(&app, storage.nas_root, temp_root);
        entry::commit_entries(&profile, &password, payload, &archiver)
    })
    .await
}

#[tauri::command]
pub async fn cis_db_get_storage_settings(
    app: AppHandle,
) -> CommandResult<CisStorageSettingsInfo> {
    run_blocking_command(move || settings::load_settings_for_app(&app)).await
}

#[tauri::command]
pub async fn cis_db_save_storage_settings(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisStorageSettingsInfo> {
    let payload: CisStorageSettings = parse_payload(payload)?;
    run_blocking_command(move || settings::save_settings_for_app(&app, payload)).await
}

#[tauri::command]
pub async fn cis_db_autofill_batch(
    app: AppHandle,
    payload: Value,
) -> CommandResult<CisAutofillBatchResponse> {
    let payload: CisAutofillBatchPayload = parse_payload(payload)?;
    run_blocking_command(move || {
        let base = profiles::cis_db_dir(&app)?;
        let (profile, password) =
            profiles::load_credentials(&base, &payload.profile_id, None)?;
        autofill::autofill_batch(&app, &profile, &password, payload)
    })
    .await
}

#[cfg(test)]
mod live_probe_tests {
    use super::*;
    use crate::cis_db::models::{CisProfile, CisQueryTablePayload};

    #[test]
    #[ignore = "requires live read-only MariaDB credentials via CIS_DB_PROBE_PASSWORD"]
    fn probe_live_read_only_database() {
        let password = std::env::var("CIS_DB_PROBE_PASSWORD")
            .expect("set CIS_DB_PROBE_PASSWORD to run the live read-only probe");
        let profile = CisProfile {
            id: "probe".to_string(),
            name: "probe".to_string(),
            host: std::env::var("CIS_DB_PROBE_HOST").unwrap_or_else(|_| "127.0.0.1".to_string()),
            port: std::env::var("CIS_DB_PROBE_PORT")
                .ok()
                .and_then(|value| value.parse().ok())
                .unwrap_or(3306),
            user: std::env::var("CIS_DB_PROBE_USER")
                .unwrap_or_else(|_| "boomflow_ro".to_string()),
            database: std::env::var("CIS_DB_PROBE_DATABASE")
                .unwrap_or_else(|_| "cadencelib".to_string()),
            charset: "gbk".to_string(),
            read_only: true,
            ssl: false,
        };

        let info = db::test_connection(&profile, &password).expect("test_connection");
        assert!(!info.server_version.is_empty());
        assert_eq!(info.database, "cadencelib");

        let tree = classification::load_classification_tree(&profile, &password)
            .expect("classification tree");
        assert!(!tree.rows.is_empty());
        assert_eq!(tree.tables.len(), 24, "expected 24 category tables");
        let zener = tree
            .rows
            .iter()
            .find(|row| row.material_name == "稳压二极管")
            .expect("稳压二极管 classification row");
        assert_eq!(zener.actual_table.as_deref(), Some("二极管"));

        let response = browse::query_table(
            &profile,
            &password,
            CisQueryTablePayload {
                profile_id: profile.id.clone(),
                table: "二极管".to_string(),
                page: Some(1),
                page_size: Some(10),
                search: Some("MMSZ4702".to_string()),
                sort_by: None,
                sort_dir: None,
            },
        )
        .expect("query 二极管");
        assert!(response.total >= 1);
        let row = response
            .rows
            .iter()
            .find(|row| {
                row.get("原厂料号").and_then(|value| value.as_str()) == Some("MMSZ4702")
            })
            .expect("MMSZ4702 row");
        assert!(row
            .get("规格书")
            .and_then(|value| value.as_str())
            .unwrap_or_default()
            .ends_with("MMSZ4702.pdf"));

        let columns = browse::list_table_columns(&profile, &password, "电压保护")
            .expect("list columns 电压保护");
        let part_type = columns
            .columns
            .iter()
            .find(|column| column.name == "Part_Type")
            .expect("Part_Type column");
        // Live cadencelib currently exposes 电压保护.Part_Type as varchar(255), not enum.
        assert!(part_type.enum_values.is_empty());
        assert_eq!(part_type.column_type, "varchar(255)");
        assert_eq!(part_type.default_value, None);
        let protection_default = |name: &str| {
            columns
                .columns
                .iter()
                .find(|column| column.name == name)
                .and_then(|column| column.default_value.clone())
        };
        assert_eq!(protection_default("原厂料号").as_deref(), Some("NC"));
        assert_eq!(
            protection_default("Schematic_Part").as_deref(),
            Some(r"TVS\TVS_1")
        );
        assert_eq!(protection_default("规格书"), None);

        let ic_columns =
            browse::list_table_columns(&profile, &password, "ic").expect("list columns ic");
        let ic_default = |name: &str| {
            ic_columns
                .columns
                .iter()
                .find(|column| column.name == name)
                .and_then(|column| column.default_value.clone())
        };
        assert_eq!(ic_default("物料编码"), None);
        assert_eq!(ic_default("Schematic_Part"), None);
        assert_eq!(ic_default("Part_Type").as_deref(), Some("必填"));
        assert_eq!(ic_default("厂家").as_deref(), Some("必填"));
        assert_eq!(
            ic_default("安装方式").as_deref(),
            Some("表贴 / 插件 / 人工")
        );
        assert_eq!(ic_default("立创料号").as_deref(), Some("NC"));
        assert_eq!(ic_default("描述").as_deref(), Some("NULL"));
        assert_eq!(
            ic_default("规格书").as_deref(),
            Some(r"\硬件\器件资料库\14-IC类")
        );

        let res_columns =
            browse::list_table_columns(&profile, &password, "电阻").expect("list columns 电阻");
        let res_default = |name: &str| {
            res_columns
                .columns
                .iter()
                .find(|column| column.name == name)
                .and_then(|column| column.default_value.clone())
        };
        assert_eq!(
            res_default("物料编码").as_deref(),
            Some("01.02.00.0000")
        );
        assert_eq!(res_default("Schematic_Part").as_deref(), Some(r"res\res"));
        assert_eq!(res_default("安装方式").as_deref(), Some("SMD"));
        assert_eq!(res_default("原厂料号").as_deref(), Some("NC"));
        assert_eq!(res_default("规格书"), None);
    }
}
