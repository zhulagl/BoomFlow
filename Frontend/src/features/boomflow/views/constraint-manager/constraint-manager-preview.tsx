import { useState } from "react";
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
  CmApplyItemResult,
  CmApplyResult,
  CmApplySummary,
  CmClassClassPlan,
  CmCsetPlan,
  CmDiffPairAutoPlan,
  CmDiffPairExplicitPlan,
  CmFieldChange,
  CmNetClassPlan,
  CmPreview,
  CmRollbackResult,
  CmSnapshotInfoResponse,
  XCrossDrcRefresh
} from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

import { formatCmTimestamp } from "./constraint-manager-model";

function statusVariant(status: string): "secondary" | "destructive" | "outline" {
  if (["applied", "ok", "reuse", "update", "create", "bind"].includes(status)) {
    return "secondary";
  }
  if (["failed", "conflict", "partial"].includes(status)) return "destructive";
  return "outline";
}

function actionVariant(action: string): "secondary" | "outline" {
  return ["create", "update", "delete"].includes(action) ? "secondary" : "outline";
}

function FieldChangeList({ fields }: { fields: CmFieldChange[] }) {
  const { t } = useTranslation("constraint-manager");
  if (fields.length === 0) return null;
  return (
    <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
      {fields.map((field, index) => (
        <li key={`${field.field}-${index}`} className="break-all">
          {t("preview.fieldLine", {
            field: field.field,
            before: field.before || "-",
            after: field.after || "-"
          })}
        </li>
      ))}
    </ul>
  );
}

function WarningList({ warnings }: { warnings: string[] }) {
  if (warnings.length === 0) return null;
  return (
    <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
      {warnings.map((warning, index) => (
        <li key={`${index}-${warning}`} className="break-words">
          {warning}
        </li>
      ))}
    </ul>
  );
}

function NoteList({ notes }: { notes: string[] }) {
  if (notes.length === 0) return null;
  return (
    <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
      {notes.map((note, index) => (
        <li key={`${index}-${note}`} className="break-words">
          {note}
        </li>
      ))}
    </ul>
  );
}

function NetLineList({ label, nets }: { label: string; nets: string[] }) {
  const { t } = useTranslation("constraint-manager");
  const [expanded, setExpanded] = useState(false);
  if (nets.length === 0) return null;
  const limit = 16;
  const shown = expanded ? nets : nets.slice(0, limit);
  const hidden = Math.max(0, nets.length - limit);
  return (
    <div className="flex flex-col gap-0.5">
      <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
        <li className="break-all">
          {t("preview.netListLine", {
            label,
            nets: shown.join(", "),
            more: !expanded && hidden > 0 ? t("preview.netListMore", { count: hidden }) : ""
          })}
        </li>
      </ul>
      {hidden > 0 ? (
        <Button
          type="button"
          size="xs"
          variant="link"
          className="self-start"
          onClick={() => setExpanded((value) => !value)}
        >
          {expanded
            ? t("preview.showLess")
            : t("preview.showAll", { count: nets.length })}
        </Button>
      ) : null}
    </div>
  );
}

function PatternMatchRow({
  pattern,
  count,
  matchedNets
}: {
  pattern: string;
  count: number;
  matchedNets: string[];
}) {
  const { t } = useTranslation("constraint-manager");
  const [expanded, setExpanded] = useState(false);
  const limit = 8;
  const hidden = Math.max(0, matchedNets.length - limit);
  const shown = expanded ? matchedNets : matchedNets.slice(0, limit);
  return (
    <li className="flex flex-col gap-0.5">
      <span className="break-all">
        {t("preview.patternMatchLine", {
          pattern,
          count,
          nets: shown.join(", ") || "-",
          more: !expanded && hidden > 0 ? t("preview.netListMore", { count: hidden }) : ""
        })}
      </span>
      {hidden > 0 ? (
        <Button
          type="button"
          size="xs"
          variant="link"
          className="self-start"
          onClick={() => setExpanded((value) => !value)}
        >
          {expanded
            ? t("preview.showLess")
            : t("preview.showAll", { count: matchedNets.length })}
        </Button>
      ) : null}
    </li>
  );
}

