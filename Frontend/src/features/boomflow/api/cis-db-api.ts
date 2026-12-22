import { bindApiMethod, bindSubscriptionMethod } from "@/features/boomflow/api/transport";
import type {
  CisAutofillBatchPayload,
  CisAutofillBatchResponse,
  CisAutofillProgressEvent,
  CisCheckDuplicatesPayload,
  CisCheckDuplicatesResponse,
  CisClassificationResponse,
  CisConnectionInfo,
  CisEntriesCommitResponse,
  CisEntriesPayload,
  CisEntriesPreviewResponse,
  CisExportTablePayload,
  CisExportTableResponse,
  CisParseModelsPayload,
  CisParseModelsResponse,
  CisProfileInfo,
  CisSaveProfilePayload,
  CisStorageSettings,
  CisStorageSettingsInfo,
  CisSuggestMaterialCodesPayload,
  CisEntryDraft,
  CisGateConfirmCommitPayload,
  CisGateConfirmCommitResponse,
  CisGateCreateDraftsPayload,
  CisGateCreateDraftsResponse,
  CisGateDraftRefPayload,
  CisGatePreparePayload,
  CisGateProfile,
  CisGateProfilesResponse,
  CisGateReportRefPayload,
  CisGateRunValidationPayload,
  CisGateSaveProfilePayload,
  CisGateUpdateDraftPayload,
  CisValidationReport,
  CisSuggestMaterialCodesResponse,
  CisTableColumnsResponse,
  CisTableQueryPayload,
  CisTableQueryResponse
} from "@/features/boomflow/types";

