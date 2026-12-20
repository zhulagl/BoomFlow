import type {
  XCrossDisplayUnit,
  XCrossImpedanceKind,
  XCrossImpedanceRow,
  XCrossLayer,
  XCrossTemplate
} from "@/features/boomflow/types";

export const XCROSS_SCHEMA_VERSION = 1;
export const MIL_TO_MM = 0.0254;
export const XCROSS_MAX_NAME_CHARS = 80;
export const XCROSS_MAX_IMPORT_BYTES = 4_000_000;

export const STANDARD_MATERIALS: readonly string[] = [
  "1OZ_COPPER",
  "2OZ_COPPER",
  "0.5OZ_COPPER",
  "3OZ_COPPER",
  "FR-4",
  "FR4",
  "PREPREG",
  "CORE",
  "SOLDERMASK",
  "AIR"
];

export const LAYER_TYPE_OPTIONS: readonly string[] = [
  "CONDUCTOR",
  "PLANE",
  "DIELECTRIC",
  "SURFACE",
  "MASK",
  "DIESTACK"
];

export const IMPEDANCE_KIND_OPTIONS: readonly { value: XCrossImpedanceKind; labelKey: string }[] = [
  { value: "single_ended", labelKey: "kind.singleEnded" },
  { value: "coplanar", labelKey: "kind.coplanar" },
  { value: "differential", labelKey: "kind.differential" }
];

export function createDefaultLayer(position: number, overrides: Partial<XCrossLayer> = {}): XCrossLayer {
  const copperType = position === 0 || position === 3 ? "CONDUCTOR" : "PLANE";
  return {
    position,
    name: `L${position + 1}`,
    layerType: copperType,
    layerFunction: "",
    material: "1OZ_COPPER",
    thicknessMil: 1.4,
    tolPlusMil: 0,
    tolMinusMil: 0,
    dk: "",
    df: "",
    conductivity: "",
    widthMil: 0,
    diffSpacingMil: 0,
    diffCouplingType: "",
    etchFactor: 0,
    negativeArtwork: false,
    shield: false,
    layerId: "",
    siIgnore: false,
    ...overrides
  };
}

export function createDefaultImpedanceRow(
  layers: XCrossLayer[],
  id: string,
  overrides: Partial<XCrossImpedanceRow> = {}
): XCrossImpedanceRow {
  const signalLayer = layers.find((layer) => layer.layerType === "CONDUCTOR")?.name ?? "";
  const referenceLayer = layers.find((layer) => layer.layerType === "PLANE")?.name ?? "";
  return {
    id,
    enabled: true,
    type: "single_ended",
    signalLayer,
    referenceLayer,
    traceWidthMil: 6,
    spacingMil: 0,
    targetOhm: 50,
    tolerancePercent: 10,
    couplingType: "",
    diffPairMode: "",
    groundNet: "",
    networkPatterns: [],
    primary: false,
    notes: "",
    ...overrides
  };
}

export function createNewTemplate(name = "New XCross Template"): XCrossTemplate {
  const layers = [
    createDefaultLayer(0, { name: "TOP", layerType: "CONDUCTOR", thicknessMil: 1.4 }),
    createDefaultLayer(1, {
      name: "GND",
      layerType: "PLANE",
      material: "FR4",
      thicknessMil: 5.0,
      dk: "4.2",
      df: "0.02"
    }),
    createDefaultLayer(2, { name: "L3", layerType: "PLANE", thicknessMil: 1.4 }),
    createDefaultLayer(3, { name: "BOTTOM", layerType: "CONDUCTOR", thicknessMil: 1.4 })
  ];
  return {
    schemaVersion: XCROSS_SCHEMA_VERSION,
    id: "",
    name,
    description: "",
    source: "custom",
    sourceDesign: "",
    copperLayerCount: computeCopperLayerCount(layers),
    totalThicknessMil: computeTotalThicknessMil(layers),
    displayUnit: "mil",
    layers,
    impedanceTable: [],
    autoPickPrimary: true,
    createdAt: 0,
    updatedAt: 0
  };
}

export function cloneTemplate(template: XCrossTemplate): XCrossTemplate {
  return JSON.parse(JSON.stringify(template)) as XCrossTemplate;
}

export function computeCopperLayerCount(layers: XCrossLayer[]): number {
  return layers.filter((layer) => {
    const type = layer.layerType.trim().toUpperCase();
    return type === "CONDUCTOR" || type === "PLANE";
  }).length;
}

export function computeTotalThicknessMil(layers: XCrossLayer[]): number {
  const total = layers.reduce((sum, layer) => sum + (Number.isFinite(layer.thicknessMil) ? layer.thicknessMil : 0), 0);
  return Math.round(total * 1_000_000) / 1_000_000;
}

