import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle
} from "@/components/ui/dialog";
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet
} from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemMedia,
  ItemTitle
} from "@/components/ui/item";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from "@/components/ui/select";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import { SHADCN_PANEL_RADIUS } from "@/features/boomflow/constants";
import type {
  CisCheckItem,
  CisClassificationRow,
  CisColumnMeta,
  CisEntryDraft,
  CisGateConfirmCommitResponse,
  CisGateRequiredConfirmation,
  CisGateRunValidationPayload,
  CisParseModelsResponse,
  CisProfileInfo,
  CisRowIssue,
  CisValidationReport,
  FcTemplateSummary
} from "@/features/boomflow/types";
import { formatResolvedError, resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

import {
  EntryField,
  isEntryWritableColumn
} from "./entry-fields";

interface CisGateEntryDialogProps {
  profile: CisProfileInfo;
  classification: CisClassificationRow;
  table: string;
  onOpenChange: (open: boolean) => void;
  onCommitted: () => void;
}

type GateStep = "1" | "2" | "3" | "4";
type SourceType = "lcsc" | "manual";

const ARCHIVE_EXCEPTION_KEY = "evidence.datasheet_archive";

function statusLabelKey(status: string): string {
  switch (status) {
    case "pass":
      return "gate.statusPass";
    case "fail":
      return "gate.statusFail";
    case "review":
      return "gate.statusReview";
    case "unable":
      return "gate.statusUnable";
    case "not_checked":
      return "gate.statusNotChecked";
    case "not_applicable":
      return "gate.statusNotApplicable";
    default:
      return "gate.statusNotChecked";
  }
}

function statusBadgeVariant(
  status: string
): "default" | "secondary" | "outline" | "destructive" {
  if (status === "pass") return "secondary";
  if (status === "fail") return "destructive";
  if (status === "review" || status === "unable") return "outline";
  return "outline";
}

function draftStatusLabelKey(status: string): string {
  switch (status) {
    case "draft":
      return "gate.draftStatusDraft";
    case "source_fetching":
      return "gate.draftStatusFetching";
    case "candidate_prepared":
      return "gate.draftStatusPrepared";
    case "validating":
      return "gate.draftStatusValidating";
    case "blocked":
      return "gate.draftStatusBlocked";
    case "ready":
      return "gate.draftStatusReady";
    case "human_review":
      return "gate.draftStatusHumanReview";
    case "confirmed":
      return "gate.draftStatusConfirmed";
    case "committing":
      return "gate.draftStatusCommitting";
    case "inserted":
      return "gate.draftStatusInserted";
    case "committed_promotion_failed":
      return "gate.draftStatusPromotionFailed";
    default:
      return "gate.draftStatusDraft";
  }
}

function draftStatusVariant(
  status: string
): "default" | "secondary" | "outline" | "destructive" {
  if (status === "inserted") return "secondary";
  if (status === "ready") return "default";
  if (status === "blocked" || status === "committed_promotion_failed") {
    return "destructive";
  }
  return "outline";
}

function allReportChecks(report: CisValidationReport): CisCheckItem[] {
  return [
    ...report.schemaChecks,
    ...report.parameterChecks,
    ...report.footprintChecks,
    ...report.crossSourceChecks
  ];
}

function duplicateCount(draft: CisEntryDraft): number {
  const info = draft.duplicates;
  return (
    info.mpnMatches.length +
    info.pairMatches.length +
    info.materialCodeMatches.length +
    info.schematicPartMatches.length +
    info.batchDuplicateFields.length
  );
}

function GeometryPreview({
  report
}: {
  report: CisValidationReport;
}) {
  const { t } = useTranslation("cis-db");
  const [hiddenLayers, setHiddenLayers] = useState<Record<string, boolean>>({});
  const [showPads, setShowPads] = useState(true);
  const preview = report.geometryPreview;
  if (!preview) {
    return (
      <FieldDescription>{t("gate.geometryEmpty")}</FieldDescription>
    );
  }
  const layerNames = Array.from(
    new Set(preview.packageGeometry.map((object) => object.layer))
  ).sort();
  const visibleObjects = preview.packageGeometry.filter(
    (object) => !hiddenLayers[object.layer]
  );
  const pads = preview.pads.filter(
    (pad) => Number.isFinite(pad.xMm) && Number.isFinite(pad.yMm)
  );
  const xs: number[] = [];
  const ys: number[] = [];
  if (showPads) {
    for (const pad of pads) {
      const halfW = Math.max(pad.padWidthMm, 0.1) / 2;
      const halfH = Math.max(pad.padHeightMm, 0.1) / 2;
      xs.push(pad.xMm - halfW, pad.xMm + halfW);
      ys.push(-pad.yMm - halfH, -pad.yMm + halfH);
    }
  }
  for (const object of visibleObjects) {
    xs.push(object.bbox.minXMm, object.bbox.maxXMm);
    ys.push(-object.bbox.minYMm, -object.bbox.maxYMm);
  }
  const minX = xs.length > 0 ? Math.min(...xs) : -5;
  const maxX = xs.length > 0 ? Math.max(...xs) : 5;
  const minY = ys.length > 0 ? Math.min(...ys) : -5;
  const maxY = ys.length > 0 ? Math.max(...ys) : 5;
  const spanX = Math.max(maxX - minX, 1);
  const spanY = Math.max(maxY - minY, 1);
  const padMargin = Math.max(spanX, spanY) * 0.08;
  const viewBox = [
    minX - padMargin,
    minY - padMargin,
    spanX + padMargin * 2,
    spanY + padMargin * 2
  ].join(" ");
  const strokeWidth = Math.max(spanX, spanY) * 0.006;

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center gap-1.5">
        <Badge variant="secondary">
          {t("gate.geometrySummary", {
            pads: preview.pads.length,
            pins: preview.pinCount,
            mount: preview.mountType || "-"
          })}
        </Badge>
        <Badge variant="outline">
          {t("gate.geometry3d")}:{" "}
          {preview.model3d.available && preview.model3d.present
            ? t("gate.geometry3dPresent")
            : t("gate.geometry3dAbsent")}
        </Badge>
        <span className="font-mono text-xs text-muted-foreground">
          {preview.footprintName}
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-3">
        <label className="flex cursor-pointer items-center gap-1.5 text-xs">
          <Checkbox
            checked={showPads}
            onCheckedChange={(checked) => setShowPads(checked === true)}
          />
          <span>{t("gate.geometryLayerPads")}</span>
        </label>
        {layerNames.map((layer) => (
          <label
            key={layer}
            className="flex cursor-pointer items-center gap-1.5 text-xs"
          >
            <Checkbox
              checked={!hiddenLayers[layer]}
              onCheckedChange={(checked) =>
                setHiddenLayers((prev) => ({
                  ...prev,
                  [layer]: checked !== true
                }))
              }
            />
            <span className="break-all font-mono text-[11px]">
              {layer.replace(/^PACKAGE GEOMETRY\//, "")}
            </span>
          </label>
        ))}
      </div>
      <div
        className={cn(
          "w-full max-w-md border border-border bg-muted/30 p-2",
          SHADCN_PANEL_RADIUS
        )}
      >
        <svg
          viewBox={viewBox}
          className="h-auto w-full"
          role="img"
          aria-label={t("gate.geometryTitle")}
        >
          <line
            x1={minX - padMargin}
            y1={0}
            x2={maxX + padMargin}
            y2={0}
            className="stroke-muted-foreground/30"
            strokeWidth={strokeWidth}
          />
          <line
            x1={0}
            y1={minY - padMargin}
            x2={0}
            y2={maxY + padMargin}
            className="stroke-muted-foreground/30"
            strokeWidth={strokeWidth}
          />
          {visibleObjects.map((object) =>
            object.segments.slice(0, 120).map((segment, index) => {
              if (segment.isCircle && segment.centerXMm !== null && segment.centerYMm !== null && segment.radiusMm !== null) {
                return (
                  <circle
                    key={`${object.id}-${index}`}
                    cx={segment.centerXMm}
                    cy={-segment.centerYMm}
                    r={segment.radiusMm}
                    fill="none"
                    className="stroke-muted-foreground"
                    strokeWidth={Math.max(segment.widthMm, strokeWidth)}
                  />
                );
              }
              return (
                <line
                  key={`${object.id}-${index}`}
                  x1={segment.x1Mm}
                  y1={-segment.y1Mm}
                  x2={segment.x2Mm}
                  y2={-segment.y2Mm}
                  className="stroke-muted-foreground"
                  strokeWidth={Math.max(segment.widthMm, strokeWidth)}
                />
              );
            })
          )}
          {showPads
            ? pads.map((pad, index) => {
                const width = Math.max(pad.padWidthMm, 0.05);
                const height = Math.max(pad.padHeightMm, 0.05);
                const cx = pad.xMm;
                const cy = -pad.yMm;
                if (pad.padFigure.toUpperCase().includes("CIRCLE")) {
                  return (
                    <circle
                      key={`${pad.number}-${index}`}
                      cx={cx}
                      cy={cy}
                      r={Math.max(width, height) / 2}
                      className="fill-primary/60 stroke-primary"
                      strokeWidth={Math.max(spanX, spanY) * 0.008}
                    />
                  );
                }
                return (
                  <rect
                    key={`${pad.number}-${index}`}
                    x={cx - width / 2}
                    y={cy - height / 2}
                    width={width}
                    height={height}
                    className="fill-primary/60 stroke-primary"
                    strokeWidth={Math.max(spanX, spanY) * 0.008}
                  />
                );
              })
            : null}
        </svg>
      </div>
      <FieldDescription>{report.templateName ?? t("gate.templateNone")}</FieldDescription>
    </div>
  );
}

function CheckItemRow({
  item,
  report
}: {
  item: CisCheckItem;
  report: CisValidationReport;
}) {
  const { t } = useTranslation("cis-db");
  return (
    <Item variant="outline" size="sm" className="items-start">
      <ItemContent className="min-w-0 gap-1">
        <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5">
          <Badge variant={statusBadgeVariant(item.status)}>
            {t(statusLabelKey(item.status))}
          </Badge>
          <Badge
            variant={item.criticality === "critical" ? "destructive" : "outline"}
          >
            {item.criticality === "critical"
              ? t("gate.checkCritical")
              : t("gate.checkNonCritical")}
          </Badge>
          {item.required ? (
            <Badge variant="outline">{t("gate.checkRequired")}</Badge>
          ) : null}
          <span className="break-all font-medium">{item.label}</span>
          <span className="break-all font-mono text-[11px] text-muted-foreground">
            {item.key}
          </span>
        </ItemTitle>
        <ItemDescription className="line-clamp-none flex flex-col gap-0.5 text-xs">
          {item.expected !== null || item.actual !== null ? (
            <span className="break-words">
              {t("gate.checkExpectedActual", {
                expected: item.expected ?? "-",
                actual: item.actual ?? "-"
              })}
              {item.tolerance !== null
                ? ` ±${item.tolerance}${item.unit ? ` ${item.unit}` : ""}`
                : item.unit
                  ? ` ${item.unit}`
                  : ""}
            </span>
          ) : null}
          <span className="break-words">
            {t("gate.checkSourceMeta", {
              group: item.group,
              source: item.source,
              object: item.object
            })}
          </span>
          {item.message ? (
            <span className="break-words text-foreground">{item.message}</span>
          ) : null}
          {item.reasonCode ? (
            <span className="break-all font-mono text-[11px] text-muted-foreground">
              {item.reasonCode}
              {item.reasonDetail ? ` · ${item.reasonDetail}` : ""}
            </span>
          ) : null}
          {item.evidence ? (
            <span className="break-all font-mono text-[11px] text-muted-foreground">
              {t("gate.checkEvidence", { value: item.evidence })}
            </span>
          ) : null}
          {report.templateName &&
          item.templateParameterKey ? (
            <span className="break-all text-[11px] text-muted-foreground">
              {t("gate.checkTemplateMeta", {
                template: report.templateName,
                key: item.templateParameterKey
              })}
            </span>
          ) : null}
        </ItemDescription>
      </ItemContent>
    </Item>
  );
}

export function CisGateEntryDialog({
  profile,
  classification,
  table,
  onOpenChange,
  onCommitted
}: CisGateEntryDialogProps) {
  const { t } = useTranslation("cis-db");

  const [columns, setColumns] = useState<CisColumnMeta[]>([]);
  const [columnsLoading, setColumnsLoading] = useState(true);
  const [columnsError, setColumnsError] = useState<string | null>(null);

  const [step, setStep] = useState<GateStep>("1");
  const [sourceType, setSourceType] = useState<SourceType>("lcsc");
  const [lcscCode, setLcscCode] = useState("");
  const [modelText, setModelText] = useState("");
  const [parsed, setParsed] = useState<CisParseModelsResponse | null>(null);
  const [parsing, setParsing] = useState(false);
  const [parseError, setParseError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [batchId, setBatchId] = useState<string | null>(null);
  const [drafts, setDrafts] = useState<CisEntryDraft[]>([]);
  const [selectedDraftId, setSelectedDraftId] = useState<string | null>(null);
  const [reports, setReports] = useState<Record<string, CisValidationReport>>({});
  const [actionBusy, setActionBusy] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [templates, setTemplates] = useState<FcTemplateSummary[]>([]);

  const [fieldDrafts, setFieldDrafts] = useState<Record<string, string | null>>({});
  const [manualDatasheetPath, setManualDatasheetPath] = useState("");
  const [preferredFootprintName, setPreferredFootprintName] = useState("");
  const [confirmReasons, setConfirmReasons] = useState<Record<string, string>>({});
  const [checkFilter, setCheckFilter] = useState("all");
  const [sourceFilter, setSourceFilter] = useState("all");
  const [groupFilter, setGroupFilter] = useState("all");
  const [categoryFilter, setCategoryFilter] = useState("all");
  const [commitResult, setCommitResult] = useState<CisGateConfirmCommitResponse | null>(
    null
  );

  const selectedDraft = useMemo(() => {
    if (drafts.length === 0) return null;
    return (
      drafts.find((draft) => draft.draftId === selectedDraftId) ?? drafts[0]
    );
  }, [drafts, selectedDraftId]);
  const selectedReport = selectedDraft?.validationReportId
    ? reports[selectedDraft.validationReportId] ??
      reports[selectedDraft.draftId] ??
      null
    : null;

  useEffect(() => {
    let cancelled = false;
    setColumnsLoading(true);
    setColumnsError(null);
    boomflowApi
      .cisDbListTableColumns({ profileId: profile.id, table })
      .then((response) => {
        if (cancelled) return;
        setColumns(response.columns);
      })
      .catch((error) => {
        if (cancelled) return;
        setColumnsError(
          formatResolvedError(resolveError(error, "CIS_DB_COLUMNS_FAILED"))
        );
      })
      .finally(() => {
        if (!cancelled) setColumnsLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [profile.id, table]);

  useEffect(() => {
    let cancelled = false;
    boomflowApi
      .fcListTemplates()
      .then((list) => {
        if (!cancelled) setTemplates(Array.isArray(list) ? list : []);
      })
      .catch(() => {
        if (!cancelled) setTemplates([]);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  useEffect(() => {
    if (!selectedDraft) return;
    setFieldDrafts({ ...(selectedDraft.fields ?? {}) });
    setManualDatasheetPath(selectedDraft.input.manualDatasheetPath ?? "");
    setPreferredFootprintName(
      selectedDraft.input.preferredFootprintName ?? selectedDraft.footprint.selectedName ?? ""
    );
    setCheckFilter("all");
    setSourceFilter("all");
    setGroupFilter("all");
    setCategoryFilter("all");
  }, [selectedDraft?.draftId, selectedDraft?.updatedAt]);

  useEffect(() => {
    if (!selectedDraft?.validationReportId) return;
    const reportId = selectedDraft.validationReportId;
    if (reports[selectedDraft.draftId]?.reportId === reportId) return;
    let cancelled = false;
    boomflowApi
      .cisDbEntryGetReport({ draftId: selectedDraft.draftId, reportId })
      .then((report) => {
        if (!cancelled) {
          setReports((prev) => ({ ...prev, [selectedDraft.draftId]: report }));
        }
      })
      .catch(() => {
        // Report load failures surface when validation is re-run.
      });
    return () => {
      cancelled = true;
    };
  }, [selectedDraft?.draftId, selectedDraft?.validationReportId]);

  const replaceDraft = (updated: CisEntryDraft) => {
    setDrafts((prev) =>
      prev.map((draft) => (draft.draftId === updated.draftId ? updated : draft))
    );
    setSelectedDraftId(updated.draftId);
  };

  const invalidateLocalReport = (draftId: string) => {
    setReports((prev) => {
      const next = { ...prev };
      delete next[draftId];
      return next;
    });
  };

  const writableColumns = useMemo(
    () => columns.filter(isEntryWritableColumn),
    [columns]
  );

  const parseSummary = useMemo(() => {
    if (!parsed) return null;
    const tokens = parsed.tokens ?? [];
    const allowed = tokens.filter(
      (token) => token.kind === "mpn" || token.kind === "lcsc_code"
    );
    const skippedSpec = tokens.length - allowed.length;
    const uniqueModels = Array.from(
      new Set(
        allowed
          .map((token) => token.raw.trim())
          .filter((value) => value.length > 0)
      )
    );
    return {
      allowedCount: allowed.length,
      skippedSpec,
      uniqueModels
    };
  }, [parsed]);

  const handleParse = async () => {
    const text = modelText.trim();
    if (!text) {
      setParseError(t("gate.noModels"));
      setParsed(null);
      return;
    }
    setParsing(true);
    setParseError(null);
    try {
      const response = await boomflowApi.cisDbParseModelInput({ text });
      setParsed(response);
    } catch (error) {
      setParsed(null);
      setParseError(
        formatResolvedError(resolveError(error, "CIS_DB_PARSE_FAILED"))
      );
    } finally {
      setParsing(false);
    }
  };

  const handleCreateDrafts = async () => {
    if (!parseSummary || parseSummary.uniqueModels.length === 0) {
      setParseError(t("gate.noModels"));
      return;
    }
    const modelLimit = parsed?.limit ?? 10;
    if (parseSummary.uniqueModels.length > modelLimit) {
      setParseError(t("gate.overLimit", { limit: modelLimit }));
      return;
    }
    setCreating(true);
    setActionError(null);
    setParseError(null);
    try {
      const response = await boomflowApi.cisDbEntryCreateDraft({
        profileId: profile.id,
        table,
        classificationId: classification.id,
        models: parseSummary.uniqueModels,
        sourceType,
        lcscCode: lcscCode.trim() || null
      });
      setBatchId(response.batchId);
      setDrafts(response.drafts);
      setReports({});
      setCommitResult(null);
      setSelectedDraftId(response.drafts[0]?.draftId ?? null);
      setStep("2");
    } catch (error) {
      setActionError(
        formatResolvedError(resolveError(error, "CIS_GATE_CREATE_FAILED"))
      );
    } finally {
      setCreating(false);
    }
  };

  const updateDraft = async (
    payload: Parameters<typeof boomflowApi.cisDbEntryUpdateDraft>[0]
  ) => {
    setActionBusy(`update:${payload.draftId}`);
    setActionError(null);
    try {
      const updated = await boomflowApi.cisDbEntryUpdateDraft(payload);
      replaceDraft(updated);
      invalidateLocalReport(updated.draftId);
      return updated;
    } catch (error) {
      setActionError(
        formatResolvedError(resolveError(error, "CIS_GATE_UPDATE_FAILED"))
      );
      return null;
    } finally {
      setActionBusy(null);
    }
  };

  const prepareOne = async (draftId: string, forceRefresh = false) => {
    setActionBusy(`prepare:${draftId}`);
    setActionError(null);
    try {
      const updated = await boomflowApi.cisDbEntryPrepareCandidate({
        draftId,
        forceRefresh
      });
      replaceDraft(updated);
      invalidateLocalReport(updated.draftId);
      return updated;
    } catch (error) {
      setActionError(
        formatResolvedError(resolveError(error, "CIS_GATE_PREPARE_FAILED"))
      );
      return null;
    } finally {
      setActionBusy(null);
    }
  };

  const applyAndPrepare = async (
    payload: Parameters<typeof boomflowApi.cisDbEntryUpdateDraft>[0]
  ) => {
    const updated = await updateDraft(payload);
    if (updated) {
      await prepareOne(updated.draftId, false);
      setStep("2");
    }
  };

  const prepareAll = async () => {
    const ids = drafts.map((draft) => draft.draftId);
    for (const id of ids) {
      setActionError(null);
      setActionBusy(`prepare:${id}`);
      try {
        const updated = await boomflowApi.cisDbEntryPrepareCandidate({
          draftId: id,
          forceRefresh: false
        });
        setDrafts((prev) =>
          prev.map((draft) =>
            draft.draftId === updated.draftId ? updated : draft
          )
        );
        invalidateLocalReport(updated.draftId);
      } catch (error) {
        setActionError(
          formatResolvedError(resolveError(error, "CIS_GATE_PREPARE_FAILED"))
        );
      }
    }
    setActionBusy(null);
  };

  const runValidation = async (
    draftId: string,
    templateId?: string | null
  ) => {
    setActionBusy(`validate:${draftId}`);
    setActionError(null);
    try {
      const payload: CisGateRunValidationPayload = {
        draftId,
        templateId: templateId ?? null
      };
      const report = await boomflowApi.cisDbEntryRunValidation(payload);
      setReports((prev) => ({ ...prev, [draftId]: report }));
      const refreshed = await boomflowApi.cisDbEntryGetDraft({ draftId });
      replaceDraft(refreshed);
      return report;
    } catch (error) {
      setActionError(
        formatResolvedError(resolveError(error, "CIS_GATE_VALIDATE_FAILED"))
      );
      return null;
    } finally {
      setActionBusy(null);
    }
  };

  const validateAll = async () => {
    for (const draft of drafts) {
      setActionError(null);
      setActionBusy(`validate:${draft.draftId}`);
      try {
        const report = await boomflowApi.cisDbEntryRunValidation({
          draftId: draft.draftId,
          templateId: null
        });
        setReports((prev) => ({ ...prev, [draft.draftId]: report }));
        const refreshed = await boomflowApi.cisDbEntryGetDraft({
          draftId: draft.draftId
        });
        setDrafts((prev) =>
          prev.map((item) =>
            item.draftId === refreshed.draftId ? refreshed : item
          )
        );
      } catch (error) {
        setActionError(
          formatResolvedError(resolveError(error, "CIS_GATE_VALIDATE_FAILED"))
        );
      }
    }
    setActionBusy(null);
  };

  const bindTemplate = async (draftId: string, templateId: string) => {
    const updated = await updateDraft({ draftId, templateId });
    if (updated) {
      await runValidation(draftId, templateId);
    }
  };

  const handleRevealPath = async (path: string | null) => {
    if (!path) return;
    try {
      await boomflowApi.quickExportRevealPath({ path });
    } catch (error) {
      setActionError(
        formatResolvedError(resolveError(error, "CIS_GATE_REVEAL_FAILED"))
      );
    }
  };

  const handleSaveFields = async () => {
    if (!selectedDraft) return;
    const updated = await updateDraft({
      draftId: selectedDraft.draftId,
      fields: fieldDrafts
    });
    if (updated) {
      await runValidation(updated.draftId);
    }
  };

  const handleDiscardDraft = async (draftId: string) => {
    setActionBusy(`discard:${draftId}`);
    setActionError(null);
    try {
      await boomflowApi.cisDbEntryDiscardDraft({ draftId });
      setDrafts((prev) => prev.filter((draft) => draft.draftId !== draftId));
      setReports((prev) => {
        const next = { ...prev };
        delete next[draftId];
        return next;
      });
      setSelectedDraftId((prev) => (prev === draftId ? null : prev));
    } catch (error) {
      setActionError(
        formatResolvedError(resolveError(error, "CIS_GATE_DISCARD_FAILED"))
      );
    } finally {
      setActionBusy(null);
    }
  };

  const allSelectedChecks = useMemo(
    () => (selectedReport ? allReportChecks(selectedReport) : []),
    [selectedReport]
  );
  const checkSources = useMemo(
    () =>
      Array.from(new Set(allSelectedChecks.map((item) => item.source))).sort(),
    [allSelectedChecks]
  );
  const checkCategories = useMemo(
    () =>
      Array.from(new Set(allSelectedChecks.map((item) => item.category))).sort(),
    [allSelectedChecks]
  );
  const filteredChecks = useMemo(() => {
    return allSelectedChecks.filter((item) => {
      if (checkFilter !== "all" && item.status !== checkFilter) return false;
      if (sourceFilter !== "all" && item.source !== sourceFilter) return false;
      if (groupFilter !== "all" && item.group !== groupFilter) return false;
      if (categoryFilter !== "all" && item.category !== categoryFilter) {
        return false;
      }
      return true;
    });
  }, [
    allSelectedChecks,
    checkFilter,
    sourceFilter,
    groupFilter,
    categoryFilter
  ]);
  const databaseChecks = useMemo(
    () => filteredChecks.filter((item) => item.group !== "footprint"),
    [filteredChecks]
  );
  const footprintCheckItems = useMemo(
    () => filteredChecks.filter((item) => item.group === "footprint"),
    [filteredChecks]
  );

  const readyDrafts = useMemo(() => {
    return drafts.filter((draft) => {
      if (draft.status !== "ready") return false;
      const report =
        reports[draft.draftId] ??
        (draft.validationReportId
          ? reports[draft.validationReportId]
          : undefined);
      return report?.status === "ready";
    });
  }, [drafts, reports]);

  const allDraftsReady =
    drafts.length > 0 && readyDrafts.length === drafts.length;
  const batchCanCommit = allDraftsReady && drafts.length > 1;

  const batchRequiredConfirmations = useMemo(() => {
    const map = new Map<string, CisGateRequiredConfirmation>();
    for (const draft of readyDrafts) {
      const report = reports[draft.draftId];
      if (!report) continue;
      for (const item of report.summary.requiredConfirmations) {
        if (!map.has(item.key)) map.set(item.key, item);
      }
    }
    if (selectedReport) {
      for (const item of selectedReport.summary.requiredConfirmations) {
        if (!map.has(item.key)) map.set(item.key, item);
      }
    }
    return Array.from(map.values());
  }, [readyDrafts, reports, selectedReport]);

  const archiveExceptionAllowed = useMemo(() => {
    if (selectedDraft?.gateProfile.allowDatasheetArchiveException) return true;
    return readyDrafts.some(
      (draft) => draft.gateProfile.allowDatasheetArchiveException
    );
  }, [readyDrafts, selectedDraft]);

  const buildConfirmations = (keys: CisGateRequiredConfirmation[]) => {
    const list = keys
      .map((item) => ({
        key: item.key,
        reason: (confirmReasons[item.key] ?? "").trim()
      }))
      .filter((item) => item.reason.length > 0);
    if (archiveExceptionAllowed) {
      const reason = (confirmReasons[ARCHIVE_EXCEPTION_KEY] ?? "").trim();
      if (reason) {
        list.push({ key: ARCHIVE_EXCEPTION_KEY, reason });
      }
    }
    return list;
  };

  const canSubmitSingle =
    selectedDraft !== null &&
    selectedDraft.status === "ready" &&
    selectedReport?.status === "ready" &&
    selectedReport.summary.requiredConfirmations.every(
      (item) => (confirmReasons[item.key] ?? "").trim().length > 0
    );

  const canSubmitBatch =
    readyDrafts.length > 0 &&
    readyDrafts.every((draft) => {
      const report = reports[draft.draftId];
      return (
        report?.status === "ready" &&
        report.summary.requiredConfirmations.every(
          (item) => (confirmReasons[item.key] ?? "").trim().length > 0
        )
      );
    }) &&
    batchRequiredConfirmations.every(
      (item) => (confirmReasons[item.key] ?? "").trim().length > 0
    );

  const handleCommit = async (batch: boolean) => {
    if (!selectedDraft && !batch) return;
    const draftIds = batch
      ? readyDrafts.map((draft) => draft.draftId)
      : selectedDraft
        ? [selectedDraft.draftId]
        : [];
    const keys = batch ? batchRequiredConfirmations : selectedReport?.summary.requiredConfirmations ?? [];
    for (const item of keys) {
      if ((confirmReasons[item.key] ?? "").trim().length === 0) {
        setActionError(
          t("gate.confirmMissing", { key: item.key, label: item.label })
        );
        return;
      }
    }
    setActionBusy(batch ? "commit:batch" : `commit:${draftIds[0]}`);
    setActionError(null);
    try {
      const response = await boomflowApi.cisDbEntryConfirmAndCommit({
        draftId: batch ? null : draftIds[0] ?? null,
        draftIds,
        manualConfirmations: buildConfirmations(keys)
      });
      setCommitResult(response);
      for (const item of response.results) {
        try {
          const refreshed = await boomflowApi.cisDbEntryGetDraft({
            draftId: item.draftId
          });
          replaceDraft(refreshed);
        } catch {
          // Result panel still shows backend commit outcome.
        }
      }
      setStep("4");
      onCommitted();
    } catch (error) {
      setActionError(
        formatResolvedError(resolveError(error, "CIS_GATE_COMMIT_FAILED"))
      );
    } finally {
      setActionBusy(null);
    }
  };

  const readOnlyBlocked = profile.readOnly;
  const selectedCandidateId = selectedDraft?.input.selectedCandidateId ?? null;
  const fieldErrors: CisRowIssue[] = selectedDraft
    ? selectedDraft.previewErrors
    : [];
  const fieldWarnings: CisRowIssue[] = selectedDraft ? selectedDraft.warnings : [];

  return (
    <Dialog open onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[92vh] flex-col sm:max-w-6xl">
        <DialogHeader className="shrink-0">
          <DialogTitle className="flex flex-wrap items-center gap-2">
            {t("gate.title", { table })}
            <Badge variant="secondary">{t("gate.writableHint")}</Badge>
          </DialogTitle>
          <DialogDescription>{t("gate.description")}</DialogDescription>
        </DialogHeader>

        <Tabs
          value={step}
          onValueChange={(value) => setStep(value as GateStep)}
          className="flex min-h-0 flex-1 flex-col gap-2"
        >
          <TabsList className="grid w-full shrink-0 grid-cols-2 sm:grid-cols-4">
            <TabsTrigger value="1">{t("gate.step1")}</TabsTrigger>
            <TabsTrigger value="2">{t("gate.step2")}</TabsTrigger>
            <TabsTrigger value="3">{t("gate.step3")}</TabsTrigger>
            <TabsTrigger value="4">{t("gate.step4")}</TabsTrigger>
          </TabsList>

          <ScrollArea
            className="min-h-0 flex-1"
            viewportClassName="[&>div]:!block p-1"
          >
            <FieldGroup className="gap-4">
              <div className="flex flex-col gap-1.5">
                <div className="flex flex-wrap items-center gap-1.5">
                  <Badge variant="outline">
                    {t("entry.classificationBadge", {
                      category: `${classification.majorCategory} / ${classification.minorCategory}`,
                      material: classification.materialName
                    })}
                  </Badge>
                  <Badge variant="secondary">
                    {t("entry.prefixBadge", { prefix: classification.codePrefix })}
                  </Badge>
                  <Badge variant="outline">
                    {t("entry.charsetBadge", { table, charset: table.toUpperCase() })}
                  </Badge>
                  {batchId ? (
                    <Badge variant="outline">{t("gate.batchBadge", { id: batchId })}</Badge>
                  ) : null}
                </div>
                <p className="break-words text-xs text-muted-foreground">
                  {t("entry.nasLabel", {
                    path: classification.nasDir || t("classificationNoNas")
                  })}
                </p>
                {readOnlyBlocked ? (
                  <Alert variant="destructive">
                    <AlertTitle>{t("gate.readOnlyTitle")}</AlertTitle>
                    <AlertDescription>{t("gate.readOnlyBlocked")}</AlertDescription>
                  </Alert>
                ) : null}
                {actionError ? (
                  <Alert variant="destructive">
                    <AlertTitle>{t("gate.errorTitle")}</AlertTitle>
                    <AlertDescription className="break-words">
                      {actionError}
                    </AlertDescription>
                  </Alert>
                ) : null}
              </div>

              {step === "1" ? (
                <>
                  <FieldSet className="gap-3">
                    <FieldLegend variant="legend">{t("gate.modelsLegend")}</FieldLegend>
                    <FieldDescription>{t("gate.modelsHint")}</FieldDescription>
                    <Field>
                      <FieldLabel htmlFor="cis-gate-models">
                        {t("gate.modelsLabel")}
                      </FieldLabel>
                      <Textarea
                        id="cis-gate-models"
                        value={modelText}
                        onChange={(event) => {
                          setModelText(event.target.value);
                          setParsed(null);
                          setParseError(null);
                        }}
                        placeholder={t("gate.modelsPlaceholder")}
                        disabled={creating}
                      />
                    </Field>
                    <div className="flex flex-wrap items-center gap-2">
                      <Button
                        type="button"
                        variant="outline"
                        disabled={parsing || creating}
                        onClick={handleParse}
                      >
                        {parsing ? t("gate.parsing") : t("gate.parseButton")}
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        disabled={creating}
                        onClick={() => {
                          setModelText("");
                          setParsed(null);
                          setParseError(null);
                        }}
                      >
                        {t("gate.clearPaste")}
                      </Button>
                    </div>
                    {parseError ? (
                      <Alert variant="destructive">
                        <AlertTitle>{t("gate.errorTitle")}</AlertTitle>
                        <AlertDescription>{parseError}</AlertDescription>
                      </Alert>
                    ) : null}
                    {parsed && parseSummary ? (
                      <div className="flex flex-col gap-1.5">
                        <div className="flex flex-wrap items-center gap-1.5">
                          <Badge variant="secondary">
                            {t("gate.parsedSummary", {
                              raw: parsed.tokenCount,
                              unique: parsed.uniqueCount,
                              duplicate: parsed.duplicateCount
                            })}
                          </Badge>
                          <Badge variant="outline">
                            {t("gate.modelCountBadge", {
                              count: parseSummary.uniqueModels.length,
                              limit: parsed.limit
                            })}
                          </Badge>
                          {parseSummary.skippedSpec > 0 ? (
                            <Badge variant="outline">
                              {t("gate.specSkipped", {
                                count: parseSummary.skippedSpec
                              })}
                            </Badge>
                          ) : null}
                        </div>
                        {parsed.exceedsLimit ||
                        parseSummary.uniqueModels.length > parsed.limit ? (
                          <Alert variant="destructive">
                            <AlertTitle>{t("gate.overLimitTitle")}</AlertTitle>
                            <AlertDescription>
                              {t("gate.overLimit", { limit: parsed.limit })}
                            </AlertDescription>
                          </Alert>
                        ) : null}
                      </div>
                    ) : null}
                  </FieldSet>

                  <FieldSet className="gap-3">
                    <FieldLegend variant="legend">{t("gate.sourceLegend")}</FieldLegend>
                    <FieldDescription>{t("gate.sourceHint")}</FieldDescription>
                    <RadioGroup
                      value={sourceType}
                      disabled={creating}
                      onValueChange={(value) => setSourceType(value as SourceType)}
                      className="flex flex-wrap gap-3"
                    >
                      <label className="flex cursor-pointer items-center gap-2">
                        <RadioGroupItem value="lcsc" />
                        <span>{t("gate.sourceLcsc")}</span>
                      </label>
                      <label className="flex cursor-pointer items-center gap-2">
                        <RadioGroupItem value="manual" />
                        <span>{t("gate.sourceManual")}</span>
                      </label>
                    </RadioGroup>
                    {sourceType === "lcsc" ? (
                      <Field>
                        <FieldLabel htmlFor="cis-gate-lcsc-code">
                          {t("gate.lcscCodeLabel")}
                        </FieldLabel>
                        <Input
                          id="cis-gate-lcsc-code"
                          value={lcscCode}
                          onChange={(event) => setLcscCode(event.target.value)}
                          placeholder={t("gate.lcscCodePlaceholder")}
                          disabled={creating}
                        />
                        <FieldDescription>{t("gate.lcscCodeHint")}</FieldDescription>
                      </Field>
                    ) : null}
                    <div className="flex flex-wrap items-center gap-2">
                      <Button
                        type="button"
                        disabled={
                          creating ||
                          parsing ||
                          !parseSummary ||
                          parseSummary.uniqueModels.length === 0 ||
                          parsed?.exceedsLimit === true
                        }
                        onClick={handleCreateDrafts}
                      >
                        {creating
                          ? t("gate.creating")
                          : t("gate.createDrafts", {
                              count: parseSummary?.uniqueModels.length ?? 0
                            })}
                      </Button>
                    </div>
                  </FieldSet>

                  {drafts.length > 0 ? (
                    <FieldSet className="gap-2">
                      <FieldLegend variant="legend">
                        {t("gate.draftListTitle", { count: drafts.length })}
                      </FieldLegend>
                      <ItemGroup className="gap-1.5">
                        {drafts.map((draft) => (
                          <Item
                            key={draft.draftId}
                            role="button"
                            tabIndex={0}
                            variant={
                              selectedDraft?.draftId === draft.draftId
                                ? "outline"
                                : "muted"
                            }
                            size="sm"
                            className="cursor-pointer text-left"
                            onClick={() => setSelectedDraftId(draft.draftId)}
                            onKeyDown={(event) => {
                              if (event.key === "Enter" || event.key === " ") {
                                event.preventDefault();
                                setSelectedDraftId(draft.draftId);
                              }
                            }}
                          >
                            <ItemContent className="min-w-0">
                              <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 font-mono text-xs">
                                <span>{draft.input.mpn || "-"}</span>
                                <Badge variant={draftStatusVariant(draft.status)}>
                                  {t(draftStatusLabelKey(draft.status))}
                                </Badge>
                                {duplicateCount(draft) > 0 ? (
                                  <Badge variant="destructive">
                                    {t("gate.duplicateBadge", {
                                      count: duplicateCount(draft)
                                    })}
                                  </Badge>
                                ) : null}
                              </ItemTitle>
                              <ItemDescription className="text-xs">
                                {draft.input.lcscCode || draft.input.manufacturer || "-"}
                              </ItemDescription>
                            </ItemContent>
                            <ItemActions>
                              <Button
                                type="button"
                                size="icon-sm"
                                variant="ghost"
                                disabled={draft.status === "inserted"}
                                aria-label={t("gate.removeDraft")}
                                title={t("gate.removeDraft")}
                                onClick={(event) => {
                                  event.stopPropagation();
                                  void handleDiscardDraft(draft.draftId);
                                }}
                              >
                                ×
                              </Button>
                            </ItemActions>
                          </Item>
                        ))}
                      </ItemGroup>
                    </FieldSet>
                  ) : null}
                </>
              ) : null}

              {step === "2" && selectedDraft ? (
                <>
                  <FieldSet className="gap-2">
                    <FieldLegend variant="legend">
                      {t("gate.draftSelectorTitle", { count: drafts.length })}
                    </FieldLegend>
                    <ItemGroup className="gap-1.5">
                      {drafts.map((draft) => {
                        const selected = draft.draftId === selectedDraft.draftId;
                        return (
                          <Item
                            key={draft.draftId}
                            role="button"
                            tabIndex={0}
                            variant={selected ? "outline" : "muted"}
                            size="sm"
                            className={cn(
                              "cursor-pointer text-left",
                              selected && "ring-1 ring-primary"
                            )}
                            onClick={() => setSelectedDraftId(draft.draftId)}
                            onKeyDown={(event) => {
                              if (event.key === "Enter" || event.key === " ") {
                                event.preventDefault();
                                setSelectedDraftId(draft.draftId);
                              }
                            }}
                          >
                            <ItemContent className="min-w-0">
                                <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 font-mono text-xs">
                                  <span>{draft.input.mpn || "-"}</span>
                                  <Badge variant={draftStatusVariant(draft.status)}>
                                    {t(draftStatusLabelKey(draft.status))}
                                  </Badge>
                                </ItemTitle>
                                <ItemDescription className="text-xs">
                                  {t("gate.footprintMatchShort", {
                                    match: draft.footprint.matchStatus || "-",
                                    gen: draft.footprint.generationStatus || "-"
                                  })}
                                </ItemDescription>
                              </ItemContent>
                          </Item>
                        );
                      })}
                    </ItemGroup>
                    <div className="flex flex-wrap items-center gap-2">
                      <Button
                        type="button"
                        disabled={actionBusy !== null}
                        onClick={() =>
                          void prepareOne(
                            selectedDraft.draftId,
                            selectedDraft.status !== "draft"
                          )
                        }
                      >
                        {actionBusy === `prepare:${selectedDraft.draftId}`
                          ? t("gate.preparing")
                          : selectedDraft.status === "draft"
                            ? t("gate.prepareSelected")
                            : t("gate.reprepare")}
                      </Button>
                      <Button
                        type="button"
                        variant="outline"
                        disabled={actionBusy !== null || drafts.length === 0}
                        onClick={() => void prepareAll()}
                      >
                        {t("gate.prepareAll")}
                      </Button>
                    </div>
                    <FieldDescription>{t("gate.prepareHint")}</FieldDescription>
                  </FieldSet>

                  <FieldSet className="gap-3">
                    <FieldLegend variant="legend">{t("gate.candidateTitle")}</FieldLegend>
                    <FieldDescription>{t("gate.candidateHint")}</FieldDescription>
                    {selectedDraft.candidates.length === 0 ? (
                      <FieldDescription>{t("gate.candidatesEmpty")}</FieldDescription>
                    ) : (
                      <RadioGroup
                        value={selectedCandidateId ?? undefined}
                        disabled={actionBusy !== null}
                        onValueChange={(value) => {
                          if (value === selectedCandidateId) return;
                          void applyAndPrepare({
                            draftId: selectedDraft.draftId,
                            selectedCandidateId: value
                          });
                        }}
                        className="flex flex-col gap-2"
                      >
                        <ItemGroup className="gap-1.5">
                          {selectedDraft.candidates.map((candidate, index) => {
                            const selected =
                              selectedCandidateId === candidate.candidateId;
                            const radioId = `cis-gate-candidate-${selectedDraft.draftId}-${index}`;
                            return (
                              <Item
                                key={candidate.candidateId}
                                asChild
                                variant={selected ? "outline" : "muted"}
                                size="sm"
                                className={cn(selected && "ring-1 ring-primary")}
                              >
                                <label htmlFor={radioId} className="cursor-pointer">
                                  <ItemMedia variant="icon">
                                    <RadioGroupItem
                                      value={candidate.candidateId}
                                      id={radioId}
                                    />
                                  </ItemMedia>
                                  <ItemContent className="min-w-0">
                                    <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 font-mono text-xs">
                                      <span>{candidate.lcscCode || "-"}</span>
                                      <span>{candidate.mpn || "-"}</span>
                                      <span className="font-sans text-muted-foreground">
                                        {candidate.manufacturer}
                                      </span>
                                      {selected ? (
                                        <Badge variant="secondary">
                                          {t("gate.candidateSelected")}
                                        </Badge>
                                      ) : null}
                                      <Badge
                                        variant={
                                          candidate.exactMatch
                                            ? "secondary"
                                            : "outline"
                                        }
                                      >
                                        {candidate.exactMatch
                                          ? t("gate.candidateExact")
                                          : t("gate.candidateNear")}
                                      </Badge>
                                    </ItemTitle>
                                    <ItemDescription className="line-clamp-none flex flex-wrap gap-x-3 gap-y-0.5 text-xs">
                                      {candidate.packageName ? (
                                        <span>
                                          {t("gate.candidatePackage", {
                                            value: candidate.packageName
                                          })}
                                        </span>
                                      ) : null}
                                      {candidate.installMethod ? (
                                        <span>
                                          {t("gate.candidateInstall", {
                                            value: candidate.installMethod
                                          })}
                                        </span>
                                      ) : null}
                                    </ItemDescription>
                                  </ItemContent>
                                </label>
                              </Item>
                            );
                          })}
                        </ItemGroup>
                      </RadioGroup>
                    )}
                  </FieldSet>

                  <FieldSet className="gap-3">
                    <FieldLegend variant="legend">{t("gate.datasheetTitle")}</FieldLegend>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge variant="outline">
                        {t("gate.datasheetStatus", {
                          status: selectedDraft.datasheet.status || "-"
                        })}
                      </Badge>
                      {selectedDraft.datasheet.planStatus ? (
                        <Badge variant="outline">
                          {t("gate.datasheetPlan", {
                            status: selectedDraft.datasheet.planStatus
                          })}
                        </Badge>
                      ) : null}
                      {selectedDraft.datasheet.sha256 ? (
                        <Badge variant="outline" title={selectedDraft.datasheet.sha256}>
                          {t("gate.datasheetHash", {
                            hash: selectedDraft.datasheet.sha256.slice(0, 12)
                          })}
                        </Badge>
                      ) : null}
                    </div>
                    {selectedDraft.datasheet.message ? (
                      <FieldDescription className="break-words">
                        {selectedDraft.datasheet.message}
                      </FieldDescription>
                    ) : null}
                    {selectedDraft.datasheet.url ? (
                      <FieldDescription className="break-all">
                        {t("gate.datasheetUrl", {
                          url: selectedDraft.datasheet.url
                        })}
                      </FieldDescription>
                    ) : null}
                    {selectedDraft.datasheet.relativePath ? (
                      <FieldDescription className="break-all font-mono text-xs">
                        {t("gate.datasheetRelative", {
                          path: selectedDraft.datasheet.relativePath
                        })}
                      </FieldDescription>
                    ) : null}
                    {selectedDraft.datasheet.stagedPath ? (
                      <div className="flex flex-wrap items-center gap-2">
                        <FieldDescription className="break-all font-mono text-xs">
                          {t("gate.datasheetStaged", {
                            path: selectedDraft.datasheet.stagedPath
                          })}
                        </FieldDescription>
                        <Button
                          type="button"
                          variant="outline"
                          disabled={actionBusy !== null}
                          onClick={() =>
                            void handleRevealPath(selectedDraft.datasheet.stagedPath)
                          }
                        >
                          {t("gate.openDatasheetLocation")}
                        </Button>
                      </div>
                    ) : null}
                    <Field>
                      <FieldLabel htmlFor="cis-gate-manual-datasheet">
                        {t("gate.manualDatasheet")}
                      </FieldLabel>
                      <div className="flex flex-wrap gap-2">
                        <Input
                          id="cis-gate-manual-datasheet"
                          value={manualDatasheetPath}
                          onChange={(event) =>
                            setManualDatasheetPath(event.target.value)
                          }
                          placeholder={t("gate.manualDatasheetPlaceholder")}
                          disabled={actionBusy !== null}
                          className="min-w-0 flex-1"
                        />
                        <Button
                          type="button"
                          variant="outline"
                          disabled={
                            actionBusy !== null ||
                            manualDatasheetPath.trim().length === 0
                          }
                          onClick={() =>
                            void applyAndPrepare({
                              draftId: selectedDraft.draftId,
                              manualDatasheetPath: manualDatasheetPath.trim()
                            })
                          }
                        >
                          {t("gate.manualDatasheetApply")}
                        </Button>
                        <Button
                          type="button"
                          variant="ghost"
                          disabled={actionBusy !== null}
                          onClick={() =>
                            void applyAndPrepare({
                              draftId: selectedDraft.draftId,
                              clearManualDatasheet: true
                            })
                          }
                        >
                          {t("gate.manualDatasheetClear")}
                        </Button>
                      </div>
                      <FieldDescription>{t("gate.manualDatasheetHint")}</FieldDescription>
                    </Field>
                  </FieldSet>

                  <FieldSet className="gap-3">
                    <FieldLegend variant="legend">{t("gate.footprintTitle")}</FieldLegend>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge variant="outline">
                        {t("gate.footprintMatch", {
                          value: selectedDraft.footprint.matchStatus || "-"
                        })}
                      </Badge>
                      <Badge variant="outline">
                        {t("gate.footprintGen", {
                          value: selectedDraft.footprint.generationStatus || "-"
                        })}
                      </Badge>
                      <Badge variant="outline">
                        {t("gate.footprintSource", {
                          value: selectedDraft.footprint.source || "-"
                        })}
                      </Badge>
                      <Badge
                        variant={
                          selectedDraft.footprint.needsPromotion
                            ? "secondary"
                            : "outline"
                        }
                      >
                        {selectedDraft.footprint.needsPromotion
                          ? t("gate.footprintPromotion")
                          : t("gate.footprintNoPromotion")}
                      </Badge>
                    </div>
                    <FieldDescription className="break-words">
                      {t("gate.footprintNames", {
                        requested: selectedDraft.footprint.requestedName || "-",
                        selected:
                          selectedDraft.footprint.selectedName ||
                          selectedDraft.footprint.generatedName ||
                          "-"
                      })}
                    </FieldDescription>
                    {selectedDraft.footprint.matchMessage ? (
                      <FieldDescription className="break-words">
                        {selectedDraft.footprint.matchMessage}
                      </FieldDescription>
                    ) : null}
                    {selectedDraft.footprint.generationMessage ? (
                      <FieldDescription className="break-words">
                        {selectedDraft.footprint.generationMessage}
                      </FieldDescription>
                    ) : null}
                    {selectedDraft.footprint.geometry.basisMessage ? (
                      <FieldDescription className="break-words">
                        {t("gate.footprintGeometryBasis", {
                          value: selectedDraft.footprint.geometry.basisMessage
                        })}
                      </FieldDescription>
                    ) : null}
                    {selectedDraft.footprint.geometry.geometryHash ? (
                      <FieldDescription className="break-all font-mono text-xs">
                        {t("gate.footprintGeometryHash", {
                          hash: selectedDraft.footprint.geometry.geometryHash
                        })}
                      </FieldDescription>
                    ) : null}
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge variant="secondary">
                        {t("gate.footprintGeoSummary", {
                          pins: selectedDraft.footprint.geometry.pinCount,
                          pads: selectedDraft.footprint.geometry.padCount,
                          holes: selectedDraft.footprint.geometry.holeCount
                        })}
                      </Badge>
                      <Badge variant="outline">
                        {t("gate.footprintGeoSize", {
                          width: selectedDraft.footprint.geometry.totalWidthMm.toFixed(2),
                          height: selectedDraft.footprint.geometry.totalHeightMm.toFixed(2)
                        })}
                      </Badge>
                    </div>
                    <FieldDescription>
                      {t("gate.footprintFiles", {
                        count: selectedDraft.footprint.files.length
                      })}
                    </FieldDescription>
                    {selectedDraft.footprint.files.length > 0 ? (
                      <ItemGroup className="gap-1.5">
                        {selectedDraft.footprint.files.map((file) => (
                          <Item key={file.relativePath} variant="muted" size="sm">
                            <ItemContent className="min-w-0">
                              <ItemTitle className="line-clamp-none flex flex-wrap items-center gap-1.5 font-mono text-xs">
                                <Badge variant="outline">{file.kind}</Badge>
                                <span className="break-all">{file.relativePath}</span>
                                {file.promote ? (
                                  <Badge variant="secondary">
                                    {t("gate.filePromote")}
                                  </Badge>
                                ) : null}
                              </ItemTitle>
                              <ItemDescription className="break-all font-mono text-[11px]">
                                {file.sha256}
                              </ItemDescription>
                            </ItemContent>
                          </Item>
                        ))}
                      </ItemGroup>
                    ) : null}
                    {selectedDraft.footprint.candidates.length > 0 ? (
                      <FieldSet className="gap-2">
                        <FieldLegend variant="label">
                          {t("gate.footprintLocalCandidates", {
                            count: selectedDraft.footprint.candidates.length
                          })}
                        </FieldLegend>
                        <ItemGroup className="gap-1.5">
                          {selectedDraft.footprint.candidates.map((candidate) => (
                            <Item
                              key={`${candidate.name}-${candidate.draPath ?? ""}`}
                              variant="muted"
                              size="sm"
                            >
                              <ItemContent className="min-w-0">
                                <ItemTitle className="line-clamp-none flex flex-wrap items-center gap-1.5 font-mono text-xs">
                                  <span className="break-all">{candidate.name}</span>
                                  <Badge variant="outline">{candidate.matchKind}</Badge>
                                  {candidate.pinCount !== null ? (
                                    <Badge variant="outline">
                                      {t("gate.pinCount", {
                                        count: candidate.pinCount
                                      })}
                                    </Badge>
                                  ) : null}
                                  {candidate.geometryConfirmed ? (
                                    <Badge variant="secondary">
                                      {t("gate.geometryConfirmed")}
                                    </Badge>
                                  ) : null}
                                </ItemTitle>
                              </ItemContent>
                              <ItemActions>
                                <Button
                                  type="button"
                                  variant="outline"
                                  disabled={actionBusy !== null}
                                  onClick={() =>
                                    void applyAndPrepare({
                                      draftId: selectedDraft.draftId,
                                      selectedFootprintName: candidate.name
                                    })
                                  }
                                >
                                  {t("gate.footprintPick")}
                                </Button>
                              </ItemActions>
                            </Item>
                          ))}
                        </ItemGroup>
                      </FieldSet>
                    ) : null}
                    <Field>
                      <FieldLabel htmlFor="cis-gate-preferred-footprint">
                        {t("gate.footprintPreferred")}
                      </FieldLabel>
                      <div className="flex flex-wrap gap-2">
                        <Input
                          id="cis-gate-preferred-footprint"
                          value={preferredFootprintName}
                          onChange={(event) =>
                            setPreferredFootprintName(event.target.value)
                          }
                          placeholder={t("gate.footprintPreferredPlaceholder")}
                          disabled={actionBusy !== null}
                          className="min-w-0 flex-1"
                        />
                        <Button
                          type="button"
                          variant="outline"
                          disabled={
                            actionBusy !== null ||
                            preferredFootprintName.trim().length === 0
                          }
                          onClick={() =>
                            void applyAndPrepare({
                              draftId: selectedDraft.draftId,
                              selectedFootprintName: preferredFootprintName.trim()
                            })
                          }
                        >
                          {t("gate.footprintApply")}
                        </Button>
                      </div>
                      <FieldDescription>{t("gate.footprintPreferredHint")}</FieldDescription>
                    </Field>
                  </FieldSet>

                  <FieldSet className="gap-3">
                    <FieldLegend variant="legend">{t("gate.templateTitle")}</FieldLegend>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Badge variant="outline">
                        {t("gate.templateStatus", {
                          status: selectedDraft.templateBinding.status || "-"
                        })}
                      </Badge>
                      {selectedDraft.templateBinding.templateName ? (
                        <Badge variant="secondary">
                          {t("gate.templateName", {
                            name: selectedDraft.templateBinding.templateName
                          })}
                        </Badge>
                      ) : null}
                    </div>
                    {selectedDraft.templateBinding.message ? (
                      <FieldDescription className="break-words">
                        {selectedDraft.templateBinding.message}
                      </FieldDescription>
                    ) : null}
                    {selectedDraft.templateBinding.candidates.length > 0 ? (
                      <ItemGroup className="gap-1.5">
                        {selectedDraft.templateBinding.candidates.map((candidate) => (
                          <Item
                            key={candidate.id}
                            variant="muted"
                            size="sm"
                          >
                            <ItemContent className="min-w-0">
                              <ItemTitle className="line-clamp-none flex flex-wrap items-center gap-1.5">
                                <span className="break-all">{candidate.name}</span>
                                <Badge variant="outline" className="font-mono">
                                  {candidate.footprintName}
                                </Badge>
                                <Badge variant="secondary">
                                  {t("gate.templateParameterCount", {
                                    count: candidate.parameterCount
                                  })}
                                </Badge>
                              </ItemTitle>
                            </ItemContent>
                            <ItemActions>
                              <Button
                                type="button"
                                variant="outline"
                                disabled={actionBusy !== null}
                                onClick={() =>
                                  void bindTemplate(selectedDraft.draftId, candidate.id)
                                }
                              >
                                {t("gate.templateBind")}
                              </Button>
                            </ItemActions>
                          </Item>
                        ))}
                      </ItemGroup>
                    ) : null}
                    <Field>
                      <FieldLabel htmlFor="cis-gate-template-select">
                        {t("gate.templatePick")}
                      </FieldLabel>
                      <Select
                        value={selectedDraft.templateBinding.templateId ?? undefined}
                        disabled={actionBusy !== null || templates.length === 0}
                        onValueChange={(value) =>
                          void bindTemplate(selectedDraft.draftId, value)
                        }
                      >
                        <SelectTrigger id="cis-gate-template-select" className="w-full">
                          <SelectValue
                            placeholder={
                              templates.length === 0
                                ? t("gate.templateListEmpty")
                                : t("gate.templatePickPlaceholder")
                            }
                          />
                        </SelectTrigger>
                        <SelectContent>
                          {templates.map((template) => (
                            <SelectItem key={template.id} value={template.id}>
                              {template.name} · {template.footprintName}
                            </SelectItem>
                          ))}
                        </SelectContent>
                      </Select>
                      <FieldDescription>{t("gate.templateManualHint")}</FieldDescription>
                    </Field>
                  </FieldSet>

                  {selectedDraft.blockers.length > 0 ? (
                    <Alert variant="destructive">
                      <AlertTitle>
                        {t("gate.blockersTitle", {
                          count: selectedDraft.blockers.length
                        })}
                      </AlertTitle>
                      <AlertDescription className="flex flex-col gap-1">
                        {selectedDraft.blockers.map((blocker, index) => (
                          <span key={`${blocker}-${index}`} className="break-words text-xs">
                            {blocker}
                          </span>
                        ))}
                      </AlertDescription>
                    </Alert>
                  ) : null}
                  {selectedDraft.warnings.length > 0 ? (
                    <Alert>
                      <AlertTitle>
                        {t("gate.warningsTitle", {
                          count: selectedDraft.warnings.length
                        })}
                      </AlertTitle>
                      <AlertDescription className="flex flex-col gap-1">
                        {selectedDraft.warnings.map((warning, index) => (
                          <span key={`${warning.code}-${index}`} className="break-words text-xs">
                            {warning.message}
                          </span>
                        ))}
                      </AlertDescription>
                    </Alert>
                  ) : null}
                </>
              ) : null}

              {step === "3" ? (
                selectedDraft ? (
                  <>
                    <FieldSet className="gap-2">
                      <FieldLegend variant="legend">
                        {t("gate.draftSelectorTitle", { count: drafts.length })}
                      </FieldLegend>
                      <ItemGroup className="gap-1.5">
                        {drafts.map((draft) => {
                          const selected = draft.draftId === selectedDraft.draftId;
                          return (
                            <Item
                            key={draft.draftId}
                            role="button"
                            tabIndex={0}
                            variant={selected ? "outline" : "muted"}
                            size="sm"
                            className={cn(
                              "cursor-pointer text-left",
                              selected && "ring-1 ring-primary"
                            )}
                            onClick={() => setSelectedDraftId(draft.draftId)}
                            onKeyDown={(event) => {
                              if (event.key === "Enter" || event.key === " ") {
                                event.preventDefault();
                                setSelectedDraftId(draft.draftId);
                              }
                            }}
                          >
                              <ItemContent className="min-w-0">
                                  <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 font-mono text-xs">
                                    <span>{draft.input.mpn || "-"}</span>
                                    <Badge variant={draftStatusVariant(draft.status)}>
                                      {t(draftStatusLabelKey(draft.status))}
                                    </Badge>
                                  </ItemTitle>
                                </ItemContent>
                                <ItemActions>
                                  <Button
                                    type="button"
                                    size="icon-sm"
                                    variant="ghost"
                                    disabled={
                                      actionBusy !== null ||
                                      draft.status === "inserted"
                                    }
                                    aria-label={t("gate.removeDraft")}
                                    title={t("gate.removeDraft")}
                                    onClick={(event) => {
                                      event.stopPropagation();
                                      void handleDiscardDraft(draft.draftId);
                                    }}
                                  >
                                    ×
                                  </Button>
                                </ItemActions>
                          </Item>
                          );
                        })}
                      </ItemGroup>
                      <div className="flex flex-wrap items-center gap-2">
                        <Button
                          type="button"
                          disabled={actionBusy !== null}
                          onClick={() =>
                            void runValidation(selectedDraft.draftId)
                          }
                        >
                          {actionBusy === `validate:${selectedDraft.draftId}`
                            ? t("gate.validating")
                            : t("gate.validateSelected")}
                        </Button>
                        <Button
                          type="button"
                          variant="outline"
                          disabled={actionBusy !== null || drafts.length === 0}
                          onClick={() => void validateAll()}
                        >
                          {t("gate.validateAll")}
                        </Button>
                      </div>
                      <FieldDescription>{t("gate.validationHint")}</FieldDescription>
                    </FieldSet>

                    {!selectedReport ? (
                      <Alert>
                        <AlertTitle>{t("gate.reportMissing")}</AlertTitle>
                        <AlertDescription>{t("gate.reportMissingDetail")}</AlertDescription>
                      </Alert>
                    ) : (
                      <>
                        <Alert
                          variant={
                            selectedReport.summary.overallStatus === "ready"
                              ? "default"
                              : "destructive"
                          }
                        >
                          <AlertTitle>
                            {selectedReport.summary.overallStatus === "ready"
                              ? t("gate.reportReady")
                              : t("gate.reportBlocked")}
                          </AlertTitle>
                          <AlertDescription className="flex flex-col gap-1.5">
                            <span>
                              {t("gate.reportSummary", {
                                pass: selectedReport.summary.pass,
                                fail: selectedReport.summary.fail,
                                review: selectedReport.summary.review,
                                unable: selectedReport.summary.unable,
                                notChecked: selectedReport.summary.notChecked,
                                notApplicable: selectedReport.summary.notApplicable
                              })}
                            </span>
                            <span className="break-all font-mono text-[11px]">
                              {t("gate.reportMeta", {
                                reportId: selectedReport.reportId,
                                template:
                                  selectedReport.templateName ??
                                  t("gate.templateNone")
                              })}
                            </span>
                          </AlertDescription>
                        </Alert>

                        {selectedReport.summary.blockers.length > 0 ? (
                          <Alert variant="destructive">
                            <AlertTitle>
                              {t("gate.blockersList", {
                                count: selectedReport.summary.blockers.length
                              })}
                            </AlertTitle>
                            <AlertDescription>
                              <ItemGroup className="gap-1.5">
                                {selectedReport.summary.blockers.map((blocker) => (
                                  <Item
                                    key={blocker.key}
                                    variant="muted"
                                    size="sm"
                                  >
                                    <ItemContent className="min-w-0">
                                      <ItemTitle className="line-clamp-none flex flex-wrap items-center gap-1.5 text-xs">
                                        <Badge variant="destructive">
                                          {t(statusLabelKey(blocker.status))}
                                        </Badge>
                                        <span>{blocker.label}</span>
                                        <span className="break-all font-mono text-[11px]">
                                          {blocker.key}
                                        </span>
                                      </ItemTitle>
                                      <ItemDescription className="break-words text-xs">
                                        {blocker.message}
                                      </ItemDescription>
                                    </ItemContent>
                                  </Item>
                                ))}
                              </ItemGroup>
                            </AlertDescription>
                          </Alert>
                        ) : null}

                        {selectedReport.summary.requiredConfirmations.length > 0 ? (
                          <Alert>
                            <AlertTitle>
                              {t("gate.confirmList", {
                                count:
                                  selectedReport.summary.requiredConfirmations.length
                              })}
                            </AlertTitle>
                            <AlertDescription>
                              <ItemGroup className="gap-1.5">
                                {selectedReport.summary.requiredConfirmations.map(
                                  (item) => (
                                    <Item key={item.key} variant="muted" size="sm">
                                      <ItemContent className="min-w-0">
                                        <ItemTitle className="line-clamp-none flex flex-wrap items-center gap-1.5 text-xs">
                                          <Badge variant="outline">
                                            {t(statusLabelKey(item.status))}
                                          </Badge>
                                          <span>{item.label}</span>
                                          <span className="break-all font-mono text-[11px]">
                                            {item.key}
                                          </span>
                                        </ItemTitle>
                                        <ItemDescription className="break-words text-xs">
                                          {item.message}
                                        </ItemDescription>
                                      </ItemContent>
                                    </Item>
                                  )
                                )}
                              </ItemGroup>
                            </AlertDescription>
                          </Alert>
                        ) : null}

                        <div className="flex flex-wrap items-center gap-2">
                          <Select
                            value={checkFilter}
                            onValueChange={setCheckFilter}
                          >
                            <SelectTrigger
                              className="w-full sm:w-44"
                              aria-label={t("gate.checkFilterLabel")}
                            >
                              <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                              <SelectItem value="all">
                                {t("gate.allStatuses")}
                              </SelectItem>
                              <SelectItem value="pass">
                                {t("gate.statusPass")}
                              </SelectItem>
                              <SelectItem value="fail">
                                {t("gate.statusFail")}
                              </SelectItem>
                              <SelectItem value="review">
                                {t("gate.statusReview")}
                              </SelectItem>
                              <SelectItem value="unable">
                                {t("gate.statusUnable")}
                              </SelectItem>
                              <SelectItem value="not_checked">
                                {t("gate.statusNotChecked")}
                              </SelectItem>
                              <SelectItem value="not_applicable">
                                {t("gate.statusNotApplicable")}
                              </SelectItem>
                            </SelectContent>
                          </Select>
                          <Select
                            value={sourceFilter}
                            onValueChange={setSourceFilter}
                          >
                            <SelectTrigger
                              className="w-full sm:w-44"
                              aria-label={t("gate.sourceFilterLabel")}
                            >
                              <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                              <SelectItem value="all">
                                {t("gate.allSources")}
                              </SelectItem>
                              {checkSources.map((source) => (
                                <SelectItem key={source} value={source}>
                                  {source}
                                </SelectItem>
                              ))}
                            </SelectContent>
                          </Select>
                          <Select
                            value={categoryFilter}
                            onValueChange={setCategoryFilter}
                          >
                            <SelectTrigger
                              className="w-full sm:w-44"
                              aria-label={t("gate.categoryFilterLabel")}
                            >
                              <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                              <SelectItem value="all">
                                {t("gate.allCategories")}
                              </SelectItem>
                              {checkCategories.map((category) => (
                                <SelectItem key={category} value={category}>
                                  {category}
                                </SelectItem>
                              ))}
                            </SelectContent>
                          </Select>
                          <Select value={groupFilter} onValueChange={setGroupFilter}>
                            <SelectTrigger
                              className="w-full sm:w-44"
                              aria-label={t("gate.groupFilterLabel")}
                            >
                              <SelectValue />
                            </SelectTrigger>
                            <SelectContent>
                              <SelectItem value="all">
                                {t("gate.allGroups")}
                              </SelectItem>
                              <SelectItem value="schema">
                                {t("gate.groupSchema")}
                              </SelectItem>
                              <SelectItem value="parameter">
                                {t("gate.groupParameter")}
                              </SelectItem>
                              <SelectItem value="footprint">
                                {t("gate.groupFootprint")}
                              </SelectItem>
                              <SelectItem value="cross_source">
                                {t("gate.groupCross")}
                              </SelectItem>
                            </SelectContent>
                          </Select>
                          <Badge variant="outline">
                            {t("gate.filteredCount", {
                              count: filteredChecks.length
                            })}
                          </Badge>
                        </div>

                        {filteredChecks.length === 0 ? (
                          <FieldDescription>{t("gate.checksEmpty")}</FieldDescription>
                        ) : (
                          <>
                            <FieldSet className="gap-2">
                              <FieldLegend variant="legend">
                                {t("gate.dbChecksTitle", {
                                  count: databaseChecks.length
                                })}
                              </FieldLegend>
                              {databaseChecks.length === 0 ? (
                                <FieldDescription>
                                  {t("gate.groupEmpty")}
                                </FieldDescription>
                              ) : (
                                <ItemGroup className="gap-1.5">
                                  {databaseChecks.map((item) => (
                                    <CheckItemRow
                                      key={item.key}
                                      item={item}
                                      report={selectedReport}
                                    />
                                  ))}
                                </ItemGroup>
                              )}
                            </FieldSet>
                            <FieldSet className="gap-2">
                              <FieldLegend variant="legend">
                                {t("gate.footprintChecksTitle", {
                                  count: footprintCheckItems.length
                                })}
                              </FieldLegend>
                              {footprintCheckItems.length === 0 ? (
                                <FieldDescription>
                                  {t("gate.groupEmpty")}
                                </FieldDescription>
                              ) : (
                                <ItemGroup className="gap-1.5">
                                  {footprintCheckItems.map((item) => (
                                    <CheckItemRow
                                      key={item.key}
                                      item={item}
                                      report={selectedReport}
                                    />
                                  ))}
                                </ItemGroup>
                              )}
                            </FieldSet>
                          </>
                        )}

                        <FieldSet className="gap-2">
                          <FieldLegend variant="legend">
                            {t("gate.geometryTitle")}
                          </FieldLegend>
                          <GeometryPreview report={selectedReport} />
                        </FieldSet>
                      </>
                    )}
                  </>
                ) : (
                  <Alert>
                    <AlertTitle>{t("gate.noDraftSelected")}</AlertTitle>
                    <AlertDescription>{t("gate.noDraftSelectedDetail")}</AlertDescription>
                  </Alert>
                )
              ) : null}

              {step === "4" ? (
                selectedDraft ? (
                  <>
                    {commitResult ? (
                      <Alert
                        variant={
                          commitResult.severeWarnings.length > 0
                            ? "destructive"
                            : "default"
                        }
                      >
                        <AlertTitle>
                          {commitResult.severeWarnings.length > 0
                            ? t("gate.commitSevereTitle")
                            : t("gate.commitSuccessTitle")}
                        </AlertTitle>
                        <AlertDescription className="flex flex-col gap-2">
                          <span>
                            {t("gate.commitSuccessSummary", {
                              inserted: commitResult.insertedCount
                            })}
                          </span>
                          <ItemGroup className="gap-1.5">
                            {commitResult.results.map((item) => (
                              <Item
                                key={item.draftId}
                                variant="muted"
                                size="sm"
                              >
                                <ItemContent className="min-w-0">
                                  <ItemTitle className="line-clamp-none flex flex-wrap items-center gap-1.5 font-mono text-xs">
                                    <span>{item.mpn || item.draftId}</span>
                                    <Badge
                                      variant={
                                        item.status === "inserted"
                                          ? "secondary"
                                          : "destructive"
                                      }
                                    >
                                      {item.status === "inserted"
                                        ? t("gate.commitItemInserted", {
                                            id: item.insertedId ?? "-"
                                          })
                                        : t("gate.commitItemPromotionFailed")}
                                    </Badge>
                                  </ItemTitle>
                                  <ItemDescription className="line-clamp-none flex flex-col gap-0.5 break-words text-xs">
                                    {item.datasheetArchive ? (
                                      <span>
                                        {t("gate.commitArchive", {
                                          status: item.datasheetArchive.status,
                                          message: item.datasheetArchive.message
                                        })}
                                      </span>
                                    ) : null}
                                    {item.promotion ? (
                                      <span>
                                        {t("gate.commitPromotion", {
                                          status: item.promotion.status,
                                          message: item.promotion.message
                                        })}
                                      </span>
                                    ) : null}
                                    {item.auditPath ? (
                                      <span className="break-all font-mono text-[11px]">
                                        {t("gate.commitAudit", {
                                          path: item.auditPath
                                        })}
                                      </span>
                                    ) : null}
                                  </ItemDescription>
                                </ItemContent>
                              </Item>
                            ))}
                          </ItemGroup>
                          {commitResult.severeWarnings.length > 0 ? (
                            <div className="flex flex-col gap-1">
                              <span className="text-xs font-medium">
                                {t("gate.commitSevere")}
                              </span>
                              {commitResult.severeWarnings.map((warning, index) => (
                                <span key={index} className="break-words text-xs">
                                  {warning}
                                </span>
                              ))}
                            </div>
                          ) : null}
                        </AlertDescription>
                      </Alert>
                    ) : null}

                    <FieldSet className="gap-2">
                      <FieldLegend variant="legend">
                        {t("gate.draftSelectorTitle", { count: drafts.length })}
                      </FieldLegend>
                      <ItemGroup className="gap-1.5">
                        {drafts.map((draft) => {
                          const selected = draft.draftId === selectedDraft.draftId;
                          return (
                            <Item
                            key={draft.draftId}
                            role="button"
                            tabIndex={0}
                            variant={selected ? "outline" : "muted"}
                            size="sm"
                            className={cn(
                              "cursor-pointer text-left",
                              selected && "ring-1 ring-primary"
                            )}
                            onClick={() => setSelectedDraftId(draft.draftId)}
                            onKeyDown={(event) => {
                              if (event.key === "Enter" || event.key === " ") {
                                event.preventDefault();
                                setSelectedDraftId(draft.draftId);
                              }
                            }}
                          >
                              <ItemContent className="min-w-0">
                                  <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 font-mono text-xs">
                                    <span>{draft.input.mpn || "-"}</span>
                                    <Badge variant={draftStatusVariant(draft.status)}>
                                      {t(draftStatusLabelKey(draft.status))}
                                    </Badge>
                                  </ItemTitle>
                                  <ItemDescription className="text-xs">
                                    {draft.input.lcscCode || "-"}
                                  </ItemDescription>
                                </ItemContent>
                                <ItemActions>
                                  <Button
                                    type="button"
                                    size="icon-sm"
                                    variant="ghost"
                                    disabled={
                                      actionBusy !== null ||
                                      draft.status === "inserted" ||
                                      draft.status === "committed_promotion_failed"
                                    }
                                    aria-label={t("gate.removeDraft")}
                                    title={t("gate.removeDraft")}
                                    onClick={(event) => {
                                      event.stopPropagation();
                                      void handleDiscardDraft(draft.draftId);
                                    }}
                                  >
                                    ×
                                  </Button>
                                </ItemActions>
                          </Item>
                          );
                        })}
                      </ItemGroup>
                      <FieldDescription>{t("gate.step4Hint")}</FieldDescription>
                    </FieldSet>

                    <FieldSet className="gap-2">
                      <FieldLegend variant="legend">{t("gate.fieldsTitle")}</FieldLegend>
                      <FieldDescription>{t("gate.fieldsHint")}</FieldDescription>
                      {selectedDraft.datasheet.stagedPath ||
                      selectedDraft.datasheet.archiveTarget ? (
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="break-all font-mono text-xs text-muted-foreground">
                            {selectedDraft.datasheet.stagedPath ??
                              selectedDraft.datasheet.archiveTarget}
                          </span>
                          <Button
                            type="button"
                            variant="outline"
                            disabled={actionBusy !== null}
                            onClick={() =>
                              void handleRevealPath(
                                selectedDraft.datasheet.stagedPath ??
                                  selectedDraft.datasheet.archiveTarget
                              )
                            }
                          >
                            {t("gate.openDatasheetLocation")}
                          </Button>
                        </div>
                      ) : null}
                      {columnsError ? (
                        <Alert variant="destructive">
                          <AlertTitle>{t("gate.errorTitle")}</AlertTitle>
                          <AlertDescription>{columnsError}</AlertDescription>
                        </Alert>
                      ) : null}
                      {columnsLoading ? (
                        <FieldDescription>{t("gate.columnsLoading")}</FieldDescription>
                      ) : (
                        <>
                          <div className="flex flex-wrap items-center gap-1.5">
                            {selectedDraft.blockers.length > 0 ? (
                              <Badge variant="destructive">
                                {t("gate.draftBlockersBadge", {
                                  count: selectedDraft.blockers.length
                                })}
                              </Badge>
                            ) : null}
                            {selectedDraft.previewErrors.length > 0 ? (
                              <Badge variant="destructive">
                                {t("gate.fieldErrorsBadge", {
                                  count: selectedDraft.previewErrors.length
                                })}
                              </Badge>
                            ) : null}
                            {selectedReport ? (
                              <Badge
                                variant={
                                  selectedReport.summary.overallStatus === "ready"
                                    ? "secondary"
                                    : "destructive"
                                }
                              >
                                {selectedReport.summary.overallStatus === "ready"
                                  ? t("gate.reportReady")
                                  : t("gate.reportBlocked")}
                              </Badge>
                            ) : (
                              <Badge variant="outline">
                                {t("gate.reportMissing")}
                              </Badge>
                            )}
                          </div>
                          {selectedDraft.input.manualDatasheetPath ? (
                            <FieldDescription className="break-all font-mono text-xs">
                              {t("gate.manualDatasheetApplied", {
                                path: selectedDraft.input.manualDatasheetPath
                              })}
                            </FieldDescription>
                          ) : null}
                          <FieldGroup className="gap-3">
                            {writableColumns.map((column) => {
                              const columnName = column.name;
                              const errors = fieldErrors.filter(
                                (issue) => issue.column === columnName
                              );
                              const warnings = fieldWarnings.filter(
                                (issue) => issue.column === columnName
                              );
                              const source = selectedDraft.fieldSources[columnName];
                              return (
                                <EntryField
                                  key={columnName}
                                  column={column}
                                  value={fieldDrafts[columnName] ?? null}
                                  onChange={(value) =>
                                    setFieldDrafts((prev) => ({
                                      ...prev,
                                      [columnName]: value
                                    }))
                                  }
                                  errors={errors}
                                  warnings={warnings}
                                  disabled={
                                    actionBusy !== null ||
                                    selectedDraft.status === "inserted" ||
                                    selectedDraft.status ===
                                      "committed_promotion_failed"
                                  }
                                  badges={
                                    source ? (
                                      <Badge variant="outline">
                                        {t("gate.fieldSource", {
                                          label: source.label || source.origin
                                        })}
                                      </Badge>
                                    ) : null
                                  }
                                />
                              );
                            })}
                          </FieldGroup>
                          <div className="flex flex-wrap items-center gap-2">
                            <Button
                              type="button"
                              variant="outline"
                              disabled={
                                actionBusy !== null ||
                                writableColumns.length === 0 ||
                                selectedDraft.status === "inserted" ||
                                selectedDraft.status === "committed_promotion_failed"
                              }
                              onClick={() => void handleSaveFields()}
                            >
                              {actionBusy === "update" ||
                              actionBusy === `validate:${selectedDraft.draftId}`
                                ? t("gate.fieldsSaving")
                                : t("gate.fieldsSave")}
                            </Button>
                          </div>
                        </>
                      )}
                    </FieldSet>

                    <FieldSet className="gap-2">
                      <FieldLegend variant="legend">
                        {t("gate.confirmTitle", {
                          count: batchRequiredConfirmations.length
                        })}
                      </FieldLegend>
                      <FieldDescription>{t("gate.confirmHint")}</FieldDescription>
                      {batchRequiredConfirmations.length === 0 ? (
                        <FieldDescription>
                          {t("gate.confirmEmpty")}
                        </FieldDescription>
                      ) : (
                        <ItemGroup className="gap-2">
                          {batchRequiredConfirmations.map((item) => {
                            const inputId = `cis-gate-confirm-${item.key}`;
                            return (
                              <Item key={item.key} variant="outline" size="sm">
                                <ItemContent className="min-w-0">
                                  <ItemTitle className="line-clamp-none flex flex-wrap items-center gap-1.5 text-xs">
                                    <Badge variant="outline">
                                      {t(statusLabelKey(item.status))}
                                    </Badge>
                                    <span>{item.label}</span>
                                    <span className="break-all font-mono text-[11px]">
                                      {item.key}
                                    </span>
                                  </ItemTitle>
                                  <ItemDescription className="break-words text-xs">
                                    {item.message}
                                  </ItemDescription>
                                  <Field>
                                    <FieldLabel htmlFor={inputId}>
                                      {t("gate.confirmLabel", {
                                        label: item.label
                                      })}
                                    </FieldLabel>
                                    <Input
                                      id={inputId}
                                      value={confirmReasons[item.key] ?? ""}
                                      onChange={(event) =>
                                        setConfirmReasons((prev) => ({
                                          ...prev,
                                          [item.key]: event.target.value
                                        }))
                                      }
                                      placeholder={t("gate.confirmPlaceholder")}
                                      disabled={actionBusy !== null}
                                    />
                                  </Field>
                                </ItemContent>
                              </Item>
                            );
                          })}
                        </ItemGroup>
                      )}
                      {archiveExceptionAllowed ? (
                        <Field>
                          <FieldLabel htmlFor="cis-gate-archive-exception">
                            {t("gate.archiveExceptionLabel")}
                          </FieldLabel>
                          <Input
                            id="cis-gate-archive-exception"
                            value={confirmReasons[ARCHIVE_EXCEPTION_KEY] ?? ""}
                            onChange={(event) =>
                              setConfirmReasons((prev) => ({
                                ...prev,
                                [ARCHIVE_EXCEPTION_KEY]: event.target.value
                              }))
                            }
                            placeholder={t("gate.archiveExceptionPlaceholder")}
                            disabled={actionBusy !== null}
                          />
                          <FieldDescription>
                            {t("gate.archiveExceptionHint")}
                          </FieldDescription>
                        </Field>
                      ) : null}
                    </FieldSet>

                    <Alert
                      variant={
                        selectedDraft.status === "ready" &&
                        selectedReport?.status === "ready"
                          ? "default"
                          : "destructive"
                      }
                    >
                      <AlertTitle>
                        {selectedDraft.status === "ready" &&
                        selectedReport?.status === "ready"
                          ? t("gate.readyToCommit")
                          : t("gate.notReadyToCommit")}
                      </AlertTitle>
                      <AlertDescription>
                        {t("gate.commitBatchHint", {
                          ready: readyDrafts.length,
                          total: drafts.length
                        })}
                      </AlertDescription>
                    </Alert>

                    <div className="flex flex-wrap items-center gap-2">
                      <Button
                        type="button"
                        disabled={
                          readOnlyBlocked ||
                          actionBusy !== null ||
                          !canSubmitSingle ||
                          selectedDraft.status === "inserted" ||
                          selectedDraft.status === "committed_promotion_failed"
                        }
                        onClick={() => void handleCommit(false)}
                      >
                        {actionBusy === `commit:${selectedDraft.draftId}`
                          ? t("gate.committing")
                          : t("gate.commitSelected")}
                      </Button>
                      <Button
                        type="button"
                        variant="outline"
                        disabled={
                          readOnlyBlocked ||
                          actionBusy !== null ||
                          !canSubmitBatch ||
                          !batchCanCommit
                        }
                        onClick={() => void handleCommit(true)}
                      >
                        {actionBusy === "commit:batch"
                          ? t("gate.committing")
                          : t("gate.commitBatch", {
                              count: readyDrafts.length
                            })}
                      </Button>
                    </div>
                    {readOnlyBlocked ? (
                      <FieldDescription>{t("gate.readOnlyBlocked")}</FieldDescription>
                    ) : null}
                  </>
                ) : (
                  <Alert>
                    <AlertTitle>{t("gate.noDraftSelected")}</AlertTitle>
                    <AlertDescription>{t("gate.noDraftSelectedDetail")}</AlertDescription>
                  </Alert>
                )
              ) : null}
            </FieldGroup>
          </ScrollArea>
        </Tabs>

        <DialogFooter className="shrink-0">
          {step === "1" ? (
            <Button
              type="button"
              variant="outline"
              disabled={drafts.length === 0}
              onClick={() => setStep("2")}
            >
              {t("gate.goStep2")}
            </Button>
          ) : null}
          {step === "2" ? (
            <>
              <Button type="button" variant="outline" onClick={() => setStep("1")}>
                {t("gate.prev")}
              </Button>
              <Button
                type="button"
                disabled={!selectedDraft}
                onClick={() => setStep("3")}
              >
                {t("gate.next")}
              </Button>
            </>
          ) : null}
          {step === "3" ? (
            <>
              <Button type="button" variant="outline" onClick={() => setStep("2")}>
                {t("gate.prev")}
              </Button>
              <Button
                type="button"
                disabled={!selectedDraft}
                onClick={() => setStep("4")}
              >
                {t("gate.next")}
              </Button>
            </>
          ) : null}
          {step === "4" ? (
            <Button type="button" variant="outline" onClick={() => setStep("3")}>
              {t("gate.prev")}
            </Button>
          ) : null}
          <Button type="button" variant="ghost" onClick={() => onOpenChange(false)}>
            {t("gate.close")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
