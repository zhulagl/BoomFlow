import type {
  CompiledFootprint,
  CompiledPadGeom,
  CompiledPath,
  CompiledPin,
  CompiledShape,
  CompiledText,
  LayerGroupId,
  LayerVisibility,
  Point2
} from "@/features/boomflow/views/footprint-hub/geometry";
import {
  classifyLayer,
  defaultLayerVisibility,
  LAYER_DEFS
} from "@/features/boomflow/views/footprint-hub/geometry";
import type {
  FcBoardSnapshot,
  FcComparison,
  FcEvaluateInput,
  FcFootprintGroup,
  FcGroupResult,
  FcIssue,
  FcManualDistance,
  FcMeasureValue,
  FcObjectCategory,
  FcOverlayReview,
  FcOverlayState,
  FcOverrideInput,
  FcParameter,
  FcParameterKind,
  FcPin,
  FcPinRoleOverrides,
  FcPointTarget,
  FcReferenceImage,
  FcSourceSummary,
  FcStandardRef,
  FcStandardRefs,
  FcStandardSource,
  FcStatus,
  FcTemplate,
  FcTemplateSummary,
  FcTemplateUnit,
  FcWarning
} from "@/features/boomflow/types";
import { resolveError } from "@/features/boomflow/utils";

export type FcTranslate = (key: string, options?: Record<string, unknown>) => string;
export type FcLanguage = "zh" | "en";
export type FcParamMode = "nominal" | "range";

export const FC_UNBOUND_SENTINEL = "__none__";
export const FC_EMPTY_SELECT_VALUE = "__unset__";
export const FC_CUSTOM_PARAM_OPTION = "__custom__";

export const FC_TEMPLATE_SCHEMA_VERSION = 2;
export const FC_BUILTIN_PARAM_KEYS = [
  "padWidth",
  "padHeight",
  "exposedPadWidth",
  "exposedPadHeight",
  "pitch",
  "rowSpan",
  "colSpan",
  "overallSpanX",
  "overallSpanY",
  "padShape",
  "exposedPadShape",
  "holeDiameter",
  "slotLength",
  "slotWidth",
  "padEdgeGap",
  "exposedPadGap",
  "locatingHoleCount",
  "locatingHoleDiameter",
  "locatingHoleSlotLength",
  "locatingHoleSlotWidth",
  "locatingHolePosition",
  "mechanicalPinCount",
  "mechanicalPinWidth",
  "mechanicalPinHeight",
  "mechanicalPinDiameter",
  "mechanicalPinShape",
  "mechanicalPinPosition",
  "placeBoundPresent",
  "placeBoundWidth",
  "placeBoundHeight",
  "assemblyBodyPresent",
  "assemblyBodyWidth",
  "assemblyBodyHeight",
  "model3dPresent",
  "model3dEnvelopeX",
  "model3dEnvelopeY",
  "model3dEnvelopeZ",
  "model3dOffsetX",
  "model3dOffsetY",
  "model3dOffsetZ",
  "model3dRotation",
  "model3dScale",
  "silkOutlinePresent",
  "silkOutlineLineWidth",
  "silkOutlineWidth",
  "silkOutlineHeight",
  "silkOutlineBodyOffset",
  "silkOutlinePadClearance",
  "pin1MarkerPresent",
  "pin1MarkerType",
  "pin1MarkerLineWidth",
  "pin1MarkerSize",
  "pin1MarkerPosition",
  "pin1MarkerPadClearance",
  "refdesSilkPresent",
  "refdesAssemblyPresent",
  "refdesTextMatchesRefdes",
  "refdesTextHeight",
  "refdesTextLineWidth",
  "refdesRotation",
  "refdesPlacement",
  "refdesInsidePlaceBound",
  "refdesPadClearance",
  "originConvention",
  "originOffsetX",
  "originOffsetY"
] as const;
export type FcBuiltinParamKey = (typeof FC_BUILTIN_PARAM_KEYS)[number];

export const FC_TOP_LEVEL_KEYS = ["pinCount", "mountType"] as const;

export interface FcBuiltinParamMeta {
  source: "datasheet" | "design_spec";
  kind: FcParameterKind;
  category: FcObjectCategory;
}

export const FC_BUILTIN_PARAM_META: Record<FcBuiltinParamKey, FcBuiltinParamMeta> = {
  padWidth: { source: "datasheet", kind: "numeric", category: "electrical" },
  padHeight: { source: "datasheet", kind: "numeric", category: "electrical" },
  exposedPadWidth: { source: "datasheet", kind: "numeric", category: "exposed" },
  exposedPadHeight: { source: "datasheet", kind: "numeric", category: "exposed" },
  pitch: { source: "datasheet", kind: "numeric", category: "electrical" },
  rowSpan: { source: "datasheet", kind: "numeric", category: "electrical" },
  colSpan: { source: "datasheet", kind: "numeric", category: "electrical" },
  overallSpanX: { source: "datasheet", kind: "numeric", category: "electrical" },
  overallSpanY: { source: "datasheet", kind: "numeric", category: "electrical" },
  padShape: { source: "datasheet", kind: "enum", category: "electrical" },
  exposedPadShape: { source: "datasheet", kind: "enum", category: "exposed" },
  holeDiameter: { source: "datasheet", kind: "numeric", category: "electrical" },
  slotLength: { source: "datasheet", kind: "numeric", category: "electrical" },
  slotWidth: { source: "datasheet", kind: "numeric", category: "electrical" },
  padEdgeGap: { source: "datasheet", kind: "numeric", category: "electrical" },
  exposedPadGap: { source: "datasheet", kind: "numeric", category: "electrical" },
  locatingHoleCount: { source: "datasheet", kind: "numeric", category: "locating_hole" },
  locatingHoleDiameter: { source: "datasheet", kind: "numeric", category: "locating_hole" },
  locatingHoleSlotLength: { source: "datasheet", kind: "numeric", category: "locating_hole" },
  locatingHoleSlotWidth: { source: "datasheet", kind: "numeric", category: "locating_hole" },
  locatingHolePosition: { source: "datasheet", kind: "point", category: "locating_hole" },
  mechanicalPinCount: { source: "datasheet", kind: "numeric", category: "mechanical_pin" },
  mechanicalPinWidth: { source: "datasheet", kind: "numeric", category: "mechanical_pin" },
  mechanicalPinHeight: { source: "datasheet", kind: "numeric", category: "mechanical_pin" },
  mechanicalPinDiameter: { source: "datasheet", kind: "numeric", category: "mechanical_pin" },
  mechanicalPinShape: { source: "datasheet", kind: "enum", category: "mechanical_pin" },
  mechanicalPinPosition: { source: "datasheet", kind: "point", category: "mechanical_pin" },
  placeBoundPresent: { source: "datasheet", kind: "boolean", category: "body" },
  placeBoundWidth: { source: "datasheet", kind: "numeric", category: "body" },
  placeBoundHeight: { source: "datasheet", kind: "numeric", category: "body" },
  assemblyBodyPresent: { source: "datasheet", kind: "boolean", category: "body" },
  assemblyBodyWidth: { source: "datasheet", kind: "numeric", category: "body" },
  assemblyBodyHeight: { source: "datasheet", kind: "numeric", category: "body" },
  model3dPresent: { source: "datasheet", kind: "boolean", category: "model3d" },
  model3dEnvelopeX: { source: "datasheet", kind: "numeric", category: "model3d" },
  model3dEnvelopeY: { source: "datasheet", kind: "numeric", category: "model3d" },
  model3dEnvelopeZ: { source: "datasheet", kind: "numeric", category: "model3d" },
  model3dOffsetX: { source: "datasheet", kind: "numeric", category: "model3d" },
  model3dOffsetY: { source: "datasheet", kind: "numeric", category: "model3d" },
  model3dOffsetZ: { source: "datasheet", kind: "numeric", category: "model3d" },
  model3dRotation: { source: "datasheet", kind: "numeric", category: "model3d" },
  model3dScale: { source: "datasheet", kind: "numeric", category: "model3d" },
  silkOutlinePresent: { source: "design_spec", kind: "boolean", category: "silk_outline" },
  silkOutlineLineWidth: { source: "design_spec", kind: "numeric", category: "silk_outline" },
  silkOutlineWidth: { source: "design_spec", kind: "numeric", category: "silk_outline" },
  silkOutlineHeight: { source: "design_spec", kind: "numeric", category: "silk_outline" },
  silkOutlineBodyOffset: { source: "design_spec", kind: "numeric", category: "silk_outline" },
  silkOutlinePadClearance: { source: "design_spec", kind: "numeric", category: "silk_outline" },
  pin1MarkerPresent: { source: "design_spec", kind: "boolean", category: "pin1_marker" },
  pin1MarkerType: { source: "design_spec", kind: "enum", category: "pin1_marker" },
  pin1MarkerLineWidth: { source: "design_spec", kind: "numeric", category: "pin1_marker" },
  pin1MarkerSize: { source: "design_spec", kind: "numeric", category: "pin1_marker" },
  pin1MarkerPosition: { source: "design_spec", kind: "point", category: "pin1_marker" },
  pin1MarkerPadClearance: { source: "design_spec", kind: "numeric", category: "pin1_marker" },
  refdesSilkPresent: { source: "design_spec", kind: "boolean", category: "refdes" },
  refdesAssemblyPresent: { source: "design_spec", kind: "boolean", category: "refdes" },
  refdesTextMatchesRefdes: { source: "design_spec", kind: "boolean", category: "refdes" },
  refdesTextHeight: { source: "design_spec", kind: "numeric", category: "refdes" },
  refdesTextLineWidth: { source: "design_spec", kind: "numeric", category: "refdes" },
  refdesRotation: { source: "design_spec", kind: "enum", category: "refdes" },
  refdesPlacement: { source: "design_spec", kind: "enum", category: "refdes" },
  refdesInsidePlaceBound: { source: "design_spec", kind: "boolean", category: "refdes" },
  refdesPadClearance: { source: "design_spec", kind: "numeric", category: "refdes" },
  originConvention: { source: "design_spec", kind: "enum", category: "origin" },
  originOffsetX: { source: "design_spec", kind: "numeric", category: "origin" },
  originOffsetY: { source: "design_spec", kind: "numeric", category: "origin" }
};

export const FC_SOURCE_CATEGORIES: Record<"datasheet" | "design_spec", FcObjectCategory[]> = {
  datasheet: ["electrical", "exposed", "locating_hole", "mechanical_pin", "body", "model3d"],
  design_spec: ["silk_outline", "pin1_marker", "refdes", "origin"]
};

export function builtinParamMeta(key: string): FcBuiltinParamMeta | undefined {
  return isBuiltinParamKey(key) ? FC_BUILTIN_PARAM_META[key] : undefined;
}

export const FC_EN_BUILTIN_LABELS: Record<string, string> = {
  pinCount: "Pin count",
  mountType: "Mount type",
  padWidth: "Peripheral pad width",
  padHeight: "Peripheral pad height",
  exposedPadWidth: "Exposed pad width",
  exposedPadHeight: "Exposed pad height",
  pitch: "Pitch",
  rowSpan: "Row span",
  colSpan: "Column span",
  overallSpanX: "Overall span X",
  overallSpanY: "Overall span Y",
  padShape: "Peripheral pad shape",
  exposedPadShape: "Exposed pad shape",
  holeDiameter: "Hole diameter",
  slotLength: "Slot length",
  slotWidth: "Slot width",
  padEdgeGap: "Pad edge gap",
  exposedPadGap: "Exposed pad gap",
  locatingHoleCount: "Locating hole count",
  locatingHoleDiameter: "Locating hole diameter",
  locatingHoleSlotLength: "Locating hole slot length",
  locatingHoleSlotWidth: "Locating hole slot width",
  locatingHolePosition: "Locating hole position",
  mechanicalPinCount: "Mechanical pin count",
  mechanicalPinWidth: "Mechanical pin width",
  mechanicalPinHeight: "Mechanical pin height",
  mechanicalPinDiameter: "Mechanical pin diameter",
  mechanicalPinShape: "Mechanical pin shape",
  mechanicalPinPosition: "Mechanical pin position",
  placeBoundPresent: "Place bound present",
  placeBoundWidth: "Place bound width",
  placeBoundHeight: "Place bound height",
  assemblyBodyPresent: "Assembly body present",
  assemblyBodyWidth: "Assembly body width",
  assemblyBodyHeight: "Assembly body height",
  model3dPresent: "3D model present",
  model3dEnvelopeX: "3D envelope X",
  model3dEnvelopeY: "3D envelope Y",
  model3dEnvelopeZ: "3D envelope Z",
  model3dOffsetX: "3D offset X",
  model3dOffsetY: "3D offset Y",
  model3dOffsetZ: "3D offset Z",
  model3dRotation: "3D rotation",
  model3dScale: "3D scale",
  silkOutlinePresent: "Silkscreen outline present",
  silkOutlineLineWidth: "Silkscreen outline line width",
  silkOutlineWidth: "Silkscreen outline width",
  silkOutlineHeight: "Silkscreen outline height",
  silkOutlineBodyOffset: "Silkscreen body offset",
  silkOutlinePadClearance: "Silkscreen pad clearance",
  pin1MarkerPresent: "Pin 1 marker present",
  pin1MarkerType: "Pin 1 marker type",
  pin1MarkerLineWidth: "Pin 1 marker line width",
  pin1MarkerSize: "Pin 1 marker size",
  pin1MarkerPosition: "Pin 1 marker position",
  pin1MarkerPadClearance: "Pin 1 marker pad clearance",
  refdesSilkPresent: "Refdes silkscreen present",
  refdesAssemblyPresent: "Refdes assembly present",
  refdesTextMatchesRefdes: "Refdes text matches refdes",
  refdesTextHeight: "Refdes text height",
  refdesTextLineWidth: "Refdes text line width",
  refdesRotation: "Refdes rotation",
  refdesPlacement: "Refdes placement",
  refdesInsidePlaceBound: "Refdes inside place bound",
  refdesPadClearance: "Refdes pad clearance",
  originConvention: "Origin convention",
  originOffsetX: "Origin offset X",
  originOffsetY: "Origin offset Y"
};