export const cisDbApi = {
  cisDbListProfiles: bindApiMethod<[], CisProfileInfo[]>("cisDbListProfiles", {
    command: "cis_db_list_profiles"
  }),
  cisDbSaveProfile: bindApiMethod<[CisSaveProfilePayload], CisProfileInfo>("cisDbSaveProfile", {
    command: "cis_db_save_profile",
    argKey: "payload"
  }),
  cisDbDeleteProfile: bindApiMethod<[{ id: string }], { deleted: string }>("cisDbDeleteProfile", {
    command: "cis_db_delete_profile",
    argKey: "payload"
  }),
  cisDbTestConnection: bindApiMethod<
    [{ profileId: string; password?: string }],
    CisConnectionInfo
  >("cisDbTestConnection", {
    command: "cis_db_test_connection",
    argKey: "payload"
  }),
  cisDbGetClassificationTree: bindApiMethod<
    [{ profileId: string }],
    CisClassificationResponse
  >("cisDbGetClassificationTree", {
    command: "cis_db_get_classification_tree",
    argKey: "payload"
  }),
  cisDbListTableColumns: bindApiMethod<
    [{ profileId: string; table: string }],
    CisTableColumnsResponse
  >("cisDbListTableColumns", {
    command: "cis_db_list_table_columns",
    argKey: "payload"
  }),
  cisDbQueryTable: bindApiMethod<[CisTableQueryPayload], CisTableQueryResponse>(
    "cisDbQueryTable",
    {
      command: "cis_db_query_table",
      argKey: "payload"
    }
  ),
  cisDbExportTable: bindApiMethod<[CisExportTablePayload], CisExportTableResponse>(
    "cisDbExportTable",
    {
      command: "cis_db_export_table",
      argKey: "payload"
    }
  ),
  cisDbParseModelInput: bindApiMethod<[CisParseModelsPayload], CisParseModelsResponse>(
    "cisDbParseModelInput",
    {
      command: "cis_db_parse_model_input",
      argKey: "payload"
    }
  ),
  cisDbSuggestMaterialCodes: bindApiMethod<
    [CisSuggestMaterialCodesPayload],
    CisSuggestMaterialCodesResponse
  >("cisDbSuggestMaterialCodes", {
    command: "cis_db_suggest_material_codes",
    argKey: "payload"
  }),
  cisDbCheckDuplicates: bindApiMethod<
    [CisCheckDuplicatesPayload],
    CisCheckDuplicatesResponse
  >("cisDbCheckDuplicates", {
    command: "cis_db_check_duplicates",
    argKey: "payload"
  }),
  cisDbPreviewEntries: bindApiMethod<[CisEntriesPayload], CisEntriesPreviewResponse>(
    "cisDbPreviewEntries",
    {
      command: "cis_db_preview_entries",
      argKey: "payload"
    }
  ),
  cisDbCommitEntries: bindApiMethod<[CisEntriesPayload], CisEntriesCommitResponse>(
    "cisDbCommitEntries",
    {
      command: "cis_db_commit_entries",
      argKey: "payload"
    }
  ),
  cisDbAutofillBatch: bindApiMethod<
    [CisAutofillBatchPayload],
    CisAutofillBatchResponse
  >("cisDbAutofillBatch", {
    command: "cis_db_autofill_batch",
    argKey: "payload"
  }),
  onCisDbAutofillProgress: bindSubscriptionMethod<CisAutofillProgressEvent>(
    "onCisDbAutofillProgress",
    "cis-db-autofill-progress"
  ),
  cisDbGetStorageSettings: bindApiMethod<[], CisStorageSettingsInfo>(
    "cisDbGetStorageSettings",
    {
      command: "cis_db_get_storage_settings"
    }
  ),
  cisDbSaveStorageSettings: bindApiMethod<[CisStorageSettings], CisStorageSettingsInfo>(
    "cisDbSaveStorageSettings",
    {
      command: "cis_db_save_storage_settings",
      argKey: "payload"
    }
  ),
  cisDbEntryCreateDraft: bindApiMethod<
    [CisGateCreateDraftsPayload],
    CisGateCreateDraftsResponse
  >("cisDbEntryCreateDraft", {
    command: "cis_db_entry_create_draft",
    argKey: "payload"
  }),
  cisDbEntryUpdateDraft: bindApiMethod<[CisGateUpdateDraftPayload], CisEntryDraft>(
    "cisDbEntryUpdateDraft",
    {
      command: "cis_db_entry_update_draft",
      argKey: "payload"
    }
  ),
  cisDbEntryPrepareCandidate: bindApiMethod<[CisGatePreparePayload], CisEntryDraft>(
    "cisDbEntryPrepareCandidate",
    {
      command: "cis_db_entry_prepare_candidate",
      argKey: "payload"
    }
  ),
  cisDbEntryRunValidation: bindApiMethod<[CisGateRunValidationPayload], CisValidationReport>(
    "cisDbEntryRunValidation",
    {
      command: "cis_db_entry_run_validation",
      argKey: "payload"
    }
  ),
  cisDbEntryConfirmAndCommit: bindApiMethod<
    [CisGateConfirmCommitPayload],
    CisGateConfirmCommitResponse
  >("cisDbEntryConfirmAndCommit", {
    command: "cis_db_entry_confirm_and_commit",
    argKey: "payload"
  }),
  cisDbEntryGetDraft: bindApiMethod<[CisGateDraftRefPayload], CisEntryDraft>(
    "cisDbEntryGetDraft",
    {
      command: "cis_db_entry_get_draft",
      argKey: "payload"
    }
  ),
  cisDbEntryGetReport: bindApiMethod<[CisGateReportRefPayload], CisValidationReport>(
    "cisDbEntryGetReport",
    {
      command: "cis_db_entry_get_report",
      argKey: "payload"
    }
  ),
  cisDbEntryDiscardDraft: bindApiMethod<[CisGateDraftRefPayload], { discarded: string }>(
    "cisDbEntryDiscardDraft",
    {
      command: "cis_db_entry_discard_draft",
      argKey: "payload"
    }
  ),
  cisDbEntryGetGateProfiles: bindApiMethod<[], CisGateProfilesResponse>(
    "cisDbEntryGetGateProfiles",
    {
      command: "cis_db_entry_get_gate_profiles"
    }
  ),
  cisDbEntrySaveGateProfile: bindApiMethod<[CisGateSaveProfilePayload], CisGateProfile>(
    "cisDbEntrySaveGateProfile",
    {
      command: "cis_db_entry_save_gate_profile",
      argKey: "payload"
    }
  )
};