function SummaryGrid({ summary }: { summary: CmApplySummary }) {
  const { t } = useTranslation("constraint-manager");
  return (
    <>
      <div className="grid grid-cols-1 gap-1 text-xs text-muted-foreground sm:grid-cols-2">
        <span>
          {t("apply.summaryTotal", {
            total: summary.total,
            warnings: summary.warnings,
            notes: summary.notes
          })}
        </span>
        <span>
          {t("apply.summaryStatus", {
            applied: summary.applied,
            partial: summary.partial,
            failed: summary.failed,
            skipped: summary.skipped,
            conflict: summary.conflict,
            reused: summary.reused
          })}
        </span>
        <span>{summary.changed ? t("apply.changed") : t("apply.unchanged")}</span>
      </div>
    </>
  );
}

function DrcLine({ drcRefresh }: { drcRefresh: XCrossDrcRefresh }) {
  const { t } = useTranslation("constraint-manager");
  const state = drcRefresh.attempted
    ? drcRefresh.ok
      ? t("apply.drcOk", { errors: drcRefresh.errorCount })
      : t("apply.drcFailed")
    : t("apply.drcNotAttempted");
  return <span>{t("apply.drcLine", { state })}</span>;
}

function ResultItemList({ results }: { results: CmApplyItemResult[] }) {
  const { t } = useTranslation("constraint-manager");
  if (results.length === 0) return null;
  return (
    <div className="flex flex-col gap-1.5">
      <h4 className="text-xs font-medium text-foreground">{t("results.title")}</h4>
      <ItemGroup className="gap-1.5">
        {results.map((item, index) => (
          <Item
            key={`${item.category}-${item.name}-${index}`}
            variant="muted"
            size="sm"
            className="flex-col items-stretch gap-1"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <ItemTitle className="break-all">
                {t(`category.${item.category}`, { defaultValue: item.category })} ·{" "}
                {item.name || "-"}
              </ItemTitle>
              <div className="flex flex-wrap items-center gap-1">
                {item.action ? (
                  <Badge variant="outline">
                    {t(`actions.${item.action}`, { defaultValue: item.action })}
                  </Badge>
                ) : null}
                {item.created ? (
                  <Badge variant="secondary">{t("results.created")}</Badge>
                ) : null}
                <Badge variant={statusVariant(item.status)}>
                  {t(`itemStatus.${item.status}`, { defaultValue: item.status })}
                </Badge>
              </div>
            </div>
            {item.error ? (
              <p className="break-words text-xs text-destructive">{item.error}</p>
            ) : null}
            <FieldChangeList fields={item.fields} />
            {item.mismatches.length > 0 ? (
              <ul className="list-disc space-y-0.5 pl-4 text-xs text-destructive">
                {item.mismatches.map((mismatch, mismatchIndex) => (
                  <li
                    key={`${mismatch.field}-${mismatchIndex}`}
                    className="break-all"
                  >
                    {t("preview.mismatchLine", {
                      field: mismatch.field,
                      expected: mismatch.expected,
                      actual: mismatch.actual
                    })}
                  </li>
                ))}
              </ul>
            ) : null}
            {item.cleared.length > 0 ? (
              <ItemDescription className="break-all">
                {t("results.clearedLine", { fields: item.cleared.join(", ") })}
              </ItemDescription>
            ) : null}
            <NetLineList label={t("preview.addedNets")} nets={item.addedNets} />
            <NetLineList label={t("preview.movedNets")} nets={item.movedNets} />
            <NetLineList label={t("preview.removedNets")} nets={item.removedNets} />
            {item.matchedCount > 0 || item.count > 0 ? (
              <ItemDescription>
                {t("results.countLine", {
                  matched: item.matchedCount,
                  count: item.count
                })}
              </ItemDescription>
            ) : null}
            <WarningList warnings={item.warnings} />
            <NoteList notes={item.notes} />
          </Item>
        ))}
      </ItemGroup>
    </div>
  );
}