const FC_LEGACY_EN_BUILTIN_LABELS: Record<string, string> = {
  padWidth: "Pad width",
  padHeight: "Pad height",
  padShape: "Pad shape"
};

export const FC_MAX_ROLE_PIN_ENTRIES = 256;
export const FC_MAX_ROLE_PIN_CHARS = 64;
export const FC_MAX_POINT_TARGETS = 128;
export const FC_MAX_STANDARD_REF_CHARS = 300;
export const FC_MAX_MARKER_SELECTOR_CHARS = 300;
export const FC_MAX_ENUM_TEXT_CHARS = 200;
export const FC_CUSTOM_PARAM_DATASHEET_OPTION = "__custom_datasheet__";
export const FC_CUSTOM_PARAM_DESIGN_SPEC_OPTION = "__custom_design_spec__";
export const FC_PIN_DATUM_OPTION = "__pin__";
export const FC_DATUM_OPTIONS = [
  "origin",
  "body_center",
  "place_bound_center",
  "assembly_center",
  "pin1",
  "pad_array_center"
] as const;
export const FC_ORIGIN_CONVENTION_TOKENS = [
  "body_center",
  "place_bound_center",
  "assembly_center",
  "pin1",
  "pad_array_center"
] as const;

export const FC_MAX_TEMPLATE_NAME_CHARS = 120;
export const FC_MAX_FOOTPRINT_NAME_CHARS = 200;
export const FC_MAX_DESCRIPTION_CHARS = 4000;
export const FC_MAX_PARAMETERS = 100;
export const FC_MAX_LABEL_CHARS = 120;
export const FC_MAX_NOTES_CHARS = 2000;
export const FC_MAX_IMAGES = 8;
export const FC_MAX_IMAGE_BYTES = 10 * 1024 * 1024;
export const FC_MAX_TOTAL_IMAGE_BYTES = 20 * 1024 * 1024;
export const FC_MAX_IMPORT_BYTES = 35_000_000;
export const FC_IMAGE_MAX_DIMENSION = 16384;
export const FC_IMAGE_MAX_PIXELS = 50_000_000;
export const FC_DEFAULT_TOLERANCE_MM = 0.05;
export const FC_DEFAULT_OPACITY = 0.6;
export const FC_MIL_PER_MM = 39.37007874015748;
export const FC_MAX_MANUAL_DISTANCES = 100;

export const FC_STATUS_ORDER: FcStatus[] = [
  "fail",
  "review",
  "unable",
  "not_checked",
  "pass"
];

export interface FcLocalizedError {
  code: string;
  message: string;
  detail: string;
  text: string;
}

export interface TemplateValidationResult {
  valid: boolean;
  global: string[];
  parameterIssues: string[][];
}

export interface PreparedImageFile {
  fileName: string;
  mimeType: string;
  sizeBytes: number;
  width: number;
  height: number;
  dataBase64: string;
  image: HTMLImageElement;
}

export type PreparedImageResult =
  | { ok: true; image: PreparedImageFile }
  | { ok: false; errorKey: string; detail?: string };

export function isBuiltinParamKey(key: string): key is FcBuiltinParamKey {
  return (FC_BUILTIN_PARAM_KEYS as readonly string[]).includes(key);
}

export function isShapeParamKey(key: string): boolean {
  return key === "padShape" || key === "exposedPadShape";
}

export function isEnumParamKey(key: string): boolean {
  return builtinParamMeta(key)?.kind === "enum";
}

export function isBooleanParamKey(key: string): boolean {
  return builtinParamMeta(key)?.kind === "boolean";
}

export function isPointParamKey(key: string): boolean {
  return builtinParamMeta(key)?.kind === "point";
}

export function isRotationParamKey(key: string): boolean {
  return key === "model3dRotation";
}

export function isCountOrScaleParamKey(key: string): boolean {
  return (
    key === "locatingHoleCount" ||
    key === "mechanicalPinCount" ||
    key === "model3dScale"
  );
}

export function parameterDisplayUnit(
  parameter: Pick<FcParameter, "key" | "kind" | "unit">,
  templateUnit: FcTemplateUnit
): string {
  if (parameter.kind === "point") return templateUnit;
  if (parameter.kind !== "numeric") return "";
  const meta = builtinParamMeta(parameter.key);
  if (meta) {
    if (isRotationParamKey(parameter.key)) return "deg";
    if (isCountOrScaleParamKey(parameter.key)) return "";
    return templateUnit;
  }
  return parameter.unit || templateUnit;
}

export function isExposedPadParamKey(key: string): boolean {
  return (
    key === "exposedPadWidth" ||
    key === "exposedPadHeight" ||
    key === "exposedPadShape"
  );
}

export function emptyStandardRef(): FcStandardRef {
  return {
    document: "",
    revision: "",
    version: "",
    section: "",
    page: "",
    date: "",
    notes: ""
  };
}

export function normalizeStandardRef(
  input: Partial<FcStandardRef> | undefined | null
): FcStandardRef {
  return {
    document: String(input?.document ?? ""),
    revision: String(input?.revision ?? ""),
    version: String(input?.version ?? ""),
    section: String(input?.section ?? ""),
    page: String(input?.page ?? ""),
    date: String(input?.date ?? ""),
    notes: String(input?.notes ?? "")
  };
}

export function normalizeStandardRefs(
  input: Partial<FcStandardRefs> | undefined | null
): FcStandardRefs {
  return {
    datasheet: normalizeStandardRef(input?.datasheet),
    designSpec: normalizeStandardRef(input?.designSpec)
  };
}

export function emptyPinRoleOverrides(): FcPinRoleOverrides {
  return {
    exposedPinNumbers: [],
    mechanicalPinNumbers: [],
    locatingHolePinNumbers: []
  };
}

export function effectivePinRoleOverrides(
  template: Pick<FcTemplate, "pinRoleOverrides" | "exposedPinNumbers"> | null | undefined
): FcPinRoleOverrides {
  const raw = template?.pinRoleOverrides;
  const exposed =
    raw && Array.isArray(raw.exposedPinNumbers) && raw.exposedPinNumbers.length > 0
      ? raw.exposedPinNumbers
      : template?.exposedPinNumbers ?? [];
  return {
    exposedPinNumbers: Array.isArray(exposed) ? exposed.map((pin) => String(pin)) : [],
    mechanicalPinNumbers:
      raw && Array.isArray(raw.mechanicalPinNumbers)
        ? raw.mechanicalPinNumbers.map((pin) => String(pin))
        : [],
    locatingHolePinNumbers:
      raw && Array.isArray(raw.locatingHolePinNumbers)
        ? raw.locatingHolePinNumbers.map((pin) => String(pin))
        : []
  };
}

export function setPinRoleOverrideList(
  template: FcTemplate,
  role: keyof FcPinRoleOverrides,
  pins: string[]
): FcTemplate {
  const current = effectivePinRoleOverrides(template);
  const next: FcPinRoleOverrides = { ...current, [role]: pins };
  return {
    ...template,
    pinRoleOverrides: next,
    exposedPinNumbers: [...next.exposedPinNumbers]
  };
}

export function standardRefHasContent(reference: FcStandardRef | null | undefined): boolean {
  if (!reference) return false;
  return [
    reference.document,
    reference.revision,
    reference.version,
    reference.section,
    reference.page,
    reference.date,
    reference.notes
  ].some((value) => String(value ?? "").trim().length > 0);
}

export function standardRefsHaveContent(refs: FcStandardRefs | null | undefined): boolean {
  return standardRefHasContent(refs?.datasheet) || standardRefHasContent(refs?.designSpec);
}

export function formatStandardRefText(reference: FcStandardRef | null | undefined): string {
  if (!reference) return "";
  return [
    reference.document,
    reference.revision,
    reference.version,
    reference.section,
    reference.page,
    reference.date,
    reference.notes
  ]
    .map((value) => String(value ?? "").trim())
    .filter(Boolean)
    .join(" / ");
}

function isDefaultBuiltinLabel(key: string, label: string): boolean {
  const trimmed = label.trim();
  if (!trimmed || trimmed === key) return true;
  const lower = trimmed.toLowerCase();
  const enDefault = FC_EN_BUILTIN_LABELS[key];
  if (enDefault && lower === enDefault.toLowerCase()) return true;
  const legacy = FC_LEGACY_EN_BUILTIN_LABELS[key];
  return Boolean(legacy && lower === legacy.toLowerCase());
}

export function defaultToleranceForUnit(unit: FcTemplateUnit): number {
  return unit === "mil"
    ? Number((FC_DEFAULT_TOLERANCE_MM * FC_MIL_PER_MM).toFixed(4))
    : FC_DEFAULT_TOLERANCE_MM;
}

export function roundToUnitPrecision(value: number, unit: string): number {
  const decimals = unit === "mil" ? 1 : 2;
  const rounded = Number(value.toFixed(decimals));
  return Object.is(rounded, -0) ? 0 : rounded;
}

export function convertMmToUnit(mmValue: number, unit: string): number {
  const converted = unit === "mil" ? mmValue * FC_MIL_PER_MM : mmValue;
  return roundToUnitPrecision(converted, unit);
}

export function convertUnitValue(value: number, fromUnit: string, toUnit: string): number {
  if (fromUnit === toUnit) return value;
  const converted = toUnit === "mil" ? value * FC_MIL_PER_MM : value * 0.0254;
  return Number(converted.toFixed(6));
}

export function displayParameterLabel(parameter: FcParameter, t: FcTranslate): string {
  const key = parameter.key;
  const label = parameter.label.trim();
  if (isBuiltinParamKey(key) && isDefaultBuiltinLabel(key, label)) {
    return t(`params.${key}`);
  }
  return label || key;
}

export function displayComparisonLabel(
  comparison: Pick<FcComparison, "key" | "label">,
  t: FcTranslate
): string {
  const label = comparison.label.trim();
  const key = comparison.key;
  const builtin = Boolean(FC_EN_BUILTIN_LABELS[key]);
  if (builtin && isDefaultBuiltinLabel(key, label)) {
    return t(`params.${key}`);
  }
  return label || key;
}

export function canonicalFootprintKey(name: string): string {
  return name.trim().toUpperCase();
}

export function cloneTemplate(template: FcTemplate): FcTemplate {
  return JSON.parse(JSON.stringify(template)) as FcTemplate;
}

function normalizePointTarget(input: Partial<FcPointTarget> | undefined | null): FcPointTarget {
  const numberOrNull = (value: unknown): number | null =>
    typeof value === "number" && Number.isFinite(value) ? value : null;
  return {
    pinNumbers: Array.isArray(input?.pinNumbers)
      ? input!.pinNumbers.map((pin) => String(pin))
      : [],
    expectedX: numberOrNull(input?.expectedX),
    expectedY: numberOrNull(input?.expectedY),
    toleranceX: numberOrNull(input?.toleranceX),
    toleranceY: numberOrNull(input?.toleranceY),
    radialTolerance: numberOrNull(input?.radialTolerance)
  };
}

export function createEmptyPointTarget(): FcPointTarget {
  return normalizePointTarget(null);
}

const FC_PARAMETER_KINDS: FcParameterKind[] = [
  "numeric",
  "enum",
  "boolean",
  "text",
  "point",
  "model3d"
];

function normalizeParameterKind(kind: unknown): FcParameterKind {
  const value = String(kind ?? "").trim().toLowerCase();
  return (FC_PARAMETER_KINDS as string[]).includes(value)
    ? (value as FcParameterKind)
    : "numeric";
}

function builtinNumericUnit(key: string, templateUnit: FcTemplateUnit): string {
  if (isRotationParamKey(key)) return "deg";
  if (isCountOrScaleParamKey(key)) return "";
  return templateUnit;
}

