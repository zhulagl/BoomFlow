use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};
use tauri::AppHandle;
use uuid::Uuid;

use crate::error::{CommandError, CommandResult};
use crate::footprint_check::{self, FcTemplate, FcTemplateSummary};
use crate::lcsc::client;
use crate::lcsc::ir::{LcscComponentIr, PadLayer};
use crate::lcsc::{self, LcscGeneratePayload};
use crate::lcsc::ir::LcscGenerateOptions;

use super::autofill;
use super::classification;
use super::datasheet;
use super::db;
use super::encoding;
use super::entry;
use super::fields;
use super::footprint_index::{self, LocalFootprintLibrary};
use super::gate_models::*;
use super::gate_store::*;
use super::material_code;
use super::model_input::MODEL_BATCH_LIMIT;
use super::models::{
    CisAutofillBatchPayload, CisClassificationRow, CisColumnMeta, CisEntriesPayload,
    CisEntryRowPayload, CisEntryRowResult, CisFootprintConfigPayload, CisProfile,
    CisRowIssue,
};
use super::profiles;
use super::schema;
use super::settings;

fn gate_error(
    code: impl Into<String>,
    message: impl Into<String>,
    detail: impl Into<String>,
) -> CommandError {
    CommandError::new(code, message, detail)
}

fn issue_from_error(err: &CommandError) -> CisGateIssue {
    CisGateIssue {
        code: err.code.clone(),
        message: err.message.clone(),
        column: None,
        detail: (!err.detail.trim().is_empty()).then(|| err.detail.clone()),
    }
}

fn push_unique(list: &mut Vec<String>, value: impl Into<String>) {
    let value = value.into();
    if !list.iter().any(|item| item == &value) {
        list.push(value);
    }
}

fn load_columns_and_charset(
    profile: &CisProfile,
    password: &str,
    table: &str,
) -> CommandResult<(String, Vec<CisColumnMeta>, String)> {
    let mut conn = db::connect(profile, password)?;
    let resolved = schema::resolve_category_table(&mut conn, table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    let charset = schema::table_charset(&mut conn, &resolved.name)?;
    Ok((resolved.name, columns, charset))
}

fn classification_to_gate(row: &CisClassificationRow, table: &str) -> CisGateClassification {
    CisGateClassification {
        id: row.id,
        table: table.to_string(),
        code_prefix: row.code_prefix.trim().to_string(),
        major_category: row.major_category.trim().to_string(),
        minor_category: row.minor_category.trim().to_string(),
        material_name: row.material_name.trim().to_string(),
        nas_dir: row
            .nas_dir
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        remark: row
            .remark
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
    }
}

fn classification_to_model_row(classification: &CisGateClassification) -> CisClassificationRow {
    CisClassificationRow {
        id: classification.id,
        code_prefix: classification.code_prefix.clone(),
        major_category: classification.major_category.clone(),
        minor_category: classification.minor_category.clone(),
        material_name: classification.material_name.clone(),
        database_table: classification.table.clone(),
        actual_table: Some(classification.table.clone()),
        nas_dir: classification.nas_dir.clone(),
        remark: classification.remark.clone(),
    }
}

fn has_nas_dir(classification: &CisGateClassification) -> bool {
    classification
        .nas_dir
        .as_deref()
        .map(str::trim)
        .is_some_and(|value| !value.is_empty())
}

fn refresh_gate_profile(base: &Path, draft: &mut CisEntryDraft) {
    draft.gate_profile = resolve_gate_profile(
        base,
        &draft.table,
        draft.classification_id,
        has_nas_dir(&draft.classification),
    );
}

fn field_text<'a>(
    fields: &'a BTreeMap<String, Option<String>>,
    name: &str,
) -> Option<&'a str> {
    fields
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .and_then(|(_, value)| value.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn set_field_if_blank(
    fields: &mut BTreeMap<String, Option<String>>,
    field_sources: &mut BTreeMap<String, CisGateFieldSource>,
    columns: &[CisColumnMeta],
    column_name: &str,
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
    let Some(column) = columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case(column_name))
    else {
        return;
    };
    let current_blank = fields
        .get(&column.name)
        .and_then(|value| value.as_deref())
        .map(str::trim)
        .map(|value| value.is_empty() || fields::is_required_placeholder(value))
        .unwrap_or(true);
    if !current_blank {
        return;
    }
    fields.insert(column.name.clone(), Some(trimmed.to_string()));
    field_sources.entry(column.name.clone()).or_insert(CisGateFieldSource {
        field: column.name.clone(),
        origin: origin.to_string(),
        basis: basis.to_string(),
        label: label.to_string(),
        evidence,
        requires_datasheet_confirmation,
    });
}

fn add_preview_field_sources(
    fields: &BTreeMap<String, Option<String>>,
    field_sources: &mut BTreeMap<String, CisGateFieldSource>,
) {
    for (key, value) in fields {
        let Some(text) = value.as_deref().map(str::trim).filter(|text| !text.is_empty()) else {
            continue;
        };
        let _ = text;
        field_sources
            .entry(key.clone())
            .or_insert(CisGateFieldSource {
                field: key.clone(),
                origin: "internal".to_string(),
                basis: "I".to_string(),
                label: "内部规则".to_string(),
                evidence: None,
                requires_datasheet_confirmation: false,
            });
    }
}

fn dataset_preview_row(
    profile: &CisProfile,
    password: &str,
    draft: &CisEntryDraft,
) -> CommandResult<CisEntryRowResult> {
    let payload = CisEntriesPayload {
        profile_id: draft.profile_id.clone(),
        table: draft.table.clone(),
        classification_id: draft.classification_id,
        rows: vec![CisEntryRowPayload {
            fields: fields_to_db_map(&draft.fields),
            skip: false,
            client_id: Some(draft.draft_id.clone()),
            cleared_fields: draft.cleared_fields.clone(),
        }],
    };
    let response = entry::preview_entries(profile, password, payload)?;
    response
        .row_results
        .into_iter()
        .next()
        .ok_or_else(|| gate_error("CIS_GATE_PREVIEW_EMPTY", "校验未返回当前行结果。", ""))
}

fn apply_preview_plan_to_datasheet(
    draft: &mut CisEntryDraft,
    plan: &super::models::CisDatasheetPlan,
) {
    draft.datasheet.plan_status = Some(plan.status.clone());
    let has_failure = matches!(
        draft.datasheet.status.as_str(),
        "no_channel" | "download_failed" | "invalid_pdf"
    );
    if !has_failure || draft.datasheet.message.trim().is_empty() {
        draft.datasheet.message = plan.message.clone();
    } else if !draft.datasheet.message.contains(&plan.message) {
        draft.datasheet.message = format!("{} 归档计划：{}", draft.datasheet.message, plan.message);
    }
    if matches!(plan.status.as_str(), "ready" | "manual_kept") {
        draft.datasheet.relative_path = plan.field_value.clone();
        draft.datasheet.field_value = plan.field_value.clone();
    } else {
        draft.datasheet.relative_path = None;
        draft.datasheet.field_value = None;
    }
}

fn bind_template_manual(
    app: &AppHandle,
    draft: &mut CisEntryDraft,
    template_id: &str,
) -> CommandResult<()> {
    let id = template_id.trim();
    if id.is_empty() {
        return Err(gate_error(
            "CIS_GATE_TEMPLATE_ID_REQUIRED",
            "请选择要绑定的 Footprint Check 模板。",
            "",
        ));
    }
    let template = footprint_check::cis_get_template(app, id)?;
    let fingerprint = template_fingerprint(&template);
    draft.template_binding = CisDraftTemplateBinding {
        status: "manual".to_string(),
        template_id: Some(template.id.clone()),
        template_name: Some(template.name.clone()),
        template_updated_at: Some(template.updated_at),
        template_fingerprint: Some(fingerprint),
        candidates: vec![CisGateTemplateCandidate {
            id: template.id.clone(),
            name: template.name.clone(),
            footprint_name: template.footprint_name.clone(),
            updated_at: template.updated_at,
            parameter_count: template.parameters.iter().filter(|item| item.enabled).count(),
        }],
        message: format!("已人工绑定检查模板「{}」。", template.name),
    };
    Ok(())
}

// -- Step 1: create drafts ---------------------------------------------------

pub fn create_drafts(
    app: &AppHandle,
    payload: CisGateCreateDraftsPayload,
) -> CommandResult<CisGateCreateDraftsResponse> {
    let base = profiles::cis_db_dir(app)?;
    let (profile, password) = profiles::load_credentials(&base, &payload.profile_id, None)?;

    let mut models: Vec<String> = if payload.models.is_empty() {
        payload
            .mpn
            .as_deref()
            .map(|value| vec![value.to_string()])
            .unwrap_or_default()
    } else {
        payload.models.clone()
    };
    let mut seen = BTreeSet::new();
    models = models
        .into_iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .filter(|value| seen.insert(value.to_ascii_lowercase()))
        .collect();
    if models.is_empty() {
        return Err(gate_error(
            "CIS_GATE_MODELS_REQUIRED",
            "请填写要新增的器件型号。",
            "",
        ));
    }
    if models.len() > MODEL_BATCH_LIMIT {
        return Err(gate_error(
            "CIS_GATE_BATCH_LIMIT_EXCEEDED",
            format!(
                "单批最多创建 {MODEL_BATCH_LIMIT} 条草稿，当前 {} 条。请删减后重试。",
                models.len()
            ),
            format!("limit={MODEL_BATCH_LIMIT}, requested={}", models.len()),
        ));
    }

    let mut conn = db::connect(&profile, &password)?;
    let classification_row =
        classification::load_classification_by_id(&mut conn, payload.classification_id)?;
    let actual_table = classification_row
        .actual_table
        .clone()
        .ok_or_else(|| {
            gate_error(
                "CIS_GATE_CLASSIFICATION_TABLE_MISSING",
                format!(
                    "分类 `{}` 对应的数据表 `{}` 不存在。",
                    classification_row.material_name, classification_row.database_table
                ),
                format!("classificationId={}", payload.classification_id),
            )
        })?;
    if !payload.table.trim().is_empty()
        && !actual_table.eq_ignore_ascii_case(payload.table.trim())
    {
        return Err(gate_error(
            "CIS_GATE_CLASSIFICATION_TABLE_MISMATCH",
            format!(
                "所选分类对应数据表 `{actual_table}`，与请求表 `{}` 不一致。",
                payload.table.trim()
            ),
            format!("classificationId={}", payload.classification_id),
        ));
    }
    let resolved = schema::resolve_category_table(&mut conn, &actual_table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    drop(conn);

    let gate_classification = classification_to_gate(&classification_row, &resolved.name);
    let default_source = payload
        .source_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("lcsc")
        .to_ascii_lowercase();
    if default_source != "lcsc" && default_source != "manual" {
        return Err(gate_error(
            "CIS_GATE_SOURCE_INVALID",
            "来源类型只能是 lcsc 或 manual。",
            default_source,
        ));
    }

    // One autofill batch call for all LCSC-source rows; manual rows skip network search.
    let autofill_rows: Option<Vec<super::models::CisAutofillRowResult>> =
        if default_source == "lcsc" {
            match autofill::autofill_batch(
                app,
                &profile,
                &password,
                CisAutofillBatchPayload {
                    profile_id: payload.profile_id.clone(),
                    table: resolved.name.clone(),
                    classification_id: payload.classification_id,
                    queries: models.clone(),
                    footprint_config: None,
                    run_id: None,
                },
            ) {
                Ok(response) => Some(response.rows),
                Err(err) => {
                    // Keep drafts usable in manual fallback mode, but record the error per row.
                    let message = CisGateIssue::from(&CisRowIssue::new(
                        err.code.clone(),
                        err.message.clone(),
                        None::<String>,
                        (!err.detail.trim().is_empty()).then(|| err.detail.clone()),
                    ));
                    let mut drafts = Vec::with_capacity(models.len());
                    let batch_id = Uuid::new_v4().to_string();
                    let now = now_ms();
                    for model in &models {
                        let mut draft = CisEntryDraft {
                            schema_version: GATE_SCHEMA_VERSION,
                            draft_id: Uuid::new_v4().to_string(),
                            batch_id: Some(batch_id.clone()),
                            created_at: now,
                            updated_at: now,
                            status: DRAFT_STATUS_DRAFT.to_string(),
                            profile_id: profile.id.clone(),
                            table: resolved.name.clone(),
                            classification_id: payload.classification_id,
                            classification: gate_classification.clone(),
                            input: CisDraftInput {
                                mpn: model.clone(),
                                source: "manual".to_string(),
                                ..CisDraftInput::default()
                            },
                            search_status: "error".to_string(),
                            search_message: Some(message.message.clone()),
                            warnings: vec![message.clone()],
                            gate_profile: resolve_gate_profile(
                                &base,
                                &resolved.name,
                                payload.classification_id,
                                has_nas_dir(&gate_classification),
                            ),
                            ..CisEntryDraft::default()
                        };
                        draft.fields.insert("原厂料号".to_string(), Some(model.clone()));
                        add_preview_field_sources(&draft.fields, &mut draft.field_sources);
                        let _ = normalize_draft_from_preview(&profile, &password, &mut draft);
                        save_draft(&base, &mut draft)?;
                        drafts.push(draft);
                    }
                    return Ok(CisGateCreateDraftsResponse { batch_id, drafts });
                }
            }
        } else {
            None
        };

    let batch_id = Uuid::new_v4().to_string();
    let now = now_ms();
    let mut drafts = Vec::with_capacity(models.len());
    let single_lcsc_code = payload
        .lcsc_code
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.to_uppercase());

    for (index, model) in models.iter().enumerate() {
        let mut draft = CisEntryDraft {
            schema_version: GATE_SCHEMA_VERSION,
            draft_id: Uuid::new_v4().to_string(),
            batch_id: Some(batch_id.clone()),
            created_at: now,
            updated_at: now,
            status: DRAFT_STATUS_DRAFT.to_string(),
            profile_id: profile.id.clone(),
            table: resolved.name.clone(),
            classification_id: payload.classification_id,
            classification: gate_classification.clone(),
            input: CisDraftInput {
                mpn: model.clone(),
                source: default_source.clone(),
                ..CisDraftInput::default()
            },
            gate_profile: resolve_gate_profile(
                &base,
                &resolved.name,
                payload.classification_id,
                has_nas_dir(&gate_classification),
            ),
            ..CisEntryDraft::default()
        };

        if default_source == "manual" {
            draft.search_status = "manual".to_string();
            draft.fields.insert("原厂料号".to_string(), Some(model.clone()));
            if let Some(code) = single_lcsc_code.as_deref().filter(|_| models.len() == 1) {
                draft.input.lcsc_code = Some(code.to_string());
                if columns.iter().any(|column| column.name.eq_ignore_ascii_case("立创料号")) {
                    draft.fields.insert("立创料号".to_string(), Some(code.to_string()));
                }
            }
            add_preview_field_sources(&draft.fields, &mut draft.field_sources);
        } else if let Some(rows) = autofill_rows.as_ref() {
            let row = rows.get(index);
            if let Some(row) = row {
                draft.candidates = row.candidates.iter().map(Into::into).collect();
                draft.warnings.extend(row.warnings.iter().map(CisGateIssue::from));
                draft.search_status = row.status.clone();
                draft.search_message = row.message.clone();
                let selected_index = select_candidate_index(
                    row,
                    single_lcsc_code.as_deref().filter(|_| models.len() == 1),
                );
                if let Some(candidate_index) = selected_index {
                    let candidate = &row.candidates[candidate_index];
                    apply_candidate_to_draft(&mut draft, candidate);
                } else {
                    // No candidate selected: preserve manual-entry base.
                    draft.fields.insert("原厂料号".to_string(), Some(model.clone()));
                    if row.status == "no_match" {
                        draft.input.source = "manual".to_string();
                        draft.search_status = "no_match".to_string();
                        draft.warnings.push(CisGateIssue {
                            code: "CIS_GATE_NO_MATCH_MANUAL_REQUIRED".to_string(),
                            message: "立创/EasyEDA 未匹配到该型号，已进入手工来源草稿；请补齐字段、数据手册与候选封装。".to_string(),
                            column: None,
                            detail: None,
                        });
                    } else if row.status == "needs_selection" {
                        draft.search_status = "needs_selection".to_string();
                    } else if row.status == "error" {
                        draft.input.source = "manual".to_string();
                    }
                    add_preview_field_sources(&draft.fields, &mut draft.field_sources);
                }
            }
        }

        if let Err(err) = normalize_draft_from_preview(&profile, &password, &mut draft) {
            draft.preview_errors.push(issue_from_error(&err));
        }
        save_draft(&base, &mut draft)?;
        drafts.push(draft);
    }

    Ok(CisGateCreateDraftsResponse { batch_id, drafts })
}

fn select_candidate_index(
    row: &super::models::CisAutofillRowResult,
    wanted_lcsc: Option<&str>,
) -> Option<usize> {
    if let Some(code) = wanted_lcsc {
        if let Some(index) = row
            .candidates
            .iter()
            .position(|candidate| candidate.lcsc_code.eq_ignore_ascii_case(code))
        {
            return Some(index);
        }
    }
    if let Some(auto_id) = row.auto_selected_candidate_id.as_deref() {
        if let Some(index) = row
            .candidates
            .iter()
            .position(|candidate| candidate.candidate_id == auto_id)
        {
            return Some(index);
        }
    }
    let exact: Vec<usize> = row
        .candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| candidate.exact_match)
        .map(|(index, _)| index)
        .collect();
    if exact.len() == 1 {
        return Some(exact[0]);
    }
    if row.candidates.len() == 1 && row.status == "matched" {
        return Some(0);
    }
    None
}

fn apply_candidate_to_draft(
    draft: &mut CisEntryDraft,
    candidate: &super::models::CisAutofillCandidate,
) {
    draft.input.selected_candidate_id = Some(candidate.candidate_id.clone());
    draft.input.source = "lcsc".to_string();
    if !candidate.mpn.trim().is_empty() {
        draft.input.mpn = candidate.mpn.trim().to_string();
    }
    if !candidate.manufacturer.trim().is_empty() {
        draft.input.manufacturer = Some(candidate.manufacturer.trim().to_string());
    }
    if !candidate.lcsc_code.trim().is_empty() {
        draft.input.lcsc_code = Some(candidate.lcsc_code.trim().to_uppercase());
    }
    draft.fields = fields_from_string_map(&candidate.fields);
    // Keep user-cleared flags only relevant to the new candidate.
    draft.cleared_fields.clear();
    draft.field_sources = candidate
        .field_sources
        .iter()
        .map(|(key, source)| (key.clone(), source.into()))
        .collect();
    add_preview_field_sources(&draft.fields, &mut draft.field_sources);
    draft.search_status = "matched".to_string();
    draft.search_message = None;
}

fn normalize_draft_from_preview(
    profile: &CisProfile,
    password: &str,
    draft: &mut CisEntryDraft,
) -> CommandResult<()> {
    let row = dataset_preview_row(profile, password, draft)?;
    draft.fields = db_fields_to_btree(&row.fields);
    add_preview_field_sources(&draft.fields, &mut draft.field_sources);
    draft.preview_errors = row.errors.iter().map(Into::into).collect();
    draft.warnings.extend(row.warnings.iter().map(CisGateIssue::from));
    draft.duplicates = (&row.duplicates).into();
    if let Some(plan) = row.datasheet_plan.as_ref() {
        apply_preview_plan_to_datasheet(draft, plan);
    }
    Ok(())
}

// -- Update draft ------------------------------------------------------------

