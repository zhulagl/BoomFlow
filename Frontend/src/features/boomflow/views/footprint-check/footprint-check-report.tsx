import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle
} from "@/components/ui/card";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from "@/components/ui/empty";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Item, ItemDescription, ItemTitle } from "@/components/ui/item";
import { ScrollArea } from "@/components/ui/scroll-area";
import { SHADCN_ITEM_RADIUS } from "@/features/boomflow/constants";
import type { FcEvaluationReport, FcGroupResult } from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

import { FcStatusBadge } from "./footprint-check-common";
import { useFootprintCheckWorkspace } from "./footprint-check-context";
import {
  displayComparisonLabel,
  exposedPinLabelsFromPins,
  formatStandardRefText,
  formatTimestamp,
  isExposedPadParamKey,
  localizeCategory,
  localizeDatum,
  localizeReason,
  localizeStandardSource,
  localizeWarning,
  standardRefHasContent,
  standardRefsHaveContent,
  statusSortRank,
  summarizeReportCategories,
  summarizeReportSources
} from "./footprint-check-model";

const STATUS_COUNT_ENTRIES: Array<{
  status: "pass" | "fail" | "review" | "unable" | "not_checked";
  countKey: keyof FcEvaluationReport["statusCounts"];
}> = [
  { status: "pass", countKey: "pass" },
  { status: "fail", countKey: "fail" },
  { status: "review", countKey: "review" },
  { status: "unable", countKey: "unable" },
  { status: "not_checked", countKey: "notChecked" }
];

function SpinnerIcon({ className }: { className?: string }) {
  return (
    <IconPlaceholder
      lucide="Loader2"
      hugeicons="Loading03Icon"
      remixicon="RiLoader4Line"
      className={className}
    />
  );
}

function hasOverlayReview(group: FcGroupResult): boolean {
  return Boolean(
    group.overlayReview &&
      (group.overlayReview.status || group.overlayReview.note.trim())
  );
}