export function normalizeTemplateLabelsForEditing(template: FcTemplate): FcTemplate {
  const next = cloneTemplate(template);
  next.schemaVersion = FC_TEMPLATE_SCHEMA_VERSION;
  next.unit = next.unit === "mil" ? "mil" : "mm";
  const overrides = effectivePinRoleOverrides(next);
  next.pinRoleOverrides = overrides;
  next.exposedPinNumbers = [...overrides.exposedPinNumbers];
  next.standardRefs = normalizeStandardRefs(next.standardRefs);
  const rawParameters = Array.isArray(next.parameters) ? next.parameters : [];
  next.parameters = rawParameters.map((raw) => {
    const parameter = raw as Partial<FcParameter>;
    const key = String(parameter.key ?? "");
    const meta = builtinParamMeta(key);
    const kind = meta?.kind ?? normalizeParameterKind(parameter.kind);
    const source: FcStandardSource = meta
      ? meta.source
      : parameter.source === "design_spec"
        ? "design_spec"
        : "datasheet";
    const label =
      meta && isDefaultBuiltinLabel(key, String(parameter.label ?? ""))
        ? ""
        : String(parameter.label ?? "");
    const base: FcParameter = {
      key,
      label,
      kind,
      source,
      expected: typeof parameter.expected === "number" ? parameter.expected : null,
      tolerance: typeof parameter.tolerance === "number" ? parameter.tolerance : null,
      min: typeof parameter.min === "number" ? parameter.min : null,
      max: typeof parameter.max === "number" ? parameter.max : null,
      expectedText: String(parameter.expectedText ?? ""),
      expectedBool: typeof parameter.expectedBool === "boolean" ? parameter.expectedBool : null,
      datum: String(parameter.datum ?? "").trim().toLowerCase(),
      targets: Array.isArray(parameter.targets)
        ? parameter.targets.map((target) => normalizePointTarget(target))
        : [],
      markerSelector: String(parameter.markerSelector ?? "").trim(),
      pinNumbers: Array.isArray(parameter.pinNumbers)
        ? parameter.pinNumbers.map((pin) => String(pin))
        : [],
      unit: "",
      enabled: parameter.enabled !== false,
      notes: String(parameter.notes ?? "")
    };
    if (kind === "numeric") {
      base.unit = meta
        ? builtinNumericUnit(key, next.unit)
        : String(parameter.unit ?? "") || next.unit;
      base.expectedText = "";
      base.expectedBool = null;
      base.targets = [];
      if (key !== "originOffsetX" && key !== "originOffsetY") base.datum = "";
    } else if (kind === "enum") {
      base.unit = "";
      base.expected = null;
      base.min = null;
      base.max = null;
      base.expectedBool = null;
      base.targets = [];
      base.datum = "";
      base.expectedText = String(parameter.expectedText ?? "").trim();
      if (key !== "originConvention") base.tolerance = null;
    } else if (kind === "boolean" || kind === "model3d") {
      base.unit = "";
      base.expected = null;
      base.tolerance = null;
      base.min = null;
      base.max = null;
      base.datum = "";
      base.targets = [];
      if (base.expectedBool === null) {
        const text = base.expectedText.trim().toLowerCase();
        if (["true", "yes", "1", "pass", "present"].includes(text)) base.expectedBool = true;
        else if (["false", "no", "0", "fail", "absent"].includes(text)) base.expectedBool = false;
      }
      base.expectedText = "";
    } else if (kind === "point") {
      base.unit = next.unit;
      base.expected = null;
      base.tolerance = null;
      base.min = null;
      base.max = null;
      base.expectedText = "";
      base.expectedBool = null;
    } else {
      base.unit = "";
      base.expected = null;
      base.tolerance = null;
      base.min = null;
      base.max = null;
      base.expectedBool = null;
      base.datum = "";
      base.targets = [];
    }
    return base;
  });
  return next;
}

export function createNewTemplate(options: {
  name: string;
  footprintName?: string;
  unit?: FcTemplateUnit;
}): FcTemplate {
  return {
    schemaVersion: FC_TEMPLATE_SCHEMA_VERSION,
    id: "",
    name: options.name.slice(0, FC_MAX_TEMPLATE_NAME_CHARS),
    footprintName: (options.footprintName ?? "").slice(0, FC_MAX_FOOTPRINT_NAME_CHARS),
    description: "",
    mountType: "",
    pinCountExpected: null,
    exposedPinNumbers: [],
    pinRoleOverrides: emptyPinRoleOverrides(),
    standardRefs: normalizeStandardRefs(null),
    unit: options.unit ?? "mm",
    parameters: [],
    referenceImages: [],
    createdAt: 0,
    updatedAt: 0
  };
}

export function createParameterKey(existingKeys: string[]): string {
  const used = new Set(existingKeys.map((key) => key.trim().toLowerCase()));
  let counter = 1;
  while (used.has(`custom_${counter}`)) counter += 1;
  return `custom_${counter}`;
}

export function createParameterRow(
  key: string,
  unit: FcTemplateUnit,
  existingKeys: string[],
  source: FcStandardSource = "datasheet"
): FcParameter {
  const meta = builtinParamMeta(key);
  const base: FcParameter = {
    key: meta ? key : createParameterKey(existingKeys),
    label: "",
    kind: meta?.kind ?? "numeric",
    source: meta?.source ?? (source === "design_spec" ? "design_spec" : "datasheet"),
    expected: null,
    tolerance: null,
    min: null,
    max: null,
    expectedText: "",
    expectedBool: null,
    datum: "",
    targets: [],
    markerSelector: "",
    pinNumbers: [],
    unit: "",
    enabled: true,
    notes: ""
  };
  if (!meta) {
    return { ...base, tolerance: defaultToleranceForUnit(unit), unit };
  }
  if (meta.kind === "enum" || meta.kind === "text") return base;
  if (meta.kind === "boolean" || meta.kind === "model3d") {
    return { ...base, expectedBool: true };
  }
  if (meta.kind === "point") {
    return {
      ...base,
      unit,
      targets:
        key === "locatingHolePosition" || key === "mechanicalPinPosition"
          ? [createEmptyPointTarget()]
          : []
    };
  }
  if (isRotationParamKey(key)) {
    return { ...base, unit: "deg", tolerance: 1 };
  }
  if (isCountOrScaleParamKey(key)) {
    return { ...base, unit: "", tolerance: null };
  }
  return { ...base, unit, tolerance: defaultToleranceForUnit(unit) };
}

export function inferParamModes(template: FcTemplate): Record<string, FcParamMode> {
  const modes: Record<string, FcParamMode> = {};
  for (const parameter of template.parameters) {
    if (parameter.kind !== "numeric") continue;
    const hasRange = parameter.min !== null || parameter.max !== null;
    const completeRange = parameter.min !== null && parameter.max !== null;
    modes[parameter.key] =
      completeRange || (hasRange && parameter.expected === null)
        ? "range"
        : "nominal";
  }
  return modes;
}

export function convertTemplateUnit(
  template: FcTemplate,
  nextUnit: FcTemplateUnit
): FcTemplate {
  if (template.unit === nextUnit) return template;
  const fromUnit = template.unit;
  const convert = (value: number | null) =>
    value === null ? null : convertUnitValue(value, fromUnit, nextUnit);
  return {
    ...template,
    unit: nextUnit,
    parameters: template.parameters.map((parameter) => {
      if (parameter.kind === "point") {
        return {
          ...parameter,
          unit: nextUnit,
          targets: parameter.targets.map((target) => ({
            ...target,
            expectedX: convert(target.expectedX),
            expectedY: convert(target.expectedY),
            toleranceX: convert(target.toleranceX),
            toleranceY: convert(target.toleranceY),
            radialTolerance: convert(target.radialTolerance)
          }))
        };
      }
      if (parameter.kind !== "numeric") return parameter;
      if (isRotationParamKey(parameter.key) || isCountOrScaleParamKey(parameter.key)) {
        return parameter;
      }
      if (parameter.unit && parameter.unit !== fromUnit && parameter.unit !== nextUnit) {
        return parameter;
      }
      return {
        ...parameter,
        unit: nextUnit,
        expected: convert(parameter.expected),
        tolerance:
          parameter.tolerance === null
            ? null
            : Math.max(0, convertUnitValue(parameter.tolerance, fromUnit, nextUnit)),
        min: convert(parameter.min),
        max: convert(parameter.max)
      };
    })
  };
}

export function defaultOverlayBaseMmPerPx(imageWidth: number, imageHeight: number, spanMm: number): number {
  const span = Math.max(spanMm, 4);
  const result = (span * 1.15) / Math.max(imageWidth || 0, imageHeight || 0, 1);
  return Number.isFinite(result) && result > 0 ? Number(result.toFixed(6)) : 0.01;
}

export function createDefaultOverlayState(
  imageWidth: number,
  imageHeight: number,
  spanMm: number
): FcOverlayState {
  return {
    opacity: FC_DEFAULT_OPACITY,
    rotationDeg: 0,
    flipX: false,
    flipY: false,
    offsetX: 0,
    offsetY: 0,
    scale: 1,
    mmPerPx: defaultOverlayBaseMmPerPx(imageWidth, imageHeight, spanMm),
    onTop: false,
    calibration: { imagePoints: [], footprintPoints: [] }
  };
}

export interface FcCanvasOverlay {
  image: HTMLImageElement;
  fileName: string;
  centerX: number;
  centerY: number;
  mmPerPx: number;
  rotDeg: number;
  flipH: boolean;
  flipV: boolean;
  opacity: number;
  onTop: boolean;
}

export function overlayBaseMmPerPx(stored: FcOverlayState, fallbackBase: number): number {
  return stored.mmPerPx > 0 && Number.isFinite(stored.mmPerPx) ? stored.mmPerPx : fallbackBase;
}

export function storedToCanvasOverlay(
  stored: FcOverlayState,
  image: HTMLImageElement,
  fileName: string,
  fallbackBase: number
): FcCanvasOverlay {
  const base = overlayBaseMmPerPx(stored, fallbackBase);
  const scale = stored.scale > 0 && Number.isFinite(stored.scale) ? stored.scale : 1;
  const effective = Math.max(1e-6, Math.min(1e6, base * scale));
  return {
    image,
    fileName,
    centerX: stored.offsetX,
    centerY: stored.offsetY,
    mmPerPx: effective,
    rotDeg: stored.rotationDeg,
    flipH: stored.flipX,
    flipV: stored.flipY,
    opacity: Math.max(0, Math.min(1, stored.opacity)),
    onTop: stored.onTop
  };
}

export function canvasOverlayToStored(
  canvasOverlay: FcCanvasOverlay,
  previous: FcOverlayState,
  baseMmPerPx: number
): FcOverlayState {
  const safeBase = baseMmPerPx > 0 && Number.isFinite(baseMmPerPx) ? baseMmPerPx : 0.01;
  const scale = Math.max(0.0001, Math.min(1000, canvasOverlay.mmPerPx / safeBase));
  return {
    ...previous,
    opacity: Math.max(0, Math.min(1, canvasOverlay.opacity)),
    rotationDeg: canvasOverlay.rotDeg,
    flipX: canvasOverlay.flipH,
    flipY: canvasOverlay.flipV,
    offsetX: Number.isFinite(canvasOverlay.centerX) ? canvasOverlay.centerX : 0,
    offsetY: Number.isFinite(canvasOverlay.centerY) ? canvasOverlay.centerY : 0,
    scale: Number.isFinite(scale) ? scale : 1,
    mmPerPx: safeBase,
    onTop: canvasOverlay.onTop
  };
}

export function footprintSpanMm(footprint: CompiledFootprint): number {
  const [x0, y0, x1, y1] = footprint.bb;
  return Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0), 4);
}

export function templateFingerprint(
  template: FcTemplate,
  pendingImageIds: string[] = []
): string {
  return JSON.stringify({
    template: {
      schemaVersion: template.schemaVersion,
      id: template.id,
      name: template.name,
      footprintName: template.footprintName,
      description: template.description,
      mountType: template.mountType,
      pinCountExpected: template.pinCountExpected,
      exposedPinNumbers: template.exposedPinNumbers ?? [],
      pinRoleOverrides: effectivePinRoleOverrides(template),
      standardRefs: normalizeStandardRefs(template.standardRefs),
      unit: template.unit,
      parameters: template.parameters,
      referenceImages: template.referenceImages,
      createdAt: template.createdAt,
      updatedAt: template.updatedAt
    },
    pendingImageIds: [...pendingImageIds].sort()
  });
}

function splitFcTokens(value: string): string[] {
  return value
    .split(/[,;|/\s]+/)
    .map((part) => part.trim())
    .filter(Boolean);
}

function isAllowedDatumValue(datum: string): boolean {
  if ((FC_DATUM_OPTIONS as readonly string[]).includes(datum)) return true;
  if (datum.startsWith("pin:")) return datum.slice(4).trim().length > 0;
  return false;
}

function markerSelectorSyntaxError(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return "empty";
  if (!trimmed.includes("=") && !trimmed.includes(";")) return null;
  let hasCriterion = false;
  let hasId = false;
  let hasLayer = false;
  let hasType = false;
  let hasCenter = false;
  for (const rawPart of trimmed.split(";")) {
    const part = rawPart.trim();
    if (!part) continue;
    const eq = part.indexOf("=");
    if (eq < 0) return part;
    const keyName = part.slice(0, eq).trim().toLowerCase();
    const value = part.slice(eq + 1).trim();
    if (keyName === "id") {
      if (!value || hasId) return part;
      hasId = true;
      hasCriterion = true;
    } else if (keyName === "layer") {
      if (!value || hasLayer) return part;
      hasLayer = true;
      hasCriterion = true;
    } else if (keyName === "type") {
      if (hasType || (value.toLowerCase() !== "circle" && value.toLowerCase() !== "marker")) {
        return part;
      }
      hasType = true;
      hasCriterion = true;
    } else if (keyName === "center") {
      if (hasCenter) return part;
      const comma = value.indexOf(",");
      if (comma < 0) return part;
      const xText = value.slice(0, comma).trim();
      const yText = value.slice(comma + 1).trim();
      const x = Number(xText);
      const y = Number(yText);
      if (!xText || !yText || !Number.isFinite(x) || !Number.isFinite(y)) return part;
      hasCenter = true;
      hasCriterion = true;
    } else {
      return part;
    }
  }
  return hasCriterion ? null : "empty";
}

