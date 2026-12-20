import { useEffect, useState, type RefObject } from "react";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger
} from "@/components/ui/collapsible";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle
} from "@/components/ui/dialog";
import {
  Field,
  FieldDescription,
  FieldLabel
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import {
  Item,
  ItemDescription,
  ItemGroup,
  ItemTitle
} from "@/components/ui/item";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { SHADCN_ITEM_RADIUS } from "@/features/boomflow/constants";
import type {
  FcBBox,
  FcComparison,
  FcFootprintGroup,
  FcGeometryObject,
  FcManualDistance,
  FcOverrideStatus,
  FcPin,
  FcTemplateUnit,
  FcTextObject
} from "@/features/boomflow/types";
import { cn } from "@/lib/utils";
import { toast } from "sonner";

import { FcNumberInput, FcStatusBadge } from "./footprint-check-common";
import { useFootprintCheckWorkspace } from "./footprint-check-context";
import { copyTextToClipboard } from "./footprint-check-files";
import {
  FC_MAX_LABEL_CHARS,
  FC_MAX_MANUAL_DISTANCES,
  FC_MAX_NOTES_CHARS,
  buildProblemSummary,
  comparisonHighlightLabels,
  diagnosticsToText,
  displayComparisonLabel,
  displayParameterLabel,
  effectivePinRoleOverrides,
  formatOverLimit,
  formatSignedDelta,
  formatStandardRefText,
  formatTolerance,
  formatUnitValue,
  generateLocalId,
  isBuiltinParamKey,
  isExposedPadParamKey,
  localizeCategory,
  localizeDatum,
  localizeReason,
  localizeStandardSource,
  localizeWarning,
  pinDisplayLabel,
  pinEffectiveRole,
  resolvePinIndicesForLabels,
  rolePinLabels,
  standardRefHasContent,
  standardRefsHaveContent
} from "./footprint-check-model";
import type { FootprintViewerHandle } from "./footprint-check-viewer";

const OVERRIDE_STATUSES: FcOverrideStatus[] = ["pass", "fail", "review", "unable"];

function isOverrideStatus(value: string): value is FcOverrideStatus {
  return (OVERRIDE_STATUSES as string[]).includes(value);
}

interface ManualDistanceForm {
  label: string;
  measured: number | null;
  expected: number | null;
  unit: FcTemplateUnit | null;
  notes: string;
}

const EMPTY_MANUAL_FORM: ManualDistanceForm = {
  label: "",
  measured: null,
  expected: null,
  unit: null,
  notes: ""
};


type HighlightRect = { x0: number; y0: number; x1: number; y1: number };

function rectFromBBox(bbox: FcBBox): HighlightRect {
  return {
    x0: Math.min(bbox.minXMm, bbox.maxXMm),
    y0: Math.min(bbox.minYMm, bbox.maxYMm),
    x1: Math.max(bbox.minXMm, bbox.maxXMm),
    y1: Math.max(bbox.minYMm, bbox.maxYMm)
  };
}

function unionHighlightRects(rects: HighlightRect[]): HighlightRect | null {
  if (rects.length === 0) return null;
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const rect of rects) {
    x0 = Math.min(x0, rect.x0);
    y0 = Math.min(y0, rect.y0);
    x1 = Math.max(x1, rect.x1);
    y1 = Math.max(y1, rect.y1);
  }
  if (![x0, y0, x1, y1].every((value) => Number.isFinite(value))) return null;
  return { x0, y0, x1, y1 };
}

function textHighlightRect(text: FcTextObject): HighlightRect {
  if (text.hasBbox && text.bbox) return rectFromBBox(text.bbox);
  const width =
    text.widthMm > 0
      ? text.widthMm
      : Math.max(text.heightMm, 0.5) * Math.max(Array.from(text.text).length, 1) * 0.7;
  const height = text.heightMm > 0 ? text.heightMm : 0.8;
  return {
    x0: text.xMm - width / 2,
    y0: text.yMm - height / 2,
    x1: text.xMm + width / 2,
    y1: text.yMm + height / 2
  };
}

function refdesHighlightRect(group: FcFootprintGroup, labels: string[]): HighlightRect | null {
  const wanted = labels
    .map((label) => label.split("@")[0].trim().toUpperCase())
    .filter(Boolean);
  const matched = group.instances.filter((instance) =>
    wanted.includes(instance.refdes.trim().toUpperCase())
  );
  const instances =
    matched.length > 0 ? matched : group.instances.length === 1 ? group.instances : [];
  const rects: HighlightRect[] = [];
  for (const instance of instances) {
    const texts = (instance.texts ?? []).filter((text) => {
      const layer = text.layer.toUpperCase();
      return layer.includes("SILKSCREEN") || layer.includes("ASSEMBLY");
    });
    const source = texts.length > 0 ? texts : instance.texts ?? [];
    if (source.length > 0) {
      for (const text of source) rects.push(textHighlightRect(text));
    } else {
      rects.push({
        x0: instance.xMm - 1,
        y0: instance.yMm - 1,
        x1: instance.xMm + 1,
        y1: instance.yMm + 1
      });
    }
  }
  return unionHighlightRects(rects);
}

function geometryObjectsForCategory(
  category: string,
  objects: FcGeometryObject[]
): FcGeometryObject[] {
  const hasLayer = (object: FcGeometryObject, needle: string) =>
    object.layer.toUpperCase().includes(needle);
  if (category === "silk_outline" || category === "pin1_marker") {
    return objects.filter((object) => hasLayer(object, "SILKSCREEN"));
  }
  if (category === "body") {
    const place = objects.filter((object) => hasLayer(object, "PLACE_BOUND"));
    return place.length > 0
      ? place
      : objects.filter((object) => hasLayer(object, "ASSEMBLY"));
  }
  return [];
}

function comparisonHighlightRect(
  comparison: FcComparison,
  group: FcFootprintGroup
): HighlightRect | null {
  const objects = group.packageGeometry ?? [];
  const labels = [
    comparison.worstLabel,
    ...comparison.instanceResults.map((item) => item.label)
  ]
    .map((label) => label.trim())
    .filter(Boolean);
  if (comparison.category === "refdes") {
    return refdesHighlightRect(group, labels);
  }
  if (comparison.category === "origin") {
    const dims = [
      ...group.pins.map((pin) => Math.max(Math.abs(pin.localXMm), Math.abs(pin.localYMm))),
      ...objects.flatMap((object) => [
        Math.abs(object.bbox.minXMm),
        Math.abs(object.bbox.minYMm),
        Math.abs(object.bbox.maxXMm),
        Math.abs(object.bbox.maxYMm)
      ])
    ];
    const span = Math.max(0.5, ...dims) * 0.08;
    return { x0: -span, y0: -span, x1: span, y1: span };
  }
  if (
    comparison.category === "silk_outline" ||
    comparison.category === "pin1_marker" ||
    comparison.category === "body"
  ) {
    const ids = new Set<string>();
    for (const label of labels) {
      ids.add(label);
      ids.add(label.split("@")[0].trim());
    }
    const byId = objects.filter((object) => ids.has(object.id));
    const chosen =
      byId.length > 0 && comparison.category !== "pin1_marker"
        ? byId
        : geometryObjectsForCategory(comparison.category, objects);
    return unionHighlightRects(chosen.map((object) => rectFromBBox(object.bbox)));
  }
  return null;
}