function CsetPlanSection({
  titleKey,
  plans
}: {
  titleKey: string;
  plans: CmCsetPlan[];
}) {
  const { t } = useTranslation("constraint-manager");
  if (plans.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-medium">{t(titleKey)}</h3>
        <Badge variant="outline">{plans.length}</Badge>
      </div>
      <ItemGroup className="gap-2">
        {plans.map((plan, index) => (
          <Item
            key={`${plan.category}-${plan.name}-${index}`}
            variant="outline"
            className="flex-col items-stretch gap-1.5"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <ItemTitle className="break-all">{plan.name || "-"}</ItemTitle>
              <div className="flex flex-wrap items-center gap-1">
                <Badge variant={actionVariant(plan.action)}>
                  {t(`actions.${plan.action}`, { defaultValue: plan.action })}
                </Badge>
                <Badge variant={statusVariant(plan.status)}>
                  {t(`itemStatus.${plan.status}`, { defaultValue: plan.status })}
                </Badge>
              </div>
            </div>
            {plan.reason ? (
              <ItemDescription className="break-words">{plan.reason}</ItemDescription>
            ) : null}
            <FieldChangeList fields={plan.fields} />
            <WarningList warnings={plan.warnings} />
            <NoteList notes={plan.notes} />
          </Item>
        ))}
      </ItemGroup>
    </div>
  );
}

function NetClassPlanSection({ plans }: { plans: CmNetClassPlan[] }) {
  const { t } = useTranslation("constraint-manager");
  if (plans.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-medium">{t("preview.netClassesTitle")}</h3>
        <Badge variant="outline">{plans.length}</Badge>
      </div>
      <ItemGroup className="gap-2">
        {plans.map((plan, index) => (
          <Item
            key={`${plan.name}-${index}`}
            variant="outline"
            className="flex-col items-stretch gap-1.5"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <ItemTitle className="break-all">{plan.name || "-"}</ItemTitle>
              <div className="flex flex-wrap items-center gap-1">
                <Badge variant={actionVariant(plan.action)}>
                  {t(`actions.${plan.action}`, { defaultValue: plan.action })}
                </Badge>
                <Badge variant={statusVariant(plan.status)}>
                  {t(`itemStatus.${plan.status}`, { defaultValue: plan.status })}
                </Badge>
              </div>
            </div>
            <ItemDescription className="break-words">
              {t("preview.netClassDomains", {
                domains: plan.domains.join(", ") || "-",
                existing: plan.existingDomains.join(", ") || "-"
              })}
            </ItemDescription>
            <ItemDescription className="break-all">
              {t("preview.netClassCsets", {
                physical: plan.physicalCset || "-",
                spacing: plan.spacingCset || "-",
                electrical: plan.electricalCset || "-"
              })}
            </ItemDescription>
            <ItemDescription className="break-words">
              {t("preview.memberSyncLine", {
                matched: plan.matchedCount,
                state: plan.memberSync
                  ? t("preview.memberSyncEnabled")
                  : t("preview.memberSyncDisabled")
              })}
            </ItemDescription>
            {plan.reason ? (
              <ItemDescription className="break-words">{plan.reason}</ItemDescription>
            ) : null}
            {plan.patternMatches.length > 0 ? (
              <div className="flex flex-col gap-1">
                <span className="text-xs font-medium text-foreground">
                  {t("preview.patternMatchesTitle")}
                </span>
                <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
                  {plan.patternMatches.map((match, matchIndex) => (
                    <PatternMatchRow
                      key={`${match.pattern}-${matchIndex}`}
                      pattern={match.pattern}
                      count={match.count}
                      matchedNets={match.matchedNets}
                    />
                  ))}
                </ul>
              </div>
            ) : null}
            <NetLineList label={t("preview.matchedNets")} nets={plan.matchedNets} />
            <NetLineList label={t("preview.addedNets")} nets={plan.addedNets} />
            <NetLineList label={t("preview.movedNets")} nets={plan.movedNets} />
            <NetLineList label={t("preview.removedNets")} nets={plan.removedNets} />
            <FieldChangeList fields={plan.fields} />
            <WarningList warnings={plan.warnings} />
            <NoteList notes={plan.notes} />
          </Item>
        ))}
      </ItemGroup>
    </div>
  );
}