function enumTokenInvalid(key: string, token: string): boolean {
  const lower = token.toLowerCase();
  if (key === "originConvention") {
    return !(FC_ORIGIN_CONVENTION_TOKENS as readonly string[]).includes(lower);
  }
  if (key === "pin1MarkerType") {
    return ![
      "dot",
      "circle",
      "round",
      "marker",
      "line",
      "mark",
      "triangle",
      "tri",
      "custom",
      "other"
    ].includes(lower);
  }
  if (key === "refdesPlacement") {
    return ![
      "inside",
      "inside_place_bound",
      "inside_placebound",
      "within",
      "outside",
      "outside_place_bound",
      "outside_placebound"
    ].includes(lower);
  }
  if (key === "refdesRotation") {
    const value = Number(token);
    return !Number.isFinite(value) || value < 0 || value > 360;
  }
  return false;
}

function rolePinListInvalid(pins: unknown): boolean {
  if (!Array.isArray(pins)) return true;
  let count = 0;
  for (const raw of pins) {
    const pin = String(raw).trim();
    if (!pin) continue;
    if (Array.from(pin).length > FC_MAX_ROLE_PIN_CHARS) return true;
    count += 1;
    if (count > FC_MAX_ROLE_PIN_ENTRIES) return true;
  }
  return false;
}

export function validateTemplateDraft(
  template: FcTemplate,
  pendingImages: Record<string, { id: string }>,
  paramModes: Record<string, FcParamMode>,
  t: FcTranslate
): TemplateValidationResult {
  const globalIssues: string[] = [];
  const parameterIssues: string[][] = template.parameters.map(() => []);
  const name = template.name.trim();
  const footprintName = template.footprintName.trim();
  if (!name) {
    globalIssues.push(t("validation.nameRequired"));
  } else if (Array.from(name).length > FC_MAX_TEMPLATE_NAME_CHARS) {
    globalIssues.push(t("validation.nameTooLong", { max: FC_MAX_TEMPLATE_NAME_CHARS }));
  }
  if (!footprintName) {
    globalIssues.push(t("validation.footprintRequired"));
  } else if (Array.from(footprintName).length > FC_MAX_FOOTPRINT_NAME_CHARS) {
    globalIssues.push(
      t("validation.footprintTooLong", { max: FC_MAX_FOOTPRINT_NAME_CHARS })
    );
  }
  if (Array.from(template.description).length > FC_MAX_DESCRIPTION_CHARS) {
    globalIssues.push(t("validation.descriptionTooLong", { max: FC_MAX_DESCRIPTION_CHARS }));
  }
  if (template.pinCountExpected !== null) {
    if (
      !Number.isFinite(template.pinCountExpected) ||
      !Number.isInteger(template.pinCountExpected) ||
      template.pinCountExpected < 0 ||
      template.pinCountExpected > 4_000_000_000
    ) {
      globalIssues.push(t("validation.pinCountInvalid"));
    }
  }
  if (template.parameters.length > FC_MAX_PARAMETERS) {
    globalIssues.push(t("validation.tooManyParameters", { max: FC_MAX_PARAMETERS }));
  }

  const overrides = effectivePinRoleOverrides(template);
  const roleLists: Array<{
    pins: string[];
    labelKey: string;
    upper: Set<string>;
  }> = [
    {
      pins: overrides.exposedPinNumbers,
      labelKey: "templates.roles.exposed",
      upper: new Set(overrides.exposedPinNumbers.map((pin) => pin.trim().toUpperCase()).filter(Boolean))
    },
    {
      pins: overrides.mechanicalPinNumbers,
      labelKey: "templates.roles.mechanical",
      upper: new Set(
        overrides.mechanicalPinNumbers.map((pin) => pin.trim().toUpperCase()).filter(Boolean)
      )
    },
    {
      pins: overrides.locatingHolePinNumbers,
      labelKey: "templates.roles.locating",
      upper: new Set(
        overrides.locatingHolePinNumbers
          .map((pin) => pin.trim().toUpperCase())
          .filter(Boolean)
      )
    }
  ];
  for (const roleList of roleLists) {
    if (rolePinListInvalid(roleList.pins)) {
      globalIssues.push(t("validation.rolePinInvalid"));
    }
  }
  for (let i = 0; i < roleLists.length; i += 1) {
    for (let j = i + 1; j < roleLists.length; j += 1) {
      for (const pin of roleLists[i].upper) {
        if (roleLists[j].upper.has(pin)) {
          globalIssues.push(
            t("validation.roleConflict", {
              pin,
              roles: `${t(roleLists[i].labelKey)} / ${t(roleLists[j].labelKey)}`
            })
          );
          break;
        }
      }
    }
  }

  const standardRefs = normalizeStandardRefs(template.standardRefs);
  const refEntries: Array<{ value: string; labelKey: string }> = [
    { value: standardRefs.datasheet.document, labelKey: "templates.standardRefs.datasheet.document" },
    { value: standardRefs.datasheet.revision, labelKey: "templates.standardRefs.datasheet.revision" },
    { value: standardRefs.datasheet.section, labelKey: "templates.standardRefs.datasheet.section" },
    { value: standardRefs.datasheet.page, labelKey: "templates.standardRefs.datasheet.page" },
    { value: standardRefs.datasheet.date, labelKey: "templates.standardRefs.datasheet.date" },
    { value: standardRefs.datasheet.notes, labelKey: "templates.standardRefs.datasheet.notes" },
    { value: standardRefs.designSpec.document, labelKey: "templates.standardRefs.design_spec.document" },
    { value: standardRefs.designSpec.version, labelKey: "templates.standardRefs.design_spec.version" },
    { value: standardRefs.designSpec.section, labelKey: "templates.standardRefs.design_spec.section" },
    { value: standardRefs.designSpec.page, labelKey: "templates.standardRefs.design_spec.page" },
    { value: standardRefs.designSpec.date, labelKey: "templates.standardRefs.design_spec.date" },
    { value: standardRefs.designSpec.notes, labelKey: "templates.standardRefs.design_spec.notes" }
  ];
  for (const entry of refEntries) {
    if (Array.from(entry.value.trim()).length > FC_MAX_STANDARD_REF_CHARS) {
      globalIssues.push(
        t("validation.standardRefTooLong", {
          field: t(entry.labelKey),
          max: FC_MAX_STANDARD_REF_CHARS
        })
      );
    }
  }

  const seenKeys = new Set<string>();
  let sharedMarkerSelector: string | null = null;
  template.parameters.forEach((parameter, index) => {
    const issues = parameterIssues[index];
    const key = parameter.key.trim();
    const builtin = isBuiltinParamKey(key);
    const meta = builtinParamMeta(key);
    if (
      !key ||
      key.length > 64 ||
      !/^[A-Za-z0-9_-]+$/.test(key)
    ) {
      issues.push(t("validation.paramKeyInvalid"));
    } else {
      const lower = key.toLowerCase();
      if (seenKeys.has(lower)) {
        issues.push(t("validation.paramKeyDuplicate"));
      }
      seenKeys.add(lower);
    }
    if (key === "pinCount" || key === "mountType" || key.toLowerCase() === "__reserved__") {
      issues.push(t("validation.paramKeyReserved"));
    }
    if (!builtin && key.startsWith("builtin_")) {
      issues.push(t("validation.paramKeyReserved"));
    }
    const label = parameter.label.trim();
    if (!builtin && !label) {
      issues.push(t("validation.customLabelRequired"));
    } else if (Array.from(label).length > FC_MAX_LABEL_CHARS) {
      issues.push(t("validation.tooLong", { max: FC_MAX_LABEL_CHARS }));
    }
    if (Array.from(parameter.notes).length > FC_MAX_NOTES_CHARS) {
      issues.push(t("validation.tooLong", { max: FC_MAX_NOTES_CHARS }));
    }
    if (rolePinListInvalid(parameter.pinNumbers)) {
      issues.push(t("validation.rolePinInvalid"));
    }

    if (!builtin && parameter.source !== "datasheet" && parameter.source !== "design_spec") {
      issues.push(t("validation.sourceRequired"));
    }
    if (!builtin && parameter.kind !== "numeric") {
      issues.push(t("validation.customKindNumeric"));
    }

    const kind: FcParameterKind = meta?.kind ?? normalizeParameterKind(parameter.kind);
    const enabled = parameter.enabled !== false;
    const checkNumber = (value: number | null, allowNegative: boolean) => {
      if (value === null) return;
      if (!Number.isFinite(value) || Math.abs(value) > 1e12 || (!allowNegative && value < 0)) {
        issues.push(t("validation.numberInvalid"));
      }
    };
    const targets = Array.isArray(parameter.targets) ? parameter.targets : [];

    if (kind === "enum") {
      const text = String(parameter.expectedText ?? "").trim();
      if (Array.from(text).length > FC_MAX_ENUM_TEXT_CHARS) {
        issues.push(t("validation.shapeTooLong"));
      } else if (!isShapeParamKey(key) && key !== "mechanicalPinShape") {
        const tokens = splitFcTokens(text);
        const invalid = tokens.find((token) => enumTokenInvalid(key, token));
        if (invalid) {
          issues.push(t("validation.enumInvalid", { detail: invalid }));
        }
      }
    } else if (kind === "boolean" || kind === "model3d") {
      if (parameter.expectedBool === null || typeof parameter.expectedBool !== "boolean") {
        issues.push(t("validation.booleanRequired"));
      }
    } else if (kind === "numeric") {
      checkNumber(parameter.expected, true);
      checkNumber(parameter.tolerance, false);
      checkNumber(parameter.min, true);
      checkNumber(parameter.max, true);
      if (
        parameter.expected !== null &&
        (parameter.min !== null || parameter.max !== null)
      ) {
        issues.push(t("validation.modeExclusive"));
      }
      const mode = paramModes[key] ?? "nominal";
      if (mode === "range") {
        if (parameter.min === null || parameter.max === null) {
          issues.push(t("validation.rangeIncomplete"));
        } else if (parameter.min > parameter.max) {
          issues.push(t("validation.rangeOrder"));
        }
      } else if (
        parameter.min !== null &&
        parameter.max !== null &&
        parameter.min > parameter.max
      ) {
        issues.push(t("validation.rangeOrder"));
      }
      if (key === "originOffsetX" || key === "originOffsetY") {
        const datum = String(parameter.datum ?? "").trim().toLowerCase();
        if (datum && !isAllowedDatumValue(datum)) {
          issues.push(t("validation.datumInvalid"));
        }
      }
    } else if (kind === "point") {
      const datum = String(parameter.datum ?? "").trim().toLowerCase();
      if (enabled && !datum) {
        issues.push(t("validation.datumRequired"));
      } else if (datum && !isAllowedDatumValue(datum)) {
        issues.push(t("validation.datumInvalid"));
      }
      if (targets.length > FC_MAX_POINT_TARGETS) {
        issues.push(t("validation.pointTargetsLimit", { max: FC_MAX_POINT_TARGETS }));
      }
      if (enabled && key !== "pin1MarkerPosition" && targets.length === 0) {
        issues.push(t("validation.pointTargetsRequired"));
      }
      for (const target of targets) {
        if (rolePinListInvalid(target.pinNumbers)) {
          issues.push(t("validation.rolePinInvalid"));
        }
        const numbers = [
          target.expectedX,
          target.expectedY,
          target.toleranceX,
          target.toleranceY,
          target.radialTolerance
        ];
        if (
          numbers.some(
            (value) =>
              value !== null &&
              value !== undefined &&
              (!Number.isFinite(value) || Math.abs(value) > 1e12)
          )
        ) {
          issues.push(t("validation.pointNumberInvalid"));
        }
        if (
          [target.toleranceX, target.toleranceY, target.radialTolerance].some(
            (value) => value !== null && value !== undefined && value < 0
          )
        ) {
          issues.push(t("validation.pointToleranceInvalid"));
        }
        if (enabled) {
          if (target.expectedX === null || target.expectedY === null) {
            issues.push(t("validation.pointTargetExpectedRequired"));
          }
          if (
            target.toleranceX === null &&
            target.toleranceY === null &&
            target.radialTolerance === null
          ) {
            issues.push(t("validation.pointToleranceRequired"));
          }
          if (
            (key === "locatingHolePosition" || key === "mechanicalPinPosition") &&
            (target.pinNumbers ?? []).length === 0
          ) {
            issues.push(t("validation.pointPinNumbersRequired"));
          }
        }
      }
    } else if (kind === "text") {
      if (Array.from(String(parameter.expectedText ?? "").trim()).length > 2000) {
        issues.push(t("validation.tooLong", { max: 2000 }));
      }
    }

    const markerSelector = String(parameter.markerSelector ?? "").trim();
    if (markerSelector) {
      if (!key.startsWith("pin1Marker")) {
        issues.push(t("validation.markerSelectorKeyInvalid"));
      } else {
        if (Array.from(markerSelector).length > FC_MAX_MARKER_SELECTOR_CHARS) {
          issues.push(
            t("validation.markerSelectorTooLong", { max: FC_MAX_MARKER_SELECTOR_CHARS })
          );
        } else {
          const error = markerSelectorSyntaxError(markerSelector);
          if (error) {
            issues.push(t("validation.markerSelectorInvalid", { detail: error }));
          }
        }
        if (sharedMarkerSelector === null) sharedMarkerSelector = markerSelector;
        else if (sharedMarkerSelector !== markerSelector) {
          issues.push(t("validation.markerSelectorMismatch"));
        }
      }
    }
  });

  const refs = template.referenceImages;
  if (refs.length > FC_MAX_IMAGES) {
    globalIssues.push(t("validation.imageCountLimit", { max: FC_MAX_IMAGES }));
  }
  let totalBytes = 0;
  const seenImageIds = new Set<string>();
  for (const ref of refs) {
    if (!ref.id || !/^[A-Za-z0-9_-]{1,64}$/.test(ref.id)) {
      globalIssues.push(t("validation.imageIdInvalid"));
    } else if (seenImageIds.has(ref.id)) {
      globalIssues.push(t("validation.imageIdDuplicate"));
    }
    seenImageIds.add(ref.id);
    const pending = pendingImages[ref.id];
    if (ref.sizeBytes > FC_MAX_IMAGE_BYTES) {
      globalIssues.push(t("validation.imageSingleTooLarge", { name: ref.fileName }));
    }
    totalBytes += Math.max(0, ref.sizeBytes);
    if (!pending && !ref.storedFile && ref.id) {
      globalIssues.push(t("validation.imagePendingMissing", { name: ref.fileName }));
    }
  }
  if (totalBytes > FC_MAX_TOTAL_IMAGE_BYTES) {
    globalIssues.push(t("validation.imageTotalTooLarge"));
  }
  const hasIssues =
    globalIssues.length > 0 || parameterIssues.some((issues) => issues.length > 0);
  return { valid: !hasIssues, global: globalIssues, parameterIssues };
}