pub fn update_draft(
    app: &AppHandle,
    payload: CisGateUpdateDraftPayload,
) -> CommandResult<CisEntryDraft> {
    let base = profiles::cis_db_dir(app)?;
    let mut draft = load_draft(&base, &payload.draft_id)?;
    if draft.status == DRAFT_STATUS_INSERTED
        || draft.status == "committed_promotion_failed"
    {
        return Err(gate_error(
            "CIS_GATE_DRAFT_ALREADY_INSERTED",
            "该草稿已入库，不能再修改。",
            format!("draftId={}, status={}", draft.draft_id, draft.status),
        ));
    }
    let mut changed = false;
    let mut reset_datasheet = false;
    let mut reset_footprint = false;
    let mut reset_template_binding = false;

    if let Some(fields) = payload.fields.as_ref() {
        for (key, value) in fields {
            draft.fields.insert(key.clone(), value.clone());
            changed = true;
        }
        add_preview_field_sources(&draft.fields, &mut draft.field_sources);
    }

    if let Some(candidate_id) = payload
        .selected_candidate_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if let Some(candidate) = draft
            .candidates
            .iter()
            .find(|candidate| candidate.candidate_id == candidate_id)
            .cloned()
        {
            let candidate_changed = draft
                .input
                .selected_candidate_id
                .as_deref()
                .map(|current| current != candidate.candidate_id.as_str())
                .unwrap_or(true);
            // Convert back through the shared fields map representation.
            let candidate_fields: BTreeMap<String, String> = candidate
                .fields
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            draft.input.selected_candidate_id = Some(candidate.candidate_id.clone());
            draft.input.source = "lcsc".to_string();
            if !candidate.mpn.trim().is_empty() {
                draft.input.mpn = candidate.mpn.trim().to_string();
            }
            if !candidate.manufacturer.trim().is_empty() {
                draft.input.manufacturer = Some(candidate.manufacturer.trim().to_string());
            }
            if !candidate.lcsc_code.trim().is_empty() {
                draft.input.lcsc_code = Some(candidate.lcsc_code.trim().to_uppercase());
            }
            draft.fields = fields_from_string_map(&candidate_fields);
            draft.field_sources = candidate.field_sources.clone();
            add_preview_field_sources(&draft.fields, &mut draft.field_sources);
            draft.search_status = "matched".to_string();
            draft.search_message = None;
            changed = true;
            if candidate_changed {
                reset_datasheet = true;
                reset_footprint = true;
                reset_template_binding = true;
            }
        }
    }

    if let Some(source_type) = payload
        .source_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let normalized = source_type.to_ascii_lowercase();
        if normalized != "lcsc" && normalized != "manual" {
            return Err(gate_error(
                "CIS_GATE_SOURCE_INVALID",
                "来源类型只能是 lcsc 或 manual。",
                source_type.to_string(),
            ));
        }
        if normalized != draft.input.source {
            reset_datasheet = true;
            reset_footprint = true;
            reset_template_binding = true;
        }
        draft.input.source = normalized.clone();
        if normalized == "manual" {
            draft.input.selected_candidate_id = None;
            draft.search_status = "manual".to_string();
        }
        changed = true;
    }

    if let Some(code) = payload.lcsc_code.as_deref() {
        let trimmed = code.trim().to_uppercase();
        let next = (!trimmed.is_empty()).then_some(trimmed);
        if next != draft.input.lcsc_code {
            reset_datasheet = true;
            reset_footprint = true;
            reset_template_binding = true;
        }
        draft.input.lcsc_code = next;
        changed = true;
    }

    if payload.clear_manual_datasheet {
        if draft.input.manual_datasheet_path.is_some() {
            reset_datasheet = true;
        }
        draft.input.manual_datasheet_path = None;
        changed = true;
    } else if let Some(path) = payload.manual_datasheet_path.as_deref() {
        let trimmed = path.trim();
        let next = (!trimmed.is_empty()).then(|| trimmed.to_string());
        if next != draft.input.manual_datasheet_path {
            reset_datasheet = true;
        }
        draft.input.manual_datasheet_path = next;
        changed = true;
    }

    if let Some(name) = payload.selected_footprint_name.as_deref() {
        let trimmed = name.trim();
        let next = (!trimmed.is_empty()).then(|| trimmed.to_string());
        if next != draft.input.preferred_footprint_name {
            reset_footprint = true;
            reset_template_binding = true;
        }
        draft.input.preferred_footprint_name = next;
        changed = true;
    }

    let mut template_bound_now = false;
    if let Some(template_id) = payload
        .template_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        bind_template_manual(app, &mut draft, template_id)?;
        template_bound_now = true;
        changed = true;
    }

    if reset_datasheet {
        draft.datasheet = CisDraftDatasheet {
            status: "not_prepared".to_string(),
            message: "输入已变更，请重新执行步骤 2 准备数据手册。".to_string(),
            ..CisDraftDatasheet::default()
        };
        let _ = remove_dir_if_exists(&staging_datasheet_dir(&base, &draft.draft_id));
    }
    if reset_footprint {
        draft.footprint = CisDraftFootprint {
            match_status: "not_prepared".to_string(),
            generation_status: "not_requested".to_string(),
            geometry: geometry_summary_unavailable("输入已变更，请重新执行步骤 2 准备候选封装。"),
            message: "输入已变更，请重新执行步骤 2 准备候选封装。".to_string(),
            ..CisDraftFootprint::default()
        };
        let _ = remove_dir_if_exists(&staging_footprint_root(&base, &draft.draft_id));
    }
    if reset_template_binding && !template_bound_now {
        draft.template_binding = CisDraftTemplateBinding {
            status: "missing".to_string(),
            message: "封装或来源已变更，请重新执行步骤 2 匹配模板。".to_string(),
            ..CisDraftTemplateBinding::default()
        };
    }
    if changed {
        draft.validation_report_id = None;
        draft.validation_fingerprint = None;
        draft.blockers.clear();
        if reset_datasheet
            || reset_footprint
            || matches!(
                draft.status.as_str(),
                DRAFT_STATUS_READY
                    | DRAFT_STATUS_BLOCKED
                    | DRAFT_STATUS_HUMAN_REVIEW
                    | DRAFT_STATUS_CONFIRMED
                    | DRAFT_STATUS_VALIDATING
                    | DRAFT_STATUS_CANDIDATE_PREPARED
            )
        {
            draft.status = DRAFT_STATUS_DRAFT.to_string();
        }
    }
    refresh_gate_profile(&base, &mut draft);
    save_draft(&base, &mut draft)?;
    Ok(draft)
}

// -- Step 2: prepare candidate ----------------------------------------------

fn ir_electrical_pin_count(ir: &LcscComponentIr) -> usize {
    ir.footprint
        .pads
        .iter()
        .filter(|pad| !pad.number.trim().is_empty())
        .count()
}

fn ir_mount_method(ir: &LcscComponentIr) -> &'static str {
    let through = ir.footprint.pads.iter().any(|pad| {
        pad.drill.is_some() || matches!(pad.layer, PadLayer::Multi)
    }) || !ir.footprint.holes.is_empty();
    if through {
        fields::INSTALL_METHOD_THROUGH_HOLE
    } else {
        fields::INSTALL_METHOD_SMT
    }
}

fn ir_geometry_hash(ir: &LcscComponentIr) -> String {
    let payload = json!({
        "footprintName": ir.footprint_name,
        "packageRaw": ir.package_raw,
        "footprint": ir.footprint,
        "stepModel": ir.step_model,
    });
    sha256_hex(&serde_json::to_vec(&payload).unwrap_or_default())
}

fn geometry_summary_from_ir(
    ir: &LcscComponentIr,
    hash: &str,
    model3d_present: bool,
    source: &str,
    basis_message: &str,
) -> CisDraftGeometrySummary {
    use crate::lcsc::ir::{FootprintGraphic, FootprintLayer};
    let mut silk = 0usize;
    let mut assembly = 0usize;
    let mut place_bound = 0usize;
    for graphic in &ir.footprint.graphics {
        let layer = match graphic {
            FootprintGraphic::Polyline { layer, .. }
            | FootprintGraphic::Circle { layer, .. }
            | FootprintGraphic::Polygon { layer, .. } => *layer,
        };
        match layer {
            FootprintLayer::SilkTop => silk += 1,
            FootprintLayer::AssemblyTop => assembly += 1,
            FootprintLayer::PlaceBoundTop => place_bound += 1,
            _ => {}
        }
    }
    CisDraftGeometrySummary {
        source: source.to_string(),
        basis_message: basis_message.to_string(),
        pin_count: ir_electrical_pin_count(ir),
        pad_count: ir.footprint.pads.len(),
        hole_count: ir.footprint.holes.len(),
        graphic_count: ir.footprint.graphics.len(),
        silk_object_count: silk,
        assembly_object_count: assembly,
        place_bound_object_count: place_bound,
        model3d_present,
        total_width_mm: ir.footprint.dimensions.total_width_mm,
        total_height_mm: ir.footprint.dimensions.total_height_mm,
        geometry_hash: Some(hash.to_string()),
    }
}

fn geometry_summary_unavailable(message: &str) -> CisDraftGeometrySummary {
    CisDraftGeometrySummary {
        source: "unavailable".to_string(),
        basis_message: message.to_string(),
        ..CisDraftGeometrySummary::default()
    }
}

fn collect_footprint_files(root: &Path) -> CommandResult<Vec<CisDraftFootprintFile>> {
    fn walk(
        root: &Path,
        current: &Path,
        out: &mut Vec<CisDraftFootprintFile>,
    ) -> CommandResult<()> {
        let entries = fs::read_dir(current).map_err(|err| {
            gate_error(
                "CIS_GATE_STAGING_READ_FAILED",
                "无法读取暂存封装目录。",
                format!("{}: {err}", current.display()),
            )
        })?;
        for entry in entries {
            let entry = entry.map_err(|err| {
                gate_error(
                    "CIS_GATE_STAGING_READ_FAILED",
                    "无法读取暂存封装目录。",
                    err.to_string(),
                )
            })?;
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "ir.json" || name == "geometry-snapshot.json" || name == "manifest.json" {
                continue;
            }
            if path.is_dir() {
                walk(root, &path, out)?;
                continue;
            }
            if !path.is_file() {
                continue;
            }
            let relative_path = path
                .strip_prefix(root)
                .map(|value| value.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| name.clone());
            let extension = path
                .extension()
                .and_then(|value| value.to_str())
                .unwrap_or("");
            let (kind, promote) = classify_footprint_file(extension);
            let size_bytes = fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
            let sha256 = sha256_file(&path)?;
            out.push(CisDraftFootprintFile {
                path: path.to_string_lossy().to_string(),
                relative_path,
                kind,
                size_bytes,
                sha256,
                promote,
            });
        }
        Ok(())
    }
    let mut out = Vec::new();
    if root.is_dir() {
        walk(root, root, &mut out)?;
    }
    sort_files(&mut out);
    Ok(out)
}

fn local_files_for_candidate(
    base: &Path,
    draft_id: &str,
    candidate: &super::models::CisFootprintCandidate,
) -> CommandResult<(Vec<CisDraftFootprintFile>, bool)> {
    let mut files = Vec::new();
    let mut has_required = false;
    for (path_opt, kind, promote, required) in [
        (candidate.dra_path.as_ref(), "dra", true, true),
        (candidate.psm_path.as_ref(), "psm", true, true),
    ] {
        let Some(path_text) = path_opt.map(String::as_str).filter(|value| !value.trim().is_empty())
        else {
            continue;
        };
        let path = Path::new(path_text);
        if !path.is_file() {
            continue;
        }
        let size_bytes = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        let sha256 = sha256_file(path)?;
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or(kind)
            .to_string();
        files.push(CisDraftFootprintFile {
            path: path.to_string_lossy().to_string(),
            relative_path: format!("{}__{name}", draft_id),
            kind: kind.to_string(),
            size_bytes,
            sha256,
            promote,
        });
        if required {
            has_required = true;
        }
    }
    // Both .dra and .psm are required for a reusable candidate.
    let has_dra = files.iter().any(|file| file.kind == "dra");
    let has_psm = files.iter().any(|file| file.kind == "psm");
    has_required = has_required && has_dra && has_psm;
    sort_files(&mut files);
    let _ = base;
    Ok((files, has_required))
}

fn match_and_bind_template(
    app: &AppHandle,
    draft: &mut CisEntryDraft,
    names: &[String],
) {
    // Keep an existing manual binding when its template file still exists.
    if draft.template_binding.status == "manual" {
        if let Some(id) = draft.template_binding.template_id.as_deref() {
            if let Ok(template) = footprint_check::cis_get_template(app, id) {
                draft.template_binding.template_fingerprint = Some(template_fingerprint(&template));
                draft.template_binding.template_name = Some(template.name.clone());
                draft.template_binding.template_updated_at = Some(template.updated_at);
                draft.template_binding.status = "manual".to_string();
                return;
            }
        }
    }
    let summaries: Vec<FcTemplateSummary> = footprint_check::cis_list_templates(app).unwrap_or_default();
    let clean_names: Vec<String> = names
        .iter()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect();
    if clean_names.is_empty() {
        draft.template_binding = CisDraftTemplateBinding {
            status: "missing".to_string(),
            message: "缺少封装名，无法匹配 Footprint Check 模板。".to_string(),
            ..CisDraftTemplateBinding::default()
        };
        return;
    }
    let mut matched: Vec<&FcTemplateSummary> = Vec::new();
    for summary in &summaries {
        let template_name = summary.footprint_name.trim();
        let exact = clean_names
            .iter()
            .any(|name| name.eq_ignore_ascii_case(template_name));
        let alias = !exact && {
            let template_key = footprint_index::normalize_key(template_name);
            !template_key.is_empty()
                && clean_names
                    .iter()
                    .any(|name| footprint_index::normalize_key(name) == template_key)
        };
        if exact || alias {
            if !matched.iter().any(|item| item.id == summary.id) {
                matched.push(summary);
            }
        }
    }
    let candidates: Vec<CisGateTemplateCandidate> = matched
        .iter()
        .map(|summary| CisGateTemplateCandidate {
            id: summary.id.clone(),
            name: summary.name.clone(),
            footprint_name: summary.footprint_name.clone(),
            updated_at: summary.updated_at,
            parameter_count: summary.enabled_parameter_count,
        })
        .collect();
    if matched.len() == 1 {
        let summary = matched[0];
        let template = footprint_check::cis_get_template(app, &summary.id).ok();
        draft.template_binding = CisDraftTemplateBinding {
            status: "matched".to_string(),
            template_id: Some(summary.id.clone()),
            template_name: Some(summary.name.clone()),
            template_updated_at: template.as_ref().map(|item| item.updated_at).or(Some(summary.updated_at)),
            template_fingerprint: template.as_ref().map(template_fingerprint),
            candidates,
            message: format!("已匹配 Footprint Check 模板「{}」。", summary.name),
        };
    } else if matched.len() > 1 {
        draft.template_binding = CisDraftTemplateBinding {
            status: "multiple".to_string(),
            message: "存在多个候选检查模板，请人工绑定其中一个。".to_string(),
            candidates,
            ..CisDraftTemplateBinding::default()
        };
    } else {
        draft.template_binding = CisDraftTemplateBinding {
            status: "missing".to_string(),
            message: "未找到与该封装匹配的 Footprint Check 模板，请创建或人工绑定模板。".to_string(),
            candidates,
            ..CisDraftTemplateBinding::default()
        };
    }
}

fn find_local_candidate<'a>(
    match_result: &'a super::models::CisFootprintMatch,
    preferred: Option<&str>,
) -> Option<&'a super::models::CisFootprintCandidate> {
    let preferred = preferred.map(str::trim).filter(|value| !value.is_empty());
    if let Some(preferred) = preferred {
        if let Some(candidate) = match_result
            .candidates
            .iter()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(preferred))
        {
            return Some(candidate);
        }
    }
    if let Some(selected) = match_result.selected_name.as_deref() {
        if let Some(candidate) = match_result
            .candidates
            .iter()
            .find(|candidate| candidate.name.eq_ignore_ascii_case(selected))
        {
            return Some(candidate);
        }
    }
    if match_result.candidates.len() == 1 {
        return match_result.candidates.first();
    }
    match_result
        .candidates
        .iter()
        .find(|candidate| candidate.match_kind == "exact")
}

fn pin_count_conflict(
    expected: Option<usize>,
    candidate: &super::models::CisFootprintCandidate,
) -> bool {
    matches!(
        (expected, candidate.pin_count),
        (Some(expected), Some(actual)) if expected != actual
    )
}

fn apply_ir_fields_to_draft(
    draft: &mut CisEntryDraft,
    columns: &[CisColumnMeta],
    ir: &LcscComponentIr,
    generated_name: &str,
) {
    set_field_if_blank(
        &mut draft.fields,
        &mut draft.field_sources,
        columns,
        "原厂料号",
        &ir.mpn,
        "lcsc",
        "S2",
        "立创 · IR 快照",
        Some(format!("LCSC {} · IR mpn", ir.lcsc_code)),
        false,
    );
    set_field_if_blank(
        &mut draft.fields,
        &mut draft.field_sources,
        columns,
        "厂家",
        &ir.manufacturer,
        "lcsc",
        "S2",
        "立创 · IR 快照",
        Some(format!("LCSC {} · IR manufacturer", ir.lcsc_code)),
        false,
    );
    set_field_if_blank(
        &mut draft.fields,
        &mut draft.field_sources,
        columns,
        "立创料号",
        &ir.lcsc_code,
        "lcsc",
        "S2",
        "立创 · IR 快照",
        None,
        false,
    );
    let package_name = if !ir.package_raw.trim().is_empty() {
        ir.package_raw.as_str()
    } else {
        ir.footprint_name.as_str()
    };
    set_field_if_blank(
        &mut draft.fields,
        &mut draft.field_sources,
        columns,
        "封装名",
        package_name,
        "lcsc",
        "S2",
        "立创 · IR 快照",
        Some(format!("LCSC {} · IR package", ir.lcsc_code)),
        true,
    );
    set_field_if_blank(
        &mut draft.fields,
        &mut draft.field_sources,
        columns,
        "PCB_Footprint",
        generated_name,
        "boomflow",
        "I",
        "BoomFlow · 封装建议",
        Some(format!("由立创 IR 封装名生成：{generated_name}")),
        false,
    );
    let mount = ir_mount_method(ir);
    set_field_if_blank(
        &mut draft.fields,
        &mut draft.field_sources,
        columns,
        "安装方式",
        mount,
        "lcsc",
        "S2",
        "立创 · IR 快照",
        Some(format!("IR 焊盘层与钻孔推断：{mount}")),
        true,
    );
    let pin_count = ir_electrical_pin_count(ir).to_string();
    set_field_if_blank(
        &mut draft.fields,
        &mut draft.field_sources,
        columns,
        "PIN数",
        &pin_count,
        "lcsc",
        "S2",
        "立创 · IR 快照",
        Some("IR 有编号焊盘数量".to_string()),
        true,
    );
}

