import { bindApiMethod } from "@/features/boomflow/api/transport";
import type {
  DrawingNumberContext,
  DrawingNumberPlacePayload,
  DrawingNumberPlaceResult,
  DrawingNumberUndoResult
} from "@/features/boomflow/types";

export const drawingNumberApi = {
  drawingNumberGetContext: bindApiMethod<[], DrawingNumberContext>(
    "drawingNumberGetContext",
    {
      command: "drawing_number_get_context"
    }
  ),
  drawingNumberPlace: bindApiMethod<[DrawingNumberPlacePayload], DrawingNumberPlaceResult>(
    "drawingNumberPlace",
    {
      command: "drawing_number_place",
      argKey: "payload"
    }
  ),
  drawingNumberUndo: bindApiMethod<[], DrawingNumberUndoResult>("drawingNumberUndo", {
    command: "drawing_number_undo"
  })
};