export function FootprintCheckReportPanel() {
  const ws = useFootprintCheckWorkspace();
  const {
    t,
    lang,
    bridgeAvailable,
    snapshot,
    reading,
    readError,
    readBoard,
    report,
    reportStale,
    runCheck,
    currentBoundCount,
    exportReport,
    working
  } = ws;

  const info = report ?? snapshot;

  if (!info) {
    const description = reading
      ? t("board.reading")
      : !bridgeAvailable
        ? t("board.bridgeUnavailableDescription")
        : readError
          ? readError.text
          : t("report.noBoardDescription");
    return (
      <Card className="flex min-h-0 flex-1 flex-col">
        <CardContent className="flex min-h-0 flex-1 items-center justify-center">
          <Empty className="max-w-md">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <IconPlaceholder
                  lucide="FileText"
                  hugeicons="File01Icon"
                  remixicon="RiFileTextLine"
                />
              </EmptyMedia>
              <EmptyTitle>{t("report.noBoardTitle")}</EmptyTitle>
              <EmptyDescription>{description}</EmptyDescription>
            </EmptyHeader>
            <EmptyContent>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={reading || !bridgeAvailable}
                onClick={() => readBoard()}
              >
                {t("board.read")}
              </Button>
            </EmptyContent>
          </Empty>
        </CardContent>
      </Card>
    );
  }

  const runDisabled =
    !snapshot || reading || working.runningCheck || currentBoundCount === 0;
  const exportDisabled =
    !report || reportStale || working.reportExporting !== null || reading;
  const exportDisabledHint = !report
    ? t("report.exportNeedsReport")
    : reportStale
      ? t("report.exportStale")
      : undefined;

  const designItems: Array<{ key: string; label: string; value: string }> = [
    {
      key: "designName",
      label: t("report.designName"),
      value: info.designName || "—"
    },
    {
      key: "designPath",
      label: t("report.designPath"),
      value: info.designPath || "—"
    },
    {
      key: "units",
      label: t("report.units"),
      value: `${info.units || "—"}${info.accuracy ? ` · ${info.accuracy}` : ""}`
    },
    {
      key: "state",
      label: t("report.designState"),
      value: `${info.readOnly ? t("report.readOnlyYes") : t("report.readOnlyNo")} · ${
        info.designModified ? t("report.modifiedYes") : t("report.modifiedNo")
      }`
    },
    {
      key: "capturedAt",
      label: t("report.capturedAt"),
      value: formatTimestamp(info.capturedAt, lang)
    },
    ...(report
      ? [
          {
            key: "evaluatedAt",
            label: t("report.evaluatedAt"),
            value: formatTimestamp(report.evaluatedAt, lang)
          }
        ]
      : []),
    {
      key: "appVersion",
      label: t("report.appVersion"),
      value: info.appVersion || "—"
    },
    {
      key: "allegroVersion",
      label: t("report.allegroVersion"),
      value: info.allegroVersion || "—"
    }
  ];

  const visibleGroups = report
    ? [...report.groups]
        .filter((group) => {
          if (!group.bound) return true;
          if (hasOverlayReview(group)) return true;
          if ((group.warnings?.length ?? 0) > 0) return true;
          if (group.status !== "pass") return true;
          if (group.comparisons.some((comparison) => comparison.status !== "pass")) {
            return true;
          }
          return (
            exposedPinLabelsFromPins(group.pads).length > 0 &&
            !group.comparisons.some((comparison) =>
              isExposedPadParamKey(comparison.key)
            )
          );
        })
        .sort((a, b) => {
          const rank = statusSortRank(a.status) - statusSortRank(b.status);
          if (rank !== 0) return rank;
          return a.footprintName.localeCompare(b.footprintName);
        })
    : [];

  const computedSourceSummaries = report
    ? summarizeReportSources(report.groups)
    : [];
  const sourceSummaries =
    report && (report.sourceSummaries?.length ?? 0) > 0
      ? report.sourceSummaries
      : computedSourceSummaries;
  const totalWarnings = report
    ? report.groups.reduce((sum, group) => sum + (group.warnings?.length ?? 0), 0)
    : 0;
  const categorySummaries = report ? summarizeReportCategories(report.groups) : [];

  return (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardHeader>
        <CardTitle>{t("report.title")}</CardTitle>
        <CardDescription>
          {report ? t("report.description") : t("report.descriptionNotRun")}
        </CardDescription>
        <CardAction>
          <Badge variant={report && !reportStale ? "secondary" : "outline"}>
            {report
              ? reportStale
                ? t("report.staleBadge")
                : t("report.readyBadge")
              : t("report.notRunBadge")}
          </Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-3">
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            disabled={runDisabled}
            title={currentBoundCount === 0 ? t("check.runNeedsBinding") : undefined}
            onClick={() => runCheck()}
          >
            {working.runningCheck ? (
              <SpinnerIcon className="animate-spin" />
            ) : (
              <IconPlaceholder
                lucide="FileSearch"
                hugeicons="FileSearchIcon"
                remixicon="RiFileSearchLine"
              />
            )}
            {working.runningCheck ? t("check.running") : t("check.run")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={exportDisabled}
            title={exportDisabledHint}
            onClick={() => exportReport("json")}
          >
            {working.reportExporting === "json" ? (
              <SpinnerIcon className="animate-spin" />
            ) : (
              <IconPlaceholder
                lucide="FileDown"
                hugeicons="FileExportIcon"
                remixicon="RiFileDownloadLine"
              />
            )}
            {working.reportExporting === "json"
              ? t("report.exporting")
              : t("report.exportJson")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={exportDisabled}
            title={exportDisabledHint}
            onClick={() => exportReport("markdown")}
          >
            {working.reportExporting === "markdown" ? (
              <SpinnerIcon className="animate-spin" />
            ) : (
              <IconPlaceholder
                lucide="FileText"
                hugeicons="File01Icon"
                remixicon="RiFileTextLine"
              />
            )}
            {working.reportExporting === "markdown"
              ? t("report.exporting")
              : t("report.exportMarkdown")}
          </Button>
        </div>

        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="flex flex-col gap-3 p-0.5 pb-2">
            {report && reportStale ? (
              <Alert>
                <AlertTitle>{t("report.staleTitle")}</AlertTitle>
                <AlertDescription>{t("report.staleDescription")}</AlertDescription>
              </Alert>
            ) : null}
            {!report && currentBoundCount > 0 ? (
              <Alert>
                <AlertTitle>{t("report.boundNotRunTitle")}</AlertTitle>
                <AlertDescription>
                  {t("report.boundNotRunDescription", { count: currentBoundCount })}
                </AlertDescription>
              </Alert>
            ) : null}
            {!report && currentBoundCount === 0 ? (
              <Alert>
                <AlertTitle>{t("report.noBindingsTitle")}</AlertTitle>
                <AlertDescription>{t("report.noBindingsDescription")}</AlertDescription>
              </Alert>
            ) : null}

            <section className="flex flex-col gap-2">
              <h3 className="text-sm font-medium">{t("report.designInfoTitle")}</h3>
              <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
                {designItems.map((item) => (
                  <div
                    key={item.key}
                    className={cn(
                      "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
                      item.key === "designPath" && "lg:col-span-2",
                      SHADCN_ITEM_RADIUS
                    )}
                  >
                    <span className="text-[11px] text-muted-foreground">
                      {item.label}
                    </span>
                    <span
                      className={cn(
                        "text-xs font-medium",
                        item.key === "designPath" && "break-all font-mono"
                      )}
                    >
                      {item.value}
                    </span>
                  </div>
                ))}
              </div>
            </section>

            {report ? (
              <>
                <section className="flex flex-col gap-2">
                  <h3 className="text-sm font-medium">{t("report.overviewTitle")}</h3>
                  <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-5">
                    <div
                      className={cn(
                        "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
                        SHADCN_ITEM_RADIUS
                      )}
                    >
                      <span className="text-[11px] text-muted-foreground">
                        {t("report.metricComponents")}
                      </span>
                      <span className="text-lg font-semibold">
                        {report.componentCount}
                      </span>
                    </div>
                    <div
                      className={cn(
                        "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
                        SHADCN_ITEM_RADIUS
                      )}
                    >
                      <span className="text-[11px] text-muted-foreground">
                        {t("report.metricGroups")}
                      </span>
                      <span className="text-lg font-semibold">
                        {report.uniqueGroupCount}
                      </span>
                    </div>
                    <div
                      className={cn(
                        "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
                        SHADCN_ITEM_RADIUS
                      )}
                    >
                      <span className="text-[11px] text-muted-foreground">
                        {t("report.metricBoundGroups")}
                      </span>
                      <span className="text-lg font-semibold">
                        {report.boundGroupCount}
                      </span>
                    </div>
                    <div
                      className={cn(
                        "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
                        SHADCN_ITEM_RADIUS
                      )}
                    >
                      <span className="text-[11px] text-muted-foreground">
                        {t("report.metricUnboundGroups")}
                      </span>
                      <span className="text-lg font-semibold">
                        {report.unboundGroupCount}
                      </span>
                    </div>
                    <div
                      className={cn(
                        "flex flex-col gap-0.5 border border-border/70 bg-card p-2.5",
                        SHADCN_ITEM_RADIUS
                      )}
                    >
                      <span className="text-[11px] text-muted-foreground">
                        {t("report.metricWarnings")}
                      </span>
                      <span className="text-lg font-semibold">{totalWarnings}</span>
                    </div>
                  </div>
                  <div className="grid grid-cols-2 gap-2 sm:grid-cols-5">
                    {STATUS_COUNT_ENTRIES.map((entry) => (
                      <div
                        key={entry.status}
                        className={cn(
                          "flex items-center justify-between gap-2 border border-border/70 bg-card p-2.5",
                          SHADCN_ITEM_RADIUS
                        )}
                      >
                        <FcStatusBadge status={entry.status} t={t} />
                        <span className="text-lg font-semibold">
                          {report.statusCounts[entry.countKey]}
                        </span>
                      </div>
                    ))}
                  </div>
                  {sourceSummaries.length > 0 ? (
                    <div className="flex flex-col gap-2">
                      <h3 className="text-sm font-medium">
                        {t("report.sourceSummaryTitle")}
                      </h3>
                      <div className="grid gap-2 sm:grid-cols-2">
                        {sourceSummaries.map((summary) => (
                          <div
                            key={summary.source || "unspecified"}
                            className={cn(
                              "flex flex-col gap-1.5 border border-border/70 bg-card p-2.5",
                              SHADCN_ITEM_RADIUS
                            )}
                          >
                            <div className="flex flex-wrap items-center gap-1.5">
                              <Badge variant="outline">
                                {localizeStandardSource(summary.source, t)}
                              </Badge>
                              <span className="text-[11px] text-muted-foreground">
                                {t("report.sourceTotal", { count: summary.total })}
                              </span>
                            </div>
                            <div className="flex flex-wrap items-center gap-x-2.5 gap-y-1">
                              {STATUS_COUNT_ENTRIES.map((entry) => {
                                const count =
                                  entry.status === "not_checked"
                                    ? summary.notChecked
                                    : summary[entry.status];
                                return count > 0 ? (
                                  <span
                                    key={entry.status}
                                    className="inline-flex items-center gap-1"
                                  >
                                    <FcStatusBadge status={entry.status} t={t} />
                                    <span className="text-xs font-medium">{count}</span>
                                  </span>
                                ) : null;
                              })}
                            </div>
                          </div>
                        ))}
                      </div>
                    </div>
                  ) : null}
                  {categorySummaries.length > 0 ? (
                    <div className="flex flex-col gap-2">
                      <h3 className="text-sm font-medium">
                        {t("report.categorySummaryTitle")}
                      </h3>
                      <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                        {categorySummaries.map((entry) => (
                          <div
                            key={entry.category || "__unspecified__"}
                            className={cn(
                              "flex flex-col gap-1 border border-border/70 bg-card p-2.5",
                              SHADCN_ITEM_RADIUS
                            )}
                          >
                            <div className="flex flex-wrap items-center justify-between gap-2">
                              <Badge variant="secondary">
                                {entry.category
                                  ? localizeCategory(entry.category, t)
                                  : t("report.categoryUnspecified")}
                              </Badge>
                              <span className="text-[11px] text-muted-foreground">
                                {t("report.categoryConfigured", {
                                  count: entry.configured
                                })}
                              </span>
                            </div>
                            <div className="flex flex-wrap gap-x-3 gap-y-0.5 text-[11px] text-muted-foreground">
                              <span>
                                {t("report.categoryProblems", {
                                  count: entry.issues
                                })}
                              </span>
                              <span>
                                {t("report.categoryWarning", {
                                  count: entry.warnings
                                })}
                              </span>
                            </div>
                          </div>
                        ))}
                      </div>
                    </div>
                  ) : null}
                </section>

                <section className="flex flex-col gap-2">
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <h3 className="text-sm font-medium">{t("report.issuesTitle")}</h3>
                    <span className="text-[11px] text-muted-foreground">
                      {t("report.issuesSummary", {
                        shown: visibleGroups.length,
                        total: report.groups.length
                      })}
                    </span>
                  </div>
                  {visibleGroups.length === 0 ? (
                    <Empty className="border border-dashed border-border p-4">
                      <EmptyHeader>
                        <EmptyMedia variant="icon">
                          <IconPlaceholder
                            lucide="Check"
                            hugeicons="Tick02Icon"
                            remixicon="RiCheckLine"
                          />
                        </EmptyMedia>
                        <EmptyTitle>{t("report.allPassTitle")}</EmptyTitle>
                        <EmptyDescription>
                          {t("report.allPassDescription")}
                        </EmptyDescription>
                      </EmptyHeader>
                    </Empty>
                  ) : (
                    <div className="flex flex-col gap-2">
                      {visibleGroups.map((group) => {
                        const nonPass = group.comparisons.filter(
                          (comparison) => comparison.status !== "pass"
                        );
                        const overlayReview =
                          hasOverlayReview(group) && group.overlayReview
                            ? group.overlayReview
                            : null;
                        const exposedPins = exposedPinLabelsFromPins(group.pads);
                        const exposedCheckConfigured = group.comparisons.some(
                          (comparison) => isExposedPadParamKey(comparison.key)
                        );
                        const groupWarnings = group.warnings ?? [];
                        const hasExposedWarning = groupWarnings.some(
                          (warning) =>
                            warning.code === "unconfigured_category" &&
                            warning.category === "exposed"
                        );
                        return (
                          <Item
                            key={`${group.footprintName}-${group.specId}`}
                            variant="outline"
                            className="flex flex-col items-stretch gap-2 p-2.5"
                          >
                            <div className="flex flex-wrap items-center justify-between gap-2">
                              <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                                <ItemTitle className="break-all font-mono">
                                  {group.footprintName}
                                </ItemTitle>
                                <FcStatusBadge status={group.status} t={t} />
                                {!group.bound ? (
                                  <Badge variant="secondary">
                                    {t("report.unboundBadge")}
                                  </Badge>
                                ) : null}
                                {hasOverlayReview(group) ? (
                                  <Badge variant="outline">
                                    {t("report.hasOverlayBadge")}
                                  </Badge>
                                ) : null}
                              </div>
                              <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px] text-muted-foreground">
                                {group.specName ? (
                                  <span>
                                    {group.specName}
                                    {group.specUnit ? ` (${group.specUnit})` : ""}
                                  </span>
                                ) : null}
                                <span>
                                  {t("report.refdesCount", {
                                    count: group.refdes.length
                                  })}
                                </span>
                              </div>
                            </div>
                            {group.refdes.length > 0 ? (
                              <ItemDescription className="break-all font-mono text-[11px]">
                                {group.refdes.slice(0, 12).join(", ")}
                                {group.refdes.length > 12 ? " …" : ""}
                              </ItemDescription>
                            ) : null}
                            {group.standardRefs &&
                            standardRefsHaveContent(group.standardRefs) ? (
                              <div className="flex flex-col gap-0.5 text-[11px] text-muted-foreground">
                                {(
                                  [
                                    ["datasheet", group.standardRefs.datasheet],
                                    ["design_spec", group.standardRefs.designSpec]
                                  ] as const
                                ).map(([source, reference]) =>
                                  reference && standardRefHasContent(reference) ? (
                                    <span key={source} className="break-words">
                                      <span className="font-medium text-foreground">
                                        {localizeStandardSource(source, t)}:
                                      </span>{" "}
                                      {formatStandardRefText(reference)}
                                    </span>
                                  ) : null
                                )}
                              </div>
                            ) : null}
                            {overlayReview ? (
                              <div
                                className={cn(
                                  "flex flex-col gap-0.5 border border-border/70 bg-muted/20 p-2 text-xs",
                                  SHADCN_ITEM_RADIUS
                                )}
                              >
                                <div className="flex flex-wrap items-center gap-1.5">
                                  <span className="text-muted-foreground">
                                    {t("report.overlayReviewLabel")}
                                  </span>
                                  {overlayReview.status ? (
                                    <FcStatusBadge
                                      status={overlayReview.status}
                                      t={t}
                                    />
                                  ) : (
                                    <Badge variant="secondary">
                                      {t("report.overlayReviewNoted")}
                                    </Badge>
                                  )}
                                </div>
                                {overlayReview.note.trim() ? (
                                  <p className="break-words text-muted-foreground">
                                    {overlayReview.note}
                                  </p>
                                ) : null}
                              </div>
                            ) : null}
                            {group.bound &&
                            exposedPins.length > 0 &&
                            !exposedCheckConfigured &&
                            !hasExposedWarning ? (
                              <p className="text-[11px] text-muted-foreground">
                                {t("check.exposedMissingDescription", {
                                  pins: exposedPins.join(", ")
                                })}
                              </p>
                            ) : null}
                            {groupWarnings.length > 0 ? (
                              <div
                                className={cn(
                                  "flex flex-col gap-1 border border-border/70 bg-muted/20 p-2 text-xs",
                                  SHADCN_ITEM_RADIUS
                                )}
                              >
                                <span className="text-[11px] font-medium">
                                  {t("check.groupWarningsTitle")}
                                </span>
                                <ul className="list-disc space-y-0.5 pl-4 text-[11px] text-muted-foreground">
                                  {groupWarnings.map((warning, index) => (
                                    <li
                                      key={`${index}-${warning.code}-${warning.category}`}
                                      className="break-words"
                                    >
                                      {localizeWarning(warning, t)}
                                    </li>
                                  ))}
                                </ul>
                              </div>
                            ) : null}
                            {nonPass.length > 0 ? (
                              <div className="flex flex-col gap-1.5">
                                {nonPass.map((comparison) => {
                                  const problemInstances = comparison.instanceResults.filter(
                                    (item) =>
                                      item.status !== "pass" &&
                                      item.status !== "not_checked"
                                  );
                                  return (
                                  <div
                                    key={comparison.key}
                                    className="flex flex-col gap-0.5 border-l-2 border-destructive/40 pl-2 text-xs"
                                  >
                                    <div className="flex flex-wrap items-center gap-1.5">
                                      <span className="font-medium">
                                        {displayComparisonLabel(comparison, t)}
                                      </span>
                                      <FcStatusBadge
                                        status={comparison.status}
                                        t={t}
                                      />
                                      {comparison.overridden ? (
                                        <Badge variant="outline">
                                          {t("check.overriddenBadge")}
                                        </Badge>
                                      ) : null}
                                      {comparison.standardSource ? (
                                        <Badge variant="outline">
                                          {localizeStandardSource(
                                            comparison.standardSource,
                                            t
                                          )}
                                        </Badge>
                                      ) : null}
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
                                    </div>
                                    <div className="flex flex-wrap gap-x-3 gap-y-0.5 font-mono text-[11px] text-muted-foreground">
                                      <span>
                                        {t("check.expectedShort")}{" "}
                                        {comparison.expectedDisplay || "—"}
                                      </span>
                                      <span>
                                        {t("check.measuredShort")}{" "}
                                        {comparison.measuredDisplay ||
                                          comparison.measuredText ||
                                          "—"}
                                      </span>
                                      {comparison.worstLabel.trim() ? (
                                        <span>
                                          {t("check.worstPinShort", {
                                            label: comparison.worstLabel.trim()
                                          })}
                                        </span>
                                      ) : null}
                                    </div>
                                    {comparison.reasonCode ? (
                                      <span className="text-[11px] text-muted-foreground">
                                        {localizeReason(
                                          comparison.reasonCode,
                                          comparison.reasonDetail,
                                          t
                                        )}
                                      </span>
                                    ) : null}
                                    {problemInstances.length > 0 ? (
                                      <div className="flex flex-col gap-0.5 pl-2 text-[11px] text-muted-foreground">
                                        {problemInstances
                                          .slice(0, 12)
                                          .map((item, index) => {
                                            const itemReason = item.reasonCode
                                              ? localizeReason(
                                                  item.reasonCode,
                                                  item.reasonDetail,
                                                  t
                                                )
                                              : "";
                                            const measured =
                                              item.measuredText ||
                                              (item.measuredX !== null ||
                                              item.measuredY !== null
                                                ? `(${item.measuredX ?? "—"}, ${
                                                    item.measuredY ?? "—"
                                                  })`
                                                : "—");
                                            return (
                                              <span
                                                key={`${item.label}-${item.layer}-${index}`}
                                                className="flex flex-wrap items-center gap-1.5"
                                              >
                                                <Badge
                                                  variant="outline"
                                                  className="font-mono"
                                                >
                                                  {item.label || "—"}
                                                  {item.layer
                                                    ? ` @ ${item.layer}`
                                                    : ""}
                                                </Badge>
                                                <FcStatusBadge
                                                  status={item.status}
                                                  t={t}
                                                />
                                                <span className="font-mono">
                                                  {t("check.measuredShort")}{" "}
                                                  {measured}
                                                </span>
                                                {itemReason ? (
                                                  <span>{itemReason}</span>
                                                ) : null}
                                              </span>
                                            );
                                          })}
                                        {problemInstances.length > 12 ? (
                                          <span>…</span>
                                        ) : null}
                                      </div>
                                    ) : null}
                                    {comparison.overridden ? (
                                      <span className="text-[11px] text-muted-foreground">
                                        {t("check.overrideSummary", {
                                          auto: t(`status.${comparison.autoStatus}`),
                                          manual: t(
                                            `status.${comparison.overridden.status}`
                                          ),
                                          reason: comparison.overridden.reason
                                        })}
                                      </span>
                                    ) : null}
                                  </div>
                                  );
                                })}
                              </div>
                            ) : !group.bound || group.comparisons.length === 0 ? (
                              <p className="text-xs text-muted-foreground">
                                {!group.bound
                                  ? t("report.unboundNoComparisons")
                                  : t("report.noEnabledComparisons")}
                              </p>
                            ) : groupWarnings.length === 0 ? (
                              <p className="text-xs text-muted-foreground">
                                {t("report.noComparisonIssues")}
                              </p>
                            ) : null}
                          </Item>
                        );
                      })}
                    </div>
                  )}
                </section>
              </>
            ) : (
              <Empty className="border border-dashed border-border p-4">
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <IconPlaceholder
                      lucide="FileSearch"
                      hugeicons="FileSearchIcon"
                      remixicon="RiFileSearchLine"
                    />
                  </EmptyMedia>
                  <EmptyTitle>{t("report.notRunTitle")}</EmptyTitle>
                  <EmptyDescription>{t("report.notRunDescription")}</EmptyDescription>
                </EmptyHeader>
              </Empty>
            )}
          </div>
        </ScrollArea>
      </CardContent>
    </Card>
  );
}