pub fn prepare_candidate(
    app: &AppHandle,
    payload: CisGatePreparePayload,
) -> CommandResult<CisEntryDraft> {
    let base = profiles::cis_db_dir(app)?;
    let mut draft = load_draft(&base, &payload.draft_id)?;
    if draft.status == DRAFT_STATUS_INSERTED
        || draft.status == "committed_promotion_failed"
    {
        return Err(gate_error(
            "CIS_GATE_DRAFT_ALREADY_INSERTED",
            "该草稿已入库，不能重新准备候选。",
            format!("draftId={}, status={}", draft.draft_id, draft.status),
        ));
    }
    let (profile, password) = profiles::load_credentials(&base, &draft.profile_id, None)?;
    refresh_gate_profile(&base, &mut draft);
    draft.status = DRAFT_STATUS_SOURCE_FETCHING.to_string();
    draft.validation_report_id = None;
    draft.validation_fingerprint = None;
    draft.blockers.clear();
    draft.datasheet.archive_status = None;
    draft.datasheet.archive_target = None;
    draft.datasheet.archive_message = None;

    let (_, columns, charset) = load_columns_and_charset(&profile, &password, &draft.table)?;

    // 1. Resolve source / LCSC IR
    let selected_candidate = draft
        .input
        .selected_candidate_id
        .as_deref()
        .and_then(|id| draft.candidates.iter().find(|candidate| candidate.candidate_id == id))
        .cloned();
    let lcsc_code = draft
        .input
        .lcsc_code
        .clone()
        .filter(|value| datasheet::is_valid_lcsc_code(value))
        .or_else(|| {
            selected_candidate
                .as_ref()
                .map(|candidate| candidate.lcsc_code.clone())
                .filter(|value| datasheet::is_valid_lcsc_code(value))
        })
        .or_else(|| {
            field_text(&draft.fields, "立创料号")
                .map(str::to_string)
                .filter(|value| datasheet::is_valid_lcsc_code(&value))
        });
    if lcsc_code.is_some() {
        draft.input.lcsc_code = lcsc_code.clone();
    }
    let mut source_error: Option<CisGateIssue> = None;
    let mut ir_opt: Option<LcscComponentIr> = None;
    let wants_lcsc = draft.input.source != "manual";
    if wants_lcsc {
        match lcsc_code.as_deref() {
            Some(code) => match lcsc::fetch_component(app, code, payload.force_refresh) {
                Ok(ir) => {
                    if draft.input.mpn.trim().is_empty() {
                        draft.input.mpn = ir.mpn.clone();
                    }
                    if draft.input.manufacturer.as_deref().map(str::trim).unwrap_or("").is_empty() && !ir.manufacturer.trim().is_empty() {
                        draft.input.manufacturer = Some(ir.manufacturer.clone());
                    }
                    ir_opt = Some(ir);
                }
                Err(err) => {
                    source_error = Some(issue_from_error(&err));
                }
            },
            None => {
                if draft.input.source != "manual" {
                    source_error = Some(CisGateIssue {
                        code: "CIS_GATE_LCSC_CODE_MISSING".to_string(),
                        message: "尚未选定立创/EasyEDA 候选或有效的立创料号（C+数字）。".to_string(),
                        column: None,
                        detail: None,
                    });
                }
            }
        }
    }

    let staging_fp = staging_footprint_root(&base, &draft.draft_id);
    let _ = remove_dir_if_exists(&staging_fp);
    let _ = remove_dir_if_exists(&staging_datasheet_dir(&base, &draft.draft_id));
    fs::create_dir_all(&staging_fp).map_err(|err| {
        gate_error(
            "CIS_GATE_STAGING_DIR_FAILED",
            "无法创建候选封装暂存目录。",
            format!("{}: {err}", staging_fp.display()),
        )
    })?;
    let mut geometry_hash: Option<String> = None;
    let mut ir_snapshot_path: Option<String> = None;
    let generated_name: String;
    if let Some(ir) = ir_opt.as_ref() {
        generated_name = if ir.footprint_name.trim().is_empty() {
            let raw = if ir.package_raw.trim().is_empty() {
                ir.lcsc_code.as_str()
            } else {
                ir.package_raw.as_str()
            };
            format!(
                "FP_{}",
                crate::lcsc::fixer::sanitize_cadence_identifier(raw, 56, &ir.lcsc_code)
            )
        } else {
            ir.footprint_name.trim().to_string()
        };
        let ir_path = staging_fp.join("ir.json");
        write_json_atomic(&ir_path, ir)?;
        ir_snapshot_path = Some(ir_path.to_string_lossy().to_string());
        geometry_hash = Some(ir_geometry_hash(ir));
        apply_ir_fields_to_draft(&mut draft, &columns, ir, &generated_name);
    } else {
        let raw_fallback = field_text(&draft.fields, "PCB_Footprint")
            .or_else(|| field_text(&draft.fields, "封装名"))
            .unwrap_or("FOOTPRINT");
        let fallback = format!("FP_{}", lcsc_code.as_deref().unwrap_or("LCSC"));
        generated_name =
            crate::lcsc::fixer::sanitize_cadence_identifier(raw_fallback, 64, &fallback);
    }
    if !draft.fields.contains_key("原厂料号") {
        draft.fields.insert("原厂料号".to_string(), Some(draft.input.mpn.clone()));
    }

    // 2. Datasheet: stage PDF locally (never NAS in step 2) and compute archive plan.
    let staging_ds = staging_datasheet_dir(&base, &draft.draft_id);
    draft.datasheet.lcsc_code = lcsc_code.clone();
    draft.datasheet.staged_path = None;
    draft.datasheet.local_path = None;
    draft.datasheet.sha256 = None;
    draft.datasheet.size_bytes = None;
    draft.datasheet.status = String::new();
    draft.datasheet.detail = None;
    let datasheet_url = selected_candidate
        .as_ref()
        .and_then(|candidate| candidate.datasheet_url.clone())
        .or_else(|| ir_opt.as_ref().map(|ir| ir.datasheet_url.clone()))
        .map(|url| url.trim().to_string())
        .filter(|url| !url.is_empty());
    draft.datasheet.url = datasheet_url.clone();
    let manual_pdf = draft
        .input
        .manual_datasheet_path
        .clone()
        .filter(|value| !value.trim().is_empty());
    if let Some(manual_path) = manual_pdf {
        let source_path = PathBuf::from(manual_path.trim());
        if !source_path.is_file() {
            draft.datasheet.status = "invalid_pdf".to_string();
            draft.datasheet.message = "手工指定的数据手册文件不存在。".to_string();
            draft.datasheet.detail = Some(source_path.to_string_lossy().to_string());
        } else {
            let file_name = datasheet::sanitize_path_segment(
                source_path
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("datasheet.pdf"),
            );
            let file_name = if file_name.to_ascii_lowercase().ends_with(".pdf") {
                file_name
            } else {
                format!("{file_name}.pdf")
            };
            fs::create_dir_all(&staging_ds).map_err(|err| {
                gate_error(
                    "CIS_GATE_DATASHEET_STAGING_FAILED",
                    "无法创建规格书暂存目录。",
                    err.to_string(),
                )
            })?;
            let dest = staging_ds.join(&file_name);
            if dest.exists() {
                let _ = fs::remove_file(&dest);
            }
            match fs::copy(&source_path, &dest) {
                Ok(_) => {
                    if datasheet::is_valid_pdf_file(&dest) {
                        draft.datasheet.status = "manual_staged".to_string();
                        draft.datasheet.message = "已复制手工指定的数据手册到本地暂存区并校验为有效 PDF。".to_string();
                        draft.datasheet.local_path = Some(source_path.to_string_lossy().to_string());
                        draft.datasheet.staged_path = Some(dest.to_string_lossy().to_string());
                        draft.datasheet.sha256 = sha256_file(&dest).ok();
                        draft.datasheet.size_bytes = fs::metadata(&dest).ok().map(|meta| meta.len());
                    } else {
                        let _ = fs::remove_file(&dest);
                        draft.datasheet.status = "invalid_pdf".to_string();
                        draft.datasheet.message = "手工指定的数据手册不是有效 PDF（缺少 %PDF 文件头）。".to_string();
                        draft.datasheet.detail = Some(source_path.to_string_lossy().to_string());
                    }
                }
                Err(err) => {
                    draft.datasheet.status = "download_failed".to_string();
                    draft.datasheet.message = "复制手工指定的数据手册失败。".to_string();
                    draft.datasheet.detail = Some(err.to_string());
                }
            }
        }
    } else if datasheet_url.is_some() && lcsc_code.as_deref().is_some_and(datasheet::is_valid_lcsc_code) {
        let code = lcsc_code.clone().unwrap_or_default();
        let url = datasheet_url.clone().unwrap_or_default();
        let mpn_part = if draft.input.mpn.trim().is_empty() {
            code.clone()
        } else {
            datasheet::sanitize_path_segment(&draft.input.mpn)
        };
        let file_name = if mpn_part.is_empty() {
            format!("{code}.pdf")
        } else {
            format!("{mpn_part}.pdf")
        };
        fs::create_dir_all(&staging_ds).map_err(|err| {
            gate_error(
                "CIS_GATE_DATASHEET_STAGING_FAILED",
                "无法创建规格书暂存目录。",
                err.to_string(),
            )
        })?;
        let dest = staging_ds.join(file_name);
        if dest.exists() {
            let _ = fs::remove_file(&dest);
        }
        match client::download_datasheet_pdf_to_path(&dest, &code, &url) {
            Ok(path) => {
                draft.datasheet.status = "staged".to_string();
                draft.datasheet.message = "已下载数据手册到本地暂存区并校验为有效 PDF。".to_string();
                draft.datasheet.staged_path = Some(path.to_string_lossy().to_string());
                draft.datasheet.sha256 = sha256_file(&path).ok();
                draft.datasheet.size_bytes = fs::metadata(&path).ok().map(|meta| meta.len());
            }
            Err(err) => {
                let status = if err.code == "LCSC_NO_DATASHEET" {
                    "no_channel"
                } else {
                    "download_failed"
                };
                let _ = fs::remove_file(&dest);
                draft.datasheet.status = status.to_string();
                draft.datasheet.message = if status == "no_channel" {
                    "没有可用的立创规格书下载链接，未能获取数据手册。".to_string()
                } else {
                    format!("数据手册下载失败：{}", err.message)
                };
                draft.datasheet.detail = Some(if err.detail.trim().is_empty() {
                    err.code.clone()
                } else {
                    format!("{}: {}", err.code, err.detail)
                });
            }
        }
    } else {
        draft.datasheet.status = "no_channel".to_string();
        draft.datasheet.message = "缺少有效的立创料号或规格书下载链接，未能获取数据手册；可手工指定本地 PDF。".to_string();
        draft.datasheet.detail = None;
    }

    // Datasheet relative path plan from current fields (without touching NAS).
    let classification_row = classification_to_model_row(&draft.classification);
    let plan = datasheet::plan_for_fields(&columns, &classification_row, &draft.fields, &charset);
    if let Some(plan) = plan.as_ref() {
        apply_preview_plan_to_datasheet(&mut draft, plan);
    }

    // 3. Candidate footprint: local reuse first, otherwise stage via lcsc generator.
    let expected_pin_count = ir_opt
        .as_ref()
        .map(ir_electrical_pin_count)
        .or_else(|| field_text(&draft.fields, "PIN数").and_then(footprint_index::parse_pin_count_text));
    let requested_raw = field_text(&draft.fields, "封装名")
        .map(str::to_string)
        .or_else(|| selected_candidate.as_ref().map(|candidate| candidate.package_name.clone()))
        .filter(|value| !value.trim().is_empty())
        .or_else(|| ir_opt.as_ref().map(|ir| ir.package_raw.clone()))
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| generated_name.clone());
    let storage = settings::load_settings(&base);
    let library: LocalFootprintLibrary =
        footprint_index::load_local_footprint_library(app, &storage, None::<&CisFootprintConfigPayload>);
    let matched = footprint_index::match_footprint(
        &library,
        &requested_raw,
        &generated_name,
        lcsc_code.as_deref().unwrap_or(""),
        expected_pin_count,
    );

    let mut footprint = CisDraftFootprint {
        requested_name: requested_raw.clone(),
        generated_name: generated_name.clone(),
        selected_name: matched.selected_name.clone(),
        pin_count_expected: expected_pin_count,
        match_status: matched.status.clone(),
        source: "none".to_string(),
        match_message: matched.message.clone(),
        candidates: matched.candidates.iter().map(Into::into).collect(),
        staging_dir: None,
        files: Vec::new(),
        generation_status: "not_requested".to_string(),
        generation_message: None,
        cadence_version: None,
        needs_promotion: false,
        geometry: geometry_summary_unavailable("尚未准备候选封装几何。"),
        ir_snapshot_path: ir_snapshot_path.clone(),
        geometry_snapshot_path: None,
        message: matched.message.clone(),
    };
    let preferred = draft.input.preferred_footprint_name.as_deref();
    let mut prepare_blockers: Vec<String> = Vec::new();
    if let Some(issue) = source_error.as_ref() {
        prepare_blockers.push(format!("[{}] {}", issue.code, issue.message));
    }

    let local_reuse_candidate: Option<&super::models::CisFootprintCandidate> = match matched.status.as_str() {
        footprint_index::STATUS_REUSED_EXACT | footprint_index::STATUS_REUSED_ALIAS => {
            find_local_candidate(&matched, preferred)
        }
        footprint_index::STATUS_NEEDS_CONFIRMATION => preferred.and_then(|name| {
            matched
                .candidates
                .iter()
                .find(|candidate| candidate.name.eq_ignore_ascii_case(name.trim()))
        }),
        _ => None,
    };

    if let Some(local_candidate) = local_reuse_candidate {
        if pin_count_conflict(expected_pin_count, local_candidate) {
            footprint.match_status = footprint_index::STATUS_NAME_CONFLICT.to_string();
            footprint.match_message = format!(
                "本地封装 `{}` 的引脚数与渠道/字段不一致，禁止复用或覆盖。",
                local_candidate.name
            );
            footprint.message = footprint.match_message.clone();
            footprint.generation_status = "failed".to_string();
            footprint.generation_message = Some(footprint.match_message.clone());
            prepare_blockers.push(format!("[footprint_pin_count_conflict] {}", footprint.match_message));
        } else {
            let (files, has_required) =
                local_files_for_candidate(&base, &draft.draft_id, local_candidate)?;
            if !has_required {
                footprint.generation_status = "failed".to_string();
                footprint.generation_message = Some("本地封装候选缺少可读取的 .dra/.psm 文件。".to_string());
                footprint.message = footprint
                    .generation_message
                    .clone()
                    .unwrap_or_else(|| "本地封装候选缺少可读取的 .dra/.psm 文件。".to_string());
                prepare_blockers.push("[footprint_local_files_missing] 本地封装候选缺少 .dra/.psm 文件。".to_string());
            } else {
                footprint.selected_name = Some(local_candidate.name.clone());
                footprint.source = "local_reused".to_string();
                footprint.files = files;
                footprint.staging_dir = None;
                footprint.generation_status = "reused_local".to_string();
                footprint.needs_promotion = false;
                footprint.message = if matched.status == footprint_index::STATUS_NEEDS_CONFIRMATION {
                    format!("已按人工选择复用本地封装 `{}`。", local_candidate.name)
                } else {
                    footprint.match_message.clone()
                };
                footprint.generation_message = Some("复用本地正式封装库文件，无需提升；未写入正式封装库。".to_string());
                if let Some(ir) = ir_opt.as_ref() {
                    let hash = geometry_hash.clone().unwrap_or_else(|| ir_geometry_hash(ir));
                    footprint.source = "local_ir_basis".to_string();
                    footprint.geometry = geometry_summary_from_ir(
                        ir,
                        &hash,
                        false,
                        "lcsc_ir",
                        "本检查基于立创/EasyEDA IR 几何快照；复用的本地 .dra/.psm 未在本模块内解析，请在步骤 4 人工复核一致性。",
                    );
                    footprint.ir_snapshot_path = Some(
                        staging_fp.join("ir.json").to_string_lossy().to_string(),
                    );
                } else {
                    let msg = "未取得立创/EasyEDA IR 几何，且本地 .dra/.psm 几何解析器不可用；无法执行几何检查。";
                    footprint.geometry = geometry_summary_unavailable(msg);
                    footprint.message = format!("{} {}", footprint.message, msg);
                    prepare_blockers.push(format!("[footprint_geometry_unavailable] {msg}"));
                }
            }
        }
    } else if matched.status == footprint_index::STATUS_NEEDS_CONFIRMATION {
        footprint.source = "local_candidates".to_string();
        footprint.generation_status = "not_requested".to_string();
        footprint.message = "本地封装库存在多个同名候选，请人工选择候选封装后重新准备（禁止自动覆盖）。".to_string();
        footprint.generation_message = Some(footprint.message.clone());
        if let Some(ir) = ir_opt.as_ref() {
            let hash = geometry_hash.clone().unwrap_or_else(|| ir_geometry_hash(ir));
            footprint.geometry = geometry_summary_from_ir(
                ir,
                &hash,
                false,
                "lcsc_ir",
                "等待人工确认本地封装候选；当前仅保存立创/EasyEDA IR 几何快照。",
            );
        } else {
            footprint.geometry = geometry_summary_unavailable("等待人工确认本地封装候选，尚无几何快照。");
        }
        prepare_blockers.push(format!("[footprint_candidate_confirmation_required] {}", footprint.message));
    } else if matched.status == footprint_index::STATUS_NAME_CONFLICT {
        footprint.source = "conflict".to_string();
        footprint.generation_status = "not_requested".to_string();
        footprint.message = format!(
            "本地封装库存在同名但内容/引脚数冲突的封装，禁止自动覆盖：{}",
            matched.message
        );
        footprint.generation_message = Some(footprint.message.clone());
        if let Some(ir) = ir_opt.as_ref() {
            let hash = geometry_hash.clone().unwrap_or_else(|| ir_geometry_hash(ir));
            footprint.geometry = geometry_summary_from_ir(
                ir,
                &hash,
                false,
                "lcsc_ir",
                "本地同名封装冲突，未执行提升；可修改 PCB_Footprint 为区分名称后重新准备。",
            );
        } else {
            footprint.geometry = geometry_summary_unavailable("本地同名封装冲突，尚无几何快照。");
        }
        prepare_blockers.push(format!("[footprint_name_conflict] {}", footprint.message));
    } else if ir_opt.is_some() && lcsc_code.is_some() {
        // Generate staged candidate via the shared "one-click library creator" backend.
        let ir = ir_opt.as_ref().expect("ir_opt checked");
        let library_name = generated_name.clone();
        let generate_payload = LcscGeneratePayload {
            lcsc_codes: vec![lcsc_code.clone().unwrap_or_default()],
            library_name: library_name.clone(),
            mode: "new".to_string(),
            output_dir: staging_fp.to_string_lossy().to_string(),
            append_paths: None,
            duplicate_policy: "skip".to_string(),
            cadence_root: None,
            options: LcscGenerateOptions {
                generate_olb: false,
                olb_mode: "merged".to_string(),
                generate_allegro: true,
                download_step: true,
                bind_step_3d: true,
                strip_lceda_logo: true,
                thermal_paste_windowing: true,
                download_datasheet: false,
                generate_devices_txt: true,
                name_compat_31: false,
                encrypted_env_mode: false,
            },
        };
        match lcsc::generate_cadence_library(app, generate_payload) {
            Ok(result) => {
                let root = PathBuf::from(&result.output_root);
                let files = collect_footprint_files(&root).unwrap_or_default();
                let has_dra = files.iter().any(|file| file.kind == "dra");
                let has_psm = files.iter().any(|file| file.kind == "psm");
                let model3d_present = files.iter().any(|file| file.kind == "step" || file.kind == "stp");
                let component_status = result
                    .components
                    .iter()
                    .find(|item| item.lcsc_code.eq_ignore_ascii_case(&lcsc_code.clone().unwrap_or_default()));
                let allegro_status = component_status
                    .map(|item| item.allegro_status.clone())
                    .unwrap_or_else(|| "unknown".to_string());
                footprint.cadence_version = (!result.cadence_version.trim().is_empty())
                    .then(|| result.cadence_version.clone());
                footprint.staging_dir = Some(root.to_string_lossy().to_string());
                footprint.files = files;
                if has_dra && has_psm {
                    footprint.match_status = "generated".to_string();
                    footprint.source = "lcsc_ir_generated".to_string();
                    footprint.selected_name = Some(library_name.clone());
                    footprint.generation_status = "generated".to_string();
                    footprint.needs_promotion = true;
                    footprint.message = format!(
                        "已在暂存区生成候选封装 `{}`（未写入正式封装库）。",
                        library_name
                    );
                    footprint.generation_message = Some(format!(
                        "Cadence 编译状态：{allegro_status}；暂存文件 {} 个。",
                        footprint.files.len()
                    ));
                    let hash = geometry_hash.clone().unwrap_or_else(|| ir_geometry_hash(ir));
                    footprint.geometry = geometry_summary_from_ir(
                        ir,
                        &hash,
                        model3d_present,
                        "lcsc_ir",
                        "候选封装暂存文件由立创/EasyEDA IR 编译生成；几何检查基于同一 IR 快照。",
                    );
                    if let Ok(snapshot_path) = write_geometry_snapshot(
                        &base,
                        &mut draft,
                        &footprint,
                        Some(ir),
                    ) {
                        footprint.geometry_snapshot_path = snapshot_path;
                    }
                } else {
                    let skipped = allegro_status.to_ascii_lowercase().contains("skip")
                        || allegro_status.to_ascii_lowercase().contains("no_allegro")
                        || result.cadence_version.trim().is_empty();
                    footprint.match_status = "generation_failed".to_string();
                    footprint.source = "lcsc_ir_generated".to_string();
                    footprint.generation_status = if skipped {
                        "skipped_no_allegro".to_string()
                    } else {
                        "failed".to_string()
                    };
                    footprint.needs_promotion = false;
                    footprint.message = if skipped {
                        "本机未检测到可用的 Cadence/Allegro 编译环境，候选封装未生成；不能视为正式封装。".to_string()
                    } else {
                        format!("候选封装编译失败（allegroStatus={allegro_status}），未生成 .dra/.psm。")
                    };
                    footprint.generation_message = Some(footprint.message.clone());
                    footprint.geometry = if has_dra {
                        geometry_summary_from_ir(
                            ir,
                            &geometry_hash.clone().unwrap_or_else(|| ir_geometry_hash(ir)),
                            model3d_present,
                            "lcsc_ir",
                            "仅取得部分暂存文件，不足以作为正式候选封装。",
                        )
                    } else {
                        geometry_summary_from_ir(
                            ir,
                            &geometry_hash.clone().unwrap_or_else(|| ir_geometry_hash(ir)),
                            false,
                            "lcsc_ir",
                            "IR 几何可用，但候选封装编译未成功；正式入库仍被阻断。",
                        )
                    };
                    if let Ok(snapshot_path) = write_geometry_snapshot(
                        &base,
                        &mut draft,
                        &footprint,
                        Some(ir),
                    ) {
                        footprint.geometry_snapshot_path = snapshot_path;
                    }
                    prepare_blockers.push(format!("[footprint_generation_failed] {}", footprint.message));
                }
                for warning in result.warnings.iter().take(8) {
                    draft.warnings.push(CisGateIssue {
                        code: "CIS_GATE_GENERATOR_WARNING".to_string(),
                        message: warning.clone(),
                        column: None,
                        detail: None,
                    });
                }
            }
            Err(err) => {
                let skipped = err.code.contains("CADENCE") || err.message.contains("Cadence");
                footprint.match_status = "generation_failed".to_string();
                footprint.source = "lcsc_ir_generated".to_string();
                footprint.generation_status = if skipped {
                    "skipped_no_allegro".to_string()
                } else {
                    "failed".to_string()
                };
                footprint.needs_promotion = false;
                footprint.message = if skipped {
                    "本机未检测到可用的 Cadence/Allegro 编译环境，候选封装未生成。".to_string()
                } else {
                    format!("候选封装编译失败：{}", err.message)
                };
                footprint.generation_message = Some(if err.detail.trim().is_empty() {
                    format!("{}: {}", err.code, err.message)
                } else {
                    format!("{}: {} ({})", err.code, err.message, err.detail)
                });
                prepare_blockers.push(format!("[footprint_generation_failed] {}", footprint.message));
                let hash = geometry_hash.clone().unwrap_or_else(|| ir_geometry_hash(ir));
                footprint.geometry = geometry_summary_from_ir(
                    ir,
                    &hash,
                    false,
                    "lcsc_ir",
                    "IR 几何可用，但候选封装编译未成功；正式入库仍被阻断。",
                );
                if let Ok(snapshot_path) =
                    write_geometry_snapshot(&base, &mut draft, &footprint, Some(ir))
                {
                    footprint.geometry_snapshot_path = snapshot_path;
                }
            }
        }
    } else {
        // No local reuse and no IR geometry to generate from.
        footprint.source = "none".to_string();
        footprint.match_status = if draft.input.source == "manual" {
            "manual".to_string()
        } else {
            matched.status.clone()
        };
        footprint.generation_status = "not_requested".to_string();
        footprint.message = if draft.input.source == "manual" {
            "手工来源：未提供立创/EasyEDA IR，且未找到可复用的本地封装；几何检查缺少依据。".to_string()
        } else {
            format!("未能取得候选封装：{}", matched.message)
        };
        footprint.generation_message = Some(footprint.message.clone());
        footprint.geometry = geometry_summary_unavailable(
            "候选封装不可用或缺少 IR 几何，无法执行封装检查。",
        );
        prepare_blockers.push(format!("[footprint_candidate_unavailable] {}", footprint.message));
    }

    // Template binding for the selected/generated/requested footprint names.
    let mut template_names: Vec<String> = Vec::new();
    push_unique(&mut template_names, footprint.requested_name.clone());
    push_unique(&mut template_names, footprint.generated_name.clone());
    if let Some(selected) = footprint.selected_name.as_deref() {
        push_unique(&mut template_names, selected.to_string());
    }
    if let Some(ir) = ir_opt.as_ref() {
        push_unique(&mut template_names, ir.footprint_name.clone());
        push_unique(&mut template_names, ir.package_raw.clone());
    }
    match_and_bind_template(app, &mut draft, &template_names);

    if draft.footprint.needs_promotion {
        let dra_dir = storage
            .dra_dirs
            .iter()
            .map(|value| value.trim())
            .find(|value| !value.is_empty() && Path::new(value).is_dir());
        let psm_dir = storage
            .psm_dirs
            .iter()
            .map(|value| value.trim())
            .find(|value| !value.is_empty() && Path::new(value).is_dir());
        if dra_dir.is_none() && psm_dir.is_none() {
            prepare_blockers.push(
                "[footprint_library_not_configured] 未配置可写的 DRA/PSM 封装库目录，无法在步骤 4 提升正式封装。"
                    .to_string(),
            );
        }
    }

    draft.footprint = footprint;
    draft.search_message = if source_error.is_some() {
        source_error.as_ref().map(|issue| issue.message.clone())
    } else {
        draft.search_message.clone()
    };
    if let Some(issue) = source_error.as_ref() {
        draft.warnings.push(issue.clone());
    }
    if draft.datasheet.staged_path.is_some() || draft.datasheet.status == "staged" || draft.datasheet.status == "manual_staged" {
        // keep
    } else {
        prepare_blockers.push(format!(
            "[datasheet_{}] {}",
            draft.datasheet.status, draft.datasheet.message
        ));
    }
    draft.blockers = prepare_blockers;
    draft.status = DRAFT_STATUS_CANDIDATE_PREPARED.to_string();
    // Geometry snapshot is required for traceability even when generation failed.
    if draft.footprint.geometry_snapshot_path.is_none() {
        let footprint_snapshot = draft.footprint.clone();
        if let Ok(Some(path)) =
            write_geometry_snapshot(&base, &mut draft, &footprint_snapshot, ir_opt.as_ref())
        {
            draft.footprint.geometry_snapshot_path = Some(path);
        }
    }
    save_draft(&base, &mut draft)?;
    Ok(draft)
}

