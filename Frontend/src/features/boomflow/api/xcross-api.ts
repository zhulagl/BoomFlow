import { bindApiMethod } from "@/features/boomflow/api/transport";
import type {
  XCrossApplyResult,
  XCrossCaptureResult,
  XCrossCurrentContext,
  XCrossPreview,
  XCrossTemplate,
  XCrossTemplateSummary
} from "@/features/boomflow/types";

export const xcrossApi = {
  xcrossListTemplates: bindApiMethod<[], XCrossTemplateSummary[]>("xcrossListTemplates", {
    command: "xcross_list_templates"
  }),
  xcrossGetTemplate: bindApiMethod<[{ id: string }], XCrossTemplate>("xcrossGetTemplate", {
    command: "xcross_get_template",
    argKey: "payload"
  }),
  xcrossSaveTemplate: bindApiMethod<[{ template: XCrossTemplate }], XCrossTemplate>(
    "xcrossSaveTemplate",
    {
      command: "xcross_save_template",
      argKey: "payload"
    }
  ),
  xcrossDeleteTemplate: bindApiMethod<[{ id: string }], { deleted: string }>(
    "xcrossDeleteTemplate",
    {
      command: "xcross_delete_template",
      argKey: "payload"
    }
  ),
  xcrossImportTemplate: bindApiMethod<[{ content: string; name?: string }], XCrossTemplate>(
    "xcrossImportTemplate",
    {
      command: "xcross_import_template",
      argKey: "payload"
    }
  ),
  xcrossGetCurrent: bindApiMethod<[], XCrossCurrentContext>("xcrossGetCurrent", {
    command: "xcross_get_current"
  }),
  xcrossCaptureTemplate: bindApiMethod<[], XCrossCaptureResult>("xcrossCaptureTemplate", {
    command: "xcross_capture_template"
  }),
  xcrossPreviewApply: bindApiMethod<[{ template: XCrossTemplate }], XCrossPreview>(
    "xcrossPreviewApply",
    {
      command: "xcross_preview_apply",
      argKey: "payload"
    }
  ),
  xcrossApply: bindApiMethod<[{ template: XCrossTemplate; refreshDrc?: boolean }], XCrossApplyResult>(
    "xcrossApply",
    {
      command: "xcross_apply",
      argKey: "payload"
    }
  )
};