export interface ResolvedBindings {
  bindings: Record<string, string>;
  ambiguous: Record<string, FcTemplateSummary[]>;
  candidates: Record<string, FcTemplateSummary[]>;
}

export function resolveBindings(
  groups: FcFootprintGroup[],
  templates: FcTemplateSummary[],
  manualBindings: Record<string, string>
): ResolvedBindings {
  const byFootprint = new Map<string, FcTemplateSummary[]>();
  for (const template of templates) {
    const key = canonicalFootprintKey(template.footprintName);
    const list = byFootprint.get(key);
    if (list) list.push(template);
    else byFootprint.set(key, [template]);
  }
  const templateIds = new Set(templates.map((template) => template.id));
  const bindings: Record<string, string> = {};
  const ambiguous: Record<string, FcTemplateSummary[]> = {};
  const candidates: Record<string, FcTemplateSummary[]> = {};
  for (const group of groups) {
    const key = canonicalFootprintKey(group.footprintName);
    const matches = byFootprint.get(key) ?? [];
    candidates[key] = matches;
    const manual = manualBindings[key];
    if (manual === FC_UNBOUND_SENTINEL) {
      continue;
    }
    if (manual && templateIds.has(manual)) {
      bindings[key] = manual;
      continue;
    }
    if (matches.length === 1) {
      bindings[key] = matches[0].id;
    } else if (matches.length > 1) {
      ambiguous[key] = matches;
    }
  }
  return { bindings, ambiguous, candidates };
}

function sortedNestedNumberMap(
  input: Record<string, Record<string, number>>
): Record<string, Record<string, number>> {
  const out: Record<string, Record<string, number>> = {};
  for (const groupKey of Object.keys(input).sort()) {
    const inner = input[groupKey] ?? {};
    const sortedInner: Record<string, number> = {};
    for (const key of Object.keys(inner).sort()) {
      const value = inner[key];
      if (Number.isFinite(value)) sortedInner[key] = value;
    }
    if (Object.keys(sortedInner).length > 0) out[groupKey] = sortedInner;
  }
  return out;
}

function sortedOverrides(
  input: Record<string, Record<string, FcOverrideInput>>
): Record<string, Record<string, FcOverrideInput>> {
  const out: Record<string, Record<string, FcOverrideInput>> = {};
  for (const groupKey of Object.keys(input).sort()) {
    const inner = input[groupKey] ?? {};
    const sortedInner: Record<string, FcOverrideInput> = {};
    for (const key of Object.keys(inner).sort()) {
      const entry = inner[key];
      if (entry && entry.status && entry.reason.trim()) {
        sortedInner[key] = { status: entry.status, reason: entry.reason.trim() };
      }
    }
    if (Object.keys(sortedInner).length > 0) out[groupKey] = sortedInner;
  }
  return out;
}

function sortedDistances(
  input: Record<string, FcManualDistance[]>
): Record<string, FcManualDistance[]> {
  const out: Record<string, FcManualDistance[]> = {};
  for (const groupKey of Object.keys(input).sort()) {
    const list = (input[groupKey] ?? []).map((item) => ({
      ...item,
      unit: item.unit === "mil" ? ("mil" as const) : ("mm" as const)
    }));
    if (list.length > 0) out[groupKey] = list;
  }
  return out;
}

function sortedReviews(
  input: Record<string, FcOverlayReview>
): Record<string, FcOverlayReview> {
  const out: Record<string, FcOverlayReview> = {};
  for (const groupKey of Object.keys(input).sort()) {
    const review = input[groupKey];
    if (!review) continue;
    const status = review.status || "";
    const note = review.note.trim();
    if (status || note) out[groupKey] = { status, note };
  }
  return out;
}

export function buildEvaluateInput(
  snapshot: FcBoardSnapshot,
  bindings: Record<string, string>,
  manualValues: Record<string, Record<string, number>>,
  manualDistances: Record<string, FcManualDistance[]>,
  overlayReviews: Record<string, FcOverlayReview>,
  overrides: Record<string, Record<string, FcOverrideInput>>
): FcEvaluateInput {
  const keys = new Set(snapshot.groups.map((group) => canonicalFootprintKey(group.footprintName)));
  const filterGroupMap = <T,>(input: Record<string, T>): Record<string, T> => {
    const out: Record<string, T> = {};
    for (const key of Object.keys(input)) {
      if (keys.has(key)) out[key] = input[key];
    }
    return out;
  };
  return {
    snapshotId: snapshot.snapshotId,
    bindings: Object.fromEntries(
      Object.entries(bindings)
        .filter(([key, value]) => keys.has(key) && Boolean(value))
        .sort(([a], [b]) => a.localeCompare(b))
    ),
    manualValues: sortedNestedNumberMap(filterGroupMap(manualValues)),
    manualDistances: sortedDistances(filterGroupMap(manualDistances)),
    overlayReviews: sortedReviews(filterGroupMap(overlayReviews)),
    overrides: sortedOverrides(filterGroupMap(overrides))
  };
}

export function buildReportSignature(
  input: FcEvaluateInput,
  templates: FcTemplateSummary[],
  bindings: Record<string, string>
): string {
  const boundIds = new Set(Object.values(bindings).filter(Boolean));
  const boundTemplateFingerprint = templates
    .filter((template) => boundIds.has(template.id))
    .map(
      (template) =>
        `${template.id}:${template.updatedAt}:${template.name}:${template.footprintName}:${template.unit}`
    )
    .sort()
    .join("|");
  return JSON.stringify({
    snapshotId: input.snapshotId,
    bindings: input.bindings,
    templates: boundTemplateFingerprint,
    manualValues: input.manualValues,
    manualDistances: input.manualDistances,
    overlayReviews: input.overlayReviews,
    overrides: input.overrides
  });
}

export function aggregateStatuses(statuses: string[]): string {
  if (statuses.length === 0) return "not_checked";
  for (const candidate of ["fail", "review", "unable", "not_checked", "pass"]) {
    if (statuses.includes(candidate)) return candidate;
  }
  return statuses[0];
}

export function statusSortRank(status: string): number {
  const index = FC_STATUS_ORDER.indexOf(status as FcStatus);
  return index >= 0 ? index : FC_STATUS_ORDER.length;
}

export function comparisonFacetSets(
  comparisons: ReadonlyArray<Pick<FcComparison, "standardSource" | "category">>
): { sources: Set<string>; categories: Set<string> } {
  const sources = new Set<string>();
  const categories = new Set<string>();
  for (const comparison of comparisons) {
    if (comparison.standardSource) sources.add(comparison.standardSource);
    if (comparison.category) categories.add(comparison.category);
  }
  return { sources, categories };
}

export interface FcCategorySummary {
  category: string;
  configured: number;
  issues: number;
  warnings: number;
}

export function summarizeReportCategories(
  groups: ReadonlyArray<Pick<FcGroupResult, "bound" | "comparisons" | "warnings">>
): FcCategorySummary[] {
  const byCategory = new Map<string, FcCategorySummary>();
  const entryFor = (category: string) => {
    const key = category || "__unspecified__";
    let entry = byCategory.get(key);
    if (!entry) {
      entry = { category, configured: 0, issues: 0, warnings: 0 };
      byCategory.set(key, entry);
    }
    return entry;
  };
  for (const group of groups) {
    if (!group.bound) continue;
    for (const comparison of group.comparisons) {
      const entry = entryFor(comparison.category || "");
      entry.configured += 1;
      if (
        comparison.status === "fail" ||
        comparison.status === "review" ||
        comparison.status === "unable"
      ) {
        entry.issues += 1;
      }
    }
    for (const warning of group.warnings ?? []) {
      entryFor(warning.category || "").warnings += 1;
    }
  }
  return [...byCategory.values()].filter(
    (entry) => entry.configured > 0 || entry.warnings > 0
  );
}

export function summarizeReportSources(
  groups: ReadonlyArray<Pick<FcGroupResult, "bound" | "comparisons">>
): FcSourceSummary[] {
  const bySource = new Map<string, FcSourceSummary>();
  for (const group of groups) {
    if (!group.bound) continue;
    for (const comparison of group.comparisons) {
      const source = comparison.standardSource || "unspecified";
      let entry = bySource.get(source);
      if (!entry) {
        entry = {
          source,
          total: 0,
          pass: 0,
          fail: 0,
          review: 0,
          unable: 0,
          notChecked: 0
        };
        bySource.set(source, entry);
      }
      entry.total += 1;
      if (comparison.status === "pass") entry.pass += 1;
      else if (comparison.status === "fail") entry.fail += 1;
      else if (comparison.status === "review") entry.review += 1;
      else if (comparison.status === "unable") entry.unable += 1;
      else if (comparison.status === "not_checked") entry.notChecked += 1;
    }
  }
  return [...bySource.values()];
}

export function isFcStatus(value: string): value is FcStatus {
  return (FC_STATUS_ORDER as string[]).includes(value);
}

export function localizeStandardSource(source: string, t: FcTranslate): string {
  if (source === "datasheet") return t("sources.datasheet");
  if (source === "design_spec") return t("sources.design_spec");
  return t("sources.unspecified");
}

export function localizeCategory(category: string, t: FcTranslate): string {
  const key = `categories.${category}`;
  const translated = t(key);
  return translated && translated !== key ? translated : category;
}

export function localizeDatum(datum: string, t: FcTranslate): string {
  const trimmed = datum.trim();
  if (!trimmed) return "—";
  if (trimmed.startsWith("pin:")) {
    return t("datum.pin", { pin: trimmed.slice(4).trim() });
  }
  const key = `datum.${trimmed}`;
  const translated = t(key);
  return translated && translated !== key ? translated : trimmed;
}

export function localizeParameterKind(kind: string, t: FcTranslate): string {
  switch (kind) {
    case "numeric":
      return t("templates.params.kindNumeric");
    case "enum":
      return t("templates.params.kindEnum");
    case "boolean":
      return t("templates.params.kindBoolean");
    case "point":
      return t("templates.params.kindPoint");
    case "text":
      return t("templates.params.kindText");
    case "model3d":
      return t("templates.params.kindModel3d");
    default:
      return kind;
  }
}

export function localizeWarning(
  warning: Pick<FcWarning, "code" | "category" | "pins" | "detail">,
  t: FcTranslate
): string {
  const category = localizeCategory(warning.category, t);
  const pins = (warning.pins ?? []).join(", ");
  if (warning.code === "unconfigured_category") {
    return pins
      ? t("warnings.unconfiguredCategoryWithPins", { category, pins })
      : t("warnings.unconfiguredCategory", { category });
  }
  if (warning.code === "uncovered_role_objects") {
    return t("warnings.uncoveredRoleObjects", { category, pins, detail: warning.detail });
  }
  return warning.detail.trim() ? `${warning.code}: ${warning.detail.trim()}` : warning.code;
}