function ClassClassPlanSection({ plans }: { plans: CmClassClassPlan[] }) {
  const { t } = useTranslation("constraint-manager");
  if (plans.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-medium">{t("preview.classClassTitle")}</h3>
        <Badge variant="outline">{plans.length}</Badge>
      </div>
      <ItemGroup className="gap-2">
        {plans.map((plan, index) => (
          <Item
            key={`${plan.class1}-${plan.class2}-${index}`}
            variant="outline"
            className="flex-col items-stretch gap-1.5"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <ItemTitle className="break-all">
                {t("classClass.summary", {
                  class1: plan.class1 || "-",
                  class2: plan.class2 || "-"
                })}
              </ItemTitle>
              <div className="flex flex-wrap items-center gap-1">
                <Badge variant={actionVariant(plan.action)}>
                  {t(`actions.${plan.action}`, { defaultValue: plan.action })}
                </Badge>
                <Badge variant={statusVariant(plan.status)}>
                  {t(`itemStatus.${plan.status}`, { defaultValue: plan.status })}
                </Badge>
              </div>
            </div>
            <ItemDescription className="break-all">
              {t("preview.classClassLine", { spacing: plan.spacingCset || "-" })}
            </ItemDescription>
            {plan.reason ? (
              <ItemDescription className="break-words">{plan.reason}</ItemDescription>
            ) : null}
            <FieldChangeList fields={plan.fields} />
            <WarningList warnings={plan.warnings} />
            <NoteList notes={plan.notes} />
          </Item>
        ))}
      </ItemGroup>
    </div>
  );
}

function DiffPairAutoMatches({ plan }: { plan: CmDiffPairAutoPlan }) {
  const { t } = useTranslation("constraint-manager");
  const [expanded, setExpanded] = useState(false);
  const pairs = plan.matchedPairs ?? [];
  const matchedCount = plan.matchedCount ?? pairs.length;
  const limit = 16;
  const hidden = Math.max(0, pairs.length - limit);
  const shown = expanded ? pairs : pairs.slice(0, limit);
  return (
    <div className="flex flex-col gap-1">
      <ItemDescription>
        {t("preview.diffAutoMatchedLine", { count: matchedCount })}
      </ItemDescription>
      {pairs.length > 0 ? (
        <>
          <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
            {shown.map((pair, pairIndex) => (
              <li key={`${pair.name}-${pairIndex}`} className="break-all">
                {t("preview.diffAutoPairLine", {
                  name: pair.name,
                  pos: pair.posNet,
                  neg: pair.negNet
                })}
              </li>
            ))}
          </ul>
          {hidden > 0 ? (
            <Button
              type="button"
              size="xs"
              variant="link"
              className="self-start"
              onClick={() => setExpanded((value) => !value)}
            >
              {expanded
                ? t("preview.showLess")
                : t("preview.showAll", { count: pairs.length })}
            </Button>
          ) : null}
        </>
      ) : null}
    </div>
  );
}

function DiffPairAutoSection({ plans }: { plans: CmDiffPairAutoPlan[] }) {
  const { t } = useTranslation("constraint-manager");
  if (plans.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-medium">{t("preview.diffAutoTitle")}</h3>
        <Badge variant="outline">{plans.length}</Badge>
      </div>
      <p className="text-xs text-muted-foreground">{t("preview.diffAutoPreviewHint")}</p>
      <ItemGroup className="gap-2">
        {plans.map((plan, index) => (
          <Item
            key={`${plan.name}-${index}`}
            variant="outline"
            className="flex-col items-stretch gap-1.5"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <ItemTitle className="break-all">{plan.name || "-"}</ItemTitle>
              <div className="flex flex-wrap items-center gap-1">
                <Badge variant={actionVariant(plan.action)}>
                  {t(`actions.${plan.action}`, { defaultValue: plan.action })}
                </Badge>
                <Badge variant={statusVariant(plan.status)}>
                  {t(`itemStatus.${plan.status}`, { defaultValue: plan.status })}
                </Badge>
              </div>
            </div>
            <ItemDescription className="break-all">
              {t("preview.diffAutoLine", {
                prefix: plan.prefix || "*",
                pos: plan.posSuffix || "?",
                neg: plan.negSuffix || "?",
                physical: plan.physicalCset || "-",
                spacing: plan.spacingCset || "-"
              })}
            </ItemDescription>
            <DiffPairAutoMatches plan={plan} />
            {plan.reason ? (
              <ItemDescription className="break-words">{plan.reason}</ItemDescription>
            ) : null}
            <FieldChangeList fields={plan.fields} />
            <WarningList warnings={plan.warnings} />
            <NoteList notes={plan.notes} />
          </Item>
        ))}
      </ItemGroup>
    </div>
  );
}

