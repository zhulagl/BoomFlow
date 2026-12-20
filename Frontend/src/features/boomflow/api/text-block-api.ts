import { bindApiMethod } from "@/features/boomflow/api/transport";
import type {
  TextBlockApplyPayload,
  TextBlockApplyResult,
  TextBlockBoardState,
  TextBlockImportTemplatePayload,
  TextBlockSaveTemplatePayload,
  TextBlockTemplate,
  TextBlockTemplateIdPayload,
  TextBlockTemplateSummary,
  TextBlockUndoResult
} from "@/features/boomflow/types";

export const textBlockApi = {
  textBlockListTemplates: bindApiMethod<[], TextBlockTemplateSummary[]>(
    "textBlockListTemplates",
    {
      command: "text_block_list_templates",
      useFallback: true,
      fallbackValue: []
    }
  ),
  textBlockGetTemplate: bindApiMethod<[TextBlockTemplateIdPayload], TextBlockTemplate>(
    "textBlockGetTemplate",
    {
      command: "text_block_get_template",
      argKey: "payload"
    }
  ),
  textBlockSaveTemplate: bindApiMethod<[TextBlockSaveTemplatePayload], TextBlockTemplate>(
    "textBlockSaveTemplate",
    {
      command: "text_block_save_template",
      argKey: "payload"
    }
  ),
  textBlockDeleteTemplate: bindApiMethod<[TextBlockTemplateIdPayload], { deleted: string }>(
    "textBlockDeleteTemplate",
    {
      command: "text_block_delete_template",
      argKey: "payload"
    }
  ),
  textBlockImportTemplate: bindApiMethod<[TextBlockImportTemplatePayload], TextBlockTemplate>(
    "textBlockImportTemplate",
    {
      command: "text_block_import_template",
      argKey: "payload"
    }
  ),
  textBlockGetCurrent: bindApiMethod<[], TextBlockBoardState>("textBlockGetCurrent", {
    command: "text_block_get_current"
  }),
  textBlockApply: bindApiMethod<[TextBlockApplyPayload], TextBlockApplyResult>("textBlockApply", {
    command: "text_block_apply",
    argKey: "payload"
  }),
  textBlockUndo: bindApiMethod<[], TextBlockUndoResult>("textBlockUndo", {
    command: "text_block_undo"
  })
};