fn write_geometry_snapshot(
    base: &Path,
    draft: &mut CisEntryDraft,
    footprint: &CisDraftFootprint,
    ir: Option<&LcscComponentIr>,
) -> CommandResult<Option<String>> {
    let dir = staging_footprint_root(base, &draft.draft_id);
    fs::create_dir_all(&dir).ok();
    let path = dir.join("geometry-snapshot.json");
    let snapshot = json!({
        "schemaVersion": GATE_SCHEMA_VERSION,
        "draftId": draft.draft_id,
        "capturedAt": now_ms(),
        "footprintName": footprint.selected_name.clone().unwrap_or_else(|| footprint.generated_name.clone()),
        "generationStatus": footprint.generation_status,
        "matchStatus": footprint.match_status,
        "geometry": footprint.geometry,
        "files": footprint.files,
        "irSnapshotPath": footprint.ir_snapshot_path,
        "hasIr": ir.is_some(),
    });
    write_json_atomic(&path, &snapshot)?;
    Ok(Some(path.to_string_lossy().to_string()))
}

// -- Step 3: validation ------------------------------------------------------

fn check_item(
    group: &str,
    category: &str,
    key: &str,
    label: &str,
    source: &str,
    object: &str,
    criticality: &str,
    required: bool,
) -> CisCheckItem {
    CisCheckItem {
        key: key.to_string(),
        group: group.to_string(),
        category: category.to_string(),
        label: label.to_string(),
        source: source.to_string(),
        object: object.to_string(),
        expected: None,
        actual: None,
        tolerance: None,
        unit: String::new(),
        status: "not_checked".to_string(),
        criticality: criticality.to_string(),
        required,
        reason_code: String::new(),
        reason_detail: String::new(),
        message: String::new(),
        evidence: None,
        column: None,
        template_id: None,
        template_parameter_key: None,
    }
}

fn set_check_status(item: &mut CisCheckItem, status: &str, reason_code: &str, message: &str) {
    item.status = status.to_string();
    item.reason_code = reason_code.to_string();
    item.reason_detail = String::new();
    item.message = message.to_string();
}

fn compare_check(
    mut item: CisCheckItem,
    pass: bool,
    expected: impl Into<String>,
    actual: impl Into<String>,
    reason_code_fail: &str,
    message_fail: &str,
) -> CisCheckItem {
    item.expected = Some(expected.into());
    item.actual = Some(actual.into());
    if pass {
        set_check_status(&mut item, "pass", "", "");
    } else {
        set_check_status(&mut item, "fail", reason_code_fail, message_fail);
    }
    item
}

fn parse_temperature_range(raw: &str) -> Option<(f64, f64)> {
    let cleaned = raw
        .replace('℃', " ")
        .replace('°', " ")
        .replace('C', " ");
    let mut numbers: Vec<f64> = Vec::new();
    let mut current = String::new();
    let flush = |current: &mut String, numbers: &mut Vec<f64>| {
        let text = current.trim().trim_end_matches('.').to_string();
        current.clear();
        if text.is_empty() {
            return;
        }
        if let Ok(value) = text.parse::<f64>() {
            if value.is_finite() {
                numbers.push(value);
            }
        }
    };
    for ch in cleaned.chars() {
        if ch.is_ascii_digit() || ch == '-' || ch == '+' || ch == '.' {
            if (ch == '-' || ch == '+') && !current.is_empty() {
                flush(&mut current, &mut numbers);
            }
            current.push(ch);
        } else {
            flush(&mut current, &mut numbers);
        }
    }
    flush(&mut current, &mut numbers);
    if numbers.len() >= 2 {
        Some((numbers[0], numbers[1]))
    } else {
        None
    }
}

fn validate_gbk_fields(
    fields: &BTreeMap<String, Option<String>>,
    charset: &str,
) -> Vec<(String, String)> {
    if !charset.eq_ignore_ascii_case("gbk") {
        return Vec::new();
    }
    let mut out = Vec::new();
    for (field, value) in fields {
        let Some(text) = value.as_deref() else {
            continue;
        };
        if let Err(err) = encoding::validate_gbk_text(text) {
            out.push((field.clone(), format!("{} {}", err.message, err.detail)));
        }
    }
    out
}

fn field_text_ci(fields: &BTreeMap<String, Option<String>>, name: &str) -> Option<String> {
    fields
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .and_then(|(_, value)| value.as_deref())
        .map(str::trim)
        .filter(|value| !value.is_empty() && !fields::is_required_placeholder(value))
        .map(str::to_string)
}

fn sibling_batch_duplicate_fields(base: &Path, draft: &CisEntryDraft) -> Vec<String> {
    let Some(batch_id) = draft.batch_id.as_deref().filter(|value| !value.trim().is_empty())
    else {
        return Vec::new();
    };
    let root = drafts_root(base);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out: Vec<String> = Vec::new();
    let mpn = field_text_ci(&draft.fields, "原厂料号");
    let manufacturer = field_text_ci(&draft.fields, "厂家");
    let material_code = field_text_ci(&draft.fields, "物料编码");
    let schematic = field_text_ci(&draft.fields, "Schematic_Part");
    let mut pair_dup = false;
    for entry in entries.flatten() {
        let path = entry.path().join("draft.json");
        if !path.is_file() {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let Ok(other) = serde_json::from_str::<CisEntryDraft>(&text) else {
            continue;
        };
        if other.draft_id == draft.draft_id
            || other.batch_id.as_deref() != Some(batch_id)
            || other.table != draft.table
            || other.classification_id != draft.classification_id
            || matches!(
                other.status.as_str(),
                DRAFT_STATUS_INSERTED | "committed_promotion_failed"
            )
        {
            continue;
        }
        let other_mpn = field_text_ci(&other.fields, "原厂料号");
        let other_manufacturer = field_text_ci(&other.fields, "厂家");
        if let (Some(a), Some(b), Some(c), Some(d)) = (
            mpn.as_deref(),
            manufacturer.as_deref(),
            other_mpn.as_deref(),
            other_manufacturer.as_deref(),
        ) {
            if a.eq_ignore_ascii_case(c) && b.eq_ignore_ascii_case(d) {
                push_unique(&mut out, "pair".to_string());
                pair_dup = true;
            }
        }
        if let (Some(a), Some(b)) = (mpn.as_deref(), other_mpn.as_deref()) {
            if a.eq_ignore_ascii_case(b) && !pair_dup {
                push_unique(&mut out, "mpn".to_string());
            }
        }
        if let (Some(a), Some(b)) = (material_code.as_deref(), field_text_ci(&other.fields, "物料编码").as_deref()) {
            if a.eq_ignore_ascii_case(b) {
                push_unique(&mut out, "material_code".to_string());
            }
        }
        if let (Some(a), Some(b)) = (schematic.as_deref(), field_text_ci(&other.fields, "Schematic_Part").as_deref()) {
            if a.eq_ignore_ascii_case(b) {
                push_unique(&mut out, "schematic_part".to_string());
            }
        }
    }
    out
}

fn schema_check_items(
    columns: &[CisColumnMeta],
    fields: &BTreeMap<String, Option<String>>,
    charset: &str,
    preview_row: &CisEntryRowResult,
) -> (Vec<CisCheckItem>, CisGateDuplicateInfo) {
    let mut items = Vec::new();

    let mut classification = check_item(
        "schema",
        "schema",
        "schema.classification",
        "分类与数据表匹配",
        "database",
        "classification",
        "critical",
        true,
    );
    classification.expected = Some("classification_id 对应实际分类表".to_string());
    classification.actual = Some(format!(
        "resolved, charset={}",
        charset.to_uppercase()
    ));
    set_check_status(&mut classification, "pass", "", "");
    items.push(classification);

    let non_gbk_errors: Vec<&CisRowIssue> = preview_row
        .errors
        .iter()
        .filter(|issue| !issue.code.contains("GBK"))
        .collect();
    let gbk_errors = validate_gbk_fields(fields, charset);
    let gbk_issue_errors: Vec<&CisRowIssue> = preview_row
        .errors
        .iter()
        .filter(|issue| issue.code.contains("GBK"))
        .collect();

    let mut field_check = check_item(
        "schema",
        "schema",
        "schema.fields",
        "数据库字段合法性（类型/长度/枚举/必填/占位值）",
        "database",
        "row",
        "critical",
        true,
    );
    if non_gbk_errors.is_empty() {
        field_check.expected = Some("无字段校验错误".to_string());
        field_check.actual = Some("0 errors".to_string());
        set_check_status(&mut field_check, "pass", "", "");
    } else {
        let first = non_gbk_errors[0];
        field_check.expected = Some("无字段校验错误".to_string());
        field_check.actual = Some(format!("{} 项错误", non_gbk_errors.len()));
        set_check_status(
            &mut field_check,
            "fail",
            &first.code,
            &non_gbk_errors
                .iter()
                .take(8)
                .map(|issue| format!("{}: {}", issue.code, issue.message))
                .collect::<Vec<_>>()
                .join("；"),
        );
        field_check.column = first.column.clone();
        field_check.reason_detail = non_gbk_errors
            .iter()
            .filter_map(|issue| issue.column.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
    }
    items.push(field_check);

    let mut gbk_check = check_item(
        "schema",
        "schema",
        "schema.gbk",
        "GBK 严格编码校验",
        "database",
        "row",
        "critical",
        true,
    );
    if charset.eq_ignore_ascii_case("gbk") {
        if gbk_errors.is_empty() && gbk_issue_errors.is_empty() {
            gbk_check.expected = Some("全部字段可严格编码为 GBK".to_string());
            gbk_check.actual = Some("0 invalid chars".to_string());
            set_check_status(&mut gbk_check, "pass", "", "");
        } else {
            let detail = gbk_errors
                .iter()
                .map(|(field, message)| format!("{field}: {message}"))
                .chain(gbk_issue_errors.iter().map(|issue| issue.message.clone()))
                .take(8)
                .collect::<Vec<_>>()
                .join("；");
            gbk_check.expected = Some("全部字段可严格编码为 GBK".to_string());
            gbk_check.actual = Some("存在不可编码字符".to_string());
            set_check_status(&mut gbk_check, "fail", "CIS_DB_GBK_ENCODE_FAILED", &detail);
        }
    } else {
        gbk_check.status = "not_applicable".to_string();
        gbk_check.required = false;
        gbk_check.reason_code = "charset_not_gbk".to_string();
        gbk_check.message = format!("当前表字符集为 {charset}，不适用 GBK 严格校验。");
    }
    items.push(gbk_check);

    let code_column = columns
        .iter()
        .find(|column| column.name.eq_ignore_ascii_case("物料编码"));
    let mut code_check = check_item(
        "schema",
        "schema",
        "schema.material_code",
        "物料编码 13 位格式校验",
        "database",
        "物料编码",
        "critical",
        false,
    );
    if let Some(column) = code_column {
        match field_text(fields, &column.name) {
            Some(value) => {
                code_check.required = true;
                let valid = material_code::is_valid_material_code(value);
                code_check = compare_check(
                    code_check,
                    valid,
                    "DD.DD.DD.DDDD（13 位）",
                    value,
                    "CIS_DB_MATERIAL_CODE_INVALID",
                    "物料编码必须为 13 位格式：DD.DD.DD.DDDD。",
                );
                code_check.column = Some(column.name.clone());
            }
            None => {
                code_check.expected = Some("DD.DD.DD.DDDD（13 位）".to_string());
                set_check_status(
                    &mut code_check,
                    "not_checked",
                    "material_code_blank",
                    "物料编码为空，无法校验 13 位格式；其他必填/取号校验由字段校验负责。",
                );
                code_check.column = Some(column.name.clone());
            }
        }
    } else {
        code_check.status = "not_applicable".to_string();
        code_check.reason_code = "column_absent".to_string();
        code_check.message = "目标表不存在物料编码列。".to_string();
    }
    items.push(code_check);

    let duplicate_info: CisGateDuplicateInfo = (&preview_row.duplicates).into();
    let pair_duplicated = !duplicate_info.pair_matches.is_empty();
    let duplicate_specs: [(&str, &str, usize, bool); 4] = [
        (
            "schema.duplicates_mpn",
            "原厂料号单表查重",
            duplicate_info.mpn_matches.len(),
            false,
        ),
        (
            "schema.duplicates_pair",
            "原厂料号+厂家组合查重",
            duplicate_info.pair_matches.len(),
            true,
        ),
        (
            "schema.duplicates_material_code",
            "物料编码单表查重",
            duplicate_info.material_code_matches.len(),
            true,
        ),
        (
            "schema.duplicates_schematic",
            "Schematic_Part 单表查重",
            duplicate_info.schematic_part_matches.len(),
            true,
        ),
    ];
    for (key, label, count, hard) in duplicate_specs {
        let mut item = check_item(
            "schema",
            "duplicates",
            key,
            label,
            "database",
            "table",
            "critical",
            true,
        );
        item.expected = Some("0 existing matches".to_string());
        item.actual = Some(format!("{count} existing matches"));
        if count == 0 {
            set_check_status(&mut item, "pass", "", "");
        } else if !hard && !pair_duplicated {
            // Same MPN with a different manufacturer is a reviewable duplicate,
            // not a silent pass and not a hard block.
            item.criticality = "non_critical".to_string();
            set_check_status(
                &mut item,
                "review",
                "duplicate_mpn_review",
                &format!(
                    "{label} 命中 {count} 条已有记录（原厂料号+厂家组合不重复）；请在步骤 4 人工确认是否为不同器件并填写原因。"
                ),
            );
        } else {
            set_check_status(
                &mut item,
                "fail",
                "duplicate_conflict",
                &format!(
                    "{label} 命中 {count} 条已有记录；数据库为 INSERT-only，无法覆盖或合并已有记录。"
                ),
            );
        }
        items.push(item);
    }
    let batch_fields = &duplicate_info.batch_duplicate_fields;
    let batch_hard = batch_fields.iter().any(|field| {
        matches!(field.as_str(), "pair" | "material_code" | "schematic_part")
    });
    let batch_mpn_only = !batch_fields.is_empty() && !batch_hard;
    let mut batch_dup = check_item(
        "schema",
        "duplicates",
        "schema.duplicates_batch",
        "批内重复校验",
        "database",
        "batch",
        if batch_mpn_only { "non_critical" } else { "critical" },
        true,
    );
    batch_dup.expected = Some("批内无重复字段".to_string());
    batch_dup.actual = Some(if batch_fields.is_empty() {
        "0 duplicates".to_string()
    } else {
        batch_fields.join(", ")
    });
    if batch_fields.is_empty() {
        set_check_status(&mut batch_dup, "pass", "", "");
    } else if batch_hard {
        set_check_status(
            &mut batch_dup,
            "fail",
            "batch_duplicate",
            "批内存在重复的原厂料号+厂家/物料编码/Schematic_Part，禁止同批写入。",
        );
    } else {
        set_check_status(
            &mut batch_dup,
            "review",
            "batch_duplicate_mpn_review",
            "批内存在相同原厂料号（厂家不同或未填写），请在步骤 4 人工确认是否为不同器件并填写原因。",
        );
    }
    items.push(batch_dup);

    (items, duplicate_info)
}

fn parameter_check_items(
    columns: &[CisColumnMeta],
    fields: &BTreeMap<String, Option<String>>,
) -> Vec<CisCheckItem> {
    let mut items = Vec::new();

    let mut identity = check_item(
        "parameter",
        "identity",
        "parameter.identity",
        "原厂料号与厂家完整性",
        "database",
        "identity",
        "critical",
        true,
    );
    let mpn = field_text(fields, "原厂料号");
    let manufacturer = field_text(fields, "厂家");
    let mpn_valid = mpn.is_some_and(|value| !fields::is_required_placeholder(value));
    let manufacturer_valid =
        manufacturer.is_some_and(|value| !fields::is_required_placeholder(value));
    if mpn_valid && manufacturer_valid {
        identity.expected = Some("原厂料号 + 厂家均为有效值".to_string());
        identity.actual = Some(format!(
            "{} / {}",
            mpn.unwrap_or(""),
            manufacturer.unwrap_or("")
        ));
        set_check_status(&mut identity, "pass", "", "");
    } else {
        identity.expected = Some("原厂料号 + 厂家均为有效值".to_string());
        identity.actual = Some(format!(
            "原厂料号={}；厂家={}",
            mpn.unwrap_or("(空)"),
            manufacturer.unwrap_or("(空)")
        ));
        set_check_status(
            &mut identity,
            "fail",
            "identity_missing",
            "原厂料号或厂家缺失/为占位值，无法作为工程语义校验基础。",
        );
    }
    items.push(identity);

    if columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case("安装方式"))
    {
        let mut install = check_item(
            "parameter",
            "consistency",
            "parameter.install_method",
            "安装方式规范化与取值",
            "database",
            "安装方式",
            "non_critical",
            true,
        );
        match field_text(fields, "安装方式") {
            Some(value) => {
                let normalized = fields::normalize_install_method(value);
                install.expected = Some("SMT 或 插件".to_string());
                install.actual = Some(value.to_string());
                install.column = Some("安装方式".to_string());
                if normalized.is_some() {
                    set_check_status(&mut install, "pass", "", "");
                } else {
                    set_check_status(
                        &mut install,
                        "fail",
                        "install_method_invalid",
                        "安装方式无法规范化为 SMT 或 插件。",
                    );
                }
            }
            None => {
                install.expected = Some("SMT 或 插件".to_string());
                install.actual = Some("(空)".to_string());
                set_check_status(
                    &mut install,
                    "unable",
                    "install_method_blank",
                    "安装方式为空，需要人工确认。",
                );
                install.column = Some("安装方式".to_string());
            }
        }
        items.push(install);
    } else {
        let mut install = check_item(
            "parameter",
            "consistency",
            "parameter.install_method",
            "安装方式规范化与取值",
            "database",
            "安装方式",
            "non_critical",
            false,
        );
        set_check_status(
            &mut install,
            "not_applicable",
            "column_absent",
            "目标表不存在安装方式列。",
        );
        items.push(install);
    }

    if columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case("PIN数"))
    {
        let mut pin_count = check_item(
            "parameter",
            "consistency",
            "parameter.pin_count",
            "PIN 数为正整数",
            "database",
            "PIN数",
            "non_critical",
            true,
        );
        pin_count.column = Some("PIN数".to_string());
        match field_text(fields, "PIN数") {
            Some(value) => {
                pin_count.expected = Some("正整数".to_string());
                pin_count.actual = Some(value.to_string());
                match value.trim().parse::<u32>() {
                    Ok(number) if number > 0 => set_check_status(&mut pin_count, "pass", "", ""),
                    Ok(_) => set_check_status(
                        &mut pin_count,
                        "fail",
                        "pin_count_non_positive",
                        "PIN数必须大于 0。",
                    ),
                    Err(_) => set_check_status(
                        &mut pin_count,
                        "unable",
                        "pin_count_unparseable",
                        "PIN数无法解析为整数，需要人工确认。",
                    ),
                }
            }
            None => {
                pin_count.expected = Some("正整数".to_string());
                pin_count.actual = Some("(空)".to_string());
                set_check_status(
                    &mut pin_count,
                    "not_checked",
                    "field_blank",
                    "PIN数为空，未执行数值校验。",
                );
                pin_count.required = false;
            }
        }
        items.push(pin_count);
    }

    if columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case("工作温度"))
    {
        let mut temp = check_item(
            "parameter",
            "consistency",
            "parameter.temperature_range",
            "工作温度上下限顺序",
            "database",
            "工作温度",
            "non_critical",
            true,
        );
        temp.column = Some("工作温度".to_string());
        match field_text(fields, "工作温度") {
            Some(value) => {
                temp.expected = Some("下限 < 上限".to_string());
                temp.actual = Some(value.to_string());
                match parse_temperature_range(value) {
                    Some((min, max)) if min < max => {
                        set_check_status(&mut temp, "pass", "", "");
                    }
                    Some((min, max)) => {
                        set_check_status(
                            &mut temp,
                            "fail",
                            "temperature_range_invalid",
                            &format!("工作温度下限 {min} 不小于上限 {max}。"),
                        );
                    }
                    None => {
                        set_check_status(
                            &mut temp,
                            "unable",
                            "temperature_unparseable",
                            "工作温度格式无法解析为上下限，需要人工确认。",
                        );
                    }
                }
            }
            None => {
                temp.expected = Some("下限 < 上限".to_string());
                temp.actual = Some("(空)".to_string());
                set_check_status(&mut temp, "not_checked", "field_blank", "工作温度为空。");
                temp.required = false;
            }
        }
        items.push(temp);
    }

    if columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case("精度"))
    {
        let mut tolerance = check_item(
            "parameter",
            "consistency",
            "parameter.tolerance_range",
            "精度数值范围",
            "database",
            "精度",
            "non_critical",
            true,
        );
        tolerance.column = Some("精度".to_string());
        match field_text(fields, "精度") {
            Some(value) => {
                tolerance.expected = Some("0 <= 精度 <= 100".to_string());
                tolerance.actual = Some(value.to_string());
                let cleaned: String = value
                    .chars()
                    .filter(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == '-')
                    .collect();
                match cleaned.parse::<f64>() {
                    Ok(number) if (0.0..=100.0).contains(&number) => {
                        set_check_status(&mut tolerance, "pass", "", "");
                    }
                    Ok(number) => {
                        set_check_status(
                            &mut tolerance,
                            "fail",
                            "tolerance_out_of_range",
                            &format!("精度 {number} 超出 0–100 范围。"),
                        );
                    }
                    Err(_) => set_check_status(
                        &mut tolerance,
                        "unable",
                        "tolerance_unparseable",
                        "精度无法解析为数值，需要人工确认。",
                    ),
                }
            }
            None => {
                tolerance.expected = Some("0 <= 精度 <= 100".to_string());
                tolerance.actual = Some("(空)".to_string());
                set_check_status(&mut tolerance, "not_checked", "field_blank", "精度为空。");
                tolerance.required = false;
            }
        }
        items.push(tolerance);
    }

    items
}

