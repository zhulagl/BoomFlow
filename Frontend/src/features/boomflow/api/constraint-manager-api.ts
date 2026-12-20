import { bindApiMethod } from "@/features/boomflow/api/transport";
import type {
  CmApplyResult,
  CmCaptureResult,
  CmCurrentContext,
  CmMatchResponse,
  CmPreview,
  CmRollbackResult,
  CmSnapshotInfoResponse,
  CmTemplate,
  CmTemplateSummary
} from "@/features/boomflow/types";

export const constraintManagerApi = {
  cmListTemplates: bindApiMethod<[], CmTemplateSummary[]>("cmListTemplates", {
    command: "cm_list_templates"
  }),
  cmGetTemplate: bindApiMethod<[{ id: string }], CmTemplate>("cmGetTemplate", {
    command: "cm_get_template",
    argKey: "payload"
  }),
  cmSaveTemplate: bindApiMethod<[{ template: CmTemplate }], CmTemplate>("cmSaveTemplate", {
    command: "cm_save_template",
    argKey: "payload"
  }),
  cmDeleteTemplate: bindApiMethod<[{ id: string }], { deleted: string }>("cmDeleteTemplate", {
    command: "cm_delete_template",
    argKey: "payload"
  }),
  cmImportTemplate: bindApiMethod<[{ content: string; name?: string }], CmTemplate>(
    "cmImportTemplate",
    {
      command: "cm_import_template",
      argKey: "payload"
    }
  ),
  cmGetCurrent: bindApiMethod<[], CmCurrentContext>("cmGetCurrent", {
    command: "cm_get_current"
  }),
  cmMatchPatterns: bindApiMethod<[{ patterns: string[] }], CmMatchResponse>("cmMatchPatterns", {
    command: "cm_match_patterns",
    argKey: "payload"
  }),
  cmCaptureTemplate: bindApiMethod<[], CmCaptureResult>("cmCaptureTemplate", {
    command: "cm_capture_template"
  }),
  cmPreviewApply: bindApiMethod<[{ template: CmTemplate }], CmPreview>("cmPreviewApply", {
    command: "cm_preview_apply",
    argKey: "payload"
  }),
  cmApply: bindApiMethod<[{ template: CmTemplate; refreshDrc?: boolean }], CmApplyResult>(
    "cmApply",
    {
      command: "cm_apply",
      argKey: "payload"
    }
  ),
  cmSnapshotInfo: bindApiMethod<[], CmSnapshotInfoResponse>("cmSnapshotInfo", {
    command: "cm_snapshot_info"
  }),
  cmRollback: bindApiMethod<[{ refreshDrc?: boolean }], CmRollbackResult>("cmRollback", {
    command: "cm_rollback",
    argKey: "payload"
  })
};
