import { bindApiMethod } from "@/features/boomflow/api/transport";
import type {
  CisClassificationResponse,
  CisConnectionInfo,
  CisProfileInfo,
  CisSaveProfilePayload,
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
  )
};