fn comparison_criticality(comparison: &crate::footprint_check::FcComparison) -> &'static str {
    let key = comparison.key.as_str();
    let model_3d =
        key.starts_with("model3d") || comparison.category.eq_ignore_ascii_case("model3d");
    if model_3d {
        return "non_critical";
    }
    if comparison.standard_source == "datasheet" {
        "critical"
    } else {
        "non_critical"
    }
}

fn footprint_comparison_to_check(
    comparison: &crate::footprint_check::FcComparison,
    template: &FcTemplate,
    geometry_hash: Option<&str>,
) -> CisCheckItem {
    let board_key = matches!(
        comparison.key.as_str(),
        "refdesSilkPresent"
            | "refdesAssemblyPresent"
            | "refdesTextMatchesRefdes"
            | "refdesTextHeight"
            | "refdesTextLineWidth"
            | "refdesRotation"
            | "refdesPlacement"
            | "refdesInsidePlaceBound"
            | "refdesPadClearance"
    );
    let on_board_scope = comparison.category == "refdes"
        || board_key
        || comparison.reason_code == "library_scope_not_applicable";
    let criticality = comparison_criticality(comparison);
    let mut item = check_item(
        "footprint",
        &comparison.category,
        &format!("footprint.{}", comparison.key),
        &comparison.label,
        if comparison.standard_source.trim().is_empty() {
            "template"
        } else {
            &comparison.standard_source
        },
        &comparison.key,
        criticality,
        !on_board_scope,
    );
    item.expected = (!comparison.expected_display.trim().is_empty())
        .then(|| comparison.expected_display.clone());
    item.actual = (!comparison.measured_display.trim().is_empty())
        .then(|| comparison.measured_display.clone());
    item.tolerance = comparison.tolerance;
    item.unit = comparison.unit.clone();
    item.reason_code = comparison.reason_code.clone();
    item.reason_detail = comparison.reason_detail.clone();
    item.evidence = Some(format!(
        "template={}@{}; geometry={}",
        template.id,
        template.updated_at,
        geometry_hash.unwrap_or("")
    ));
    item.template_id = Some(template.id.clone());
    item.template_parameter_key = Some(comparison.key.clone());
    if on_board_scope {
        set_check_status(
            &mut item,
            "not_applicable",
            "library_scope_not_applicable",
            "板级实例 RefDes 文本规则不适用于本地库封装检查。",
        );
        item.required = false;
    } else {
        let status = match comparison.status.as_str() {
            "pass" | "fail" | "review" | "unable" | "not_checked" | "not_applicable" => {
                comparison.status.as_str()
            }
            _ => "unable",
        };
        item.status = status.to_string();
        item.message = if !comparison.reason_detail.trim().is_empty() {
            comparison.reason_detail.clone()
        } else if !comparison.reason_code.trim().is_empty() {
            comparison.reason_code.clone()
        } else {
            String::new()
        };
    }
    item
}

fn verify_staged_files(files: &[CisDraftFootprintFile]) -> Result<(), String> {
    for file in files {
        let path = Path::new(&file.path);
        if !path.is_file() {
            return Err(format!("候选封装文件缺失：{}", file.relative_path));
        }
        let digest = sha256_file(path).map_err(|err| err.message)?;
        if digest != file.sha256 {
            return Err(format!(
                "候选封装文件哈希已变化：{}（期望 {}，实际 {}）",
                file.relative_path, file.sha256, digest
            ));
        }
    }
    Ok(())
}

fn ir_from_snapshot(draft: &CisEntryDraft) -> Option<LcscComponentIr> {
    let path = draft.footprint.ir_snapshot_path.as_deref()?;
    let bytes = fs::read(path).ok()?;
    serde_json::from_slice::<LcscComponentIr>(&bytes).ok()
}

fn datasheet_evidence_check(draft: &CisEntryDraft) -> CisCheckItem {
    let required = draft.gate_profile.datasheet_required;
    let criticality = if required { "critical" } else { "non_critical" };
    let mut item = check_item(
        "cross_source",
        "evidence",
        "evidence.datasheet",
        "数据手册 PDF 证据有效性（%PDF + 哈希）",
        "datasheet",
        "datasheet",
        criticality,
        required,
    );
    item.evidence = draft.datasheet.staged_path.clone();
    let staged_ok = draft
        .datasheet
        .staged_path
        .as_deref()
        .map(Path::new)
        .filter(|path| path.is_file() && datasheet::is_valid_pdf_file(path))
        .and_then(|path| {
            let digest = sha256_file(path).ok()?;
            if draft
                .datasheet
                .sha256
                .as_deref()
                .is_some_and(|expected| expected != digest)
            {
                None
            } else {
                Some((path.to_path_buf(), digest))
            }
        });
    if let Some((_, digest)) = staged_ok.as_ref() {
        item.expected = Some("有效 %PDF 且哈希与暂存快照一致".to_string());
        item.actual = Some(format!(
            "status={} sha256={}",
            draft.datasheet.status,
            &digest[..digest.len().min(16)]
        ));
        set_check_status(&mut item, "pass", "", "");
        return item;
    }
    item.expected = Some("有效 %PDF 且哈希与暂存快照一致".to_string());
    item.actual = Some(format!(
        "status={}；{}",
        draft.datasheet.status, draft.datasheet.message
    ));
    if required {
        set_check_status(
            &mut item,
            "fail",
            &format!("datasheet_{}", draft.datasheet.status),
            &format!(
                "分类策略要求数据手册证据，但当前未取得有效 PDF：{}",
                draft.datasheet.message
            ),
        );
    } else {
        set_check_status(
            &mut item,
            "not_checked",
            "policy_not_required",
            "当前分类策略未强制要求数据手册证据；未取得有效 PDF 时保持未检查状态，不视为通过。",
        );
        item.required = false;
    }
    item
}

fn cross_source_items(
    draft: &CisEntryDraft,
    columns: &[CisColumnMeta],
    ir: Option<&LcscComponentIr>,
) -> Vec<CisCheckItem> {
    let mut items = Vec::new();

    let mut fp_name = check_item(
        "cross_source",
        "consistency",
        "cross_source.footprint_name",
        "数据库封装名与候选封装一致性",
        "database",
        "PCB_Footprint",
        "non_critical",
        true,
    );
    let field_fp = field_text(&draft.fields, "PCB_Footprint")
        .or_else(|| field_text(&draft.fields, "封装名"));
    let expected_name = draft.footprint.selected_name.as_deref().or_else(|| {
        (!draft.footprint.generated_name.trim().is_empty())
            .then_some(draft.footprint.generated_name.as_str())
    });
    if field_fp.is_none() || expected_name.is_none() {
        fp_name.expected = expected_name.map(str::to_string);
        fp_name.actual = field_fp.map(str::to_string);
        set_check_status(
            &mut fp_name,
            "unable",
            "footprint_name_missing",
            "数据库封装名字段或候选封装名为空，无法比对一致性。",
        );
    } else {
        let field_value = field_fp.unwrap_or("");
        let expected_value = expected_name.unwrap_or("");
        let field_key = footprint_index::normalize_key(field_value);
        let expected_key = footprint_index::normalize_key(expected_value);
        let matches = field_value.eq_ignore_ascii_case(expected_value)
            || (!field_key.is_empty() && field_key == expected_key);
        fp_name.expected = Some(expected_value.to_string());
        fp_name.actual = Some(if matches {
            format!("{field_value} (match)")
        } else {
            format!("{field_value} (conflict)")
        });
        if matches {
            set_check_status(&mut fp_name, "pass", "", "");
        } else {
            set_check_status(
                &mut fp_name,
                "review",
                "footprint_name_mismatch",
                "数据库封装名字段与已选候选封装名不一致，请人工复核或修改字段后重新校验。",
            );
        }
    }
    items.push(fp_name);

    let mut pin_check = check_item(
        "cross_source",
        "consistency",
        "cross_source.pin_count",
        "数据库 PIN 数与立创 IR 焊盘数一致性",
        "lcsc",
        "PIN数",
        "non_critical",
        true,
    );
    let pin_column_exists = columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case("PIN数"));
    let pin_field = field_text(&draft.fields, "PIN数");
    match (pin_column_exists, pin_field, ir) {
        (false, _, _) => {
            set_check_status(
                &mut pin_check,
                "not_applicable",
                "column_absent",
                "目标表不存在 PIN数 列。",
            );
            pin_check.required = false;
        }
        (true, None, _) => {
            pin_check.expected = ir.map(|item| ir_electrical_pin_count(item).to_string());
            pin_check.actual = Some("(空)".to_string());
            set_check_status(&mut pin_check, "not_checked", "field_blank", "PIN数为空。");
            pin_check.required = false;
        }
        (true, Some(value), None) => {
            pin_check.actual = Some(value.to_string());
            set_check_status(
                &mut pin_check,
                "unable",
                "ir_unavailable",
                "缺少立创/EasyEDA IR 引脚数，无法比对。",
            );
            pin_check.required = false;
        }
        (true, Some(value), Some(ir)) => {
            let expected_count = ir_electrical_pin_count(ir);
            let parsed = value.trim().parse::<usize>().ok();
            pin_check.expected = Some(expected_count.to_string());
            pin_check.actual = Some(value.to_string());
            if parsed == Some(expected_count) {
                set_check_status(&mut pin_check, "pass", "", "");
            } else if parsed.is_none() {
                set_check_status(
                    &mut pin_check,
                    "unable",
                    "pin_count_unparseable",
                    "数据库 PIN数 无法解析为整数，无法与 IR 比对。",
                );
            } else {
                set_check_status(
                    &mut pin_check,
                    "review",
                    "pin_count_mismatch",
                    "数据库 PIN数 与立创/EasyEDA IR 有编号焊盘数量不一致，请人工复核。",
                );
            }
        }
    }
    items.push(pin_check);

    let mut mount_check = check_item(
        "cross_source",
        "consistency",
        "cross_source.install_method",
        "数据库安装方式与立创 IR 封装类型一致性",
        "lcsc",
        "安装方式",
        "non_critical",
        true,
    );
    let mount_column_exists = columns
        .iter()
        .any(|column| column.name.eq_ignore_ascii_case("安装方式"));
    let mount_field = field_text(&draft.fields, "安装方式");
    match (mount_column_exists, mount_field, ir) {
        (false, _, _) => {
            set_check_status(
                &mut mount_check,
                "not_applicable",
                "column_absent",
                "目标表不存在安装方式列。",
            );
            mount_check.required = false;
        }
        (true, None, _) => {
            mount_check.expected = ir.map(|item| ir_mount_method(item).to_string());
            mount_check.actual = Some("(空)".to_string());
            set_check_status(&mut mount_check, "not_checked", "field_blank", "安装方式为空。");
            mount_check.required = false;
        }
        (true, Some(value), None) => {
            mount_check.actual = Some(value.to_string());
            set_check_status(
                &mut mount_check,
                "unable",
                "ir_unavailable",
                "缺少立创/EasyEDA IR，无法比对安装方式。",
            );
            mount_check.required = false;
        }
        (true, Some(value), Some(ir)) => {
            let expected_mount = ir_mount_method(ir);
            let normalized = fields::normalize_install_method(value);
            mount_check.expected = Some(expected_mount.to_string());
            mount_check.actual = Some(value.to_string());
            if normalized == Some(expected_mount) {
                set_check_status(&mut mount_check, "pass", "", "");
            } else {
                set_check_status(
                    &mut mount_check,
                    "review",
                    "install_method_mismatch",
                    "数据库安装方式与立创/EasyEDA IR 推断的封装类型不一致，请人工复核。",
                );
            }
        }
    }
    items.push(mount_check);

    items
}

fn aggregate_report(report: &mut CisValidationReport) {
    let mut summary = CisGateSummary::default();
    let mut seen_blockers = BTreeSet::new();
    let mut seen_confirmations = BTreeSet::new();
    for item in report.all_checks() {
        summary.total += 1;
        match item.status.as_str() {
            "pass" => summary.pass += 1,
            "fail" => summary.fail += 1,
            "review" => summary.review += 1,
            "unable" => summary.unable += 1,
            "not_applicable" => summary.not_applicable += 1,
            _ => summary.not_checked += 1,
        }
        if item.status == "pass" || item.status == "not_applicable" {
            continue;
        }
        let hard_block = if item.criticality == "critical" {
            true
        } else if item.status == "fail" {
            !report.gate_profile.allow_non_critical_exception
        } else {
            false
        };
        if hard_block {
            if seen_blockers.insert(item.key.clone()) {
                if item.criticality == "critical" {
                    summary.critical_failures += 1;
                }
                summary.blockers.push(CisGateBlocker {
                    key: item.key.clone(),
                    category: item.category.clone(),
                    label: item.label.clone(),
                    status: item.status.clone(),
                    message: item.message.clone(),
                    reason_code: item.reason_code.clone(),
                    criticality: item.criticality.clone(),
                });
            }
        } else if seen_confirmations.insert(item.key.clone()) {
            summary
                .required_confirmations
                .push(CisGateRequiredConfirmation {
                    key: item.key.clone(),
                    category: item.category.clone(),
                    label: item.label.clone(),
                    status: item.status.clone(),
                    reason_code: item.reason_code.clone(),
                    message: item.message.clone(),
                });
        }
    }
    for key in &report.gate_profile.required_check_keys {
        let item = report.all_checks().find(|item| item.key == *key);
        let satisfied =
            item.is_some_and(|item| item.status == "pass" || item.status == "not_applicable");
        if !satisfied && seen_blockers.insert(format!("policy.required_key:{key}")) {
            summary.critical_failures += 1;
            summary.blockers.push(CisGateBlocker {
                key: format!("policy.required_key:{key}"),
                category: "policy".to_string(),
                label: "分类策略必需检查项".to_string(),
                status: item
                    .map(|item| item.status.clone())
                    .unwrap_or_else(|| "not_checked".to_string()),
                message: format!(
                    "分类门禁策略要求检查项 `{key}` 存在且通过，当前缺失或未通过。"
                ),
                reason_code: "required_check_key_not_passed".to_string(),
                criticality: "critical".to_string(),
            });
        }
    }
    summary.overall_status = if summary.blockers.is_empty() {
        REPORT_STATUS_READY.to_string()
    } else {
        REPORT_STATUS_BLOCKED.to_string()
    };
    report.summary = summary;
}

