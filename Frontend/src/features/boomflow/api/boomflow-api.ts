import { allegroApi } from "@/features/boomflow/api/allegro-api";
import { autoRefdesApi } from "@/features/boomflow/api/auto-refdes-api";
import { captureApi } from "@/features/boomflow/api/capture-api";
import { cisDbApi } from "@/features/boomflow/api/cis-db-api";
import { constraintManagerApi } from "@/features/boomflow/api/constraint-manager-api";
import { coreApi } from "@/features/boomflow/api/core-api";
import { customSkillApi } from "@/features/boomflow/api/custom-skill-api";
import { designQaApi } from "@/features/boomflow/api/design-qa-api";
import { drawingNumberApi } from "@/features/boomflow/api/drawing-number-api";
import { footprintCheckApi } from "@/features/boomflow/api/footprint-check-api";
import { footprintHubApi } from "@/features/boomflow/api/footprint-hub-api";
import { ibomApi } from "@/features/boomflow/api/ibom-api";
import { layerViewApi } from "@/features/boomflow/api/layer-view-api";
import { lcscApi } from "@/features/boomflow/api/lcsc-api";
import { routeCopyApi } from "@/features/boomflow/api/route-copy-api";
import { schDiffApi } from "@/features/boomflow/api/sch-diff-api";
import { silkApi } from "@/features/boomflow/api/silk-api";
import { textBlockApi } from "@/features/boomflow/api/text-block-api";
import { xcrossApi } from "@/features/boomflow/api/xcross-api";

export {
  isApiUnavailableError,
  isNativeBridgeAvailable
} from "@/features/boomflow/api/transport";
export {
  allegroApi,
  autoRefdesApi,
  captureApi,
  cisDbApi,
  constraintManagerApi,
  coreApi,
  customSkillApi,
  designQaApi,
  drawingNumberApi,
  footprintCheckApi,
  footprintHubApi,
  ibomApi,
  layerViewApi,
  lcscApi,
  routeCopyApi,
  schDiffApi,
  silkApi,
  textBlockApi,
  xcrossApi
};

export const boomflowApi = {
  ...coreApi,
  ...captureApi,
  ...cisDbApi,
  ...constraintManagerApi,
  ...silkApi,
  ...allegroApi,
  ...autoRefdesApi,
  ...lcscApi,
  ...customSkillApi,
  ...designQaApi,
  ...drawingNumberApi,
  ...footprintCheckApi,
  ...footprintHubApi,
  ...ibomApi,
  ...layerViewApi,
  ...routeCopyApi,
  ...schDiffApi,
  ...textBlockApi,
  ...xcrossApi
};

export type BoomFlowApi = typeof boomflowApi;