function DiffPairExplicitSection({ plans }: { plans: CmDiffPairExplicitPlan[] }) {
  const { t } = useTranslation("constraint-manager");
  if (plans.length === 0) return null;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-2">
        <h3 className="text-sm font-medium">{t("preview.diffExplicitTitle")}</h3>
        <Badge variant="outline">{plans.length}</Badge>
      </div>
      <ItemGroup className="gap-2">
        {plans.map((plan, index) => (
          <Item
            key={`${plan.name}-${index}`}
            variant="outline"
            className="flex-col items-stretch gap-1.5"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <ItemTitle className="break-all">{plan.name || "-"}</ItemTitle>
              <div className="flex flex-wrap items-center gap-1">
                <Badge variant={actionVariant(plan.action)}>
                  {t(`actions.${plan.action}`, { defaultValue: plan.action })}
                </Badge>
                <Badge variant={statusVariant(plan.status)}>
                  {t(`itemStatus.${plan.status}`, { defaultValue: plan.status })}
                </Badge>
              </div>
            </div>
            <ItemDescription className="break-all">
              {t("preview.diffExplicitLine", {
                pos: plan.posNet || "-",
                neg: plan.negNet || "-",
                physical: plan.physicalCset || "-",
                spacing: plan.spacingCset || "-"
              })}
            </ItemDescription>
            {plan.reason ? (
              <ItemDescription className="break-words">{plan.reason}</ItemDescription>
            ) : null}
            <FieldChangeList fields={plan.fields} />
            <WarningList warnings={plan.warnings} />
            <NoteList notes={plan.notes} />
          </Item>
        ))}
      </ItemGroup>
    </div>
  );
}

function ApplyResultBlock({ result }: { result: CmApplyResult }) {
  const { t } = useTranslation("constraint-manager");
  return (
    <div className={cn("border border-border", SHADCN_ITEM_RADIUS)}>
      <div className="flex flex-col gap-2 p-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <IconPlaceholder
              lucide={result.ok ? "Check" : "Info"}
              hugeicons={result.ok ? "Tick02Icon" : "InformationCircleIcon"}
              remixicon={result.ok ? "RiCheckLine" : "RiInformationLine"}
            />
          <span className="text-sm font-medium">{t("apply.title")}</span>
        </div>
        <Badge variant={result.ok ? "secondary" : "destructive"}>
          {result.ok ? t("apply.badgeOk") : t("apply.badgeIssues")}
        </Badge>
      </div>

      <div className="grid grid-cols-1 gap-1 text-xs text-muted-foreground sm:grid-cols-2">
        <span className="break-all">
          {t("apply.templateLine", { name: result.templateName || "-" })}
        </span>
        <span className="break-all">
          {t("apply.designLine", { design: result.designName || "-" })}
        </span>
        <span className="break-all">
          {t("apply.snapshotLine", { date: formatCmTimestamp(result.snapshotSavedAt) })}
        </span>
        <DrcLine drcRefresh={result.drcRefresh} />
        <span>
          {result.designModified
            ? t("apply.designModified")
            : t("apply.designUnmodified")}
        </span>
        {result.drcOutOfDate ? <span>{t("apply.drcOutOfDate")}</span> : null}
      </div>

      <SummaryGrid summary={result.summary} />

      <div className="flex flex-col gap-0.5 text-xs text-muted-foreground">
        <span className="break-all">
          {t("apply.backupLine", { path: result.backupPath || "-" })}
        </span>
        <span className="break-all">
          {t("apply.designPathLine", { path: result.designPath || "-" })}
        </span>
      </div>

      {(result.preflightWarnings ?? []).length > 0 ? (
        <Alert>
          <AlertTitle>{t("preview.warningsTitle")}</AlertTitle>
          <AlertDescription>
            <WarningList warnings={result.preflightWarnings ?? []} />
          </AlertDescription>
        </Alert>
      ) : null}

      {(result.snapshotWarnings ?? []).length > 0 ? (
        <Alert>
          <AlertTitle>{t("apply.snapshotWarningsTitle")}</AlertTitle>
          <AlertDescription>
            <WarningList warnings={result.snapshotWarnings ?? []} />
          </AlertDescription>
        </Alert>
      ) : null}

      {(result.warnings ?? []).length > 0 ? (
        <Alert>
          <AlertTitle>{t("apply.warningsTitle")}</AlertTitle>
          <AlertDescription>
            <WarningList warnings={result.warnings ?? []} />
          </AlertDescription>
        </Alert>
      ) : null}

      {(result.previewNotes ?? []).length > 0 || (result.notes ?? []).length > 0 ? (
        <Alert>
          <AlertTitle>{t("apply.notesTitle")}</AlertTitle>
          <AlertDescription>
            <NoteList
              notes={[...(result.previewNotes ?? []), ...(result.notes ?? [])]}
            />
          </AlertDescription>
        </Alert>
      ) : null}

      <ResultItemList results={result.results} />
      </div>
    </div>
  );
}