pub fn run_validation(
    app: &AppHandle,
    payload: CisGateRunValidationPayload,
) -> CommandResult<CisValidationReport> {
    let base = profiles::cis_db_dir(app)?;
    let mut draft = load_draft(&base, &payload.draft_id)?;
    if draft.status == DRAFT_STATUS_INSERTED
        || draft.status == "committed_promotion_failed"
    {
        return Err(gate_error(
            "CIS_GATE_DRAFT_ALREADY_INSERTED",
            "该草稿已入库，不能重新校验。",
            format!("draftId={}, status={}", draft.draft_id, draft.status),
        ));
    }
    let (profile, password) = profiles::load_credentials(&base, &draft.profile_id, None)?;

    if let Some(template_id) = payload
        .template_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        if draft.template_binding.status != "manual"
            || draft.template_binding.template_id.as_deref() != Some(template_id)
        {
            bind_template_manual(app, &mut draft, template_id)?;
            draft.validation_report_id = None;
            draft.validation_fingerprint = None;
        }
    }

    refresh_gate_profile(&base, &mut draft);

    // Re-read classification / schema from the live database (read-only introspection).
    let mut conn = db::connect(&profile, &password)?;
    let classification_row =
        classification::load_classification_by_id(&mut conn, draft.classification_id)?;
    let actual_table = classification_row.actual_table.clone().ok_or_else(|| {
        gate_error(
            "CIS_GATE_CLASSIFICATION_TABLE_MISSING",
            format!(
                "分类 `{}` 指定的数据表 `{}` 不存在。",
                classification_row.material_name, classification_row.database_table
            ),
            format!("classificationId={}", draft.classification_id),
        )
    })?;
    if !actual_table.eq_ignore_ascii_case(&draft.table) {
        return Err(gate_error(
            "CIS_GATE_CLASSIFICATION_TABLE_MISMATCH",
            format!(
                "所选分类对应数据表 `{actual_table}`，与草稿表 `{}` 不一致。",
                draft.table
            ),
            format!("classificationId={}", draft.classification_id),
        ));
    }
    let resolved = schema::resolve_category_table(&mut conn, &actual_table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    let charset = schema::table_charset(&mut conn, &resolved.name)?;
    drop(conn);
    draft.classification = classification_to_gate(&classification_row, &resolved.name);
    draft.table = resolved.name.clone();
    refresh_gate_profile(&base, &mut draft);
    let schema_hash = schema_fingerprint(&columns, &charset);

    // Re-run database/schema validation via existing preview rules.
    let mut preview_row = dataset_preview_row(&profile, &password, &draft)?;
    let sibling_batch_fields = sibling_batch_duplicate_fields(&base, &draft);
    for field in sibling_batch_fields {
        if !preview_row
            .duplicates
            .batch_duplicate_fields
            .iter()
            .any(|existing| existing == &field)
        {
            preview_row.duplicates.batch_duplicate_fields.push(field);
        }
    }
    draft.fields = db_fields_to_btree(&preview_row.fields);
    add_preview_field_sources(&draft.fields, &mut draft.field_sources);
    draft.preview_errors = preview_row.errors.iter().map(Into::into).collect();
    let mut known_warnings: BTreeSet<(String, String, Option<String>)> = draft
        .warnings
        .iter()
        .map(|issue| (issue.code.clone(), issue.message.clone(), issue.column.clone()))
        .collect();
    for warning in &preview_row.warnings {
        let key = (
            warning.code.clone(),
            warning.message.clone(),
            warning.column.clone(),
        );
        if known_warnings.insert(key) {
            draft.warnings.push(CisGateIssue::from(warning));
        }
    }
    draft.duplicates = (&preview_row.duplicates).into();
    if let Some(plan) = preview_row.datasheet_plan.as_ref() {
        apply_preview_plan_to_datasheet(&mut draft, plan);
    }

    let (schema_checks, duplicate_info) =
        schema_check_items(&columns, &draft.fields, &charset, &preview_row);
    draft.duplicates = duplicate_info;
    let parameter_checks = parameter_check_items(&columns, &draft.fields);

    // Template binding / load
    let mut template: Option<FcTemplate> = None;
    let mut template_fp: Option<String> = None;
    let mut template_error: Option<CommandError> = None;
    if matches!(draft.template_binding.status.as_str(), "matched" | "manual") {
        if let Some(id) = draft.template_binding.template_id.clone() {
            match footprint_check::cis_get_template(app, &id) {
                Ok(loaded) => {
                    let fingerprint = template_fingerprint(&loaded);
                    draft.template_binding.template_name = Some(loaded.name.clone());
                    draft.template_binding.template_updated_at = Some(loaded.updated_at);
                    draft.template_binding.template_fingerprint = Some(fingerprint.clone());
                    template = Some(loaded);
                    template_fp = Some(fingerprint);
                }
                Err(err) => {
                    template_error = Some(err);
                    draft.template_binding.status = "missing".to_string();
                    draft.template_binding.template_id = None;
                    draft.template_binding.template_name = None;
                    draft.template_binding.template_updated_at = None;
                    draft.template_binding.template_fingerprint = None;
                }
            }
        }
    }

    // Footprint checks
    let mut footprint_checks: Vec<CisCheckItem> = Vec::new();
    let mut cross_checks: Vec<CisCheckItem> = Vec::new();
    let mut geometry_preview: Option<CisFootprintPreview> = None;
    let policy = draft.gate_profile.clone();
    let footprint_required = policy.footprint_check_required;
    let selected_fp_name = draft
        .footprint
        .selected_name
        .clone()
        .unwrap_or_else(|| draft.footprint.generated_name.clone());

    let mut candidate_check = check_item(
        "footprint",
        "candidate",
        "footprint.candidate_available",
        "候选封装文件可用性",
        "lcsc",
        "footprint",
        if footprint_required {
            "critical"
        } else {
            "non_critical"
        },
        footprint_required,
    );
    let local_reuse_ok = draft.footprint.generation_status == "reused_local"
        && draft.footprint.files.iter().any(|file| file.kind == "dra")
        && draft.footprint.files.iter().any(|file| file.kind == "psm");
    let generated_ok = draft.footprint.generation_status == "generated"
        && draft.footprint.files.iter().any(|file| file.kind == "dra")
        && draft.footprint.files.iter().any(|file| file.kind == "psm");
    let candidate_ok = local_reuse_ok || generated_ok;
    if !footprint_required {
        set_check_status(
            &mut candidate_check,
            "not_applicable",
            "policy_not_required",
            "当前分类策略未强制要求封装检查。",
        );
        candidate_check.required = false;
    } else if candidate_ok {
        candidate_check.expected = Some("暂存/本地候选包含 .dra 与 .psm".to_string());
        candidate_check.actual = Some(format!(
            "{}（{} 个文件）",
            draft.footprint.generation_status,
            draft.footprint.files.len()
        ));
        set_check_status(&mut candidate_check, "pass", "", "");
    } else {
        candidate_check.expected = Some("暂存/本地候选包含 .dra 与 .psm".to_string());
        candidate_check.actual = Some(format!(
            "{}：{}",
            draft.footprint.generation_status, draft.footprint.message
        ));
        set_check_status(
            &mut candidate_check,
            "fail",
            &format!("footprint_{}", draft.footprint.generation_status),
            &draft.footprint.message,
        );
    }
    footprint_checks.push(candidate_check);

    let mut match_check = check_item(
        "footprint",
        "candidate",
        "footprint.local_match",
        "本地封装匹配/冲突状态",
        "manual",
        "footprint",
        if footprint_required {
            "critical"
        } else {
            "non_critical"
        },
        footprint_required,
    );
    let match_ok = matches!(
        draft.footprint.match_status.as_str(),
        "exact_reused" | "alias_reused" | "generated" | "no_match" | "not_configured"
    ) || (draft.footprint.match_status == "manual" && draft.input.source == "manual")
        || (draft.footprint.match_status == "needs_confirmation" && local_reuse_ok);
    if !footprint_required {
        set_check_status(
            &mut match_check,
            "not_applicable",
            "policy_not_required",
            "当前分类策略未强制要求封装检查。",
        );
        match_check.required = false;
    } else if match_ok {
        match_check.expected = Some("无未解决的名称冲突/多候选".to_string());
        match_check.actual = Some(draft.footprint.match_status.clone());
        set_check_status(&mut match_check, "pass", "", "");
    } else {
        match_check.expected = Some("无未解决的名称冲突/多候选".to_string());
        match_check.actual = Some(draft.footprint.match_status.clone());
        let reason = if draft.footprint.match_status == "name_conflict" {
            "footprint_name_conflict"
        } else if draft.footprint.match_status == "needs_confirmation" {
            "footprint_candidate_confirmation_required"
        } else {
            "footprint_candidate_unavailable"
        };
        set_check_status(&mut match_check, "fail", reason, &draft.footprint.message);
    }
    footprint_checks.push(match_check);

    let mut geometry_check = check_item(
        "footprint",
        "geometry",
        "footprint.geometry_snapshot",
        "候选封装几何快照可用性",
        "lcsc",
        "footprint",
        if footprint_required {
            "critical"
        } else {
            "non_critical"
        },
        footprint_required,
    );
    let geometry_available = draft.footprint.geometry.source != "unavailable"
        && draft.footprint.geometry.geometry_hash.is_some();
    if !footprint_required {
        set_check_status(
            &mut geometry_check,
            "not_applicable",
            "policy_not_required",
            "当前分类策略未强制要求封装检查。",
        );
        geometry_check.required = false;
    } else if geometry_available {
        let hash_text = draft
            .footprint
            .geometry
            .geometry_hash
            .clone()
            .unwrap_or_default();
        geometry_check.expected = Some("已生成几何快照与哈希".to_string());
        geometry_check.actual = Some(format!(
            "hash={} pads={} graphics={} basis={}",
            &hash_text[..hash_text.len().min(12)],
            draft.footprint.geometry.pad_count,
            draft.footprint.geometry.graphic_count,
            draft.footprint.geometry.source
        ));
        geometry_check.evidence = draft.footprint.geometry_snapshot_path.clone();
        set_check_status(&mut geometry_check, "pass", "", "");
    } else {
        geometry_check.expected = Some("已生成几何快照与哈希".to_string());
        geometry_check.actual = Some("unavailable".to_string());
        set_check_status(
            &mut geometry_check,
            "unable",
            "geometry_snapshot_unavailable",
            &format!(
                "未能生成候选封装几何快照：{}",
                draft.footprint.geometry.basis_message
            ),
        );
    }
    footprint_checks.push(geometry_check);

    let mut template_check = check_item(
        "footprint",
        "template",
        "footprint.template_binding",
        "Footprint Check 模板绑定",
        "template",
        "template",
        if policy.footprint_template_required {
            "critical"
        } else {
            "non_critical"
        },
        policy.footprint_template_required,
    );
    let template_bound = template.is_some();
    if !template_bound && !policy.footprint_template_required {
        set_check_status(
            &mut template_check,
            "not_applicable",
            "policy_not_required",
            "当前分类策略未强制要求 Footprint Check 模板。",
        );
        template_check.required = false;
    } else if template_bound {
        let loaded = template.as_ref().unwrap();
        template_check.expected = Some("已绑定可用模板".to_string());
        template_check.actual = Some(format!("{} ({})", loaded.name, loaded.id));
        template_check.evidence = template_fp.clone();
        set_check_status(&mut template_check, "pass", "", "");
    } else {
        template_check.expected = Some("已绑定可用模板".to_string());
        template_check.actual = Some(draft.template_binding.status.clone());
        let reason = if draft.template_binding.status == "multiple" {
            "footprint_template_multiple"
        } else {
            "footprint_template_missing"
        };
        let message = template_error
            .as_ref()
            .map(|err| format!("{}：{}", draft.template_binding.message, err.message))
            .unwrap_or_else(|| draft.template_binding.message.clone());
        set_check_status(&mut template_check, "fail", reason, &message);
    }
    footprint_checks.push(template_check);

    let mut promotion_check = check_item(
        "footprint",
        "promotion",
        "footprint.promotion_target",
        "正式封装库提升目标可用性",
        "manual",
        "footprint",
        "critical",
        draft.footprint.needs_promotion,
    );
    if !draft.footprint.needs_promotion {
        set_check_status(
            &mut promotion_check,
            "not_applicable",
            "promotion_not_required",
            "无需提升暂存封装（本地复用或未生成暂存封装）。",
        );
        promotion_check.required = false;
    } else {
        let storage = settings::load_settings(&base);
        let has_dra = storage
            .dra_dirs
            .iter()
            .any(|value| !value.trim().is_empty() && Path::new(value.trim()).is_dir());
        let has_psm = storage
            .psm_dirs
            .iter()
            .any(|value| !value.trim().is_empty() && Path::new(value.trim()).is_dir());
        if has_dra || has_psm {
            promotion_check.expected = Some("已配置可写的 DRA/PSM 封装库目录".to_string());
            promotion_check.actual =
                Some(format!("draConfigured={has_dra}, psmConfigured={has_psm}"));
            set_check_status(&mut promotion_check, "pass", "", "");
        } else {
            promotion_check.expected = Some("已配置可写的 DRA/PSM 封装库目录".to_string());
            promotion_check.actual = Some("未配置".to_string());
            set_check_status(
                &mut promotion_check,
                "fail",
                "footprint_library_not_configured",
                "未配置可写的 DRA/PSM 封装库目录，无法在步骤 4 提升暂存封装。",
            );
        }
    }
    footprint_checks.push(promotion_check);

    let mut file_check = check_item(
        "footprint",
        "files",
        "footprint.file_hashes",
        "候选封装文件完整性（SHA-256）",
        "manual",
        "footprint",
        if footprint_required {
            "critical"
        } else {
            "non_critical"
        },
        footprint_required && !draft.footprint.files.is_empty(),
    );
    if draft.footprint.files.is_empty() {
        if footprint_required {
            file_check.expected = Some("候选封装文件哈希列表".to_string());
            file_check.actual = Some("无文件".to_string());
            set_check_status(
                &mut file_check,
                "fail",
                "footprint_files_missing",
                "候选封装没有可校验的文件。",
            );
        } else {
            set_check_status(
                &mut file_check,
                "not_applicable",
                "policy_not_required",
                "当前分类策略未强制要求封装检查。",
            );
            file_check.required = false;
        }
    } else {
        match verify_staged_files(&draft.footprint.files) {
            Ok(()) => {
                file_check.expected = Some("全部文件存在且哈希一致".to_string());
                file_check.actual = Some(format!(
                    "{} files verified",
                    draft.footprint.files.len()
                ));
                set_check_status(&mut file_check, "pass", "", "");
            }
            Err(detail) => {
                file_check.expected = Some("全部文件存在且哈希一致".to_string());
                file_check.actual = Some("哈希/文件不一致".to_string());
                set_check_status(&mut file_check, "fail", "footprint_file_changed", &detail);
            }
        }
    }
    footprint_checks.push(file_check);

    let ir_opt = ir_from_snapshot(&draft);
    if footprint_required && template_bound && geometry_available {
        let template_ref = template.as_ref().unwrap();
        match ir_opt.as_ref() {
            Some(ir) => {
                let expected_hash = ir_geometry_hash(ir);
                let hash_ok = draft
                    .footprint
                    .geometry
                    .geometry_hash
                    .as_deref()
                    .map(|hash| hash == expected_hash)
                    .unwrap_or(false);
                if !hash_ok {
                    let mut check = check_item(
                        "footprint",
                        "geometry",
                        "footprint.geometry_fingerprint",
                        "几何快照哈希复核",
                        "lcsc",
                        "footprint",
                        "critical",
                        true,
                    );
                    check.expected = draft.footprint.geometry.geometry_hash.clone();
                    check.actual = Some(expected_hash);
                    set_check_status(
                        &mut check,
                        "fail",
                        "geometry_snapshot_changed",
                        "IR 快照内容与记录的几何哈希不一致，请重新执行步骤 2。",
                    );
                    footprint_checks.push(check);
                } else {
                    match footprint_check::cis_evaluate_library_group(
                        &selected_fp_name,
                        Some(template_ref),
                        ir,
                        draft.footprint.geometry.model3d_present,
                    ) {
                        Ok(evaluation) => {
                            let applicable_count = evaluation
                                .result
                                .comparisons
                                .iter()
                                .filter(|comparison| {
                                    comparison.status != "not_applicable"
                                        && comparison.category != "refdes"
                                })
                                .count();
                            if applicable_count == 0 {
                                let mut empty_check = check_item(
                                    "footprint",
                                    "template",
                                    "footprint.template_parameters",
                                    "模板启用检查项",
                                    "template",
                                    "template",
                                    "critical",
                                    true,
                                );
                                empty_check.expected =
                                    Some("至少 1 个启用的适用检查项".to_string());
                                empty_check.actual = Some(
                                    "0 个（仅含板级 RefDes 规则或未启用参数）".to_string(),
                                );
                                set_check_status(
                                    &mut empty_check,
                                    "unable",
                                    "template_has_no_applicable_parameters",
                                    "模板没有可用于本地库封装的参数；请配置至少一个启用参数。",
                                );
                                footprint_checks.push(empty_check);
                            }
                            for comparison in &evaluation.result.comparisons {
                                footprint_checks.push(footprint_comparison_to_check(
                                    comparison,
                                    template_ref,
                                    draft.footprint.geometry.geometry_hash.as_deref(),
                                ));
                            }
                            geometry_preview = Some(CisFootprintPreview {
                                footprint_name: evaluation.group.footprint_name.clone(),
                                mount_type: evaluation.group.mount_type.clone(),
                                pin_count: evaluation.group.pin_count,
                                pads: evaluation.group.pins.clone(),
                                package_geometry: evaluation.group.package_geometry.clone(),
                                model3d: evaluation.group.model3d.clone(),
                                diagnostics: evaluation.group.diagnostics.clone(),
                            });
                        }
                        Err(err) => {
                            let mut eval_check = check_item(
                                "footprint",
                                "evaluation",
                                "footprint.evaluation",
                                "Footprint Check 评估执行",
                                "template",
                                "footprint",
                                "critical",
                                true,
                            );
                            set_check_status(
                                &mut eval_check,
                                "unable",
                                &err.code,
                                &format!("封装评估内核执行失败：{}", err.message),
                            );
                            footprint_checks.push(eval_check);
                        }
                    }
                }
            }
            None => {
                let mut check = check_item(
                    "footprint",
                    "geometry",
                    "footprint.geometry_fingerprint",
                    "几何快照哈希复核",
                    "lcsc",
                    "footprint",
                    "critical",
                    true,
                );
                set_check_status(
                    &mut check,
                    "unable",
                    "ir_snapshot_missing",
                    "无法读取步骤 2 保存的立创/EasyEDA IR 快照，请重新执行步骤 2。",
                );
                footprint_checks.push(check);
            }
        }
    }

    // Datasheet evidence + archive path checks
    let ds_check = datasheet_evidence_check(&draft);
    let has_staged_pdf = ds_check.status == "pass";
    if draft.gate_profile.datasheet_required && draft.gate_profile.require_archive_path {
        let relative = draft.datasheet.relative_path.clone();
        let mut path_check = check_item(
            "cross_source",
            "evidence",
            "evidence.datasheet_path",
            "数据手册归档相对路径",
            "database",
            "规格书",
            "critical",
            true,
        );
        path_check.expected = Some("符合规则的 NAS 归档相对路径".to_string());
        path_check.actual = relative.clone().or_else(|| {
            draft.datasheet.plan_status.clone()
        });
        if relative.is_none() {
            set_check_status(
                &mut path_check,
                "fail",
                "datasheet_archive_path_missing",
                &format!(
                    "未能构造规格书归档路径：{}",
                    if draft.datasheet.message.trim().is_empty() {
                        "缺少 NAS 目录/厂家/原厂料号或路径校验失败"
                    } else {
                        draft.datasheet.message.as_str()
                    }
                ),
            );
        } else if !has_staged_pdf {
            set_check_status(
                &mut path_check,
                "fail",
                "datasheet_staged_missing",
                "尚未取得可归档的有效数据手册 PDF。",
            );
        } else {
            path_check.evidence = Some("步骤 4 归档成功后写入规格书字段".to_string());
            set_check_status(&mut path_check, "pass", "", "");
        }
        cross_checks.push(path_check);
    }
    cross_checks.push(ds_check.clone());
    cross_checks.extend(cross_source_items(&draft, &columns, ir_opt.as_ref()));

    let input_fingerprint = fingerprint_draft(&draft, &schema_hash, template_fp.as_deref());
    let report_id = Uuid::new_v4().to_string();
    let now = now_ms();
    let mut report = CisValidationReport {
        schema_version: GATE_SCHEMA_VERSION,
        report_id: report_id.clone(),
        draft_id: draft.draft_id.clone(),
        created_at: now,
        engine_version: GATE_ENGINE_VERSION.to_string(),
        rule_set_version: GATE_RULE_SET_VERSION.to_string(),
        gate_profile: draft.gate_profile.clone(),
        table: draft.table.clone(),
        classification_id: draft.classification_id,
        input_fingerprint: input_fingerprint.clone(),
        schema_hash: schema_hash.clone(),
        geometry_hash: draft.footprint.geometry.geometry_hash.clone(),
        template_id: template.as_ref().map(|item| item.id.clone()),
        template_name: template.as_ref().map(|item| item.name.clone()),
        template_updated_at: template.as_ref().map(|item| item.updated_at),
        template_fingerprint: template_fp.clone(),
        schema_checks,
        parameter_checks,
        footprint_checks,
        cross_source_checks: cross_checks,
        summary: CisGateSummary::default(),
        manual_confirmations: Vec::new(),
        status: REPORT_STATUS_BLOCKED.to_string(),
        geometry_preview,
    };
    aggregate_report(&mut report);
    report.status = report.summary.overall_status.clone();

    draft.validation_report_id = Some(report_id);
    draft.validation_fingerprint = Some(input_fingerprint);
    draft.blockers = report
        .summary
        .blockers
        .iter()
        .map(|blocker| format!("[{}] {}", blocker.reason_code, blocker.message))
        .collect();
    draft.status = if report.status == REPORT_STATUS_READY {
        DRAFT_STATUS_READY.to_string()
    } else {
        DRAFT_STATUS_BLOCKED.to_string()
    };
    save_report(&base, &mut report)?;
    save_draft(&base, &mut draft)?;
    Ok(report)
}

// -- Step 4: confirm and commit ---------------------------------------------

struct GateNoopArchiver;

impl datasheet::DatasheetArchiver for GateNoopArchiver {
    fn archive(&self, _item: &datasheet::DatasheetWorkItem) -> datasheet::DatasheetArchiveOutcome {
        datasheet::DatasheetArchiveOutcome::failure(
            datasheet::STATUS_NO_CHANNEL,
            "四步式入库门禁已处理规格书，提交阶段不再自动下载/归档规格书。",
            None,
        )
    }
}

struct CommitPromotionFile {
    source: PathBuf,
    target: PathBuf,
    file: CisDraftFootprintFile,
}

struct CommitPlan {
    draft: CisEntryDraft,
    report: CisValidationReport,
    effective_fields: BTreeMap<String, Option<String>>,
    confirmations: Vec<CisManualConfirmation>,
    archive_result: Option<CisGateArchiveResult>,
    promotion_files: Vec<CommitPromotionFile>,
}

fn mark_report_stale(base: &Path, draft: &mut CisEntryDraft, message: &str) -> CommandResult<()> {
    if let Some(report_id) = draft.validation_report_id.clone() {
        if let Ok(mut report) = load_report(base, &draft.draft_id, Some(&report_id)) {
            report.status = REPORT_STATUS_STALE.to_string();
            let _ = save_report(base, &mut report);
        }
    }
    draft.validation_report_id = None;
    draft.validation_fingerprint = None;
    draft.status = DRAFT_STATUS_BLOCKED.to_string();
    draft.blockers = vec![format!("[report_stale] {message}")];
    save_draft(base, draft)?;
    Ok(())
}

fn promotion_targets(
    storage: &super::models::CisStorageSettings,
) -> (Option<PathBuf>, Option<PathBuf>) {
    let dra = storage
        .dra_dirs
        .iter()
        .map(|value| value.trim())
        .find(|value| !value.is_empty() && Path::new(value).is_dir())
        .map(PathBuf::from);
    let psm = storage
        .psm_dirs
        .iter()
        .map(|value| value.trim())
        .find(|value| !value.is_empty() && Path::new(value).is_dir())
        .map(PathBuf::from);
    (dra, psm)
}

fn build_promotion_files(
    draft: &CisEntryDraft,
    storage: &super::models::CisStorageSettings,
) -> Result<Vec<CommitPromotionFile>, String> {
    if !draft.footprint.needs_promotion {
        return Ok(Vec::new());
    }
    let (dra_dir, psm_dir) = promotion_targets(storage);
    let mut planned = Vec::new();
    for file in draft
        .footprint
        .files
        .iter()
        .filter(|file| file.promote)
    {
        let target_dir = if file.kind == "psm" {
            psm_dir.as_ref().or(dra_dir.as_ref())
        } else {
            dra_dir.as_ref().or(psm_dir.as_ref())
        };
        let Some(target_dir) = target_dir else {
            return Err("未配置可写的 DRA/PSM 封装库目录，无法提升正式封装。".to_string());
        };
        let source = PathBuf::from(&file.path);
        if !source.is_file() {
            return Err(format!("暂存封装文件缺失：{}", file.relative_path));
        }
        let file_name = source
            .file_name()
            .and_then(|value| value.to_str())
            .map(str::to_string)
            .ok_or_else(|| format!("暂存封装文件名无效：{}", file.relative_path))?;
        if file_name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
            return Err(format!("暂存封装文件名包含非法字符：{file_name}"));
        }
        let target = target_dir.join(&file_name);
        if target.exists() {
            return Err(format!(
                "正式封装库已存在同名文件，禁止覆盖：{}",
                target.to_string_lossy()
            ));
        }
        planned.push(CommitPromotionFile {
            source,
            target,
            file: file.clone(),
        });
    }
    if planned.is_empty() {
        return Err("候选封装没有可提升的 .dra/.psm/.pad/.ssm 文件。".to_string());
    }
    Ok(planned)
}

fn perform_promotion(files: &[CommitPromotionFile]) -> CisGatePromotionResult {
    let mut created: Vec<PathBuf> = Vec::new();
    let mut promoted: Vec<String> = Vec::new();
    let mut failure: Option<String> = None;
    for planned in files {
        if planned.target.exists() {
            failure = Some(format!(
                "正式封装库已存在同名文件，禁止覆盖：{}",
                planned.target.to_string_lossy()
            ));
            break;
        }
        let Some(parent) = planned.target.parent() else {
            failure = Some(format!("提升目标路径无效：{}", planned.target.to_string_lossy()));
            break;
        };
        let file_name = planned
            .target
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("file");
        let tmp = parent.join(format!(
            ".{file_name}.part-{}-{}.tmp",
            std::process::id(),
            Uuid::new_v4().simple()
        ));
        if let Err(err) = fs::copy(&planned.source, &tmp) {
            let _ = fs::remove_file(&tmp);
            failure = Some(format!(
                "复制暂存文件到正式封装库失败（{}）：{err}",
                planned.file.relative_path
            ));
            break;
        }
        match sha256_file(&tmp) {
            Ok(digest) if digest == planned.file.sha256 => {}
            Ok(digest) => {
                let _ = fs::remove_file(&tmp);
                failure = Some(format!(
                    "提升临时文件哈希校验失败（{}）：期望 {}，实际 {}",
                    planned.file.relative_path, planned.file.sha256, digest
                ));
                break;
            }
            Err(err) => {
                let _ = fs::remove_file(&tmp);
                failure = Some(format!("提升临时文件哈希读取失败：{}", err.message));
                break;
            }
        }
        if let Err(err) = fs::rename(&tmp, &planned.target) {
            let _ = fs::remove_file(&tmp);
            failure = Some(format!(
                "重命名暂存文件到正式封装库失败（{}）：{err}",
                planned.target.to_string_lossy()
            ));
            break;
        }
        created.push(planned.target.clone());
        promoted.push(planned.target.to_string_lossy().to_string());
    }
    if let Some(message) = failure {
        let mut rolled_back = Vec::new();
        let mut rollback_failed = Vec::new();
        for path in created.iter().rev() {
            match fs::remove_file(path) {
                Ok(()) => rolled_back.push(path.to_string_lossy().to_string()),
                Err(err) => rollback_failed.push(format!("{}: {err}", path.to_string_lossy())),
            }
        }
        let status = if rollback_failed.is_empty() {
            "rolled_back".to_string()
        } else {
            "failed".to_string()
        };
        let final_message = if rollback_failed.is_empty() {
            format!("正式封装提升失败，已回滚本次新增文件：{message}")
        } else {
            format!(
                "正式封装提升失败，且回滚以下新增文件失败（需人工处理）：{}；原因：{message}",
                rollback_failed.join("；")
            )
        };
        return CisGatePromotionResult {
            status,
            promoted_files: Vec::new(),
            rolled_back_files: rolled_back,
            message: final_message,
        };
    }
    CisGatePromotionResult {
        status: "promoted".to_string(),
        promoted_files: promoted,
        rolled_back_files: Vec::new(),
        message: format!("已将 {} 个候选封装文件原子提升到正式封装库。", files.len()),
    }
}