export function normalizeTemplatePositions(template: XCrossTemplate): XCrossTemplate {
  const layers = template.layers.map((layer, index) => ({ ...layer, position: index }));
  return {
    ...template,
    layers,
    copperLayerCount: computeCopperLayerCount(layers),
    totalThicknessMil: computeTotalThicknessMil(layers)
  };
}

export function nextImpedanceRowId(template: XCrossTemplate): string {
  const used = new Set(template.impedanceTable.map((row) => row.id.trim().toUpperCase()));
  for (let index = 1; index <= 999; index += 1) {
    const candidate = `IMP-${index}`;
    if (!used.has(candidate.toUpperCase())) return candidate;
  }
  return `IMP-${Date.now()}`;
}

export function formatDisplayNumber(milValue: number, unit: XCrossDisplayUnit): string {
  if (!Number.isFinite(milValue)) return "0";
  const display = unit === "mm" ? milValue * MIL_TO_MM : milValue;
  const text = display.toFixed(6).replace(/0+$/, "").replace(/\.$/, "");
  return text === "-0" || text === "" ? "0" : text;
}

export function parseDisplayNumber(text: string, unit: XCrossDisplayUnit): number | null {
  const trimmed = text.trim();
  if (trimmed === "") return null;
  const parsed = Number(trimmed);
  if (!Number.isFinite(parsed)) return null;
  return unit === "mm" ? parsed / MIL_TO_MM : parsed;
}

export function isBlank(value: string | null | undefined): boolean {
  return !value || value.trim() === "";
}

export interface TemplateValidation {
  nameError: string | null;
  templateErrors: string[];
  layerIssues: Record<number, string[]>;
  rowIssues: Record<string, string[]>;
  valid: boolean;
}

function isOptionalNonNegativeNumber(value: string): boolean {
  if (value.trim() === "") return true;
  const parsed = Number(value);
  return Number.isFinite(parsed) && parsed >= 0;
}