function formatCoordinate(value: number | null | undefined, unit: string): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return "—";
  return unit ? `${value.toFixed(unit === "mil" ? 1 : 2)} ${unit}` : String(Number(value.toFixed(3)));
}

function pinHoleText(pin: FcPin, t: (key: string, options?: Record<string, unknown>) => string): string {
  if (pin.drillWidthMm > 0 && pin.drillHeightMm > 0) {
    return t("check.pinHoleSlot", {
      width: pin.drillWidthMm.toFixed(3),
      height: pin.drillHeightMm.toFixed(3)
    });
  }
  if (pin.drillDiameterMm > 0) {
    return t("check.pinHoleRound", {
      diameter: pin.drillDiameterMm.toFixed(3)
    });
  }
  return "—";
}

export function CheckInspectTab({
  group,
  groupKey,
  viewerRef,
  selectedPinIdx,
  onSelectedPinIdxChange
}: {
  group: FcFootprintGroup;
  groupKey: string;
  viewerRef: RefObject<FootprintViewerHandle | null>;
  selectedPinIdx: number | null;
  onSelectedPinIdxChange: (index: number | null) => void;
}) {
  const ws = useFootprintCheckWorkspace();
  const {
    t,
    bindings,
    templates,
    templateCache,
    templateLoadErrors,
    reportStale,
    groupResultFor,
    manualValues,
    setManualValue,
    manualDistances,
    addManualDistance,
    removeManualDistance,
    overrides,
    comparisonOverrideFor,
    setOverride
  } = ws;

  const boundSpecId = bindings[groupKey] ?? "";
  const boundSpec = boundSpecId
    ? templates.find((item) => item.id === boundSpecId) ?? null
    : null;
  const boundTemplate = boundSpecId ? templateCache[boundSpecId] ?? null : null;
  const specLoadError = boundSpecId ? templateLoadErrors[boundSpecId] : undefined;
  const specLoading = Boolean(boundSpecId && !boundTemplate && !specLoadError);
  const boundSpecName = boundSpec?.name ?? boundTemplate?.name ?? "";

  const rawResult = groupResultFor(groupKey);
  const resultMatchesBinding = Boolean(
    rawResult && boundSpecId && rawResult.bound && rawResult.specId === boundSpecId
  );
  const result = resultMatchesBinding ? rawResult : null;
  const specChanged = Boolean(
    rawResult && boundSpecId && rawResult.bound && rawResult.specId !== boundSpecId
  );

  const [selectedRefdes, setSelectedRefdes] = useState<string | null>(null);
  const [openInstances, setOpenInstances] = useState<Record<string, boolean>>({});
  const [padsOpen, setPadsOpen] = useState(false);
  const [overrideTarget, setOverrideTarget] = useState<{
    comparisonKey: string;
    label: string;
    autoStatus: string;
  } | null>(null);
  const [overrideStatus, setOverrideStatus] = useState<FcOverrideStatus>("pass");
  const [overrideReason, setOverrideReason] = useState("");
  const [manualForm, setManualForm] = useState<ManualDistanceForm>(EMPTY_MANUAL_FORM);
  const [prevGroupKey, setPrevGroupKey] = useState(groupKey);
  if (groupKey !== prevGroupKey) {
    setPrevGroupKey(groupKey);
    setSelectedRefdes(null);
    setOpenInstances({});
    setPadsOpen(false);
    setOverrideTarget(null);
    setManualForm(EMPTY_MANUAL_FORM);
  }

  const comparisons = result?.comparisons ?? [];
  const customParams = (boundTemplate?.parameters ?? []).filter(
    (parameter) =>
      parameter.enabled &&
      parameter.kind === "numeric" &&
      !isBuiltinParamKey(parameter.key)
  );
  const roleOverrides = effectivePinRoleOverrides(boundTemplate);
  const exposedPinLabels = rolePinLabels(group.pins, "exposed", roleOverrides);
  const locatingHolePinLabels = rolePinLabels(group.pins, "locating_hole", roleOverrides);
  const hasEnabledExposedParam = Boolean(
    boundTemplate?.parameters.some(
      (parameter) => parameter.enabled && isExposedPadParamKey(parameter.key)
    )
  );
  const hasExposedUnconfiguredWarning = Boolean(
    result?.warnings?.some(
      (warning) => warning.code === "unconfigured_category" && warning.category === "exposed"
    )
  );
  const showExposedMissingAlert = Boolean(
    boundTemplate &&
      exposedPinLabels.length > 0 &&
      !hasEnabledExposedParam &&
      !hasExposedUnconfiguredWarning
  );
  const standardRefs = result?.standardRefs ?? boundTemplate?.standardRefs ?? null;
  const distanceRecords = manualDistances[groupKey] ?? [];
  const manualGroupValues = manualValues[groupKey] ?? {};
  const groupOverrides = overrides[groupKey] ?? {};
  const diagnosticsList = diagnosticsToText(group.diagnostics, t);
  const selectedPin =
    selectedPinIdx !== null && selectedPinIdx >= 0 && selectedPinIdx < group.pins.length
      ? group.pins[selectedPinIdx]
      : null;
  const selectedInstance = selectedRefdes
    ? group.instances.find((item) => item.refdes === selectedRefdes) ?? null
    : null;
  const effectiveManualUnit: FcTemplateUnit =
    manualForm.unit ?? boundTemplate?.unit ?? "mm";
  const existingOverride = overrideTarget
    ? comparisonOverrideFor(groupKey, overrideTarget.comparisonKey) ??
      groupOverrides[overrideTarget.comparisonKey]
    : undefined;
  const overrideReasonTrimmed = overrideReason.trim();
  const overrideReasonChars = Array.from(overrideReasonTrimmed).length;
  const overrideReasonValid =
    overrideReasonTrimmed.length > 0 && overrideReasonChars <= FC_MAX_NOTES_CHARS;

  useEffect(() => {
    viewerRef.current?.highlightRect(null);
  }, [groupKey, viewerRef]);

  const selectPin = (index: number) => {
    onSelectedPinIdxChange(index);
    viewerRef.current?.highlightRect(null);
    const pin = group.pins[index];
    if (pin) viewerRef.current?.focusPoint(pin.localXMm, pin.localYMm);
  };

  const focusRect = (rect: HighlightRect) => {
    viewerRef.current?.highlightRect(rect);
    const width = Math.abs(rect.x1 - rect.x0);
    const height = Math.abs(rect.y1 - rect.y0);
    viewerRef.current?.focusPoint(
      (rect.x0 + rect.x1) / 2,
      (rect.y0 + rect.y1) / 2,
      Math.max(width, height, 1) * 2.5
    );
  };

  const toggleRefdes = (refdes: string) => {
    const next = selectedRefdes === refdes ? null : refdes;
    setSelectedRefdes(next);
    if (!next) {
      viewerRef.current?.highlightRect(null);
      return;
    }
    const rect = refdesHighlightRect(group, [refdes]);
    if (rect) focusRect(rect);
    else viewerRef.current?.highlightRect(null);
  };

  const focusComparison = (comparison: FcComparison) => {
    const rect = comparisonHighlightRect(comparison, group);
    if (rect) {
      onSelectedPinIdxChange(null);
      focusRect(rect);
      return;
    }
    viewerRef.current?.highlightRect(null);
    const labels = comparisonHighlightLabels(comparison);
    if (labels.length === 0) {
      const first =
        comparison.instanceResults.find((item) => item.status !== "pass") ??
        comparison.instanceResults[0];
      if (first?.label.trim()) labels.push(first.label.trim());
    }
    const indices = resolvePinIndicesForLabels(labels, group.pins);
    if (indices.length === 0) {
      onSelectedPinIdxChange(null);
      return;
    }
    selectPin(indices[0]);
  };

  const openOverrideDialog = (comparison: FcComparison) => {
    const existing =
      comparisonOverrideFor(groupKey, comparison.key) ?? groupOverrides[comparison.key];
    setOverrideTarget({
      comparisonKey: comparison.key,
      label: displayComparisonLabel(comparison, t),
      autoStatus: comparison.autoStatus
    });
    setOverrideStatus(
      existing?.status ??
        (isOverrideStatus(comparison.autoStatus) ? comparison.autoStatus : "pass")
    );
    setOverrideReason(existing?.reason ?? "");
  };

  const closeOverrideDialog = () => {
    setOverrideTarget(null);
  };

  const saveOverride = () => {
    if (!overrideTarget || !overrideReasonValid) return;
    setOverride(groupKey, overrideTarget.comparisonKey, {
      status: overrideStatus,
      reason: overrideReasonTrimmed
    });
    closeOverrideDialog();
    toast.success(t("check.overrideSaved"));
  };

  const clearOverride = () => {
    if (!overrideTarget) return;
    setOverride(groupKey, overrideTarget.comparisonKey, null);
    closeOverrideDialog();
    toast.success(t("check.overrideCleared"));
  };

  const addDistance = () => {
    const measured = manualForm.measured;
    const expected = manualForm.expected;
    const invalidValue = (value: number | null) =>
      value !== null && (!Number.isFinite(value) || Math.abs(value) > 1e12);
    if (invalidValue(measured) || invalidValue(expected)) {
      toast.error(t("check.manualDistanceInvalid"));
      return;
    }
    if (
      (measured === null || measured === undefined) &&
      (expected === null || expected === undefined)
    ) {
      toast.error(t("check.manualDistanceNeedValue"));
      return;
    }
    if (distanceRecords.length >= FC_MAX_MANUAL_DISTANCES) {
      toast.error(
        t("check.manualDistanceLimit", { max: FC_MAX_MANUAL_DISTANCES })
      );
      return;
    }
    const label = manualForm.label.trim() || `#${distanceRecords.length + 1}`;
    if (Array.from(label).length > FC_MAX_LABEL_CHARS) {
      toast.error(t("check.manualDistanceLabelTooLong", { max: FC_MAX_LABEL_CHARS }));
      return;
    }
    const notes = manualForm.notes.trim();
    if (Array.from(notes).length > FC_MAX_NOTES_CHARS) {
      toast.error(t("check.manualDistanceNotesTooLong", { max: FC_MAX_NOTES_CHARS }));
      return;
    }
    const record: FcManualDistance = {
      id: generateLocalId("md_"),
      label,
      measured,
      expected,
      unit: effectiveManualUnit,
      notes
    };
    addManualDistance(groupKey, record);
    setManualForm((prev) => ({
      label: "",
      measured: null,
      expected: null,
      unit: prev.unit,
      notes: ""
    }));
    toast.success(t("check.manualDistanceAdded"));
  };

  const copyRefdes = async () => {
    const ok = await copyTextToClipboard(group.refdes.join(", "));
    if (ok) toast.success(t("check.copiedRefdes"));
    else toast.error(t("check.copyFailed"));
  };

  const copyProblemSummary = async () => {
    const summary = buildProblemSummary(group, result, t);
    const ok = await copyTextToClipboard(summary);
    if (ok) toast.success(t("check.copiedSummary"));
    else toast.error(t("check.copyFailed"));
  };

  return (
    <div className="flex flex-col gap-3">
      {!boundSpecId ? (
        <Alert>
          <AlertTitle>{t("check.unboundTitle")}</AlertTitle>
          <AlertDescription>{t("check.unboundDescription")}</AlertDescription>
        </Alert>
      ) : null}
      {specLoadError ? (
        <Alert variant="destructive">
          <AlertDescription>{specLoadError.text}</AlertDescription>
        </Alert>
      ) : null}
      {specLoading ? (
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          <IconPlaceholder
            lucide="Loader2"
            hugeicons="Loading03Icon"
            remixicon="RiLoader4Line"
            className="size-3.5 animate-spin"
          />
          {t("check.specLoading")}
        </div>
      ) : null}
      {boundSpecId && specChanged ? (
        <Alert>
          <AlertTitle>{t("check.specChangedTitle")}</AlertTitle>
          <AlertDescription>{t("check.specChangedDescription")}</AlertDescription>
        </Alert>
      ) : boundSpecId && reportStale ? (
        <Alert>
          <AlertTitle>{t("check.staleTitle")}</AlertTitle>
          <AlertDescription>{t("check.staleDescription")}</AlertDescription>
        </Alert>
      ) : null}
      {boundSpecId && !result && !specLoadError ? (
        <Alert>
          <AlertTitle>{t("check.notRunTitle")}</AlertTitle>
          <AlertDescription>{t("check.notRunDescription")}</AlertDescription>
        </Alert>
      ) : null}
      {showExposedMissingAlert ? (
        <Alert>
          <AlertTitle>{t("check.exposedMissingTitle")}</AlertTitle>
          <AlertDescription>
            {t("check.exposedMissingDescription", {
              pins: exposedPinLabels.join(", ")
            })}
          </AlertDescription>
        </Alert>
      ) : null}
      {result && (result.warnings?.length ?? 0) > 0 ? (
        <section className="flex flex-col gap-1.5">
          <h3 className="text-sm font-medium">{t("check.groupWarningsTitle")}</h3>
          <Alert>
            <AlertDescription>
              <ul className="list-disc space-y-0.5 pl-4 text-xs">
                {result.warnings.map((warning, index) => (
                  <li
                    key={`${index}-${warning.code}-${warning.category}`}
                    className="break-words"
                  >
                    {localizeWarning(warning, t)}
                  </li>
                ))}
              </ul>
            </AlertDescription>
          </Alert>
        </section>
      ) : null}

      <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
        <div
          className={cn(
            "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
            SHADCN_ITEM_RADIUS
          )}
        >
          <span className="text-[11px] text-muted-foreground">
            {t("check.metricPinsLabel")}
          </span>
          <span className="text-sm font-medium">{group.pinCount}</span>
          <span className="text-[11px] text-muted-foreground">
            {t("check.metricPinsSub", {
              total: group.totalPinCount,
              mechanical: group.mechanicalPinCount
            })}
          </span>
          {exposedPinLabels.length > 0 ? (
            <span className="text-[11px] text-muted-foreground">
              {t("check.metricExposedSub", { count: exposedPinLabels.length })}
            </span>
          ) : null}
          {locatingHolePinLabels.length > 0 ? (
            <span className="text-[11px] text-muted-foreground">
              {t("check.metricLocatingSub", {
                count: Math.max(group.locatingHoleCount, locatingHolePinLabels.length)
              })}
            </span>
          ) : null}
        </div>
        <div
          className={cn(
            "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
            SHADCN_ITEM_RADIUS
          )}
        >
          <span className="text-[11px] text-muted-foreground">
            {t("check.metricMountLabel")}
          </span>
          <span className="text-sm font-medium">{group.mountType || "—"}</span>
          <span className="text-[11px] text-muted-foreground">
            {t("check.metricSymbolSub", { symbol: group.symbolType || "—" })}
          </span>
        </div>
        <div
          className={cn(
            "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
            SHADCN_ITEM_RADIUS
          )}
        >
          <span className="text-[11px] text-muted-foreground">
            {t("check.metricLayersLabel")}
          </span>
          <span className="text-sm font-medium">
            {t("check.metricLayersValue", {
              top: group.layerCounts.top,
              bottom: group.layerCounts.bottom
            })}
          </span>
          <span className="truncate text-[11px] text-muted-foreground">
            {group.layers.length > 0 ? group.layers.join(", ") : "—"}
          </span>
        </div>
        <div
          className={cn(
            "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
            SHADCN_ITEM_RADIUS
          )}
        >
          <span className="text-[11px] text-muted-foreground">
            {t("check.metricInstancesLabel")}
          </span>
          <span className="text-sm font-medium">{group.refdes.length}</span>
          <span className="text-[11px] text-muted-foreground">
            {t("check.metricInstancesSub", { count: group.instanceCount })}
          </span>
        </div>
      </div>

      {selectedPin ? (
        <div
          className={cn(
            "flex flex-wrap items-center gap-1.5 border border-border bg-muted/30 p-2 text-xs",
            SHADCN_ITEM_RADIUS
          )}
        >
          <Badge variant="outline" className="font-mono">
            {t("check.selectedPin", {
              label: pinDisplayLabel(selectedPin, selectedPinIdx ?? 0)
            })}
          </Badge>
          {pinEffectiveRole(selectedPin, selectedPinIdx ?? 0, roleOverrides) ===
          "locating_hole" ? (
            <Badge variant="secondary">{t("check.pinLocatingHole")}</Badge>
          ) : null}
          {pinEffectiveRole(selectedPin, selectedPinIdx ?? 0, roleOverrides) ===
          "mechanical" ? (
            <Badge variant="secondary">{t("check.pinMechanical")}</Badge>
          ) : null}
          {pinEffectiveRole(selectedPin, selectedPinIdx ?? 0, roleOverrides) ===
          "exposed" ? (
            <Badge variant="secondary">{t("check.pinExposed")}</Badge>
          ) : null}
          <span className="font-mono text-muted-foreground">
            x {selectedPin.localXMm.toFixed(3)} · y {selectedPin.localYMm.toFixed(3)} mm
          </span>
          <span className="font-mono text-muted-foreground">
            {selectedPin.padstack || "—"} · {selectedPin.padWidthMm.toFixed(3)}×
            {selectedPin.padHeightMm.toFixed(3)} mm · {selectedPin.padShape || "—"}
          </span>
          <span className="font-mono text-muted-foreground">
            {pinHoleText(selectedPin, t)}
          </span>
          <Button
            type="button"
            size="sm"
            variant="ghost"
            onClick={() => {
              onSelectedPinIdxChange(null);
              viewerRef.current?.highlightRect(null);
            }}
          >
            {t("check.clearFocus")}
          </Button>
        </div>
      ) : null}

      {standardRefs && standardRefsHaveContent(standardRefs) ? (
        <section className="flex flex-col gap-1.5">
          <h3 className="text-sm font-medium">{t("check.standardRefsTitle")}</h3>
          <div className="grid gap-2 sm:grid-cols-2">
            {(
              [
                ["datasheet", standardRefs.datasheet],
                ["design_spec", standardRefs.designSpec]
              ] as const
            ).map(([source, reference]) =>
              standardRefHasContent(reference) ? (
                <div
                  key={source}
                  className={cn(
                    "flex flex-col gap-1 border border-border/70 bg-card p-2.5 text-xs",
                    SHADCN_ITEM_RADIUS
                  )}
                >
                  <Badge variant="outline" className="w-fit">
                    {localizeStandardSource(source, t)}
                  </Badge>
                  <span className="break-words text-muted-foreground">
                    {formatStandardRefText(reference)}
                  </span>
                </div>
              ) : null
            )}
          </div>
        </section>
      ) : null}

      <section className="flex flex-col gap-2">
        <div className="flex flex-col gap-1">
          <h3 className="text-sm font-medium">{t("check.comparisonsTitle")}</h3>
          <p className="text-[11px] text-muted-foreground">
            {result
              ? t("check.comparisonsDescription", {
                  spec: boundSpecName || result.specName || "—"
                })
              : t("check.comparisonsEmptyDescription")}
          </p>
        </div>
        {comparisons.length === 0 ? (
          <div
            className={cn(
              "border border-dashed border-border p-3 text-xs text-muted-foreground",
              SHADCN_ITEM_RADIUS
            )}
          >
            {boundSpecId
              ? t("check.comparisonsEmptyBound")
              : t("check.comparisonsEmptyUnbound")}
          </div>
        ) : (
          <ItemGroup className="gap-2">
            {comparisons.map((comparison) => {
              const label = displayComparisonLabel(comparison, t);
              const reason = comparison.reasonCode
                ? localizeReason(comparison.reasonCode, comparison.reasonDetail, t)
                : "";
              const overLimit = formatOverLimit(comparison);
              const sourceLabel =
                comparison.source === "manual"
                  ? t("check.sourceManual")
                  : t("check.sourceAuto");
              const instancesOpen =
                openInstances[comparison.key] ??
                (comparison.status !== "pass" &&
                  comparison.instanceResults.length <= 12);
              return (
                <Item
                  key={comparison.key}
                  variant="outline"
                  className="flex flex-col items-stretch gap-2 p-2.5"
                >
                  <button
                    type="button"
                    className="flex w-full cursor-pointer flex-col gap-1.5 rounded-sm text-left outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50"
                    onClick={() => focusComparison(comparison)}
                  >
                    <span className="flex flex-wrap items-center gap-1.5">
                      <span className="text-sm font-medium">{label}</span>
                      <FcStatusBadge status={comparison.status} t={t} />
                      {comparison.overridden ? (
                        <Badge variant="outline">{t("check.overriddenBadge")}</Badge>
                      ) : null}
                      <Badge variant="secondary">{sourceLabel}</Badge>
                      <Badge variant="outline">
                        {localizeStandardSource(comparison.standardSource, t)}
                      </Badge>
                      {comparison.category ? (
                        <Badge variant="outline">
                          {localizeCategory(comparison.category, t)}
                        </Badge>
                      ) : null}
                      {comparison.datum ? (
                        <Badge variant="secondary">
                          {t("check.datumLabel", {
                            datum: localizeDatum(comparison.datum, t)
                          })}
                        </Badge>
                      ) : null}
                    </span>
                    <span className="grid gap-1 text-xs sm:grid-cols-2">
                      <span className="flex flex-wrap gap-x-1.5">
                        <span className="text-muted-foreground">
                          {t("check.expectedShort")}
                        </span>
                        <span className="font-mono">
                          {comparison.expectedDisplay || "—"}
                        </span>
                      </span>
                      <span className="flex flex-wrap gap-x-1.5">
                        <span className="text-muted-foreground">
                          {t("check.measuredShort")}
                        </span>
                        <span className="font-mono">
                          {comparison.measuredDisplay || comparison.measuredText || "—"}
                        </span>
                      </span>
                      <span className="flex flex-wrap gap-x-1.5">
                        <span className="text-muted-foreground">
                          {t("check.deltaShort")}
                        </span>
                        <span className="font-mono">{formatSignedDelta(comparison)}</span>
                      </span>
                      <span className="flex flex-wrap gap-x-1.5">
                        <span className="text-muted-foreground">
                          {t("check.toleranceShort")}
                        </span>
                        <span className="font-mono">{formatTolerance(comparison)}</span>
                      </span>
                    </span>
                    <span className="flex flex-wrap gap-x-3 gap-y-0.5 text-[11px] text-muted-foreground">
                      {comparison.measuredMedian !== null ? (
                        <span className="font-mono">
                          {t("check.medianShort", {
                            value: formatUnitValue(
                              comparison.measuredMedian,
                              comparison.unit
                            )
                          })}
                        </span>
                      ) : null}
                      {comparison.measuredDominant !== null ? (
                        <span className="font-mono">
                          {t("check.dominantShort", {
                            value: formatUnitValue(
                              comparison.measuredDominant,
                              comparison.unit
                            )
                          })}
                        </span>
                      ) : null}
                      {comparison.worstLabel.trim() ? (
                        <span className="font-mono">
                          {t("check.worstPinShort", {
                            label: comparison.worstLabel.trim()
                          })}
                        </span>
                      ) : null}
                      {overLimit ? (
                        <span className="font-mono text-destructive">
                          {t("check.overLimitShort", { value: overLimit })}
                        </span>
                      ) : null}
                    </span>
                    {reason ? (
                      <span className="text-[11px] text-muted-foreground">{reason}</span>
                    ) : null}
                    {comparison.overridden ? (
                      <span className="text-[11px] text-muted-foreground">
                        {t("check.overrideSummary", {
                          auto: t(`status.${comparison.autoStatus}`),
                          manual: t(`status.${comparison.overridden.status}`),
                          reason: comparison.overridden.reason
                        })}
                      </span>
                    ) : null}
                  </button>
                  {comparison.instanceResults.length > 0 ? (
                    <Collapsible
                      open={instancesOpen}
                      onOpenChange={(open) =>
                        setOpenInstances((prev) => ({
                          ...prev,
                          [comparison.key]: open
                        }))
                      }
                    >
                      <CollapsibleTrigger asChild>
                        <Button
                          type="button"
                          size="xs"
                          variant="ghost"
                          className="w-fit"
                        >
                          <IconPlaceholder
                            lucide="ChevronDown"
                            hugeicons="ArrowDown01Icon"
                            remixicon="RiArrowDownSLine"
                          />
                          {instancesOpen
                            ? t("check.instanceResultsHide")
                            : t("check.instanceResultsShow", {
                                count: comparison.instanceResults.length
                              })}
                        </Button>
                      </CollapsibleTrigger>
                      <CollapsibleContent className="mt-1.5">
                        <div
                          className={cn(
                            "flex flex-col divide-y divide-border border border-border/70 bg-muted/20 text-[11px]",
                            SHADCN_ITEM_RADIUS
                          )}
                        >
                          {comparison.instanceResults.map((item, index) => {
                            const itemReason = item.reasonCode
                              ? localizeReason(
                                  item.reasonCode,
                                  item.reasonDetail,
                                  t
                                )
                              : "";
                            const hasExpectedPoint =
                              (item.expectedX !== null &&
                                item.expectedX !== undefined) ||
                              (item.expectedY !== null &&
                                item.expectedY !== undefined);
                            const hasRelative =
                              (comparison.kind === "point" ||
                                comparison.category === "origin") &&
                              ((item.measuredX !== null &&
                                item.measuredX !== undefined) ||
                                (item.measuredY !== null &&
                                  item.measuredY !== undefined));
                            const hasLocal =
                              (item.localX !== undefined &&
                                item.localX !== null) ||
                              (item.localY !== undefined &&
                                item.localY !== null);
                            return (
                              <div
                                key={`${item.label}-${item.layer}-${index}`}
                                className="flex flex-col gap-0.5 p-2"
                              >
                                <div className="flex flex-wrap items-center gap-1.5">
                                  <Badge variant="outline" className="font-mono">
                                    {item.label || "—"}
                                  </Badge>
                                  {item.layer ? (
                                    <span className="font-mono text-muted-foreground">
                                      {item.layer}
                                    </span>
                                  ) : null}
                                  <FcStatusBadge status={item.status} t={t} />
                                  {item.overLimit !== null &&
                                  item.overLimit > 0 ? (
                                    <span className="font-mono text-destructive">
                                      {t("check.overLimitShort", {
                                        value: formatUnitValue(
                                          item.overLimit,
                                          comparison.unit
                                        )
                                      })}
                                    </span>
                                  ) : null}
                                </div>
                                <div className="flex flex-wrap gap-x-3 gap-y-0.5 font-mono text-muted-foreground">
                                  {item.expectedText ? (
                                    <span>
                                      {t("check.expectedShort")} {item.expectedText}
                                    </span>
                                  ) : null}
                                  {item.measuredText ? (
                                    <span>
                                      {t("check.measuredShort")} {item.measuredText}
                                    </span>
                                  ) : null}
                                  {hasExpectedPoint ? (
                                    <span>
                                      {t("check.pointTargetShort", {
                                        x: formatCoordinate(
                                          item.expectedX,
                                          comparison.unit
                                        ),
                                        y: formatCoordinate(
                                          item.expectedY,
                                          comparison.unit
                                        )
                                      })}
                                    </span>
                                  ) : null}
                                  {hasRelative ? (
                                    <span>
                                      {t("check.relativeCoordShort", {
                                        x: formatCoordinate(
                                          item.measuredX,
                                          comparison.unit
                                        ),
                                        y: formatCoordinate(
                                          item.measuredY,
                                          comparison.unit
                                        )
                                      })}
                                    </span>
                                  ) : null}
                                  {hasLocal ? (
                                    <span>
                                      {t("check.localCoordShort", {
                                        x: formatCoordinate(
                                          item.localX,
                                          comparison.unit
                                        ),
                                        y: formatCoordinate(
                                          item.localY,
                                          comparison.unit
                                        )
                                      })}
                                    </span>
                                  ) : null}
                                  {item.delta !== null ? (
                                    <span>
                                      {t("check.deltaShort")}{" "}
                                      {formatSignedDelta({
                                        ...comparison,
                                        delta: item.delta,
                                        kind: "number"
                                      })}
                                    </span>
                                  ) : null}
                                </div>
                                {itemReason ? (
                                  <span className="text-muted-foreground">
                                    {itemReason}
                                  </span>
                                ) : null}
                              </div>
                            );
                          })}
                        </div>
                      </CollapsibleContent>
                    </Collapsible>
                  ) : null}
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => openOverrideDialog(comparison)}
                    >
                      <IconPlaceholder
                        lucide="Pencil"
                        hugeicons="Edit02Icon"
                        remixicon="RiEditLine"
                      />
                      {comparison.overridden
                        ? t("check.editOverride")
                        : t("check.overrideAction")}
                    </Button>
                  </div>
                </Item>
              );
            })}
          </ItemGroup>
        )}
      </section>

      {customParams.length > 0 && boundTemplate ? (
        <section className="flex flex-col gap-2">
          <div className="flex flex-col gap-1">
            <h3 className="text-sm font-medium">{t("check.customValuesTitle")}</h3>
            <p className="text-[11px] text-muted-foreground">
              {t("check.customValuesDescription", { unit: boundTemplate.unit })}
            </p>
          </div>
          <div className="grid gap-3 sm:grid-cols-2">
            {customParams.map((parameter) => {
              const comparison = comparisons.find(
                (item) => item.key === parameter.key
              );
              const value = manualGroupValues[parameter.key] ?? null;
              return (
                <Field key={parameter.key}>
                  <FieldLabel
                    htmlFor={`fc-manual-${parameter.key}`}
                    className="flex flex-wrap items-center gap-1.5"
                  >
                    <span>{displayParameterLabel(parameter, t)}</span>
                    <Badge variant="outline" className="font-mono">
                      {parameter.key}
                    </Badge>
                    {comparison ? (
                      <FcStatusBadge status={comparison.status} t={t} />
                    ) : null}
                  </FieldLabel>
                  <FcNumberInput
                    id={`fc-manual-${parameter.key}`}
                    value={value}
                    placeholder={t("check.customValuePlaceholder", {
                      unit: boundTemplate.unit
                    })}
                    onChange={(next) =>
                      setManualValue(groupKey, parameter.key, next)
                    }
                  />
                  <FieldDescription>
                    {parameter.notes.trim() ||
                      t("check.customValueHint", { unit: boundTemplate.unit })}
                  </FieldDescription>
                </Field>
              );
            })}
          </div>
        </section>
      ) : null}

      <section className="flex flex-col gap-2">
        <div className="flex flex-col gap-1">
          <h3 className="text-sm font-medium">{t("check.manualDistancesTitle")}</h3>
          <p className="text-[11px] text-muted-foreground">
            {t("check.manualDistancesDescription", {
              count: distanceRecords.length,
              max: FC_MAX_MANUAL_DISTANCES
            })}
          </p>
        </div>
        {distanceRecords.length > 0 ? (
          <ItemGroup className="gap-1.5">
            {distanceRecords.map((record) => (
              <Item
                key={record.id}
                variant="outline"
                className="flex flex-col items-stretch gap-1.5"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                    <ItemTitle className="truncate">{record.label}</ItemTitle>
                    <Badge variant="secondary">{record.unit}</Badge>
                  </div>
                  <Button
                    type="button"
                    size="icon-sm"
                    variant="ghost"
                    className="text-destructive hover:text-destructive"
                    title={t("check.manualDistanceRemove")}
                    aria-label={t("check.manualDistanceRemove")}
                    onClick={() => removeManualDistance(groupKey, record.id)}
                  >
                    <IconPlaceholder
                      lucide="Trash2"
                      hugeicons="Delete02Icon"
                      remixicon="RiDeleteBinLine"
                    />
                  </Button>
                </div>
                <div className="grid gap-1 text-xs sm:grid-cols-2">
                  <div className="flex flex-wrap gap-x-1.5">
                    <span className="text-muted-foreground">
                      {t("check.manualMeasured")}
                    </span>
                    <span className="font-mono">
                      {formatUnitValue(record.measured, record.unit)}
                    </span>
                  </div>
                  <div className="flex flex-wrap gap-x-1.5">
                    <span className="text-muted-foreground">
                      {t("check.manualExpected")}
                    </span>
                    <span className="font-mono">
                      {formatUnitValue(record.expected, record.unit)}
                    </span>
                  </div>
                </div>
                {record.notes.trim() ? (
                  <ItemDescription className="break-words">
                    {record.notes}
                  </ItemDescription>
                ) : null}
              </Item>
            ))}
          </ItemGroup>
        ) : null}
        <div
          className={cn(
            "flex flex-col gap-2.5 border border-border/70 bg-muted/20 p-3",
            SHADCN_ITEM_RADIUS
          )}
        >
          <div className="grid gap-3 sm:grid-cols-2">
            <Field>
              <FieldLabel htmlFor="fc-md-label">
                {t("check.manualDistanceLabel")}
              </FieldLabel>
              <Input
                id="fc-md-label"
                value={manualForm.label}
                maxLength={FC_MAX_LABEL_CHARS}
                placeholder={t("check.manualDistanceLabelPlaceholder")}
                onChange={(event) =>
                  setManualForm((prev) => ({ ...prev, label: event.target.value }))
                }
              />
            </Field>
            <Field>
              <FieldLabel>{t("check.manualDistanceUnit")}</FieldLabel>
              <Select
                value={effectiveManualUnit}
                onValueChange={(value) =>
                  setManualForm((prev) => ({
                    ...prev,
                    unit: value === "mil" ? "mil" : "mm"
                  }))
                }
              >
                <SelectTrigger className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent position="popper">
                  <SelectItem value="mm">mm</SelectItem>
                  <SelectItem value="mil">mil</SelectItem>
                </SelectContent>
              </Select>
            </Field>
            <Field>
              <FieldLabel htmlFor="fc-md-measured">
                {t("check.manualMeasured")}
              </FieldLabel>
              <FcNumberInput
                id="fc-md-measured"
                value={manualForm.measured}
                placeholder={t("check.manualDistanceValuePlaceholder")}
                onChange={(value) =>
                  setManualForm((prev) => ({ ...prev, measured: value }))
                }
              />
            </Field>
            <Field>
              <FieldLabel htmlFor="fc-md-expected">
                {t("check.manualExpected")}
              </FieldLabel>
              <FcNumberInput
                id="fc-md-expected"
                value={manualForm.expected}
                placeholder={t("check.manualDistanceValuePlaceholder")}
                onChange={(value) =>
                  setManualForm((prev) => ({ ...prev, expected: value }))
                }
              />
            </Field>
          </div>
          <Field>
            <FieldLabel htmlFor="fc-md-notes">{t("check.manualDistanceNotes")}</FieldLabel>
            <Input
              id="fc-md-notes"
              value={manualForm.notes}
              maxLength={FC_MAX_NOTES_CHARS}
              placeholder={t("check.manualDistanceNotesPlaceholder")}
              onChange={(event) =>
                setManualForm((prev) => ({ ...prev, notes: event.target.value }))
              }
            />
          </Field>
          <p className="text-[11px] text-muted-foreground">
            {t("check.manualDistanceHint")}
          </p>
          <div className="flex flex-wrap items-center gap-1.5">
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={distanceRecords.length >= FC_MAX_MANUAL_DISTANCES}
              onClick={addDistance}
            >
              <IconPlaceholder
                lucide="Plus"
                hugeicons="PlusSignIcon"
                remixicon="RiAddLine"
              />
              {t("check.manualDistanceAdd")}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() =>
                setManualForm((prev) => ({
                  ...EMPTY_MANUAL_FORM,
                  unit: prev.unit
                }))
              }
            >
              {t("check.manualDistanceReset")}
            </Button>
          </div>
        </div>
      </section>

      <section className="flex flex-col gap-2">
        <h3 className="text-sm font-medium">{t("check.diagnosticsTitle")}</h3>
        {diagnosticsList.length > 0 ? (
          <Alert>
            <AlertDescription>
              <ul className="list-disc space-y-0.5 pl-4 text-xs">
                {diagnosticsList.map((item, index) => (
                  <li key={`${index}-${item}`} className="break-words">
                    {item}
                  </li>
                ))}
              </ul>
            </AlertDescription>
          </Alert>
        ) : (
          <p className="text-xs text-muted-foreground">{t("check.diagnosticsEmpty")}</p>
        )}
      </section>

      <Collapsible open={padsOpen} onOpenChange={setPadsOpen}>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-col gap-0.5">
            <h3 className="text-sm font-medium">{t("check.padsTitle")}</h3>
            <p className="text-[11px] text-muted-foreground">
              {t("check.padsDescription", { count: group.pins.length })}
            </p>
          </div>
          <CollapsibleTrigger asChild>
            <Button type="button" size="sm" variant="outline">
              <IconPlaceholder
                lucide="TableProperties"
                hugeicons="Table01Icon"
                remixicon="RiTableView"
              />
              {padsOpen ? t("check.padsCollapse") : t("check.padsExpand")}
            </Button>
          </CollapsibleTrigger>
        </div>
        <CollapsibleContent className="mt-2">
          <div className={cn("border border-border bg-card", SHADCN_ITEM_RADIUS)}>
            <ScrollArea
              viewportClassName="max-h-[300px] [&>div]:!block"
              className="min-h-0"
            >
              <div className="flex flex-col divide-y divide-border p-1">
                {group.pins.map((pin, index) => {
                  const active = selectedPinIdx === index;
                  return (
                    <button
                      key={`${pin.number}-${pin.padstack}-${index}`}
                      type="button"
                      onClick={() => selectPin(index)}
                      className={cn(
                        "flex w-full cursor-pointer flex-col items-start gap-0.5 rounded-sm px-2 py-1.5 text-left text-xs hover:bg-muted/60 focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-ring/50",
                        active && "bg-muted"
                      )}
                    >
                      <span className="flex flex-wrap items-center gap-1.5">
                        <Badge variant="outline" className="font-mono">
                          {pinDisplayLabel(pin, index)}
                        </Badge>
                        <span className="break-all font-mono text-muted-foreground">
                          {pin.padstack || "—"}
                        </span>
                        {pinEffectiveRole(pin, index, roleOverrides) ===
                        "locating_hole" ? (
                          <Badge variant="secondary">
                            {t("check.pinLocatingHole")}
                          </Badge>
                        ) : null}
                        {pinEffectiveRole(pin, index, roleOverrides) ===
                        "mechanical" ? (
                          <Badge variant="secondary">{t("check.pinMechanical")}</Badge>
                        ) : null}
                        {pinEffectiveRole(pin, index, roleOverrides) ===
                        "exposed" ? (
                          <Badge variant="secondary">{t("check.pinExposed")}</Badge>
                        ) : null}
                        {!pin.padValid ? (
                          <Badge variant="destructive">{t("check.pinInvalid")}</Badge>
                        ) : null}
                      </span>
                      <span className="break-all font-mono text-[11px] text-muted-foreground">
                        {t("check.pinCoord", {
                          x: pin.localXMm.toFixed(3),
                          y: pin.localYMm.toFixed(3)
                        })}{" "}
                        · {pin.padWidthMm.toFixed(3)} × {pin.padHeightMm.toFixed(3)} mm ·{" "}
                        {pin.padShape || "—"} · {pinHoleText(pin, t)}
                      </span>
                    </button>
                  );
                })}
              </div>
            </ScrollArea>
          </div>
        </CollapsibleContent>
      </Collapsible>

      <section className="flex flex-col gap-2">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div className="flex flex-col gap-0.5">
            <h3 className="text-sm font-medium">{t("check.refdesTitle")}</h3>
            <p className="text-[11px] text-muted-foreground">
              {t("check.refdesDescription", {
                count: group.refdes.length,
                top: group.layerCounts.top,
                bottom: group.layerCounts.bottom
              })}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void copyRefdes()}
            >
              <IconPlaceholder
                lucide="Copy"
                hugeicons="Copy01Icon"
                remixicon="RiFileCopyLine"
              />
              {t("check.copyRefdes")}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => void copyProblemSummary()}
            >
              <IconPlaceholder
                lucide="Copy"
                hugeicons="Copy01Icon"
                remixicon="RiFileCopyLine"
              />
              {t("check.copySummary")}
            </Button>
          </div>
        </div>
        <div className={cn("border border-border bg-card", SHADCN_ITEM_RADIUS)}>
          <ScrollArea
            viewportClassName="max-h-[168px] [&>div]:!block"
            className="min-h-0"
          >
            <div className="flex flex-wrap gap-1.5 p-1.5">
              {group.refdes.map((refdes) => {
                const selected = selectedRefdes === refdes;
                return (
                  <Button
                    key={refdes}
                    type="button"
                    size="sm"
                    variant={selected ? "default" : "outline"}
                    className="font-mono"
                    aria-pressed={selected}
                    onClick={() => toggleRefdes(refdes)}
                  >
                    {refdes}
                  </Button>
                );
              })}
            </div>
          </ScrollArea>
        </div>
        {selectedInstance ? (
          <div
            className={cn(
              "flex flex-col gap-1.5 border border-border bg-muted/30 p-2.5 text-xs",
              SHADCN_ITEM_RADIUS
            )}
          >
            <div className="flex flex-wrap items-center gap-1.5">
              <Badge variant="outline" className="font-mono">
                {selectedInstance.refdes}
              </Badge>
              <span className="font-mono text-muted-foreground">
                {selectedInstance.layer || "—"}
              </span>
              {selectedInstance.mirrored ? (
                <Badge variant="secondary">{t("check.instanceMirrored")}</Badge>
              ) : null}
            </div>
            <div className="grid gap-1 sm:grid-cols-3">
              <span className="font-mono text-muted-foreground">
                x {selectedInstance.xMm.toFixed(3)} mm
              </span>
              <span className="font-mono text-muted-foreground">
                y {selectedInstance.yMm.toFixed(3)} mm
              </span>
              <span className="font-mono text-muted-foreground">
                {t("check.instanceRotation", {
                  rotation: selectedInstance.rotationDeg.toFixed(1)
                })}
              </span>
            </div>
          </div>
        ) : (
          <p className="text-[11px] text-muted-foreground">
            {t("check.refdesSelectHint")}
          </p>
        )}
        {group.libraryPath.trim() ? (
          <p className="break-all text-[11px] text-muted-foreground">
            {t("check.libraryPath", { path: group.libraryPath })}
          </p>
        ) : null}
      </section>

      <Dialog
        open={overrideTarget !== null}
        onOpenChange={(open) => {
          if (!open) closeOverrideDialog();
        }}
      >
        {overrideTarget ? (
          <DialogContent className="w-[calc(100vw-2rem)] max-w-md">
            <DialogHeader>
              <DialogTitle>{t("check.overrideDialogTitle")}</DialogTitle>
              <DialogDescription>
                {t("check.overrideDialogDescription", {
                  label: overrideTarget.label,
                  auto: t(`status.${overrideTarget.autoStatus}`)
                })}
              </DialogDescription>
            </DialogHeader>
            <div className="flex flex-col gap-3">
              <Field>
                <FieldLabel>{t("check.overrideStatusLabel")}</FieldLabel>
                <Select
                  value={overrideStatus}
                  onValueChange={(value) => {
                    if (isOverrideStatus(value)) setOverrideStatus(value);
                  }}
                >
                  <SelectTrigger className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent position="popper">
                    {OVERRIDE_STATUSES.map((status) => (
                      <SelectItem key={status} value={status}>
                        {t(`status.${status}`)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
              <Field>
                <FieldLabel htmlFor="fc-override-reason">
                  {t("check.overrideReasonLabel")} *
                </FieldLabel>
                <Textarea
                  id="fc-override-reason"
                  value={overrideReason}
                  maxLength={FC_MAX_NOTES_CHARS}
                  className="min-h-[88px]"
                  placeholder={t("check.overrideReasonPlaceholder")}
                  onChange={(event) => setOverrideReason(event.target.value)}
                />
                <FieldDescription
                  className={
                    overrideReasonChars > FC_MAX_NOTES_CHARS
                      ? "text-destructive"
                      : undefined
                  }
                >
                  {t("check.overrideReasonHint", {
                    count: overrideReasonChars,
                    max: FC_MAX_NOTES_CHARS
                  })}
                </FieldDescription>
              </Field>
            </div>
            <DialogFooter className="flex-wrap">
              {existingOverride ? (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  className="text-destructive hover:text-destructive"
                  onClick={clearOverride}
                >
                  {t("check.overrideClear")}
                </Button>
              ) : null}
              <DialogClose asChild>
                <Button type="button" size="sm" variant="outline">
                  {t("check.overrideCancel")}
                </Button>
              </DialogClose>
              <Button
                type="button"
                size="sm"
                disabled={!overrideReasonValid}
                onClick={saveOverride}
              >
                {t("check.overrideSave")}
              </Button>
            </DialogFooter>
          </DialogContent>
        ) : null}
      </Dialog>
    </div>
  );
}