pub fn confirm_and_commit(
    app: &AppHandle,
    payload: CisGateConfirmCommitPayload,
) -> CommandResult<CisGateConfirmCommitResponse> {
    let base = profiles::cis_db_dir(app)?;
    let mut ids: Vec<String> = Vec::new();
    if let Some(single) = payload.draft_id.as_deref() {
        let trimmed = single.trim();
        if !trimmed.is_empty() {
            ids.push(validate_draft_id(trimmed)?);
        }
    }
    for raw in &payload.draft_ids {
        let id = validate_draft_id(raw)?;
        if !ids.iter().any(|item| item == &id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err(gate_error(
            "CIS_GATE_DRAFTS_REQUIRED",
            "请选择要确认入库的草稿。",
            "",
        ));
    }
    if ids.len() > MODEL_BATCH_LIMIT {
        return Err(gate_error(
            "CIS_GATE_BATCH_LIMIT_EXCEEDED",
            format!(
                "单批最多入库 {MODEL_BATCH_LIMIT} 条，当前 {} 条。",
                ids.len()
            ),
            format!("limit={MODEL_BATCH_LIMIT}, requested={}", ids.len()),
        ));
    }

    let provided_confirmations: BTreeMap<String, String> = payload
        .manual_confirmations
        .iter()
        .map(|item| (item.key.trim().to_string(), item.reason.trim().to_string()))
        .filter(|(key, reason)| !key.is_empty() && !reason.is_empty())
        .collect();

    let mut drafts: Vec<CisEntryDraft> = Vec::with_capacity(ids.len());
    for id in &ids {
        drafts.push(load_draft(&base, id)?);
    }
    if let Some(first) = drafts.first() {
        for draft in &drafts {
            if draft.status == DRAFT_STATUS_INSERTED
                || draft.status == "committed_promotion_failed"
            {
                return Err(gate_error(
                    "CIS_GATE_ALREADY_INSERTED",
                    format!("草稿 `{}` 已入库，不能重复提交。", draft.draft_id),
                    format!("status={}", draft.status),
                ));
            }
            if draft.profile_id != first.profile_id {
                return Err(gate_error(
                    "CIS_GATE_BATCH_MIXED_PROFILE",
                    "同一批只能提交同一数据库连接的草稿。",
                    "",
                ));
            }
            if draft.table != first.table || draft.classification_id != first.classification_id {
                return Err(gate_error(
                    "CIS_GATE_BATCH_MIXED_CLASSIFICATION",
                    "同一批只能提交同一分类与同一数据表的草稿。",
                    "",
                ));
            }
        }
    }
    // A batch commits only when every remaining sibling draft of the same batch is included.
    let submitted_ids: BTreeSet<String> = ids.iter().cloned().collect();
    let batch_ids: BTreeSet<String> = drafts
        .iter()
        .filter_map(|draft| draft.batch_id.clone().filter(|value| !value.trim().is_empty()))
        .collect();
    if !batch_ids.is_empty() {
        if let Ok(entries) = fs::read_dir(drafts_root(&base)) {
            for entry in entries.flatten() {
                let path = entry.path().join("draft.json");
                if !path.is_file() {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&path) else {
                    continue;
                };
                let Ok(other) = serde_json::from_str::<CisEntryDraft>(&text) else {
                    continue;
                };
                let same_batch = other
                    .batch_id
                    .as_deref()
                    .is_some_and(|batch| batch_ids.contains(batch));
                if !same_batch || submitted_ids.contains(&other.draft_id) {
                    continue;
                }
                if matches!(
                    other.status.as_str(),
                    DRAFT_STATUS_INSERTED | "committed_promotion_failed"
                ) {
                    continue;
                }
                return Err(gate_error(
                    "CIS_GATE_BATCH_INCOMPLETE",
                    format!(
                        "同批草稿 `{}`（{}）尚未就绪；请先完成该行校验，或丢弃该草稿后再整批提交。",
                        other.draft_id, other.input.mpn
                    ),
                    format!("batchId={:?}", other.batch_id),
                ));
            }
        }
    }
    let profile_id = drafts
        .first()
        .map(|draft| draft.profile_id.clone())
        .unwrap_or_default();
    let (profile, password) = profiles::load_credentials(&base, &profile_id, None)?;
    if profile.read_only {
        return Err(gate_error(
            "CIS_DB_READ_ONLY",
            "当前连接配置为只读模式，无法执行确认入库。请关闭只读模式并保存配置后重试。",
            "",
        ));
    }
    let storage = settings::load_settings(&base);
    let first_table = drafts
        .first()
        .map(|draft| draft.table.clone())
        .unwrap_or_default();
    let first_classification_id = drafts
        .first()
        .map(|draft| draft.classification_id)
        .unwrap_or_default();

    // Refresh live classification/table schema; any change invalidates saved reports.
    let mut conn = db::connect(&profile, &password)?;
    let classification_row =
        classification::load_classification_by_id(&mut conn, first_classification_id)?;
    let actual_table = classification_row.actual_table.clone().ok_or_else(|| {
        gate_error(
            "CIS_GATE_CLASSIFICATION_TABLE_MISSING",
            format!(
                "分类 `{}` 对应的数据表 `{}` 不存在。",
                classification_row.material_name, classification_row.database_table
            ),
            format!("classificationId={first_classification_id}"),
        )
    })?;
    if !actual_table.eq_ignore_ascii_case(&first_table) {
        return Err(gate_error(
            "CIS_GATE_CLASSIFICATION_TABLE_MISMATCH",
            format!(
                "所选分类对应数据表 `{actual_table}`，与草稿表 `{first_table}` 不一致。"
            ),
            "",
        ));
    }
    let resolved = schema::resolve_category_table(&mut conn, &actual_table)?;
    let columns = schema::list_columns(&mut conn, &resolved.name)?;
    let charset = schema::table_charset(&mut conn, &resolved.name)?;
    drop(conn);
    let fresh_classification = classification_to_gate(&classification_row, &resolved.name);
    let fresh_schema_hash = schema_fingerprint(&columns, &charset);

    // Phase 1: verify every draft/report/fingerprint/confirmation and preflight all side effects.
    let mut plans: Vec<CommitPlan> = Vec::with_capacity(drafts.len());
    for mut draft in drafts {
        draft.classification = fresh_classification.clone();
        draft.table = resolved.name.clone();
        refresh_gate_profile(&base, &mut draft);

        let report_result = load_report(&base, &draft.draft_id, None);
        let report = match report_result {
            Ok(report) => report,
            Err(err) => {
                mark_report_stale(&base, &mut draft, &err.message)?;
                return Err(gate_error(
                    "CIS_GATE_REPORT_STALE",
                    format!("草稿 `{}` 缺少有效校验报告，请重新执行步骤 3。", draft.draft_id),
                    err.message,
                ));
            }
        };
        if report.status != REPORT_STATUS_READY
            || draft.status != DRAFT_STATUS_READY
            || draft.validation_report_id.as_deref() != Some(report.report_id.as_str())
        {
            let detail = if report.status == REPORT_STATUS_BLOCKED {
                report
                    .summary
                    .blockers
                    .iter()
                    .map(|blocker| format!("[{}] {}", blocker.reason_code, blocker.message))
                    .collect::<Vec<_>>()
                    .join("\n")
            } else {
                format!(
                    "draftStatus={}, reportStatus={}",
                    draft.status, report.status
                )
            };
            mark_report_stale(
                &base,
                &mut draft,
                "草稿未处于 Ready 状态或校验报告已被使用/失效。",
            )?;
            return Err(gate_error(
                "CIS_GATE_BATCH_NOT_READY",
                format!("草稿 `{}` 尚未通过步骤 3 校验，整批不可提交。", draft.draft_id),
                detail,
            ));
        }
        if report.engine_version != GATE_ENGINE_VERSION
            || report.rule_set_version != GATE_RULE_SET_VERSION
        {
            mark_report_stale(&base, &mut draft, "校验引擎或规则版本已变化，请重新校验。")?;
            return Err(gate_error(
                "CIS_GATE_REPORT_STALE",
                "校验引擎或规则版本已变化，请重新执行步骤 3。",
                format!("draftId={}", draft.draft_id),
            ));
        }
        if report.gate_profile != draft.gate_profile {
            mark_report_stale(&base, &mut draft, "分类门禁策略已变化，请重新校验。")?;
            return Err(gate_error(
                "CIS_GATE_REPORT_STALE",
                "分类门禁策略已变化，请重新执行步骤 3。",
                format!("draftId={}", draft.draft_id),
            ));
        }
        if report.schema_hash != fresh_schema_hash {
            mark_report_stale(&base, &mut draft, "数据库表结构或字符集已变化，请重新校验。")?;
            return Err(gate_error(
                "CIS_GATE_REPORT_STALE",
                "数据库表结构或字符集已变化，请重新执行步骤 3。",
                format!("draftId={}", draft.draft_id),
            ));
        }

        // Template must still match the version bound during validation.
        let mut current_template_fp: Option<String> = None;
        match (
            report.template_id.as_deref(),
            draft.template_binding.template_id.as_deref(),
        ) {
            (Some(report_template), _) => match footprint_check::cis_get_template(app, report_template) {
                Ok(loaded) => {
                    let fp = template_fingerprint(&loaded);
                    if report.template_fingerprint.as_deref() != Some(fp.as_str())
                        || report.template_updated_at != Some(loaded.updated_at)
                    {
                        mark_report_stale(
                            &base,
                            &mut draft,
                            "Footprint Check 模板已变更，请重新执行步骤 3。",
                        )?;
                        return Err(gate_error(
                            "CIS_GATE_REPORT_STALE",
                            "Footprint Check 模板已变更，请重新执行步骤 3。",
                            format!("draftId={}, templateId={report_template}", draft.draft_id),
                        ));
                    }
                    current_template_fp = Some(fp);
                }
                Err(err) => {
                    mark_report_stale(
                        &base,
                        &mut draft,
                        "Footprint Check 模板已被删除或不可读取。",
                    )?;
                    return Err(gate_error(
                        "CIS_GATE_REPORT_STALE",
                        "Footprint Check 模板已被删除或不可读取，请重新执行步骤 3。",
                        err.message,
                    ));
                }
            },
            (None, _) => {
                if draft.gate_profile.footprint_template_required {
                    mark_report_stale(
                        &base,
                        &mut draft,
                        "当前分类策略要求绑定 Footprint Check 模板。",
                    )?;
                    return Err(gate_error(
                        "CIS_GATE_REPORT_STALE",
                        "当前分类策略要求绑定 Footprint Check 模板，请重新执行步骤 3。",
                        format!("draftId={}", draft.draft_id),
                    ));
                }
            }
        }

        // Datasheet staging file must still be valid and unchanged.
        if let Some(staged) = draft.datasheet.staged_path.as_deref() {
            let staged_path = Path::new(staged);
            let digest_ok = staged_path.is_file()
                && datasheet::is_valid_pdf_file(staged_path)
                && draft
                    .datasheet
                    .sha256
                    .as_deref()
                    .map(|expected| sha256_file(staged_path).ok().as_deref() == Some(expected))
                    .unwrap_or(true);
            if !digest_ok && draft.gate_profile.datasheet_required {
                mark_report_stale(
                    &base,
                    &mut draft,
                    "暂存数据手册文件已变化或不是有效 PDF，请重新执行步骤 2。",
                )?;
                return Err(gate_error(
                    "CIS_GATE_REPORT_STALE",
                    "暂存数据手册文件已变化或无效，请重新执行步骤 2。",
                    format!("draftId={}", draft.draft_id),
                ));
            }
        }
        if let Err(detail) = verify_staged_files(&draft.footprint.files) {
            mark_report_stale(&base, &mut draft, &detail)?;
            return Err(gate_error(
                "CIS_GATE_REPORT_STALE",
                "候选封装文件已变化，请重新执行步骤 2/3。",
                detail,
            ));
        }
        if let Some(ir) = ir_from_snapshot(&draft) {
            let expected_hash = ir_geometry_hash(&ir);
            if draft.footprint.geometry.geometry_hash.as_deref() != Some(expected_hash.as_str()) {
                mark_report_stale(
                    &base,
                    &mut draft,
                    "IR 几何快照已变化，请重新执行步骤 2/3。",
                )?;
                return Err(gate_error(
                    "CIS_GATE_REPORT_STALE",
                    "IR 几何快照已变化，请重新执行步骤 2/3。",
                    format!("draftId={}", draft.draft_id),
                ));
            }
        }

        let recomputed_fingerprint =
            fingerprint_draft(&draft, &fresh_schema_hash, current_template_fp.as_deref());
        if recomputed_fingerprint != report.input_fingerprint
            || draft.validation_fingerprint.as_deref() != Some(report.input_fingerprint.as_str())
        {
            mark_report_stale(
                &base,
                &mut draft,
                "草稿输入或校验依据发生变化，报告指纹已失效。",
            )?;
            return Err(gate_error(
                "CIS_GATE_REPORT_STALE",
                "草稿输入或校验依据已变化，请重新执行步骤 3。",
                format!(
                    "draftId={}, expected={}, actual={}",
                    draft.draft_id, report.input_fingerprint, recomputed_fingerprint
                ),
            ));
        }

        // Required non-critical confirmations must carry explicit reasons.
        let mut confirmations: Vec<CisManualConfirmation> = Vec::new();
        let mut missing_confirmations: Vec<String> = Vec::new();
        let now = now_ms();
        for required in &report.summary.required_confirmations {
            let reason = provided_confirmations
                .get(&required.key)
                .map(String::as_str)
                .unwrap_or("");
            if reason.trim().is_empty() {
                missing_confirmations.push(format!("{}（{}）", required.key, required.label));
            } else {
                confirmations.push(CisManualConfirmation {
                    key: required.key.clone(),
                    reason: reason.trim().to_string(),
                    confirmed_at: now,
                });
            }
        }
        if !missing_confirmations.is_empty() {
            return Err(gate_error(
                "CIS_GATE_CONFIRMATION_REQUIRED",
                format!(
                    "草稿 `{}` 存在非关键项或无法判定项，必须在步骤 4 逐项填写原因确认。",
                    draft.draft_id
                ),
                missing_confirmations.join("\n"),
            ));
        }

        // Archive staged datasheet PDF to NAS before DB INSERT (strict mode blocks on failure).
        let mut effective_fields = draft.fields.clone();
        let mut archive_result: Option<CisGateArchiveResult> = None;
        let relative_path = draft.datasheet.relative_path.clone();
        let needs_archive = draft.gate_profile.datasheet_required
            || (draft.datasheet.staged_path.is_some()
                && relative_path.is_some()
                && has_nas_dir(&draft.classification));
        if needs_archive {
            let staged_path = draft
                .datasheet
                .staged_path
                .as_deref()
                .map(PathBuf::from);
            let nas_root = storage.nas_root.trim();
            let mut archived_ok = false;
            if let (Some(staged), Some(relative)) = (staged_path.as_ref(), relative_path.as_ref()) {
                if draft.gate_profile.require_archive_path || has_nas_dir(&draft.classification) {
                    let outcome = if nas_root.is_empty() {
                        datasheet::DatasheetArchiveOutcome::failure(
                            datasheet::STATUS_NAS_UNAVAILABLE,
                            "未配置 NAS 根目录，未能归档规格书。",
                            None,
                        )
                    } else {
                        datasheet::archive_prepared_pdf(relative, staged, Path::new(nas_root))
                    };
                    if matches!(outcome.status.as_str(), datasheet::STATUS_ARCHIVED | datasheet::STATUS_REUSED) {
                        archived_ok = true;
                        if let Some(field_value) = outcome.field_value.clone() {
                            let datasheet_column = columns
                                .iter()
                                .find(|column| column.name.eq_ignore_ascii_case("规格书"))
                                .map(|column| column.name.clone())
                                .unwrap_or_else(|| "规格书".to_string());
                            effective_fields.insert(datasheet_column, Some(field_value));
                        }
                        draft.datasheet.archive_status = Some(outcome.status.clone());
                        draft.datasheet.archive_target = outcome.target_path.clone();
                        draft.datasheet.archive_message = Some(outcome.message.clone());
                    } else {
                        let exception_reason = provided_confirmations
                            .get("evidence.datasheet_archive")
                            .map(String::as_str)
                            .unwrap_or("");
                        if draft.gate_profile.allow_datasheet_archive_exception
                            && !exception_reason.trim().is_empty()
                        {
                            archived_ok = true;
                            confirmations.push(CisManualConfirmation {
                                key: "evidence.datasheet_archive".to_string(),
                                reason: exception_reason.trim().to_string(),
                                confirmed_at: now,
                            });
                            draft.datasheet.archive_status = Some(outcome.status.clone());
                            draft.datasheet.archive_message = Some(format!(
                                "{}（已人工签核例外：{}）",
                                outcome.message,
                                exception_reason.trim()
                            ));
                        } else {
                            draft.datasheet.archive_status = Some(outcome.status.clone());
                            draft.datasheet.archive_message = Some(outcome.message.clone());
                            let _ = save_draft(&base, &mut draft);
                            return Err(gate_error(
                                "CIS_GATE_DATASHEET_ARCHIVE_FAILED",
                                format!(
                                    "草稿 `{}` 数据手册归档失败，整批未写入数据库。",
                                    draft.draft_id
                                ),
                                format!(
                                    "{}；状态={}；{}",
                                    outcome.message,
                                    outcome.status,
                                    outcome.detail.unwrap_or_default()
                                ),
                            ));
                        }
                    }
                    archive_result = Some(CisGateArchiveResult {
                        status: outcome.status.clone(),
                        field_value: outcome.field_value.clone().or(relative_path.clone()),
                        target_path: outcome.target_path.clone(),
                        message: outcome.message.clone(),
                        detail: outcome.detail.clone(),
                        sha256: draft.datasheet.sha256.clone(),
                    });
                }
            }
            if !archived_ok && draft.gate_profile.require_archive_path {
                let exception_reason = provided_confirmations
                    .get("evidence.datasheet_archive")
                    .map(String::as_str)
                    .unwrap_or("");
                if draft.gate_profile.allow_datasheet_archive_exception
                    && !exception_reason.trim().is_empty()
                {
                    confirmations.push(CisManualConfirmation {
                        key: "evidence.datasheet_archive".to_string(),
                        reason: exception_reason.trim().to_string(),
                        confirmed_at: now,
                    });
                } else {
                    return Err(gate_error(
                        "CIS_GATE_DATASHEET_ARCHIVE_FAILED",
                        format!(
                            "草稿 `{}` 缺少可归档的数据手册证据，整批未写入数据库。",
                            draft.draft_id
                        ),
                        format!(
                            "status={}, relativePath={:?}",
                            draft.datasheet.status, relative_path
                        ),
                    ));
                }
            }
        }

        // Footprint promotion preflight (no filesystem writes to the formal library yet).
        let promotion_files = match build_promotion_files(&draft, &storage) {
            Ok(files) => files,
            Err(message) => {
                return Err(gate_error(
                    "CIS_GATE_PROMOTION_PREFLIGHT_FAILED",
                    format!(
                        "草稿 `{}` 正式封装提升预检失败，整批未写入数据库。",
                        draft.draft_id
                    ),
                    message,
                ));
            }
        };

        let gbk_issues = validate_gbk_fields(&effective_fields, &charset);
        if !gbk_issues.is_empty() {
            let detail = gbk_issues
                .iter()
                .take(8)
                .map(|(field, message)| format!("{field}: {message}"))
                .collect::<Vec<_>>()
                .join("\n");
            let _ = save_draft(&base, &mut draft);
            return Err(gate_error(
                "CIS_GATE_GBK_INVALID",
                format!("草稿 `{}` 字段未通过 GBK 严格预校验，整批未写入数据库。", draft.draft_id),
                detail,
            ));
        }
        if let Some(result) = archive_result.as_ref() {
            if let Some(field_value) = result.field_value.clone() {
                draft.datasheet.field_value = Some(field_value);
            }
            draft.datasheet.archive_status = Some(result.status.clone());
            draft.datasheet.archive_target = result.target_path.clone();
            draft.datasheet.archive_message = Some(result.message.clone());
        }
        let _ = recomputed_fingerprint;
        plans.push(CommitPlan {
            draft,
            report,
            effective_fields,
            confirmations,
            archive_result,
            promotion_files,
        });
    }

    // Phase 2: single DB transaction (all rows of this table/classification, all-or-nothing).
    for plan in plans.iter_mut() {
        plan.draft.status = DRAFT_STATUS_COMMITTING.to_string();
        save_draft(&base, &mut plan.draft)?;
    }
    let rows: Vec<CisEntryRowPayload> = plans
        .iter()
        .map(|plan| CisEntryRowPayload {
            fields: fields_to_db_map(&plan.effective_fields),
            skip: false,
            client_id: Some(plan.draft.draft_id.clone()),
            cleared_fields: plan.draft.cleared_fields.clone(),
        })
        .collect();
    let commit_payload = CisEntriesPayload {
        profile_id: profile_id.clone(),
        table: resolved.name.clone(),
        classification_id: first_classification_id,
        rows,
    };
    let commit_response = match entry::commit_entries(
        &profile,
        &password,
        commit_payload,
        &GateNoopArchiver,
    ) {
        Ok(response) => response,
        Err(err) => {
            for plan in plans.iter_mut() {
                plan.draft.status = DRAFT_STATUS_READY.to_string();
                let _ = save_draft(&base, &mut plan.draft);
            }
            let failure_audit_path = audit_dir(&base).join(format!(
                "{}-failed-{}.json",
                now_ms(),
                Uuid::new_v4().simple()
            ));
            let _ = write_json_atomic(
                &failure_audit_path,
                &json!({
                    "schemaVersion": GATE_SCHEMA_VERSION,
                    "status": "failed",
                    "stage": "database_insert",
                    "createdAt": now_ms(),
                    "table": resolved.name,
                    "classificationId": first_classification_id,
                    "draftIds": plans.iter().map(|plan| plan.draft.draft_id.clone()).collect::<Vec<_>>(),
                    "errorCode": err.code,
                    "errorMessage": err.message,
                    "errorDetail": err.detail,
                }),
            );
            return Err(gate_error(
                "CIS_GATE_INSERT_FAILED",
                format!("数据库写入失败，整批已回滚，未写入任何记录：{}", err.message),
                if err.detail.trim().is_empty() {
                    err.code
                } else {
                    format!("{}: {}", err.code, err.detail)
                },
            ));
        }
    };
    let inserted_by_client: BTreeMap<String, Option<i64>> = commit_response
        .inserted
        .iter()
        .filter_map(|item| {
            item.client_id
                .as_ref()
                .map(|client_id| (client_id.clone(), item.id))
        })
        .collect();

    // Phase 3: promote staged footprint files after DB success, then persist audit copies.
    let mut results: Vec<CisGateCommitItemResult> = Vec::with_capacity(plans.len());
    let mut severe_warnings: Vec<String> = Vec::new();
    for mut plan in plans {
        let inserted_id = inserted_by_client
            .get(&plan.draft.draft_id)
            .copied()
            .flatten();
        let promotion = if plan.promotion_files.is_empty() {
            Some(CisGatePromotionResult {
                status: "not_required".to_string(),
                promoted_files: Vec::new(),
                rolled_back_files: Vec::new(),
                message: "无需提升暂存封装（本地复用或未生成暂存封装）。".to_string(),
            })
        } else {
            Some(perform_promotion(&plan.promotion_files))
        };
        let promotion_failed = promotion
            .as_ref()
            .is_some_and(|result| result.status != "promoted" && result.status != "not_required");
        let mut item_severe: Vec<String> = Vec::new();
        if promotion_failed {
            if let Some(result) = promotion.as_ref() {
                let warning = format!(
                    "草稿 `{}` 数据库已提交（ID {}），但正式封装提升失败：{}。禁止重复提交，请按暂存目录人工恢复/补偿。",
                    plan.draft.draft_id,
                    inserted_id
                        .map(|id| id.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                    result.message
                );
                item_severe.push(warning.clone());
                severe_warnings.push(warning);
            }
        }
        let committed_at = now_ms();
        plan.draft.commit_result = Some(CisGateCommitItemResult {
            draft_id: plan.draft.draft_id.clone(),
            mpn: plan.draft.input.mpn.clone(),
            status: if promotion_failed {
                "committed_promotion_failed".to_string()
            } else {
                "inserted".to_string()
            },
            inserted_id,
            table: resolved.name.clone(),
            datasheet_archive: plan.archive_result.clone(),
            promotion: promotion.clone(),
            audit_path: None,
            severe_warnings: item_severe.clone(),
            committed_at,
            input_fingerprint: plan.report.input_fingerprint.clone(),
            template_id: plan.report.template_id.clone(),
            template_fingerprint: plan.report.template_fingerprint.clone(),
            manual_confirmations: plan.confirmations.clone(),
        });
        plan.report.manual_confirmations = plan.confirmations.clone();
        plan.report.status = REPORT_STATUS_USED.to_string();

        // Audit copy is written for every DB-committed draft, even if promotion failed.
        let audit_path = audit_dir(&base).join(format!(
            "{}-{}.json",
            committed_at, plan.draft.draft_id
        ));
        let audit_payload = json!({
            "schemaVersion": GATE_SCHEMA_VERSION,
            "committedAt": committed_at,
            "draftId": plan.draft.draft_id,
            "draft": plan.draft,
            "effectiveFields": plan.effective_fields,
            "report": plan.report,
            "manualConfirmations": plan.confirmations,
            "commitResult": plan.draft.commit_result,
        });
        let mut audit_error: Option<String> = None;
        match write_json_atomic(&audit_path, &audit_payload) {
            Ok(()) => {
                let path_text = audit_path.to_string_lossy().to_string();
                if let Some(item) = plan.draft.commit_result.as_mut() {
                    item.audit_path = Some(path_text);
                }
            }
            Err(err) => {
                let warning = format!(
                    "草稿 `{}` 审计副本写入失败：{}",
                    plan.draft.draft_id, err.message
                );
                item_severe.push(warning.clone());
                severe_warnings.push(warning.clone());
                if let Some(item) = plan.draft.commit_result.as_mut() {
                    item.severe_warnings.push(warning);
                }
            }
        }
        let _ = audit_error.take();

        // Persist draft + report state.
        plan.draft.status = if promotion_failed {
            "committed_promotion_failed".to_string()
        } else {
            DRAFT_STATUS_INSERTED.to_string()
        };
        plan.draft.blockers.clear();
        if !promotion_failed {
            let _ = remove_dir_if_exists(&staging_footprint_root(&base, &plan.draft.draft_id));
            let _ = remove_dir_if_exists(&staging_datasheet_dir(&base, &plan.draft.draft_id));
        }
        let _ = save_report(&base, &mut plan.report);
        save_draft(&base, &mut plan.draft)?;
        if let Some(item) = plan.draft.commit_result.clone() {
            results.push(item);
        }
    }

    Ok(CisGateConfirmCommitResponse {
        table: resolved.name,
        inserted_count: results
            .iter()
            .filter(|item| item.inserted_id.is_some())
            .count(),
        results,
        severe_warnings,
    })
}

// -- Draft / report query and cleanup commands ------------------------------

pub fn get_draft(app: &AppHandle, payload: CisGateDraftRefPayload) -> CommandResult<CisEntryDraft> {
    let base = profiles::cis_db_dir(app)?;
    load_draft(&base, &payload.draft_id)
}

pub fn get_report(
    app: &AppHandle,
    payload: CisGateReportRefPayload,
) -> CommandResult<CisValidationReport> {
    let base = profiles::cis_db_dir(app)?;
    load_report(&base, &payload.draft_id, payload.report_id.as_deref())
}

pub fn discard_draft(app: &AppHandle, payload: CisGateDraftRefPayload) -> CommandResult<Value> {
    let base = profiles::cis_db_dir(app)?;
    let draft = load_draft(&base, &payload.draft_id)?;
    if draft.status == DRAFT_STATUS_INSERTED
        || draft.status == "committed_promotion_failed"
    {
        return Err(gate_error(
            "CIS_GATE_DRAFT_ALREADY_INSERTED",
            "已入库草稿不能删除（含封装提升失败需补偿的草稿），审计记录保留。",
            format!("draftId={}, status={}", draft.draft_id, draft.status),
        ));
    }
    remove_dir_if_exists(&draft_dir(&base, &draft.draft_id))?;
    let _ = remove_dir_if_exists(&staging_footprint_root(&base, &draft.draft_id));
    let _ = remove_dir_if_exists(&staging_datasheet_dir(&base, &draft.draft_id));
    Ok(json!({ "discarded": draft.draft_id }))
}

pub fn get_gate_profiles(app: &AppHandle) -> CommandResult<CisGateProfilesResponse> {
    let base = profiles::cis_db_dir(app)?;
    Ok(CisGateProfilesResponse {
        builtin: builtin_gate_profiles(),
        overrides: load_profile_overrides(&base)?,
    })
}

pub fn save_gate_profile(
    app: &AppHandle,
    payload: CisGateSaveProfilePayload,
) -> CommandResult<CisGateProfile> {
    let base = profiles::cis_db_dir(app)?;
    super::gate_store::save_gate_profile(&base, payload.profile)
}

// -- Tests -------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn test_ir() -> LcscComponentIr {
        use crate::lcsc::ir::{
            FootprintDimensions, FootprintGraphic, FootprintIr, FootprintLayer, LcscComponentIr,
            PadIr, PadLayer, PadShape, SymbolIr,
        };
        let pad = |number: &str, x: f64| PadIr {
            number: number.to_string(),
            original_number: None,
            layer: PadLayer::Top,
            x_mm: x,
            y_mm: 0.0,
            rotation_deg: 0.0,
            shape: PadShape::Rect,
            width_mm: 1.5,
            height_mm: 1.0,
            drill: None,
            soldermask_expansion_mm: 0.0,
            pastemask_expansion_mm: 0.0,
            padstack_name: format!("SMD_1P5X1P0_{number}"),
            shape_symbol_name: None,
            sm_shape_symbol_name: None,
            pm_shape_symbol_name: None,
            is_thermal_pad: false,
        };
        let outline = vec![
            [0.0, 0.0],
            [3.0, 0.0],
            [3.0, 2.0],
            [0.0, 2.0],
            [0.0, 0.0],
        ];
        LcscComponentIr {
            lcsc_code: "C100".to_string(),
            mpn: "RES_1K".to_string(),
            manufacturer: "TEST".to_string(),
            description: String::new(),
            package_raw: "R0603".to_string(),
            footprint_name: "R0603".to_string(),
            symbol_name: "RES_1K".to_string(),
            refdes_prefix: "R".to_string(),
            thumb_url: String::new(),
            product_image_url: String::new(),
            datasheet_url: String::new(),
            product_url: String::new(),
            price: None,
            stock: None,
            symbol: SymbolIr {
                is_heterogeneous: false,
                units: Vec::new(),
            },
            footprint: FootprintIr {
                origin_x_mm: 0.0,
                origin_y_mm: 0.0,
                pads: vec![pad("1", 0.0), pad("2", 2.0)],
                holes: Vec::new(),
                graphics: vec![
                    FootprintGraphic::Polyline {
                        layer: FootprintLayer::SilkTop,
                        width_mm: 0.15,
                        points: outline.clone(),
                    },
                    FootprintGraphic::Polygon {
                        layer: FootprintLayer::PlaceBoundTop,
                        points: outline,
                        filled: true,
                    },
                ],
                dimensions: FootprintDimensions {
                    total_width_mm: 3.0,
                    total_height_mm: 2.0,
                    pad_count: 2,
                    ..FootprintDimensions::default()
                },
            },
            step_model: None,
            repairs: Vec::new(),
            source_attribution: String::new(),
        }
    }

    fn sample_draft(ir: &LcscComponentIr) -> CisEntryDraft {
        let mut fields = BTreeMap::new();
        fields.insert("物料编码".to_string(), Some("01.02.01.0001".to_string()));
        fields.insert("原厂料号".to_string(), Some("RES_1K".to_string()));
        fields.insert("厂家".to_string(), Some("TEST".to_string()));
        fields.insert("Part_Type".to_string(), Some("电阻".to_string()));
        fields.insert("Schematic_Part".to_string(), Some("res\\RES_1K".to_string()));
        fields.insert("PCB_Footprint".to_string(), Some(ir.footprint_name.clone()));
        fields.insert("规格书".to_string(), Some(r"硬件\器件资料库\2-电阻\1-通用电阻\TEST\RES_1K\RES_1K.pdf".to_string()));
        CisEntryDraft {
            schema_version: GATE_SCHEMA_VERSION,
            draft_id: "draft-test".to_string(),
            status: DRAFT_STATUS_READY.to_string(),
            profile_id: "p".to_string(),
            table: "电阻".to_string(),
            classification_id: 1,
            classification: CisGateClassification {
                id: 1,
                table: "电阻".to_string(),
                code_prefix: "01.02.01".to_string(),
                major_category: "电子物料".to_string(),
                minor_category: "电阻".to_string(),
                material_name: "通用电阻".to_string(),
                nas_dir: Some(r"2-电阻\1-通用电阻".to_string()),
                remark: None,
            },
            input: CisDraftInput {
                mpn: "RES_1K".to_string(),
                manufacturer: Some("TEST".to_string()),
                lcsc_code: Some("C100".to_string()),
                source: "lcsc".to_string(),
                ..CisDraftInput::default()
            },
            fields,
            gate_profile: default_profile_for_table("电阻", true),
            ..CisEntryDraft::default()
        }
    }

    #[test]
    fn default_profiles_are_strict_for_electronic_and_structural_for_lightweight() {
        let resistor = default_profile_for_table("电阻", true);
        assert!(resistor.datasheet_required);
        assert!(resistor.footprint_check_required);
        assert!(resistor.footprint_template_required);
        assert!(!resistor.allow_non_critical_exception);
        let hardware = default_profile_for_table("五金", false);
        assert!(!hardware.footprint_check_required);
        assert!(!hardware.datasheet_required);
    }

    #[test]
    fn library_adapter_includes_pads_and_marks_refdes_not_applicable() {
        let ir = test_ir();
        let mut template = FcTemplate {
            id: "tpl-1".to_string(),
            name: "Test template".to_string(),
            footprint_name: ir.footprint_name.clone(),
            updated_at: 42,
            pin_count_expected: Some(2),
            mount_type: "SMD".to_string(),
            ..FcTemplate::default()
        };
        template.parameters.push(crate::footprint_check::FcParameter {
            key: "padWidth".to_string(),
            label: "Pad width".to_string(),
            kind: "numeric".to_string(),
            source: "datasheet".to_string(),
            expected: Some(1.5),
            tolerance: Some(0.05),
            ..crate::footprint_check::FcParameter::default()
        });
        template.parameters.push(crate::footprint_check::FcParameter {
            key: "refdesSilkPresent".to_string(),
            label: "Refdes silkscreen present".to_string(),
            kind: "boolean".to_string(),
            source: "design_spec".to_string(),
            expected_bool: Some(true),
            ..crate::footprint_check::FcParameter::default()
        });
        let evaluation =
            footprint_check::cis_evaluate_library_group(&ir.footprint_name, Some(&template), &ir, false)
                .expect("evaluate");
        let pad = evaluation
            .result
            .comparisons
            .iter()
            .find(|item| item.key == "padWidth")
            .expect("padWidth comparison");
        assert_eq!(pad.status, "pass");
        let refdes = evaluation
            .result
            .comparisons
            .iter()
            .find(|item| item.key == "refdesSilkPresent")
            .expect("refdes comparison");
        assert_eq!(refdes.status, "not_applicable");
        assert!(!evaluation.group.pins.is_empty());
    }

    #[test]
    fn temperature_range_parser_handles_negative_bounds() {
        assert_eq!(parse_temperature_range("-40℃~+85℃"), Some((-40.0, 85.0)));
        assert_eq!(parse_temperature_range("25"), None);
    }

    #[test]
    fn fingerprint_changes_when_fields_or_template_change() {
        let ir = test_ir();
        let draft = sample_draft(&ir);
        let base = fingerprint_draft(&draft, "schema", Some("tpl"));
        assert_eq!(base, fingerprint_draft(&draft, "schema", Some("tpl")));
        assert_ne!(base, fingerprint_draft(&draft, "schema", Some("tpl2")));
        let mut changed = draft.clone();
        changed.fields.insert("厂家".to_string(), Some("OTHER".to_string()));
        assert_ne!(base, fingerprint_draft(&changed, "schema", Some("tpl")));
    }

    #[test]
    fn fingerprint_roundtrip_and_datasheet_archive_rejects_unsafe_path() {
        let workspace = std::env::temp_dir().join(format!(
            "boomflow-gate-test-{}",
            Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&workspace).unwrap();
        let pdf = workspace.join("sample.pdf");
        fs::write(&pdf, b"%PDF-1.4\n%%EOF\n").unwrap();
        let outcome = datasheet::archive_prepared_pdf(r"..\escape.pdf", &pdf, &workspace);
        assert_eq!(outcome.status, datasheet::STATUS_INVALID_PATH);
        let outcome = datasheet::archive_prepared_pdf(
            r"硬件\器件资料库\2-电阻\通用电阻\TEST\RES_1K\RES_1K.pdf",
            &pdf,
            &workspace,
        );
        assert_eq!(outcome.status, datasheet::STATUS_ARCHIVED);
        let archived_target = workspace
            .join(r"硬件\器件资料库\2-电阻\通用电阻\TEST\RES_1K\RES_1K.pdf");
        assert!(archived_target.is_file());
        let outcome_again = datasheet::archive_prepared_pdf(
            r"硬件\器件资料库\2-电阻\通用电阻\TEST\RES_1K\RES_1K.pdf",
            &pdf,
            &workspace,
        );
        assert_eq!(outcome_again.status, datasheet::STATUS_REUSED);
        // Existing invalid target is never overwritten.
        fs::write(&archived_target, b"not a pdf").unwrap();
        let outcome_invalid = datasheet::archive_prepared_pdf(
            r"硬件\器件资料库\2-电阻\通用电阻\TEST\RES_1K\RES_1K.pdf",
            &pdf,
            &workspace,
        );
        assert_eq!(outcome_invalid.status, datasheet::STATUS_ARCHIVE_FAILED);
        let _ = fs::remove_dir_all(&workspace);
    }

    fn status_check(
        key: &str,
        criticality: &str,
        status: &str,
    ) -> CisCheckItem {
        let mut item = check_item(
            "parameter",
            "test",
            key,
            key,
            "datasheet",
            "row",
            criticality,
            true,
        );
        set_check_status(&mut item, status, "test_reason", "test detail");
        item
    }

    #[test]
    fn aggregate_blocks_critical_and_requires_signoff_for_non_critical() {
        let mut profile = default_profile_for_table("电阻", true);
        profile.required_check_keys = vec!["policy.atomic".to_string()];
        let mut report = CisValidationReport {
            gate_profile: profile.clone(),
            parameter_checks: vec![
                status_check("a.pass", "critical", "pass"),
                status_check("a.fail", "critical", "fail"),
                status_check("b.unable", "non_critical", "unable"),
                status_check("c.fail", "non_critical", "fail"),
            ],
            ..CisValidationReport::default()
        };
        aggregate_report(&mut report);
        assert_eq!(report.summary.overall_status, REPORT_STATUS_BLOCKED);
        assert!(report
            .summary
            .blockers
            .iter()
            .any(|blocker| blocker.key == "a.fail"));
        assert!(report
            .summary
            .blockers
            .iter()
            .any(|blocker| blocker.key == "c.fail"));
        assert!(report
            .summary
            .required_confirmations
            .iter()
            .any(|item| item.key == "b.unable"));
        assert!(report
            .summary
            .blockers
            .iter()
            .any(|blocker| blocker.key == "policy.required_key:policy.atomic"));

        // Allowing non-critical exceptions turns non-critical fail into sign-off, not pass.
        let mut permissive = CisValidationReport {
            gate_profile: {
                let mut value = profile;
                value.allow_non_critical_exception = true;
                value.required_check_keys = vec!["a.pass".to_string()];
                value
            },
            parameter_checks: vec![
                status_check("a.pass", "critical", "pass"),
                status_check("c.fail", "non_critical", "fail"),
            ],
            ..CisValidationReport::default()
        };
        aggregate_report(&mut permissive);
        assert_eq!(permissive.summary.overall_status, REPORT_STATUS_READY);
        assert!(permissive
            .summary
            .required_confirmations
            .iter()
            .any(|item| item.key == "c.fail"));
        assert!(permissive
            .summary
            .blockers
            .iter()
            .all(|blocker| blocker.key != "c.fail"));
    }

    #[test]
    fn sibling_batch_duplicates_detect_pair_material_code_and_mpn_only() {
        let workspace = std::env::temp_dir().join(format!(
            "boomflow-gate-sibling-test-{}",
            Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&workspace).unwrap();
        let ir = test_ir();
        let mut first = sample_draft(&ir);
        first.draft_id = "draft-a".to_string();
        first.batch_id = Some("batch-1".to_string());
        first.status = DRAFT_STATUS_DRAFT.to_string();
        save_draft(&workspace, &mut first).unwrap();
        let mut second = first.clone();
        second.draft_id = "draft-b".to_string();
        second.fields.insert(
            "原厂料号".to_string(),
            Some("RES_1K".to_string()),
        );
        save_draft(&workspace, &mut second).unwrap();
        let fields = sibling_batch_duplicate_fields(&workspace, &first);
        assert!(fields.iter().any(|field| field == "pair"));
        assert!(fields.iter().any(|field| field == "material_code"));
        assert!(fields.iter().any(|field| field == "schematic_part"));

        // Same MPN with a different manufacturer is mpn-only review, not a hard pair duplicate.
        second.fields.insert(
            "厂家".to_string(),
            Some("OTHER".to_string()),
        );
        second.fields.insert(
            "物料编码".to_string(),
            Some("01.02.01.0099".to_string()),
        );
        second.fields.insert(
            "Part_Type".to_string(),
            Some("电阻".to_string()),
        );
        second.cleared_fields.clear();
        save_draft(&workspace, &mut second).unwrap();
        let fields = sibling_batch_duplicate_fields(&workspace, &first);
        assert!(fields.iter().any(|field| field == "mpn"));
        assert!(!fields.iter().any(|field| field == "pair"));
        let _ = fs::remove_dir_all(&workspace);
    }
}