export function localizeReason(
  code: string,
  detail: string,
  t: FcTranslate
): string {
  const trimmedDetail = detail.trim();
  if (!code) return "";
  const withDetail = (key: string) => t(key, { detail: trimmedDetail }).trim();
  switch (code) {
    case "not_configured":
      return t("reasons.not_configured");
    case "out_of_tolerance":
      return t("reasons.out_of_tolerance");
    case "boundary_value":
      return t("reasons.boundary_value");
    case "measurement_uncertain":
      return t("reasons.measurement_uncertain");
    case "partial_invalid_pads":
      return withDetail("reasons.partial_invalid_pads");
    case "duplicate_pin_numbers":
      return withDetail("reasons.duplicate_pin_numbers");
    case "unnamed_pin_numbers":
      return withDetail("reasons.unnamed_pin_numbers");
    case "no_electrical_pins":
      return t("reasons.no_electrical_pins");
    case "no_exposed_pads":
      return t("reasons.no_exposed_pads");
    case "no_peripheral_pads":
      return t("reasons.no_peripheral_pads");
    case "no_valid_pads":
      return t("reasons.no_valid_pads");
    case "no_adjacent_pins":
      return withDetail("reasons.no_adjacent_pins");
    case "no_through_holes":
      return t("reasons.no_through_holes");
    case "no_hole_data":
      return t("reasons.no_hole_data");
    case "partial_missing_holes":
      return withDetail("reasons.partial_missing_holes");
    case "custom_pad_shape":
      return withDetail("reasons.custom_pad_shape");
    case "unknown_pad_shape":
      return withDetail("reasons.unknown_pad_shape");
    case "no_pins":
      return t("reasons.no_pins");
    case "non_package_symbol":
      return withDetail("reasons.non_package_symbol");
    case "count_mismatch":
      return t("reasons.count_mismatch");
    case "mount_mismatch":
      return t("reasons.mount_mismatch");
    case "shape_mismatch":
      return t("reasons.shape_mismatch");
    case "missing_manual_value":
      return t("reasons.missing_manual_value");
    case "no_measurement":
      return t("reasons.no_measurement");
    case "slot_hole":
      return withDetail("reasons.slot_hole");
    case "missing_geometry":
      return withDetail("reasons.missing_geometry");
    case "unexpected_geometry":
      return withDetail("reasons.unexpected_geometry");
    case "ambiguous_geometry":
      return withDetail("reasons.ambiguous_geometry");
    case "ambiguous_silkscreen_marker":
      return withDetail("reasons.ambiguous_silkscreen_marker");
    case "ambiguous_pin_role":
      return withDetail("reasons.ambiguous_pin_role");
    case "datum_unavailable":
      return withDetail("reasons.datum_unavailable");
    case "model3d_unavailable":
      return withDetail("reasons.model3d_unavailable");
    case "model3d_unparseable":
      return withDetail("reasons.model3d_unparseable");
    case "unexpected_model3d":
      return withDetail("reasons.unexpected_model3d");
    case "missing_refdes":
      return withDetail("reasons.missing_refdes");
    case "unexpected_refdes":
      return withDetail("reasons.unexpected_refdes");
    case "multiple_refdes_failures":
      return withDetail("reasons.multiple_refdes_failures");
    case "refdes_text_mismatch":
      return withDetail("reasons.refdes_text_mismatch");
    case "refdes_layer_mismatch":
      return withDetail("reasons.refdes_layer_mismatch");
    case "refdes_outside_place_bound":
      return withDetail("reasons.refdes_outside_place_bound");
    case "refdes_placement_mismatch":
      return withDetail("reasons.refdes_placement_mismatch");
    case "refdes_rotation_mismatch":
      return withDetail("reasons.refdes_rotation_mismatch");
    case "target_pin_not_found":
      return withDetail("reasons.target_pin_not_found");
    case "position_out_of_tolerance":
      return withDetail("reasons.position_out_of_tolerance");
    case "origin_convention_mismatch":
      return withDetail("reasons.origin_convention_mismatch");
    case "pin1_marker_type_mismatch":
      return withDetail("reasons.pin1_marker_type_mismatch");
    case "pin1_unavailable":
      return withDetail("reasons.pin1_unavailable");
    case "no_pin1_marker":
      return withDetail("reasons.no_pin1_marker");
    case "no_locating_holes":
      return t("reasons.no_locating_holes");
    case "no_locating_hole_diameter":
      return t("reasons.no_locating_hole_diameter");
    case "no_locating_hole_slots":
      return t("reasons.no_locating_hole_slots");
    case "no_mechanical_pins":
      return t("reasons.no_mechanical_pins");
    case "no_mechanical_pin_diameter":
      return t("reasons.no_mechanical_pin_diameter");
    case "no_instances":
      return t("reasons.no_instances");
    case "no_refdes_text":
      return t("reasons.no_refdes_text");
    case "selector_unmatched":
      return withDetail("reasons.selector_unmatched");
    case "no_line_width":
      return t("reasons.no_line_width");
    case "no_silkscreen_outline":
      return t("reasons.no_silkscreen_outline");
    case "geometry_truncated":
      return t("reasons.geometry_truncated");
    case "arc_or_truncated":
      return withDetail("reasons.arc_or_truncated");
    case "partial_line_width":
      return withDetail("reasons.partial_line_width");
    case "refdes_bbox_unavailable":
      return t("reasons.refdes_bbox_unavailable");
    case "refdes_metrics_unavailable":
      return t("reasons.refdes_metrics_unavailable");
    default:
      return trimmedDetail ? `${code}: ${trimmedDetail}` : code;
  }
}

const FC_EXTERNAL_ERROR_KEYS: Record<string, string> = {
  APP_DATA_DIR_UNAVAILABLE: "errors.APP_DATA_DIR_UNAVAILABLE",
  PARENT_DIR_CREATE_FAILED: "errors.PARENT_DIR_CREATE_FAILED",
  DESIGN_NOT_FOUND: "errors.DESIGN_NOT_FOUND",
  BRIDGE_TIMEOUT: "errors.BRIDGE_TIMEOUT",
  BRIDGE_DISCONNECTED: "errors.BRIDGE_DISCONNECTED",
  BRIDGE_CONNECTION_ERROR: "errors.BRIDGE_CONNECTION_ERROR",
  BRIDGE_PARSE_ERROR: "errors.BRIDGE_PARSE_ERROR",
  BRIDGE_PROTOCOL_MISMATCH: "errors.BRIDGE_PROTOCOL_MISMATCH",
  BRIDGE_SERIALIZE_ERROR: "errors.BRIDGE_SERIALIZE_ERROR",
  BRIDGE_HMAC_INIT_FAILED: "errors.BRIDGE_HMAC_INIT_FAILED"
};

export function toFcError(
  error: unknown,
  t: FcTranslate,
  fallbackCode = "FC_FAILED"
): FcLocalizedError {
  const resolved = resolveError(error, fallbackCode);
  const { code, detail } = resolved;
  let message = resolved.message;
  let text = "";
  const probe = `${resolved.message} ${detail}`.toLowerCase();
  if (code === "FC_CANCELLED") {
    text = t("errors.FC_CANCELLED");
  } else if (code === "FC_BOARD_READ_FAILED") {
    if (
      probe.includes("no allegro board") ||
      probe.includes("no board") ||
      probe.includes("currently open")
    ) {
      text = t("board.noBoardDescription");
      message = t("board.noBoardTitle");
    } else if (
      probe.includes("requires an open allegro layout board") ||
      probe.includes("layout board") ||
      probe.includes("symbol editor")
    ) {
      text = t("board.symbolEditorDescription");
      message = t("board.symbolEditorTitle");
    } else {
      text = t("errors.FC_BOARD_READ_FAILED");
    }
  } else if (code.startsWith("FC_")) {
    const key = `errors.${code}`;
    const translated = t(key);
    text =
      translated && translated !== key
        ? translated
        : detail.trim() || resolved.message || code;
  } else if (code in FC_EXTERNAL_ERROR_KEYS) {
    const key = FC_EXTERNAL_ERROR_KEYS[code];
    const translated = t(key);
    text =
      translated && translated !== key
        ? translated
        : detail.trim() || resolved.message || code;
  } else {
    text = detail.trim() ? `${resolved.message} (${detail.trim()})` : resolved.message;
  }
  if (!text) text = detail.trim() || resolved.message || code;
  return { code, message, detail, text };
}

export function formatUnitValue(value: number | null | undefined, unit: string): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "—";
  if (!unit) {
    const rounded = Math.round(value);
    return Math.abs(value - rounded) < 1e-9 ? String(rounded) : String(Number(value.toFixed(3)));
  }
  return `${value.toFixed(unit === "mil" ? 1 : 2)} ${unit}`;
}

export function formatSignedDelta(comparison: FcComparison): string {
  if (comparison.delta === null || !Number.isFinite(comparison.delta)) return "—";
  if (comparison.kind === "integer") {
    const value = Math.round(comparison.delta);
    if (value === 0) return "0";
    return value > 0 ? `+${value}` : String(value);
  }
  const decimals = comparison.unit === "mil" ? 1 : 2;
  const threshold = Math.pow(10, -decimals) * 0.000001;
  if (Math.abs(comparison.delta) < threshold) return (0).toFixed(decimals);
  const abs = Math.abs(comparison.delta).toFixed(decimals);
  return `${comparison.delta > 0 ? "+" : "-"}${abs}`;
}

export function formatOverLimit(comparison: FcComparison): string {
  if (comparison.overLimit === null || comparison.overLimit <= 0) return "";
  if (comparison.kind === "integer") {
    return String(Math.round(comparison.overLimit));
  }
  return formatUnitValue(comparison.overLimit, comparison.unit);
}

export function formatTolerance(comparison: FcComparison): string {
  if (
    comparison.min !== null &&
    comparison.max !== null &&
    comparison.expected === null
  ) {
    return "—";
  }
  if (comparison.tolerance === null) {
    if (comparison.expected === null && comparison.kind === "number") return "—";
    if (comparison.expected !== null && comparison.kind === "number") {
      return `± ${formatUnitValue(0, comparison.unit)}`;
    }
    return "—";
  }
  return `± ${formatUnitValue(comparison.tolerance, comparison.unit)}`;
}

export function formatTimestamp(ms: number, lang: FcLanguage): string {
  if (!ms || !Number.isFinite(ms)) return "—";
  try {
    return new Date(ms).toLocaleString(lang === "zh" ? "zh-CN" : "en-US", {
      year: "numeric",
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit",
      second: "2-digit",
      hour12: false
    });
  } catch {
    return new Date(ms).toISOString();
  }
}

export function formatFileStamp(ms: number): string {
  const date = new Date(ms || Date.now());
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}${pad(date.getMonth() + 1)}${pad(date.getDate())}-${pad(
    date.getHours()
  )}${pad(date.getMinutes())}${pad(date.getSeconds())}`;
}

export function sanitizeFileStem(value: string, fallback = "footprint-check"): string {
  let cleaned = "";
  let previousInvalid = false;
  for (const ch of value.trim().replace(/\.[A-Za-z0-9]+$/, "")) {
    const code = ch.codePointAt(0) ?? 0;
    const invalid = code <= 0x1f || '<>:"/\\|?*'.includes(ch);
    if (invalid) {
      if (!previousInvalid) cleaned += "_";
    } else {
      cleaned += ch;
    }
    previousInvalid = invalid;
  }
  cleaned = cleaned.replace(/\s+/g, "_").replace(/^_+|_+$/g, "");
  return (cleaned || fallback).slice(0, 80);
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return "—";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function generateLocalId(prefix: string, randomLength = 12): string {
  const alphabet = "0123456789abcdefghijklmnopqrstuvwxyz";
  let random = "";
  if (typeof crypto !== "undefined" && typeof crypto.getRandomValues === "function") {
    const bytes = new Uint8Array(randomLength);
    crypto.getRandomValues(bytes);
    for (let i = 0; i < bytes.length; i += 1) random += alphabet[bytes[i] % alphabet.length];
  } else {
    for (let i = 0; i < randomLength; i += 1) {
      random += alphabet[Math.floor(Math.random() * alphabet.length)];
    }
  }
  return `${prefix}${random}`;
}

export function pinDisplayLabel(pin: FcPin, index: number): string {
  const trimmed = pin.number.trim();
  return trimmed || `#${index + 1}`;
}

export function parsePinNumberList(input: string): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const raw of input.split(/[\s,;]+/)) {
    const value = raw.trim();
    if (!value) continue;
    const key = value.toUpperCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(value);
  }
  return out;
}

export function exposedPinOverrideSet(
  exposedPinNumbers?: string[] | null
): Set<string> | null {
  const list = (exposedPinNumbers ?? [])
    .map((pin) => pin.trim().toUpperCase())
    .filter(Boolean);
  return list.length > 0 ? new Set(list) : null;
}

function pinSelectorSet(values: string[] | undefined | null): Set<string> {
  return new Set(
    (values ?? []).map((value) => String(value).trim().toUpperCase()).filter(Boolean)
  );
}

export function pinMatchesSelector(
  set: Set<string>,
  pin: FcPin,
  index: number
): boolean {
  if (set.size === 0) return false;
  const number = pin.number.trim().toUpperCase();
  if (number && set.has(number)) return true;
  return set.has(`#${index + 1}`);
}