function RollbackResultBlock({ result }: { result: CmRollbackResult }) {
  const { t } = useTranslation("constraint-manager");
  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <IconPlaceholder
            lucide={result.ok ? "Check" : "Info"}
            hugeicons={result.ok ? "Tick02Icon" : "InformationCircleIcon"}
            remixicon={result.ok ? "RiCheckLine" : "RiInformationLine"}
          />
          <span className="text-sm font-medium">{t("rollback.resultTitle")}</span>
        </div>
        <Badge variant={result.ok ? "secondary" : "destructive"}>
          {result.ok ? t("apply.badgeOk") : t("apply.badgeIssues")}
        </Badge>
      </div>

      <div className="grid grid-cols-1 gap-1 text-xs text-muted-foreground sm:grid-cols-2">
        <span className="break-all">
          {t("rollback.templateLine", { name: result.templateName || "-" })}
        </span>
        <span className="break-all">
          {t("rollback.snapshotDesignLine", {
            design: result.snapshotDesignName || "-"
          })}
        </span>
        <span className="break-all">
          {t("rollback.snapshotLine", { date: formatCmTimestamp(result.snapshotSavedAt) })}
        </span>
        <DrcLine drcRefresh={result.drcRefresh} />
        <span>
          {result.designModified
            ? t("apply.designModified")
            : t("apply.designUnmodified")}
        </span>
        {result.drcOutOfDate ? <span>{t("apply.drcOutOfDate")}</span> : null}
      </div>

      <SummaryGrid summary={result.summary} />

      <div className="flex flex-col gap-0.5 text-xs text-muted-foreground">
        <span className="break-all">
          {t("apply.backupLine", { path: result.backupPath || "-" })}
        </span>
        <span className="break-all">
          {t("apply.designPathLine", { path: result.designPath || "-" })}
        </span>
      </div>

      {(result.warnings ?? []).length > 0 ? (
        <Alert>
          <AlertTitle>{t("rollback.warningsTitle")}</AlertTitle>
          <AlertDescription>
            <WarningList warnings={result.warnings ?? []} />
          </AlertDescription>
        </Alert>
      ) : null}

      {(result.notes ?? []).length > 0 ? (
        <Alert>
          <AlertTitle>{t("apply.notesTitle")}</AlertTitle>
          <AlertDescription>
            <NoteList notes={result.notes ?? []} />
          </AlertDescription>
        </Alert>
      ) : null}

      <ResultItemList results={result.results} />
    </div>
  );
}

export interface CmPreviewPanelProps {
  preview: CmPreview | null;
  previewError: string | null;
  stale: boolean;
  previewing: boolean;
  applying: boolean;
  canGenerate: boolean;
  canApply: boolean;
  refreshDrc: boolean;
  bridgeAvailable: boolean;
  applyResult: CmApplyResult | null;
  applyError: string | null;
  snapshot: CmSnapshotInfoResponse | null;
  snapshotLoading: boolean;
  snapshotError: string | null;
  snapshotMatchesActive: boolean;
  activeDesignName: string;
  canRollback: boolean;
  rollingBack: boolean;
  rollbackResult: CmRollbackResult | null;
  rollbackError: string | null;
  onRefreshDrcChange: (checked: boolean) => void;
  onGenerate: () => void;
  onApply: () => void;
  onRollback: () => void;
}