export function validateTemplate(
  template: XCrossTemplate,
  t: (key: string, options?: Record<string, unknown>) => string
): TemplateValidation {
  const templateErrors: string[] = [];
  const layerIssues: Record<number, string[]> = {};
  const rowIssues: Record<string, string[]> = {};
  let nameError: string | null = null;

  const name = template.name.trim();
  if (!name) {
    nameError = t("validation.nameRequired");
  } else if (Array.from(name).length > XCROSS_MAX_NAME_CHARS) {
    nameError = t("validation.nameTooLong", { max: XCROSS_MAX_NAME_CHARS });
  }

  if (template.layers.length === 0) {
    templateErrors.push(t("validation.layersRequired"));
  }
  const layerNameCounts = new Map<string, number>();
  const layerByName = new Map<string, XCrossLayer>();
  template.layers.forEach((layer, index) => {
    const issues: string[] = [];
    const layerName = layer.name.trim();
    const typeKey =
      layer.layerType.trim().toUpperCase() ||
      (layer.layerFunction.trim().toUpperCase() === "SURFACE" ? "SURFACE" : "");
    if (!typeKey) {
      issues.push(t("validation.layerTypeRequired", { name: layerName || index + 1 }));
    } else if (!layerName && typeKey !== "DIELECTRIC" && typeKey !== "SURFACE") {
      issues.push(t("validation.layerNameRequired", { index: index + 1 }));
    }
    if (layerName) {
      const key = layerName.toUpperCase();
      layerNameCounts.set(key, (layerNameCounts.get(key) ?? 0) + 1);
      layerByName.set(key, layer);
    }
    for (const [field, value] of [
      ["thicknessMil", layer.thicknessMil],
      ["tolPlusMil", layer.tolPlusMil],
      ["tolMinusMil", layer.tolMinusMil],
      ["widthMil", layer.widthMil],
      ["diffSpacingMil", layer.diffSpacingMil]
    ] as const) {
      if (!Number.isFinite(value) || value < 0) {
        issues.push(t("validation.nonNegative", { field }));
      }
    }
    for (const [field, value] of [
      ["dk", layer.dk],
      ["df", layer.df],
      ["conductivity", layer.conductivity]
    ] as const) {
      if (!isOptionalNonNegativeNumber(value)) {
        issues.push(t("validation.numberOrEmpty", { field }));
      }
    }
    if (
      layer.etchFactor !== 0 &&
      !(
        (layer.etchFactor >= 45 && layer.etchFactor <= 135) ||
        (layer.etchFactor >= 225 && layer.etchFactor <= 315)
      )
    ) {
      issues.push(t("validation.etchFactorRange"));
    }
    if (Array.from(layer.layerId.trim()).length > 3) {
      issues.push(t("validation.layerIdTooLong"));
    }
    const coupling = layer.diffCouplingType.trim().toUpperCase();
    if (coupling !== "" && coupling !== "EDGE") {
      issues.push(t("validation.couplingOnlyEdge"));
    }
    if (issues.length > 0) layerIssues[index] = issues;
  });
  for (const [key, count] of layerNameCounts) {
    if (count > 1) {
      const index = template.layers.findIndex((layer) => layer.name.trim().toUpperCase() === key);
      layerIssues[index] = [...(layerIssues[index] ?? []), t("validation.layerNameDuplicate", { name: template.layers[index]?.name ?? key })];
    }
  }
  if (template.layers.length > 0 && computeCopperLayerCount(template.layers) === 0) {
    templateErrors.push(t("validation.copperRequired"));
  }

  const seenIds = new Set<string>();
  const primaryCounts = new Map<string, number>();
  template.impedanceTable.forEach((row) => {
    const issues: string[] = [];
    const rowId = row.id.trim();
    if (!rowId) {
      issues.push(t("validation.rowIdRequired"));
    } else if (!/^[A-Za-z0-9_-]{1,32}$/.test(rowId)) {
      issues.push(t("validation.rowIdInvalid"));
    } else {
      const key = rowId.toUpperCase();
      if (seenIds.has(key)) issues.push(t("validation.rowIdDuplicate", { id: rowId }));
      seenIds.add(key);
    }
    if (!["single_ended", "coplanar", "differential"].includes(row.type)) {
      issues.push(t("validation.typeInvalid"));
    }
    if (!Number.isFinite(row.traceWidthMil) || row.traceWidthMil < 0) issues.push(t("validation.nonNegative", { field: "traceWidthMil" }));
    if (!Number.isFinite(row.spacingMil) || row.spacingMil < 0) issues.push(t("validation.nonNegative", { field: "spacingMil" }));
    if (!Number.isFinite(row.targetOhm) || row.targetOhm < 0) issues.push(t("validation.nonNegative", { field: "targetOhm" }));
    if (!Number.isFinite(row.tolerancePercent) || row.tolerancePercent < 0 || row.tolerancePercent > 100) {
      issues.push(t("validation.toleranceRange"));
    }
    const coupling = row.couplingType.trim().toUpperCase();
    if (row.type === "differential") {
      if (coupling !== "" && coupling !== "EDGE") issues.push(t("validation.couplingOnlyEdge"));
    } else if (coupling !== "" && coupling !== "EDGE") {
      issues.push(t("validation.couplingOnlyEdge"));
    }
    if (row.enabled) {
      const signalKey = row.signalLayer.trim().toUpperCase();
      const referenceKey = row.referenceLayer.trim().toUpperCase();
      const signal = layerByName.get(signalKey);
      const reference = layerByName.get(referenceKey);
      if (!row.signalLayer.trim()) {
        issues.push(t("validation.signalRequired"));
      } else if (!signal) {
        issues.push(t("validation.signalMissing", { layer: row.signalLayer }));
      }
      if (!row.referenceLayer.trim()) {
        issues.push(t("validation.referenceRequired"));
      } else if (!reference) {
        issues.push(t("validation.referenceMissing", { layer: row.referenceLayer }));
      } else if (reference.layerType.trim().toUpperCase() !== "PLANE") {
        issues.push(t("validation.referenceNotPlane", { layer: row.referenceLayer }));
      }
      if (row.traceWidthMil <= 0) issues.push(t("validation.widthPositive"));
      if (row.targetOhm <= 0) issues.push(t("validation.targetPositive"));
      if ((row.type === "differential" || row.type === "coplanar") && row.spacingMil <= 0) {
        issues.push(t("validation.spacingPositive"));
      }
      if (row.type === "coplanar" && signal && signal.layerType.trim().toUpperCase() === "PLANE") {
        issues.push(t("validation.coplanarSignalNotPlane"));
      }
      if (row.primary) {
        const key = signalKey;
        primaryCounts.set(key, (primaryCounts.get(key) ?? 0) + 1);
        if ((primaryCounts.get(key) ?? 0) > 1) {
          issues.push(t("validation.primaryDuplicate", { layer: row.signalLayer }));
        }
      }
    }
    if (issues.length > 0) rowIssues[rowId || `#${template.impedanceTable.indexOf(row)}`] = issues;
  });

  return {
    nameError,
    templateErrors,
    layerIssues,
    rowIssues,
    valid: nameError === null && templateErrors.length === 0 && Object.keys(layerIssues).length === 0 && Object.keys(rowIssues).length === 0
  };
}

export function templateToImportJson(template: XCrossTemplate): string {
  return JSON.stringify(normalizeTemplatePositions(template), null, 2);
}
