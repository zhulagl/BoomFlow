import { bindApiMethod, bindSubscriptionMethod } from "@/features/boomflow/api/transport";
import type {
  FcBoardSnapshot,
  FcDeleteTemplateResult,
  FcEvaluateInput,
  FcEvaluationReport,
  FcImportTemplateResult,
  FcPendingImage,
  FcProgress,
  FcReportExportResult,
  FcReportFormat,
  FcTemplate,
  FcTemplateExportResult,
  FcTemplateImagePayload,
  FcTemplateSaveResult,
  FcTemplateSummary
} from "@/features/boomflow/types";

export const footprintCheckApi = {
  fcReadBoard: bindApiMethod<[], FcBoardSnapshot>("fcReadBoard", {
    command: "fc_read_board"
  }),
  fcCancelBoardRead: bindApiMethod<[], boolean>("fcCancelBoardRead", {
    command: "fc_cancel_board_read"
  }),
  fcListTemplates: bindApiMethod<[], FcTemplateSummary[]>("fcListTemplates", {
    command: "fc_list_templates"
  }),
  fcGetTemplate: bindApiMethod<[{ id: string }], FcTemplate>("fcGetTemplate", {
    command: "fc_get_template",
    argKey: "payload"
  }),
  fcSaveTemplate: bindApiMethod<
    [{ template: FcTemplate; pendingImages?: FcPendingImage[] }],
    FcTemplateSaveResult
  >("fcSaveTemplate", {
    command: "fc_save_template",
    argKey: "payload"
  }),
  fcDeleteTemplate: bindApiMethod<[{ id: string }], FcDeleteTemplateResult>(
    "fcDeleteTemplate",
    {
      command: "fc_delete_template",
      argKey: "payload"
    }
  ),
  fcDuplicateTemplate: bindApiMethod<[{ id: string; name?: string }], FcTemplateSaveResult>(
    "fcDuplicateTemplate",
    {
      command: "fc_duplicate_template",
      argKey: "payload"
    }
  ),
  fcGetTemplateImage: bindApiMethod<
    [{ templateId: string; imageId: string }],
    FcTemplateImagePayload
  >("fcGetTemplateImage", {
    command: "fc_get_template_image",
    argKey: "payload"
  }),
  fcExportTemplate: bindApiMethod<
    [{ id: string; includeImages?: boolean }],
    FcTemplateExportResult
  >("fcExportTemplate", {
    command: "fc_export_template",
    argKey: "payload"
  }),
  fcImportTemplate: bindApiMethod<
    [{ content: string; name?: string }],
    FcImportTemplateResult
  >("fcImportTemplate", {
    command: "fc_import_template",
    argKey: "payload"
  }),
  fcEvaluate: bindApiMethod<[FcEvaluateInput], FcEvaluationReport>("fcEvaluate", {
    command: "fc_evaluate",
    argKey: "payload"
  }),
  fcExportReport: bindApiMethod<
    [
      {
        format: FcReportFormat | "md";
        outputPath: string;
        locale: string;
        report: FcEvaluationReport;
      }
    ],
    FcReportExportResult
  >("fcExportReport", {
    command: "fc_export_report",
    argKey: "payload"
  }),
  onFootprintCheckProgress: bindSubscriptionMethod<FcProgress>(
    "onFootprintCheckProgress",
    "footprint-check-progress"
  )
};