export function ConstraintManagerPreviewPanel({
  preview,
  previewError,
  stale,
  previewing,
  applying,
  canGenerate,
  canApply,
  refreshDrc,
  bridgeAvailable,
  applyResult,
  applyError,
  snapshot,
  snapshotLoading,
  snapshotError,
  snapshotMatchesActive,
  activeDesignName,
  canRollback,
  rollingBack,
  rollbackResult,
  rollbackError,
  onRefreshDrcChange,
  onGenerate,
  onApply,
  onRollback
}: CmPreviewPanelProps) {
  const { t } = useTranslation("constraint-manager");
  const busy = previewing || applying || rollingBack;
  const snapshotData = snapshot?.hasSnapshot ? snapshot.snapshot : null;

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
          <Button
            type="button"
            size="default"
            disabled={!canApply || busy}
            onClick={onApply}
          >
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
            id="cm-refresh-drc"
            checked={refreshDrc}
            disabled={busy}
            onCheckedChange={(value) => onRefreshDrcChange(value === true)}
          />
          <FieldLabel htmlFor="cm-refresh-drc">{t("preview.refreshDrc")}</FieldLabel>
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

      {applyResult ? <ApplyResultBlock result={applyResult} /> : null}

      <div
        className={cn("flex flex-col gap-2 border border-border p-3", SHADCN_ITEM_RADIUS)}
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <IconPlaceholder
              lucide="Undo2"
              hugeicons="Undo02Icon"
              remixicon="RiArrowGoBackLine"
            />
            <span className="text-sm font-medium">{t("snapshot.title")}</span>
          </div>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={!canRollback || busy}
            onClick={onRollback}
          >
            <IconPlaceholder
              lucide={rollingBack ? "Loader2" : "Undo2"}
              hugeicons={rollingBack ? "Loading03Icon" : "Undo02Icon"}
              remixicon={rollingBack ? "RiLoader4Line" : "RiArrowGoBackLine"}
              className={rollingBack ? "animate-spin" : undefined}
            />
            {rollingBack ? t("snapshot.rollingBack") : t("snapshot.rollback")}
          </Button>
        </div>

        {snapshotLoading && !snapshotData ? (
          <p className="text-xs text-muted-foreground">{t("snapshot.loading")}</p>
        ) : snapshotData ? (
          <>
            <div className="grid grid-cols-1 gap-1 text-xs text-muted-foreground sm:grid-cols-2">
              <span className="break-all">
                {t("snapshot.metaTemplate", {
                  name: snapshotData.templateName || "-",
                  date: formatCmTimestamp(snapshotData.savedAt)
                })}
              </span>
              <span className="break-all">
                {t("snapshot.metaDesign", { design: snapshotData.designName || "-" })}
              </span>
              <span>
                {t("snapshot.metaCounts", {
                  physical: snapshotData.physicalCsetCount,
                  spacing: snapshotData.spacingCsetCount,
                  electrical: snapshotData.electricalCsetCount,
                  netClasses: snapshotData.netClassCount,
                  classTables: snapshotData.classTableCount,
                  diffPairs: snapshotData.diffPairCount
                })}
              </span>
              <span>
                {t("snapshot.metaNets", { count: snapshotData.netPropertyCount })}
              </span>
              <span className="break-all">
                {t("snapshot.activeDesignLine", { design: activeDesignName || "-" })}
              </span>
            </div>
            {snapshotError ? (
              <p className="text-xs text-muted-foreground">{t("snapshot.staleNotice")}</p>
            ) : null}
            {!snapshotMatchesActive && activeDesignName.trim().length > 0 ? (
              <Alert variant="destructive">
                <AlertTitle>{t("snapshot.designMismatchTitle")}</AlertTitle>
                <AlertDescription>
                  {t("snapshot.designMismatch", {
                    snapshotDesign: snapshotData.designName || "-",
                    activeDesign: activeDesignName || "-"
                  })}
                </AlertDescription>
              </Alert>
            ) : null}
            <Alert>
              <AlertTitle>{t("snapshot.rollbackLimitationsTitle")}</AlertTitle>
              <AlertDescription>{t("snapshot.rollbackLimitations")}</AlertDescription>
            </Alert>
            <span className="break-all text-xs text-muted-foreground">
              {t("snapshot.backupPath", { path: snapshotData.backupPath || "-" })}
            </span>
            <WarningList warnings={snapshotData.warnings} />
          </>
        ) : snapshotError || !bridgeAvailable ? null : (
          <p className="text-xs text-muted-foreground">{t("snapshot.empty")}</p>
        )}

        {snapshotError ? (
          <Alert variant="destructive">
            <AlertTitle>{t("snapshot.loadErrorTitle")}</AlertTitle>
            <AlertDescription className="break-words">{snapshotError}</AlertDescription>
          </Alert>
        ) : null}

        {rollbackError ? (
          <Alert variant="destructive">
            <AlertTitle>{t("rollback.errorTitle")}</AlertTitle>
            <AlertDescription className="break-words">{rollbackError}</AlertDescription>
          </Alert>
        ) : null}
        {rollbackResult ? <RollbackResultBlock result={rollbackResult} /> : null}
      </div>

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
                units: preview.units || "-",
                accuracy: preview.accuracy
              })}
            </span>
            <span className="break-all">
              {t("preview.backupDir", { dir: preview.backupDir || "-" })}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            {preview.saved ? (
              <Badge variant="outline">{t("preview.stateSaved")}</Badge>
            ) : (
              <Badge variant="outline">{t("preview.stateUnsaved")}</Badge>
            )}
            {preview.readOnly ? (
              <Badge variant="destructive">{t("preview.stateReadOnly")}</Badge>
            ) : null}
            {preview.fileReadOnly ? (
              <Badge variant="destructive">{t("preview.stateFileReadOnly")}</Badge>
            ) : null}
            {preview.designModified ? (
              <Badge variant="outline">{t("preview.stateDesignModified")}</Badge>
            ) : null}
            {preview.drcOutOfDate ? (
              <Badge variant="outline">{t("preview.stateDrcOutOfDate")}</Badge>
            ) : null}
          </div>

          <div className="flex flex-wrap items-center gap-1.5">
            <Badge variant="outline">
              {t("preview.summaryTotal", { count: preview.summary.totalItems })}
            </Badge>
            <Badge variant="secondary">
              {t("preview.summaryPlanned", { count: preview.summary.planned })}
            </Badge>
            <Badge variant="outline">
              {t("preview.summaryReused", { count: preview.summary.reused })}
            </Badge>
            {preview.summary.skipped > 0 ? (
              <Badge variant="outline">
                {t("preview.summarySkipped", { count: preview.summary.skipped })}
              </Badge>
            ) : null}
            {preview.summary.conflicts > 0 ? (
              <Badge variant="destructive">
                {t("preview.summaryConflicts", { count: preview.summary.conflicts })}
              </Badge>
            ) : null}
            {preview.summary.warnings > 0 ? (
              <Badge variant="outline">
                {t("preview.summaryWarnings", { count: preview.summary.warnings })}
              </Badge>
            ) : null}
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
                <WarningList warnings={preview.warnings} />
              </AlertDescription>
            </Alert>
          ) : null}

          {preview.notes.length > 0 ? (
            <Alert>
              <AlertTitle>{t("preview.notesTitle")}</AlertTitle>
              <AlertDescription>
                <NoteList notes={preview.notes} />
              </AlertDescription>
            </Alert>
          ) : null}

          <CsetPlanSection titleKey="preview.physicalTitle" plans={preview.physicalCsets} />
          <CsetPlanSection titleKey="preview.spacingTitle" plans={preview.spacingCsets} />
          <CsetPlanSection
            titleKey="preview.electricalTitle"
            plans={preview.electricalCsets}
          />
          <NetClassPlanSection plans={preview.netClasses} />
          <ClassClassPlanSection plans={preview.classClasses} />
          <DiffPairAutoSection plans={preview.diffPairAuto} />
          <DiffPairExplicitSection plans={preview.diffPairExplicit} />

          {preview.summary.totalItems === 0 ? (
            <Empty
              className={cn("border border-dashed border-border py-6", SHADCN_ITEM_RADIUS)}
            >
              <EmptyHeader>
                <EmptyTitle>{t("preview.noItemsTitle")}</EmptyTitle>
                <EmptyDescription>{t("preview.noItemsDescription")}</EmptyDescription>
              </EmptyHeader>
            </Empty>
          ) : null}
        </div>
      ) : !previewError ? (
        <Empty
          className={cn("border border-dashed border-border py-8", SHADCN_ITEM_RADIUS)}
        >
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconPlaceholder
                lucide="SlidersHorizontal"
                hugeicons="SlidersHorizontalIcon"
                remixicon="RiEqualizerLine"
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
