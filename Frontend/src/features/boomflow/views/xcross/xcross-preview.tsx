import { useTranslation } from "react-i18next";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from "@/components/ui/empty";
import { FieldDescription, FieldLabel } from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import {
  Item,
  ItemDescription,
  ItemGroup,
  ItemTitle
} from "@/components/ui/item";
import { SHADCN_ITEM_RADIUS } from "@/features/boomflow/constants";
import type {
  XCrossApplyResult,
  XCrossDisplayUnit,
  XCrossImpedanceKind,
  XCrossPreview
} from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

import {
  formatDisplayNumber,
  IMPEDANCE_KIND_OPTIONS
} from "./xcross-model";

function kindLabel(
  kind: XCrossImpedanceKind | string,
  t: (key: string, options?: Record<string, unknown>) => string
): string {
  const found = IMPEDANCE_KIND_OPTIONS.find((option) => option.value === kind);
  return found ? t(found.labelKey) : kind;
}

function layerStatusVariant(status: string): "default" | "secondary" | "outline" {
  if (status === "added") return "default";
  if (status === "updated") return "secondary";
  return "outline";
}

function applyLayerStatusVariant(status: string): "secondary" | "destructive" | "outline" {
  if (status === "updated" || status === "added" || status === "applied") return "secondary";
  if (status === "failed") return "destructive";
  return "outline";
}

function applyRowStatusVariant(status: string): "secondary" | "destructive" | "outline" {
  if (status === "applied") return "secondary";
  if (status === "failed") return "destructive";
  return "outline";
}

export interface XCrossPreviewPanelProps {
  preview: XCrossPreview | null;
  previewError: string | null;
  stale: boolean;
  previewing: boolean;
  applying: boolean;
  canGenerate: boolean;
  canApply: boolean;
  refreshDrc: boolean;
  bridgeAvailable: boolean;
  unit: XCrossDisplayUnit;
  applyResult: XCrossApplyResult | null;
  applyError: string | null;
  onRefreshDrcChange: (checked: boolean) => void;
  onGenerate: () => void;
  onApply: () => void;
}