export function pinEffectiveRole(
  pin: FcPin,
  index: number,
  overrides: FcPinRoleOverrides | null | undefined
): string {
  const base = pin.padClass?.trim() || (pin.isMechanical ? "mechanical" : "peripheral");
  if (!overrides) return base;
  const exposedSet = pinSelectorSet(overrides.exposedPinNumbers);
  const mechanicalSet = pinSelectorSet(overrides.mechanicalPinNumbers);
  const locatingSet = pinSelectorSet(overrides.locatingHolePinNumbers);
  if (exposedSet.size === 0 && mechanicalSet.size === 0 && locatingSet.size === 0) {
    return base;
  }
  const matchedExposed = pinMatchesSelector(exposedSet, pin, index);
  const matchedMechanical = pinMatchesSelector(mechanicalSet, pin, index);
  const matchedLocating = pinMatchesSelector(locatingSet, pin, index);
  if (matchedLocating) return "locating_hole";
  if (matchedMechanical) return "mechanical";
  if (matchedExposed && !pin.isMechanical) return "exposed";
  if (
    exposedSet.size > 0 &&
    !pin.isMechanical &&
    (base === "exposed" || base === "peripheral")
  ) {
    return "peripheral";
  }
  return base;
}

export function pinExposedState(
  pin: FcPin,
  overrideSet: Set<string> | null,
  index = -1
): boolean {
  if (pin.isMechanical) return false;
  if (overrideSet) {
    const overrides: FcPinRoleOverrides = {
      exposedPinNumbers: [...overrideSet],
      mechanicalPinNumbers: [],
      locatingHolePinNumbers: []
    };
    const safeIndex = index >= 0 ? index : 0;
    return pinEffectiveRole(pin, safeIndex, overrides) === "exposed";
  }
  return pinEffectiveRole(pin, Math.max(0, index), null) === "exposed";
}

export function exposedPinLabelsFromPins(
  pins: FcPin[],
  overrides?: FcPinRoleOverrides | null
): string[] {
  if (overrides) {
    return pins
      .map((pin, index) =>
        pinEffectiveRole(pin, index, overrides) === "exposed"
          ? pinDisplayLabel(pin, index)
          : null
      )
      .filter((value): value is string => Boolean(value));
  }
  return pins
    .map((pin, index) =>
      pin.padClass === "exposed" ? pinDisplayLabel(pin, index) : null
    )
    .filter((value): value is string => Boolean(value));
}

export function rolePinLabels(
  pins: FcPin[],
  role: "exposed" | "mechanical" | "locating_hole",
  overrides?: FcPinRoleOverrides | null
): string[] {
  return pins
    .map((pin, index) =>
      pinEffectiveRole(pin, index, overrides ?? null) === role
        ? pinDisplayLabel(pin, index)
        : null
    )
    .filter((value): value is string => Boolean(value));
}

export function exposedPinLabels(
  group: FcFootprintGroup,
  overrides?: FcPinRoleOverrides | null
): string[] {
  return exposedPinLabelsFromPins(group.pins, overrides);
}

export function mechanicalPinLabels(
  group: FcFootprintGroup,
  overrides?: FcPinRoleOverrides | null
): string[] {
  return rolePinLabels(group.pins, "mechanical", overrides ?? null);
}

export function locatingHolePinLabels(
  group: FcFootprintGroup,
  overrides?: FcPinRoleOverrides | null
): string[] {
  return rolePinLabels(group.pins, "locating_hole", overrides ?? null);
}

export function resolvePinIndicesForLabels(labels: string[], pins: FcPin[]): number[] {
  const names = pins.map((pin, index) => pinDisplayLabel(pin, index));
  const out: number[] = [];
  const push = (index: number) => {
    if (index >= 0 && !out.includes(index)) out.push(index);
  };
  for (const raw of labels) {
    const text = raw.trim();
    if (!text) continue;
    const exact = names.findIndex((name) => name === text);
    if (exact >= 0) {
      push(exact);
      continue;
    }
    let matchedPair = false;
    for (let i = 1; i < text.length; i += 1) {
      if (text[i] !== "-") continue;
      const left = text.slice(0, i).trim();
      const right = text.slice(i + 1).trim();
      const li = names.findIndex((name) => name === left);
      const ri = names.findIndex((name) => name === right);
      if (li >= 0 && ri >= 0) {
        push(li);
        push(ri);
        matchedPair = true;
        break;
      }
    }
    if (matchedPair) continue;
    const parts = text.split(/[,，;；|]/).map((part) => part.trim()).filter(Boolean);
    if (parts.length > 1) {
      for (const part of parts) {
        const index = names.findIndex((name) => name === part);
        if (index >= 0) push(index);
      }
    }
  }
  return out;
}

export function comparisonHighlightLabels(comparison: FcComparison): string[] {
  const labels: string[] = [];
  if (comparison.worstLabel.trim()) {
    labels.push(comparison.worstLabel.trim());
  } else if (comparison.kind === "enum") {
    labels.push(comparison.measuredText.trim());
  }
  return labels;
}

export function measurementFor(
  group: FcFootprintGroup,
  key: string
): FcMeasureValue | undefined {
  return group.measurements.find((item) => item.key === key);
}

export function measureSummaryText(
  measurement: FcMeasureValue | undefined,
  t: FcTranslate
): string {
  if (!measurement) return "—";
  if (!measurement.available) {
    const reason = measurement.reasonCode
      ? localizeReason(measurement.reasonCode, measurement.reasonDetail, t)
      : t("status.unable");
    return reason;
  }
  if (measurement.kind === "enum") return measurement.valueText || "—";
  if (measurement.kind === "integer") {
    return measurement.min !== null ? String(Math.round(measurement.min)) : "—";
  }
  const min = measurement.min;
  const max = measurement.max;
  if (min === null) return "—";
  const fmt = (value: number) => value.toFixed(3);
  const rangeText =
    max !== null && Math.abs(max - min) > 1e-6 ? `${fmt(min)} ~ ${fmt(max)}` : fmt(min);
  return `${rangeText} mm${measurement.uncertain ? " ?" : ""}`;
}

export function diagnosticsToText(issues: FcIssue[], t: FcTranslate): string[] {
  return issues.map((issue) =>
    localizeReason(issue.code, issue.detail, t)
  );
}

export function buildProblemSummary(
  group: FcFootprintGroup,
  result: { status: string; specName: string; comparisons: FcComparison[] } | null,
  t: FcTranslate
): string {
  const lines: string[] = [];
  lines.push(`${group.footprintName} [${result ? t(`status.${result.status}`) : t("status.not_run")}]`);
  if (result?.specName) lines.push(`${t("check.specLabel")}: ${result.specName}`);
  lines.push(`${t("check.refdesLabel")}: ${group.refdes.join(", ") || "—"}`);
  if (!result) {
    lines.push(t("check.notRunHint"));
    return lines.join("\n");
  }
  for (const comparison of result.comparisons) {
    if (comparison.status === "pass") continue;
    const label = displayComparisonLabel(comparison, t);
    const expected = comparison.expectedDisplay || "—";
    const measured = comparison.measuredDisplay || comparison.measuredText || "—";
    const reason = comparison.reasonCode
      ? localizeReason(comparison.reasonCode, comparison.reasonDetail, t)
      : "";
    lines.push(
      `- ${label}: ${t(`status.${comparison.status}`)} | ${t("check.expectedShort")} ${expected} | ${t("check.measuredShort")} ${measured}${reason ? ` | ${reason}` : ""}`
    );
    if (comparison.overridden) {
      lines.push(
        `  ${t("check.overrideSummary", {
          auto: t(`status.${comparison.autoStatus}`),
          manual: t(`status.${comparison.overridden.status}`),
          reason: comparison.overridden.reason
        })}`
      );
    }
  }
  return lines.join("\n");
}

export function snapshotDesignKey(snapshot: FcBoardSnapshot): string {
  return `${snapshot.designPath.trim().toLowerCase()}|${snapshot.designName.trim().toLowerCase()}`;
}

export function boundaryValuesDiffer(min: number | null, max: number | null): boolean {
  return min !== null && max !== null && Math.abs(max - min) > 1e-9;
}

export function normalizeMountTypeValue(value: string): "" | "SMD" | "PTH" | "MIX" {
  const upper = value.trim().toUpperCase();
  if (upper === "SMD" || upper === "PTH" || upper === "MIX") return upper;
  return "";
}

// -- Synthetic footprint geometry for reusing the Footprint Workbench canvas ---

function rotatePoints(points: Point2[], rotationDeg: number): Point2[] {
  if (!rotationDeg) return points;
  const rad = (rotationDeg * Math.PI) / 180;
  const c = Math.cos(rad);
  const s = Math.sin(rad);
  return points.map(([x, y]) => [x * c - y * s, x * s + y * c]);
}

function rectanglePoly(w: number, h: number): Point2[] {
  return [
    [-w / 2, -h / 2],
    [w / 2, -h / 2],
    [w / 2, h / 2],
    [-w / 2, h / 2]
  ];
}

function ellipsePoly(w: number, h: number, segments = 28): Point2[] {
  const rx = w / 2;
  const ry = h / 2;
  const points: Point2[] = [];
  for (let i = 0; i < segments; i += 1) {
    const angle = (i / segments) * Math.PI * 2;
    points.push([rx * Math.cos(angle), ry * Math.sin(angle)]);
  }
  return points;
}

function stadiumPoly(w: number, h: number): Point2[] {
  if (Math.abs(w - h) < 1e-6) return ellipsePoly(w, h, 28);
  const steps = 8;
  const radius = Math.min(w, h) / 2;
  const half = Math.max(w, h) / 2 - radius;
  const points: Point2[] = [];
  if (w > h) {
    for (let i = 0; i <= steps; i += 1) {
      const angle = -Math.PI / 2 + (i / steps) * Math.PI;
      points.push([half + radius * Math.cos(angle), radius * Math.sin(angle)]);
    }
    for (let i = 0; i <= steps; i += 1) {
      const angle = Math.PI / 2 + (i / steps) * Math.PI;
      points.push([-half + radius * Math.cos(angle), radius * Math.sin(angle)]);
    }
  } else {
    for (let i = 0; i <= steps; i += 1) {
      const angle = (i / steps) * Math.PI;
      points.push([radius * Math.cos(angle), half + radius * Math.sin(angle)]);
    }
    for (let i = 0; i <= steps; i += 1) {
      const angle = Math.PI + (i / steps) * Math.PI;
      points.push([radius * Math.cos(angle), -half + radius * Math.sin(angle)]);
    }
  }
  return points;
}

function roundedRectPoly(w: number, h: number): Point2[] {
  const radius = Math.max(0, Math.min(w, h) * 0.25);
  if (radius <= 1e-5) return rectanglePoly(w, h);
  const steps = 4;
  const hx = w / 2 - radius;
  const hy = h / 2 - radius;
  const corners: Array<[number, number, number]> = [
    [hx, hy, 0],
    [-hx, hy, Math.PI / 2],
    [-hx, -hy, Math.PI],
    [hx, -hy, (Math.PI * 3) / 2]
  ];
  const points: Point2[] = [];
  for (const [cx, cy, start] of corners) {
    for (let i = 0; i <= steps; i += 1) {
      const angle = start + (i / steps) * (Math.PI / 2);
      points.push([cx + radius * Math.cos(angle), cy + radius * Math.sin(angle)]);
    }
  }
  return points;
}

function padPolygonFor(pin: FcPin): { localPoly: Point2[]; hole: CompiledPin["hole"]; holePoly: Point2[] | null } {
  let w = Number.isFinite(pin.padWidthMm) ? pin.padWidthMm : 0;
  let h = Number.isFinite(pin.padHeightMm) ? pin.padHeightMm : 0;
  if (!pin.padValid || w <= 0 || h <= 0) {
    w = 0.4;
    h = 0.4;
  }
  const shape = pin.padShape || "unknown";
  let base: Point2[];
  switch (shape) {
    case "circle":
      base = ellipsePoly(w, h, 28);
      break;
    case "oblong":
      base = stadiumPoly(w, h);
      break;
    case "rounded_rectangle":
      base = roundedRectPoly(w, h);
      break;
    case "square":
    case "rectangle":
    case "custom":
    case "unknown":
    default:
      base = rectanglePoly(w, h);
      break;
  }
  const localPoly = rotatePoints(base, pin.localRotationDeg || 0);

  let hole: CompiledPin["hole"] = null;
  let holePoly: Point2[] | null = null;
  const hasHoleType = pin.holeType && pin.holeType.toUpperCase() !== "NONE";
  if (pin.isThrough || pin.isMechanical || hasHoleType) {
    let hw = 0;
    let hh = 0;
    if (pin.drillWidthMm > 0 && pin.drillHeightMm > 0) {
      hw = pin.drillWidthMm;
      hh = pin.drillHeightMm;
    } else if (pin.drillDiameterMm > 0) {
      hw = pin.drillDiameterMm;
      hh = pin.drillDiameterMm;
    }
    if (hw > 0 && hh > 0) {
      hole = {
        t: pin.holeType || (Math.abs(hw - hh) > 0.02 ? "SLOT" : "CIRCLE"),
        w: hw,
        h: hh,
        ox: 0,
        oy: 0
      };
      const holeBase =
        Math.abs(hw - hh) > 0.02 ? stadiumPoly(hw, hh) : ellipsePoly(hw, hh, 28);
      holePoly = rotatePoints(holeBase, pin.localRotationDeg || 0);
    }
  }
  return { localPoly, hole, holePoly };
}

