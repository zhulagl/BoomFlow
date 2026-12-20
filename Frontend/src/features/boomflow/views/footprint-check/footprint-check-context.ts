import { createContext, useContext } from "react";

import type {
  FcBoardSnapshot,
  FcFootprintGroup,
  FcManualDistance,
  FcOverlayReview,
  FcOverrideInput,
  FcParameter,
  FcProgress,
  FcReportFormat,
  FcTemplate,
  FcTemplateSummary,
  FcTemplateUnit,
  FcEvaluationReport,
  FcComparison,
  FcPinRoleOverrides,
  FcStandardSource
} from "@/features/boomflow/types";

import type {
  FcLanguage,
  FcLocalizedError,
  FcParamMode,
  FcTranslate,
  TemplateValidationResult
} from "./footprint-check-model";

export type FootprintCheckTopTab = "check" | "templates" | "report";
export type TemplateNarrowTab = "library" | "editor";

export interface PendingDraftImage {
  id: string;
  fileName: string;
  mimeType: string;
  sizeBytes: number;
  width: number;
  height: number;
  dataBase64: string;
  image: HTMLImageElement;
}

export interface FcImageResource {
  status: "loading" | "ready" | "error";
  image?: HTMLImageElement;
  src?: string;
  error?: string;
}

export interface FcWorkingFlags {
  savingTemplate: boolean;
  exportingTemplate: boolean;
  importingTemplate: boolean;
  duplicatingTemplate: boolean;
  deletingTemplate: boolean;
  loadingTemplate: boolean;
  runningCheck: boolean;
  reportExporting: FcReportFormat | null;
}

export interface FootprintCheckWorkspace {
  t: FcTranslate;
  lang: FcLanguage;
  isWide: boolean;

  topTab: FootprintCheckTopTab;
  setTopTab: (tab: FootprintCheckTopTab) => void;
  narrowTemplateTab: TemplateNarrowTab;
  setNarrowTemplateTab: (tab: TemplateNarrowTab) => void;
  canvasUnit: "mm" | "mil";
  setCanvasUnit: (unit: "mm" | "mil") => void;

  bridgeAvailable: boolean;
  snapshot: FcBoardSnapshot | null;
  reading: boolean;
  cancelling: boolean;
  progress: FcProgress | null;
  readError: FcLocalizedError | null;
  readBoard: () => void;
  cancelRead: () => void;

  templates: FcTemplateSummary[];
  libraryLoading: boolean;
  libraryError: FcLocalizedError | null;
  refreshTemplates: () => void;
  templateCache: Record<string, FcTemplate>;
  templateLoadErrors: Record<string, FcLocalizedError>;
  ensureTemplateLoaded: (id: string) => void;

  draft: FcTemplate;
  draftDirty: boolean;
  paramModes: Record<string, FcParamMode>;
  validation: TemplateValidationResult;
  pendingImages: Record<string, PendingDraftImage>;
  editorActiveImageId: string | null;
  setEditorActiveImageId: (id: string | null) => void;
  matchedGroupForDraft: FcFootprintGroup | null;

  working: FcWorkingFlags;

  updateDraft: (updater: (prev: FcTemplate) => FcTemplate) => void;
  setParamMode: (key: string, mode: FcParamMode) => void;
  addParameter: (key: string, options?: { source?: FcStandardSource }) => void;
  removeParameter: (key: string) => void;
  updateParameter: (key: string, patch: Partial<FcParameter>) => void;
  updatePinRoleOverrides: (role: keyof FcPinRoleOverrides, pins: string[]) => void;
  changeTemplateUnit: (unit: FcTemplateUnit) => void;
  backfillParameter: (parameter: FcParameter) => void;
  backfillPinCount: () => void;
  backfillMountType: () => void;

  newTemplate: (options?: { footprintName?: string; open?: boolean }) => void;
  requestOpenTemplate: (
    id: string,
    options?: { activeImageId?: string | null }
  ) => void;
  saveTemplate: () => void;
  duplicateTemplate: () => void;
  exportTemplate: (includeImages: boolean) => void;
  importTemplateFile: (file: File) => void;
  requestDeleteTemplate: (id: string, name: string) => void;

  addImages: (files: File[], replaceId?: string) => void;
  removeImage: (id: string) => void;
  getImageElement: (templateId: string, imageId: string) => HTMLImageElement | null;
  getImageSrc: (templateId: string, imageId: string) => string | null;
  isPendingImage: (imageId: string) => boolean;
  isImageLoading: (templateId: string, imageId: string) => boolean;
  isImageError: (templateId: string, imageId: string) => boolean;

  bindings: Record<string, string>;
  ambiguousMatches: Record<string, FcTemplateSummary[]>;
  candidatesForGroup: (groupKey: string) => FcTemplateSummary[];
  bindGroup: (groupKey: string, specId: string | null) => void;

  manualValues: Record<string, Record<string, number>>;
  setManualValue: (groupKey: string, paramKey: string, value: number | null) => void;
  manualDistances: Record<string, FcManualDistance[]>;
  addManualDistance: (groupKey: string, record: FcManualDistance) => void;
  removeManualDistance: (groupKey: string, id: string) => void;
  overlayReviews: Record<string, FcOverlayReview>;
  setOverlayReview: (groupKey: string, review: FcOverlayReview) => void;
  overrides: Record<string, Record<string, FcOverrideInput>>;
  setOverride: (
    groupKey: string,
    comparisonKey: string,
    entry: FcOverrideInput | null
  ) => void;

  report: FcEvaluationReport | null;
  reportStale: boolean;
  runCheck: () => void;
  currentBoundCount: number;
  currentUnboundCount: number;
  groupResultFor: (groupKey: string) => import("@/features/boomflow/types").FcGroupResult | null;
  comparisonOverrideFor: (
    groupKey: string,
    comparisonKey: string
  ) => FcOverrideInput | undefined;
  reportComparisonFor: (
    groupKey: string,
    comparison: FcComparison
  ) => FcComparison | undefined;

  createTemplateForGroup: (group: FcFootprintGroup) => void;
  editTemplateFromCheck: (templateId: string, activeImageId?: string | null) => void;

  exportReport: (format: FcReportFormat) => void;
}

const FootprintCheckWorkspaceContext = createContext<FootprintCheckWorkspace | null>(null);

export const FootprintCheckWorkspaceProvider = FootprintCheckWorkspaceContext.Provider;

export function useFootprintCheckWorkspace(): FootprintCheckWorkspace {
  const value = useContext(FootprintCheckWorkspaceContext);
  if (!value) {
    throw new Error("useFootprintCheckWorkspace must be used inside FootprintCheckWorkspaceProvider");
  }
  return value;
}