export function XCrossPreviewPanel({
  preview,
  previewError,
  stale,
  previewing,
  applying,
  canGenerate,
  canApply,
  refreshDrc,
  bridgeAvailable,
  unit,
  applyResult,
  applyError,
  onRefreshDrcChange,
  onGenerate,
  onApply
}: XCrossPreviewPanelProps) {
  const { t } = useTranslation("xcross");

  const actionLabel = (action: string) =>
    t(`preview.actions.${action}`, { defaultValue: action });

  const busy = previewing || applying;
  const addedLayerCount = preview
    ? preview.layers.filter((layer) => layer.status === "added").length
    : 0;
  const targetCopperLayerCount = preview
    ? preview.layers.filter((layer) => {
        const type = layer.layerType.trim().toUpperCase();
        return type === "CONDUCTOR" || type === "PLANE";
      }).length
    : 0;

  return (
    <>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="default"
            variant="outline"
            disabled={!canGenerate || busy}
            onClick={onGenerate}
          >
            <IconPlaceholder
              lucide={previewing ? "Loader2" : "RotateCw"}
              hugeicons={previewing ? "Loading03Icon" : "Refresh01Icon"}
              remixicon={previewing ? "RiLoader4Line" : "RiRefreshLine"}
              className={previewing ? "animate-spin" : undefined}
            />
            {previewing ? t("preview.generating") : t("preview.generate")}
          </Button>
          <Button type="button" size="default" disabled={!canApply || busy} onClick={onApply}>
            <IconPlaceholder
              lucide={applying ? "Loader2" : "Upload"}
              hugeicons={applying ? "Loading03Icon" : "Upload01Icon"}
              remixicon={applying ? "RiLoader4Line" : "RiUploadLine"}
              className={applying ? "animate-spin" : undefined}
            />
            {applying ? t("preview.applying") : t("preview.apply")}
          </Button>
        </div>
        <div className="flex items-center gap-2">
          <Checkbox
            id="xcross-refresh-drc"
            checked={refreshDrc}
            disabled={busy}
            onCheckedChange={(value) => onRefreshDrcChange(value === true)}
          />
          <FieldLabel htmlFor="xcross-refresh-drc">{t("preview.refreshDrc")}</FieldLabel>
        </div>
      </div>
      <FieldDescription>{t("preview.refreshDrcHint")}</FieldDescription>

      {!bridgeAvailable ? (
        <Alert>
          <AlertTitle>{t("status.bridgeTitle")}</AlertTitle>
          <AlertDescription>{t("status.bridgeUnavailable")}</AlertDescription>
        </Alert>
      ) : null}

      {applyError ? (
        <Alert variant="destructive">
          <AlertTitle>{t("apply.errorTitle")}</AlertTitle>
          <AlertDescription className="break-words">{applyError}</AlertDescription>
        </Alert>
      ) : null}

      {previewError ? (
        <Alert variant="destructive">
          <AlertTitle>{t("preview.errorTitle")}</AlertTitle>
          <AlertDescription className="break-words">{previewError}</AlertDescription>
        </Alert>
      ) : null}

      {stale && preview ? (
        <Alert>
          <AlertTitle>{t("preview.staleTitle")}</AlertTitle>
          <AlertDescription>{t("preview.staleDescription")}</AlertDescription>
        </Alert>
      ) : null}

      {applyResult ? (
        <div
          className={cn(
            "flex flex-col gap-2 border border-border p-3",
            SHADCN_ITEM_RADIUS
          )}
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <IconPlaceholder
                lucide={applyResult.ok ? "Check" : "Info"}
                hugeicons={applyResult.ok ? "Tick02Icon" : "InformationCircleIcon"}
                remixicon={applyResult.ok ? "RiCheckLine" : "RiInformationLine"}
              />
              <span className="text-sm font-medium">{t("apply.title")}</span>
            </div>
            <Badge variant={applyResult.ok ? "secondary" : "destructive"}>
              {applyResult.ok ? t("apply.badgeOk") : t("apply.badgeIssues")}
            </Badge>
          </div>

          <div className="grid grid-cols-1 gap-1 text-xs text-muted-foreground sm:grid-cols-2">
            <span>
              {t("apply.layerStats", {
                updated: applyResult.layerSummary.updated,
                added: applyResult.layerSummary.added ?? 0,
                failed: applyResult.layerSummary.failed,
                skipped: applyResult.layerSummary.skipped
              })}
            </span>
            <span>
              {t("apply.rowStats", {
                applied: applyResult.impedanceSummary.applied,
                failed: applyResult.impedanceSummary.failed,
                skipped: applyResult.impedanceSummary.skipped
              })}
            </span>
            <span>
              {t("apply.thickness", {
                before: formatDisplayNumber(applyResult.totalThicknessBeforeMil, unit),
                after: formatDisplayNumber(applyResult.totalThicknessAfterMil, unit),
                unit
              })}
            </span>
            <span>
              {applyResult.designModified ? t("apply.designModified") : t("apply.designUnmodified")}
            </span>
            <span>
              {t("apply.drcRefresh", {
                state: applyResult.drcRefresh.attempted
                  ? applyResult.drcRefresh.ok
                    ? t("apply.drcOk", { errors: applyResult.drcRefresh.errorCount })
                    : t("apply.drcFailed")
                  : t("apply.drcNotAttempted")
              })}
            </span>
            <span>{applyResult.changed ? t("apply.changed") : t("apply.unchanged")}</span>
            {applyResult.routingPreserved !== undefined ? (
              <span>
                {t(
                  applyResult.routingPreserved
                    ? "apply.routingPreserved"
                    : "apply.routingChanged"
                )}
              </span>
            ) : null}
          </div>

          {applyResult.error ? (
            <Alert variant="destructive">
              <AlertTitle>{t("apply.errorTitle")}</AlertTitle>
              <AlertDescription className="break-words">{applyResult.error}</AlertDescription>
            </Alert>
          ) : null}

          <div className="flex flex-col gap-0.5 text-xs text-muted-foreground">
            <span className="break-all">
              {t("apply.backupPath", { path: applyResult.backupPath || "-" })}
            </span>
            <span className="break-all">
              {t("apply.designPath", { path: applyResult.designPath || "-" })}
            </span>
          </div>

          {(applyResult.preflightWarnings ?? []).length > 0 ? (
            <Alert>
              <AlertTitle>{t("preview.warningsTitle")}</AlertTitle>
              <AlertDescription>
                <ul className="list-disc space-y-0.5 pl-4 text-xs">
                  {(applyResult.preflightWarnings ?? []).map((warning, index) => (
                    <li key={`${index}-${warning}`} className="break-words">
                      {warning}
                    </li>
                  ))}
                </ul>
              </AlertDescription>
            </Alert>
          ) : null}

          {applyResult.layers.length > 0 ? (
            <div className="flex flex-col gap-1.5">
              <h4 className="text-xs font-medium text-foreground">
                {t("apply.layersTitle")}
              </h4>
              <ItemGroup>
                {applyResult.layers.map((layer) => (
                  <Item
                    key={`apply-layer-${layer.position}`}
                    variant="muted"
                    size="sm"
                    className="flex-col items-stretch gap-1"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <ItemTitle>
                        {t("apply.layerItem", {
                          index: layer.position + 1,
                          name: layer.name || t("layer.unnamed"),
                          type: layer.layerType || "-"
                        })}
                      </ItemTitle>
                      <Badge variant={applyLayerStatusVariant(layer.status)}>
                        {t(`apply.layerStatus.${layer.status}`, {
                          defaultValue: layer.status
                        })}
                      </Badge>
                    </div>
                    {layer.materialAction ? (
                      <ItemDescription>
                        {t("apply.materialAction", { action: layer.materialAction })}
                      </ItemDescription>
                    ) : null}
                    {layer.reason ? <ItemDescription>{layer.reason}</ItemDescription> : null}
                    {layer.error ? (
                      <p className="break-words text-xs text-destructive">{layer.error}</p>
                    ) : null}
                    {layer.mismatches.length > 0 ? (
                      <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                        {layer.mismatches.map((mismatch) => (
                          <li key={mismatch.field} className="break-all">
                            {t("preview.diffLine", {
                              field: mismatch.field,
                              before: mismatch.expected,
                              after: mismatch.actual
                            })}
                          </li>
                        ))}
                      </ul>
                    ) : null}
                  </Item>
                ))}
              </ItemGroup>
            </div>
          ) : null}

          {applyResult.impedanceRows.length > 0 ? (
            <div className="flex flex-col gap-1.5">
              <h4 className="text-xs font-medium text-foreground">
                {t("apply.rowsTitle")}
              </h4>
              <ItemGroup>
                {applyResult.impedanceRows.map((row, index) => (
                  <Item
                    key={`apply-row-${row.id}-${index}`}
                    variant="muted"
                    size="sm"
                    className="flex-col items-stretch gap-1"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <ItemTitle>
                        {row.id}
                        {row.type ? ` · ${kindLabel(row.type, t)}` : ""}
                      </ItemTitle>
                      <div className="flex flex-wrap items-center gap-1">
                        {row.action ? (
                          <Badge variant="outline">{actionLabel(row.action)}</Badge>
                        ) : null}
                        <Badge variant={applyRowStatusVariant(row.status)}>
                          {t(`apply.rowStatus.${row.status}`, { defaultValue: row.status })}
                        </Badge>
                      </div>
                    </div>
                    {row.ecsetName ? (
                      <ItemDescription className="break-all">
                        {t("apply.ecset", {
                          name: row.ecsetName,
                          symbol: row.ecsetSymbol || "-",
                          value: row.ecsetValue || "-",
                          readback: row.ecsetReadback || "-"
                        })}
                      </ItemDescription>
                    ) : null}
                    {row.physicalCset || row.spacingCset ? (
                      <ItemDescription className="break-all">
                        {t("apply.csets", {
                          physical: row.physicalCset || "-",
                          spacing: row.spacingCset || "-"
                        })}
                      </ItemDescription>
                    ) : null}
                    {row.netclassName || row.groundNetclassName ? (
                      <ItemDescription className="break-all">
                        {t("apply.netclasses", {
                          netclass: row.netclassName || "-",
                          ground: row.groundNetclassName || "-"
                        })}
                      </ItemDescription>
                    ) : null}
                    {typeof row.matchedCount === "number" ? (
                      <ItemDescription>
                        {t("apply.matched", {
                          matched: row.matchedCount,
                          bound: row.boundNets?.length ?? 0,
                          moved: row.moved?.length ?? 0
                        })}
                      </ItemDescription>
                    ) : null}
                    {(row.matchedNets ?? []).length > 0 ? (
                      <ItemDescription className="break-all">
                        {t("apply.matchedDetail", {
                          nets: (row.matchedNets ?? []).slice(0, 12).join(", "),
                          more: Math.max(0, (row.matchedNets ?? []).length - 12)
                        })}
                      </ItemDescription>
                    ) : null}
                    {(row.warnings ?? []).length > 0 ? (
                      <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                        {(row.warnings ?? []).map((warning, warningIndex) => (
                          <li key={`w-${warningIndex}-${warning}`} className="break-words">
                            {warning}
                          </li>
                        ))}
                      </ul>
                    ) : null}
                    {(row.errors ?? []).length > 0 ? (
                      <ul className="list-disc space-y-0.5 pl-4 text-xs text-destructive">
                        {(row.errors ?? []).map((errorItem, errorIndex) => (
                          <li key={`e-${errorIndex}-${errorItem}`} className="break-words">
                            {errorItem}
                          </li>
                        ))}
                      </ul>
                    ) : null}
                    {(row.notes ?? []).length > 0 ? (
                      <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                        {(row.notes ?? []).map((note, noteIndex) => (
                          <li key={`n-${noteIndex}-${note}`} className="break-words">
                            {note}
                          </li>
                        ))}
                      </ul>
                    ) : null}
                    {row.error ? (
                      <p className="break-words text-xs text-destructive">{row.error}</p>
                    ) : null}
                  </Item>
                ))}
              </ItemGroup>
            </div>
          ) : null}
        </div>
      ) : null}

      {preview ? (
        <div className={cn("flex flex-col gap-3", stale && "opacity-60")}>
          <div className="flex flex-col gap-0.5 text-xs text-muted-foreground">
            <span className="break-all">
              {t("preview.designSummary", {
                design: preview.designName || "-",
                path: preview.designPath || "-"
              })}
            </span>
            <span>
              {t("preview.boardSummary", {
                layers: preview.layerCount,
                copper: preview.copperLayerCount,
                units: preview.units || "-",
                accuracy: preview.accuracy
              })}
            </span>
            <span>
              {t("preview.targetSummary", {
                layers: preview.layers.length,
                copper: targetCopperLayerCount
              })}
            </span>
            <span>
              {t("preview.thicknessSummary", {
                before: formatDisplayNumber(preview.totalBeforeMil, unit),
                after: formatDisplayNumber(preview.totalAfterMil, unit),
                unit,
                dir: preview.backupDir || "-"
              })}
            </span>
          </div>

          {preview.blockers.length > 0 ? (
            <Alert variant="destructive">
              <AlertTitle>{t("preview.blockersTitle")}</AlertTitle>
              <AlertDescription>
                <ul className="list-disc space-y-0.5 pl-4 text-xs">
                  {preview.blockers.map((issue, index) => (
                    <li key={`${issue.code}-${index}`} className="break-words">
                      {t("preview.blockerLine", {
                        code: issue.code,
                        message: issue.message
                      })}
                    </li>
                  ))}
                </ul>
              </AlertDescription>
            </Alert>
          ) : null}

          {preview.warnings.length > 0 ? (
            <Alert>
              <AlertTitle>{t("preview.warningsTitle")}</AlertTitle>
              <AlertDescription>
                <ul className="list-disc space-y-0.5 pl-4 text-xs">
                  {preview.warnings.map((warning, index) => (
                    <li key={`${index}-${warning}`} className="break-words">
                      {warning}
                    </li>
                  ))}
                </ul>
              </AlertDescription>
            </Alert>
          ) : null}

          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-sm font-medium">{t("preview.layersTitle")}</h3>
              <div className="flex flex-wrap items-center gap-1">
                {addedLayerCount > 0 ? (
                  <Badge>{t("preview.addedBadge", { count: addedLayerCount })}</Badge>
                ) : null}
                <Badge variant="outline">{preview.layers.length}</Badge>
              </div>
            </div>
            <ItemGroup>
              {preview.layers.map((layer) => (
                <Item
                  key={`plan-layer-${layer.position}`}
                  variant="outline"
                  className="flex-col items-stretch gap-1"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <ItemTitle>
                      {t("preview.layerTitle", {
                        index: layer.position + 1,
                        name: layer.name || t("layer.unnamed"),
                        type: layer.layerType || "-"
                      })}
                    </ItemTitle>
                    <Badge variant={layerStatusVariant(layer.status)}>
                      {t(`preview.layerStatus.${layer.status}`, {
                        defaultValue: layer.status
                      })}
                    </Badge>
                  </div>
                  {layer.status === "added" ? (
                    <>
                      <ItemDescription>{t("preview.addedNote")}</ItemDescription>
                      {layer.diffs.length > 0 ? (
                        <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                          {layer.diffs.map((diff) => (
                            <li key={`${diff.field}-added`} className="break-all">
                              {t("preview.diffLineAdded", {
                                field: diff.field,
                                after: diff.after
                              })}
                            </li>
                          ))}
                        </ul>
                      ) : null}
                    </>
                  ) : (
                    <>
                      {layer.templateName &&
                      layer.templateName.trim().toUpperCase() !==
                        layer.name.trim().toUpperCase() ? (
                        <ItemDescription>
                          {t("preview.renameNote", {
                            from: layer.name || "-",
                            to: layer.templateName
                          })}
                        </ItemDescription>
                      ) : null}
                      {layer.diffs.length === 0 ? (
                        <ItemDescription>{t("preview.noDiff")}</ItemDescription>
                      ) : (
                        <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                          {layer.diffs.map((diff) => (
                            <li key={diff.field} className="break-all">
                              {t("preview.diffLine", {
                                field: diff.field,
                                before: diff.before,
                                after: diff.after
                              })}
                            </li>
                          ))}
                        </ul>
                      )}
                    </>
                  )}
                </Item>
              ))}
            </ItemGroup>
          </div>

          <div className="flex flex-col gap-2">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-sm font-medium">{t("preview.rowsTitle")}</h3>
              <Badge variant="outline">{preview.impedanceRows.length}</Badge>
            </div>
            {preview.impedanceRows.length === 0 ? (
              <Empty className={cn("border border-dashed border-border py-6", SHADCN_ITEM_RADIUS)}>
                <EmptyHeader>
                  <EmptyTitle>{t("preview.noRowsTitle")}</EmptyTitle>
                  <EmptyDescription>{t("preview.noRowsDescription")}</EmptyDescription>
                </EmptyHeader>
              </Empty>
            ) : (
              <ItemGroup>
                {preview.impedanceRows.map((row) => (
                  <Item
                    key={`plan-row-${row.id}`}
                    variant="outline"
                    className="flex-col items-stretch gap-1"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <ItemTitle>
                        {row.id} · {kindLabel(row.type, t)}
                      </ItemTitle>
                      <div className="flex flex-wrap items-center gap-1">
                        {row.primaryEffective ? (
                          <Badge variant="secondary">{t("impedance.primaryBadge")}</Badge>
                        ) : null}
                        {!row.enabled ? (
                          <Badge variant="outline">{t("impedance.disabledBadge")}</Badge>
                        ) : null}
                        <Badge variant="outline">{actionLabel(row.action)}</Badge>
                      </div>
                    </div>
                    <ItemDescription>
                      {t("preview.rowStack", {
                        signal: row.signalLayer || "-",
                        reference: row.referenceLayer || "-",
                        width: formatDisplayNumber(row.traceWidthMil, unit),
                        spacing: formatDisplayNumber(row.spacingMil, unit),
                        unit,
                        target: row.targetOhm,
                        tolerance: row.tolerancePercent
                      })}
                    </ItemDescription>
                    {row.enabled ? (
                      <ItemDescription className="break-all">
                        {row.matchedCount > 0
                          ? t("preview.rowMatched", {
                              count: row.matchedCount,
                              nets: row.matchedNets.slice(0, 8).join(", "),
                              moreSuffix:
                                row.matchedCount > 8
                                  ? t("preview.moreNets", { count: row.matchedCount - 8 })
                                  : ""
                            })
                          : t("preview.rowMatchedNone")}
                      </ItemDescription>
                    ) : null}
                    {row.type === "coplanar" && row.enabled ? (
                      row.groundNetFound === true ? (
                        <ItemDescription>
                          {t("preview.groundFound", {
                            netclass: row.groundNetClass || "-"
                          })}
                        </ItemDescription>
                      ) : row.groundNetFound === false ? (
                        <ItemDescription>{t("preview.groundMissing")}</ItemDescription>
                      ) : null
                    ) : null}
                    {row.warnings.length > 0 ? (
                      <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                        {row.warnings.map((warning, index) => (
                          <li key={`${index}-${warning}`} className="break-words">
                            {warning}
                          </li>
                        ))}
                      </ul>
                    ) : null}
                  </Item>
                ))}
              </ItemGroup>
            )}
          </div>
        </div>
      ) : !previewError ? (
        <Empty className={cn("border border-dashed border-border py-8", SHADCN_ITEM_RADIUS)}>
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconPlaceholder
                lucide="TableProperties"
                hugeicons="Table01Icon"
                remixicon="RiTableView"
              />
            </EmptyMedia>
            <EmptyTitle>{t("preview.emptyTitle")}</EmptyTitle>
            <EmptyDescription>{t("preview.emptyDescription")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : null}
    </>
  );
}