export function createEmptySyntheticGroup(footprintName: string): FcFootprintGroup {
  return {
    footprintName,
    symbolName: footprintName,
    libraryPath: "",
    sourceHint: "",
    refdes: [],
    instanceCount: 0,
    layerCounts: { top: 0, bottom: 0 },
    layers: [],
    pinCount: 0,
    totalPinCount: 0,
    mechanicalPinCount: 0,
    locatingHoleCount: 0,
    mountType: "UNKNOWN",
    symbolType: "no_pin",
    representative: {
      refdes: "",
      layer: "TOP",
      xMm: 0,
      yMm: 0,
      rotationDeg: 0,
      mirrored: false
    },
    instances: [],
    pins: [],
    measurements: [],
    diagnostics: []
  };
}

export function buildSyntheticFootprint(group: FcFootprintGroup): CompiledFootprint {
  const geoms: Record<string, CompiledPadGeom> = {};
  const pins: CompiledPin[] = [];
  let minX = Infinity;
  let minY = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  const counts = Object.fromEntries(LAYER_DEFS.map((def) => [def.id, 0])) as Record<
    LayerGroupId,
    number
  >;
  group.pins.forEach((pin, idx) => {
    const { localPoly, hole, holePoly } = padPolygonFor(pin);
    let bx0 = Infinity;
    let by0 = Infinity;
    let bx1 = -Infinity;
    let by1 = -Infinity;
    for (const [px, py] of localPoly) {
      if (px < bx0) bx0 = px;
      if (py < by0) by0 = py;
      if (px > bx1) bx1 = px;
      if (py > by1) by1 = py;
    }
    if (!Number.isFinite(bx0)) {
      bx0 = -0.2;
      by0 = -0.2;
      bx1 = 0.2;
      by1 = 0.2;
    }
    const gid = `fcpad_${idx}`;
    geoms[gid] = {
      polys: [localPoly],
      bb: [bx0, by0, bx1, by1],
      area: Math.max(0.0001, (bx1 - bx0) * (by1 - by0))
    };
    const x = Number.isFinite(pin.localXMm) ? pin.localXMm : 0;
    const y = Number.isFinite(pin.localYMm) ? pin.localYMm : 0;
    minX = Math.min(minX, x + bx0);
    minY = Math.min(minY, y + by0);
    maxX = Math.max(maxX, x + bx1);
    maxY = Math.max(maxY, y + by1);
    const holePts = holePoly ? holePoly.map(([px, py]): Point2 => [px + x, py + y]) : null;
    pins.push({
      idx,
      num: pin.number.trim(),
      x,
      y,
      r: pin.localRotationDeg || 0,
      ps: pin.padstack,
      th: Boolean(pin.isThrough || pin.isMechanical || hole),
      et: gid,
      eb: gid,
      smt: gid,
      smb: gid,
      pmt: undefined,
      pmb: undefined,
      hole,
      holePts,
      bb: [bx0, by0, bx1, by1],
      area: geoms[gid].area
    });
    counts.etchTop += 1;
    counts.etchBot += 1;
    counts.solderMask += 1;
    if (hole) counts.drill += 1;
  });

  const expandBounds = (x0: number, y0: number, x1: number, y1: number) => {
    if (
      !Number.isFinite(x0) ||
      !Number.isFinite(y0) ||
      !Number.isFinite(x1) ||
      !Number.isFinite(y1)
    ) {
      return;
    }
    minX = Math.min(minX, x0, x1);
    minY = Math.min(minY, y0, y1);
    maxX = Math.max(maxX, x0, x1);
    maxY = Math.max(maxY, y0, y1);
  };

  const shapes: CompiledShape[] = [];
  const paths: CompiledPath[] = [];
  const geometryObjects = Array.isArray(group.packageGeometry)
    ? group.packageGeometry
    : [];
  for (const obj of geometryObjects) {
    if (!obj || !Array.isArray(obj.segments) || obj.segments.length === 0) continue;
    const layerName = String(obj.layer ?? "");
    const groupId = classifyLayer(layerName);
    if (groupId === "other" || groupId === "text") continue;
    const segs: CompiledPath["segs"] = [];
    for (const seg of obj.segments) {
      if (!seg) continue;
      const width = Number.isFinite(seg.widthMm) ? Math.max(0, seg.widthMm) : 0;
      if (
        seg.isCircle &&
        seg.radiusMm !== null &&
        seg.radiusMm !== undefined &&
        seg.centerXMm !== null &&
        seg.centerXMm !== undefined &&
        seg.centerYMm !== null &&
        seg.centerYMm !== undefined &&
        Number.isFinite(seg.radiusMm) &&
        seg.radiusMm > 0
      ) {
        segs.push({
          type: "C",
          cx: seg.centerXMm,
          cy: seg.centerYMm,
          r: seg.radiusMm,
          w: width
        });
      } else if (
        Number.isFinite(seg.x1Mm) &&
        Number.isFinite(seg.y1Mm) &&
        Number.isFinite(seg.x2Mm) &&
        Number.isFinite(seg.y2Mm)
      ) {
        if (Math.hypot(seg.x2Mm - seg.x1Mm, seg.y2Mm - seg.y1Mm) < 1e-6) continue;
        segs.push({
          type: "L",
          pts: [
            [seg.x1Mm, seg.y1Mm],
            [seg.x2Mm, seg.y2Mm]
          ],
          w: width
        });
      }
    }
    if (segs.length > 0) {
      paths.push({ lyName: layerName, group: groupId, segs });
      counts[groupId] += 1;
    }
    if (
      obj.bbox &&
      Number.isFinite(obj.bbox.minXMm) &&
      Number.isFinite(obj.bbox.minYMm) &&
      Number.isFinite(obj.bbox.maxXMm) &&
      Number.isFinite(obj.bbox.maxYMm)
    ) {
      expandBounds(
        obj.bbox.minXMm,
        obj.bbox.minYMm,
        obj.bbox.maxXMm,
        obj.bbox.maxYMm
      );
    }
  }

  const texts: CompiledText[] = [];
  const seenTexts = new Set<string>();
  let textIdx = 0;
  for (const instance of group.instances ?? []) {
    const instanceTexts = Array.isArray(instance.texts) ? instance.texts : [];
    for (const text of instanceTexts) {
      if (!text || !Number.isFinite(text.xMm) || !Number.isFinite(text.yMm)) continue;
      const content = String(text.text || instance.refdes || "").trim();
      if (!content) continue;
      const layer = String(text.layer ?? "");
      const upperLayer = layer.toUpperCase();
      const isSilk = upperLayer.includes("SILKSCREEN");
      const dedupeKey = `${content}|${upperLayer}|${text.xMm.toFixed(3)}|${text.yMm.toFixed(3)}|${text.rotationDeg}`;
      if (seenTexts.has(dedupeKey)) continue;
      seenTexts.add(dedupeKey);
      const height = Number.isFinite(text.heightMm) && text.heightMm > 0 ? text.heightMm : 1;
      const lineWidth =
        Number.isFinite(text.lineWidthMm) && text.lineWidthMm > 0 ? text.lineWidthMm : 0.15;
      texts.push({
        idx: textIdx++,
        lyName: layer,
        isSilk,
        text: content,
        x: text.xMm,
        y: text.yMm,
        r: Number.isFinite(text.rotationDeg) ? text.rotationDeg : 0,
        j: "C",
        m: Boolean(text.mirrored),
        h: height,
        pw: lineWidth,
        tb: "",
        strokes: []
      });
      counts.text += 1;
      if (isSilk) counts.silk += 1;
      else if (upperLayer.includes("ASSEMBLY")) counts.assembly += 1;
      if (text.hasBbox && text.bbox) {
        expandBounds(
          text.bbox.minXMm,
          text.bbox.minYMm,
          text.bbox.maxXMm,
          text.bbox.maxYMm
        );
      } else {
        const width =
          Number.isFinite(text.widthMm) && text.widthMm > 0
            ? text.widthMm
            : Math.max(height * 0.9, content.length * height * 0.68);
        const half = Math.max(width, height) / 2 + lineWidth;
        expandBounds(text.xMm - half, text.yMm - half, text.xMm + half, text.yMm + half);
      }
    }
  }

  const bb: [number, number, number, number] = Number.isFinite(minX)
    ? [minX, minY, maxX, maxY]
    : [-2, -2, 2, 2];
  const hitOrder = [...pins].sort((a, b) => a.area - b.area);
  return {
    name: group.footprintName || group.symbolName || "FOOTPRINT",
    symbolType: group.symbolType || "PACKAGE",
    sourceKind: "psm",
    units: "mm",
    heightMax: null,
    bb,
    w: Math.max(0, bb[2] - bb[0]),
    h: Math.max(0, bb[3] - bb[1]),
    textBlocks: [],
    geoms,
    pins,
    hitOrder,
    shapes,
    paths,
    texts,
    counts
  };
}

export function defaultFcLayerVisibility(): LayerVisibility {
  return {
    ...defaultLayerVisibility(),
    etchTop: true,
    etchBot: false,
    solderMask: true,
    pasteMask: false,
    drill: true,
    silk: true,
    assembly: true,
    placeBound: true,
    dfaBound: false,
    keepout: false,
    other: false,
    text: true
  };
}

// -- Image file validation helpers ------------------------------------------

export function sniffImageMime(bytes: Uint8Array): PreparedImageFile["mimeType"] | null {
  if (
    bytes.length >= 8 &&
    bytes[0] === 0x89 &&
    bytes[1] === 0x50 &&
    bytes[2] === 0x4e &&
    bytes[3] === 0x47 &&
    bytes[4] === 0x0d &&
    bytes[5] === 0x0a &&
    bytes[6] === 0x1a &&
    bytes[7] === 0x0a
  ) {
    return "image/png";
  }
  if (bytes.length >= 3 && bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) {
    return "image/jpeg";
  }
  if (
    bytes.length >= 12 &&
    bytes[0] === 0x52 &&
    bytes[1] === 0x49 &&
    bytes[2] === 0x46 &&
    bytes[3] === 0x46 &&
    bytes[8] === 0x57 &&
    bytes[9] === 0x45 &&
    bytes[10] === 0x42 &&
    bytes[11] === 0x50
  ) {
    return "image/webp";
  }
  if (bytes.length >= 2 && bytes[0] === 0x42 && bytes[1] === 0x4d) {
    return "image/bmp";
  }
  return null;
}

export function bytesToBase64(bytes: Uint8Array): string {
  const chunk = 0x8000;
  let binary = "";
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

export function decodeImageSource(src: string): Promise<HTMLImageElement> {
  return new Promise((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("IMAGE_DECODE_FAILED"));
    image.src = src;
  });
}

export async function readAndValidateImageFile(file: File): Promise<PreparedImageResult> {
  if (file.size <= 0) {
    return { ok: false, errorKey: "templates.images.errorEmpty" };
  }
  if (file.size > FC_MAX_IMAGE_BYTES) {
    return { ok: false, errorKey: "templates.images.errorSingleTooLarge", detail: file.name };
  }
  let bytes: Uint8Array;
  try {
    bytes = new Uint8Array(await file.arrayBuffer());
  } catch {
    return { ok: false, errorKey: "templates.images.errorRead", detail: file.name };
  }
  const mimeType = sniffImageMime(bytes);
  if (!mimeType) {
    return { ok: false, errorKey: "templates.images.errorFormat", detail: file.name };
  }
  let dataBase64: string;
  try {
    dataBase64 = bytesToBase64(bytes);
  } catch {
    return { ok: false, errorKey: "templates.images.errorRead", detail: file.name };
  }
  const dataUrl = `data:${mimeType};base64,${dataBase64}`;
  let image: HTMLImageElement;
  try {
    image = await decodeImageSource(dataUrl);
  } catch {
    return { ok: false, errorKey: "templates.images.errorDecode", detail: file.name };
  }
  const width = image.naturalWidth || image.width;
  const height = image.naturalHeight || image.height;
  if (
    width <= 0 ||
    height <= 0 ||
    width > FC_IMAGE_MAX_DIMENSION ||
    height > FC_IMAGE_MAX_DIMENSION ||
    width * height > FC_IMAGE_MAX_PIXELS
  ) {
    return { ok: false, errorKey: "templates.images.errorDimensions", detail: file.name };
  }
  return {
    ok: true,
    image: {
      fileName: file.name || "clipboard.png",
      mimeType,
      sizeBytes: file.size,
      width,
      height,
      dataBase64,
      image
    }
  };
}

export function pendingImageToReference(
  prepared: PreparedImageFile,
  id: string,
  spanMm: number
): FcReferenceImage {
  return {
    id,
    fileName: prepared.fileName,
    storedFile: "",
    mimeType: prepared.mimeType,
    sizeBytes: prepared.sizeBytes,
    width: prepared.width,
    height: prepared.height,
    sha256: "",
    addedAt: Date.now(),
    overlayState: createDefaultOverlayState(prepared.width, prepared.height, spanMm)
  };
}

export function referenceImageDisplayName(ref: FcReferenceImage): string {
  return ref.fileName.trim() || ref.id;
}

export function overlayCalibrationPixelPoints(
  imagePts: Point2[],
  image: HTMLImageElement
): [number, number][] {
  const width = image.naturalWidth || image.width;
  const height = image.naturalHeight || image.height;
  return imagePts.map(([lx, ly]) => [width / 2 + lx, height / 2 - ly]);
}
