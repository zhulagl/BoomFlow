import { useEffect, useMemo, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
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
  FieldContent,
  FieldDescription,
  FieldLabel,
  FieldLegend,
  FieldSet,
  FieldTitle
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemTitle
} from "@/components/ui/item";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Textarea } from "@/components/ui/textarea";
import type { TextBlockRow } from "@/features/boomflow/types";

import {
  formatBlockName,
  formatDiffLine,
  formatIdList,
  formatParseError,
  formatRowValuesLabeled,
  parseTextBlockDelimited,
  stageLabel,
  type TextBlockApplyPreview,
  type TextBlockReport,
  type TextBlockUnit
} from "./text-block-model";

function SectionTitle({ children }: { children: ReactNode }) {
  return (
    <h3 className="text-xs font-medium tracking-wide text-muted-foreground">
      {children}
    </h3>
  );
}

function ResultBlockItem({
  id,
  row,
  unit,
  badge,
  variant = "outline"
}: {
  id: number;
  row?: TextBlockRow;
  unit: TextBlockUnit;
  badge: ReactNode;
  variant?: "outline" | "muted";
}) {
  const { t } = useTranslation("text-block");
  return (
    <Item variant={variant}>
      <ItemContent>
        <ItemTitle>
          #{id} {formatBlockName(row?.name, t)}
        </ItemTitle>
        {row ? (
          <ItemDescription className="line-clamp-none whitespace-normal break-words">
            {formatRowValuesLabeled(row, unit, t)}
          </ItemDescription>
        ) : null}
      </ItemContent>
      <ItemActions>{badge}</ItemActions>
    </Item>
  );
}

interface ApplyPreviewDialogProps {
  open: boolean;
  preview: TextBlockApplyPreview | null;
  unit: TextBlockUnit;
  applying: boolean;
  error: string | null;
  onClose: () => void;
  onConfirm: () => void;
}

export function ApplyPreviewDialog({
  open,
  preview,
  unit,
  applying,
  error,
  onClose,
  onConfirm
}: ApplyPreviewDialogProps) {
  const { t } = useTranslation("text-block");
  if (!preview) return null;
  const maxTargetId = preview.entries.reduce((max, entry) => Math.max(max, entry.id), 0);
  const missingBlocked = preview.missingIds.length > 0;
  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!nextOpen && !applying) onClose();
      }}
    >
      <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>{t("preview.title")}</DialogTitle>
          <DialogDescription>
            {t("preview.description", {
              design: preview.designName || "-",
              before: preview.beforeCount,
              after: preview.afterCount
            })}
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-wrap items-center gap-1.5">
          <Badge variant="secondary">
            {t("preview.badgeUpdated", { count: preview.updated.length })}
          </Badge>
          <Badge>{t("preview.badgeCreated", { count: preview.created.length })}</Badge>
          <Badge variant="outline">
            {t("preview.badgeUnchanged", { count: preview.unchanged.length })}
          </Badge>
          <Badge variant="outline">
            {t("preview.badgeUntouched", { count: preview.untouchedIds.length })}
          </Badge>
          <Badge variant="outline">
            {t("preview.scaleBadge", {
              unit: unit,
              accuracy: preview.accuracy
            })}
          </Badge>
        </div>

        {missingBlocked ? (
          <Alert variant="destructive">
            <AlertTitle>{t("preview.missingTitle")}</AlertTitle>
            <AlertDescription>
              {t("preview.missingDescription", {
                current: preview.beforeCount,
                max: maxTargetId,
                ids: formatIdList(preview.missingIds)
              })}
            </AlertDescription>
          </Alert>
        ) : null}

        {error ? (
          <Alert variant="destructive">
            <AlertTitle>{t("preview.applyErrorTitle")}</AlertTitle>
            <AlertDescription className="break-words">{error}</AlertDescription>
          </Alert>
        ) : null}

        <ScrollArea className="min-h-0" viewportClassName="max-h-[42vh] [&>div]:!block">
          <div className="flex flex-col gap-3 p-0.5">
            {preview.updated.length > 0 ? (
              <div className="flex flex-col gap-1.5">
                <SectionTitle>
                  {t("preview.updatedSection", { count: preview.updated.length })}
                </SectionTitle>
                <ItemGroup>
                  {preview.updated.map((entry) => (
                    <Item key={`preview-update-${entry.id}`} variant="outline">
                      <ItemContent>
                        <ItemTitle>
                          #{entry.id} {formatBlockName(entry.after.name, t)}
                        </ItemTitle>
                        <ItemDescription className="line-clamp-none whitespace-normal break-words">
                          {entry.changedFields
                            .map((field) => formatDiffLine(entry, field, unit, t))
                            .join(" · ")}
                        </ItemDescription>
                      </ItemContent>
                      <ItemActions>
                        <Badge variant="secondary">{t("diff.updated")}</Badge>
                      </ItemActions>
                    </Item>
                  ))}
                </ItemGroup>
              </div>
            ) : null}

            {preview.created.length > 0 ? (
              <div className="flex flex-col gap-1.5">
                <SectionTitle>
                  {t("preview.createdSection", { count: preview.created.length })}
                </SectionTitle>
                <ItemGroup>
                  {preview.created.map((entry) => (
                    <ResultBlockItem
                      key={`preview-create-${entry.id}`}
                      id={entry.id}
                      row={entry.after}
                      unit={unit}
                      badge={<Badge>{t("diff.created")}</Badge>}
                    />
                  ))}
                </ItemGroup>
              </div>
            ) : null}

            {preview.unchanged.length > 0 ? (
              <Item variant="muted">
                <ItemContent>
                  <ItemTitle>
                    {t("preview.unchangedSection", {
                      count: preview.unchanged.length
                    })}
                  </ItemTitle>
                  <ItemDescription className="line-clamp-none whitespace-normal break-words">
                    {preview.unchanged
                      .map((entry) => `#${entry.id} ${formatBlockName(entry.after.name, t)}`)
                      .join(" · ")}
                  </ItemDescription>
                </ItemContent>
              </Item>
            ) : null}

            <p className="text-xs text-muted-foreground">
              {preview.untouchedIds.length > 0
                ? t("preview.untouchedSummary", {
                    count: preview.untouchedIds.length,
                    ids: formatIdList(preview.untouchedIds)
                  })
                : t("preview.untouchedNone")}
            </p>

            <Alert>
              <AlertTitle>{t("preview.warningTitle")}</AlertTitle>
              <AlertDescription>{t("preview.warningDescription")}</AlertDescription>
            </Alert>
          </div>
        </ScrollArea>

        <DialogFooter>
          <Button type="button" variant="outline" disabled={applying} onClick={onClose}>
            {t("actions.cancel")}
          </Button>
          <Button
            type="button"
            disabled={applying || missingBlocked}
            onClick={onConfirm}
          >
            <IconPlaceholder
              lucide={applying ? "Loader2" : "Upload"}
              hugeicons={applying ? "Loading03Icon" : "Upload01Icon"}
              remixicon={applying ? "RiLoader4Line" : "RiUploadLine"}
              className={applying ? "animate-spin" : undefined}
            />
            {applying ? t("preview.applying") : t("preview.confirm")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

interface PasteRowsDialogProps {
  open: boolean;
  unit: TextBlockUnit;
  onOpenChange: (open: boolean) => void;
  onImport: (rows: TextBlockRow[], mode: "replace" | "merge") => void;
}

export function PasteRowsDialog({
  open,
  unit,
  onOpenChange,
  onImport
}: PasteRowsDialogProps) {
  const { t } = useTranslation("text-block");
  const [text, setText] = useState("");
  const [mode, setMode] = useState<"replace" | "merge">("replace");

  useEffect(() => {
    if (open) {
      setText("");
      setMode("replace");
    }
  }, [open]);

  const parsed = useMemo(
    () => parseTextBlockDelimited(text, { delimiter: "auto", unit }),
    [text, unit]
  );
  const hasErrors = parsed.errors.length > 0;
  const canImport = text.trim().length > 0 && !hasErrors && parsed.rows.length > 0;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>{t("paste.title")}</DialogTitle>
          <DialogDescription>{t("paste.description")}</DialogDescription>
        </DialogHeader>

        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pr-1">
          <Field>
            <FieldLabel htmlFor="text-block-paste-text">
              {t("paste.textareaLabel")}
            </FieldLabel>
            <Textarea
              id="text-block-paste-text"
              value={text}
              rows={8}
              spellCheck={false}
              placeholder={t("paste.placeholder")}
              className="font-mono text-xs"
              onChange={(event) => setText(event.target.value)}
            />
            <FieldDescription>{t("paste.hint", { unit })}</FieldDescription>
          </Field>

          <FieldSet>
            <FieldLegend variant="label">{t("paste.modeLegend")}</FieldLegend>
            <RadioGroup
              value={mode}
              onValueChange={(value) => {
                if (value === "replace" || value === "merge") setMode(value);
              }}
              className="grid gap-2 sm:grid-cols-2"
            >
              <FieldLabel htmlFor="text-block-paste-replace" className="cursor-pointer">
                <Field orientation="horizontal">
                  <RadioGroupItem id="text-block-paste-replace" value="replace" />
                  <FieldContent>
                    <FieldTitle>{t("paste.modeReplaceTitle")}</FieldTitle>
                    <FieldDescription>
                      {t("paste.modeReplaceDescription")}
                    </FieldDescription>
                  </FieldContent>
                </Field>
              </FieldLabel>
              <FieldLabel htmlFor="text-block-paste-merge" className="cursor-pointer">
                <Field orientation="horizontal">
                  <RadioGroupItem id="text-block-paste-merge" value="merge" />
                  <FieldContent>
                    <FieldTitle>{t("paste.modeMergeTitle")}</FieldTitle>
                    <FieldDescription>{t("paste.modeMergeDescription")}</FieldDescription>
                  </FieldContent>
                </Field>
              </FieldLabel>
            </RadioGroup>
          </FieldSet>

          {text.trim() && hasErrors ? (
            <Alert variant="destructive">
              <AlertTitle>
                {t("paste.errorsTitle", { count: parsed.errors.length })}
              </AlertTitle>
              <AlertDescription>
                <ScrollArea className="mt-1" viewportClassName="max-h-24 [&>div]:!block">
                  <div className="p-0.5 text-xs">
                    <ul className="list-disc space-y-1 pl-4">
                      {parsed.errors.slice(0, 8).map((error, index) => (
                        <li key={`${error.line}-${error.code}-${index}`}>
                          {formatParseError(error, t)}
                        </li>
                      ))}
                    </ul>
                    {parsed.errors.length > 8 ? (
                      <p className="mt-1">
                        {t("paste.errorsMore", { count: parsed.errors.length - 8 })}
                      </p>
                    ) : null}
                  </div>
                </ScrollArea>
              </AlertDescription>
            </Alert>
          ) : text.trim() && parsed.rows.length > 0 ? (
            <p className="text-xs text-muted-foreground">
              {t("paste.parsed", {
                count: parsed.rows.length,
                unit: parsed.detectedUnit
              })}
            </p>
          ) : null}
        </div>

        <DialogFooter>
          <Button type="button" variant="outline" onClick={() => onOpenChange(false)}>
            {t("actions.cancel")}
          </Button>
          <Button
            type="button"
            disabled={!canImport}
            onClick={() => onImport(parsed.rows, mode)}
          >
            <IconPlaceholder
              lucide="ClipboardPaste"
              hugeicons="ClipboardIcon"
              remixicon="RiClipboardLine"
            />
            {t("paste.import")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

interface ResultDialogProps {
  report: TextBlockReport | null;
  unit: TextBlockUnit;
  onClose: () => void;
  onRequestUndo: () => void;
}

export function ResultDialog({
  report,
  unit,
  onClose,
  onRequestUndo
}: ResultDialogProps) {
  const { t } = useTranslation("text-block");
  if (!report) return null;

  if (report.kind === "apply") {
    const result = report.result;
    const afterById = new Map(result.afterBlocks.map((row) => [row.id, row]));
    const beforeById = new Map(result.beforeBlocks.map((row) => [row.id, row]));
    const failedIds = new Set(result.failed.map((failure) => failure.id));
    const listedIds = new Set<number>([
      ...result.updated,
      ...result.unchanged,
      ...Array.from(failedIds)
    ]);
    const untouched = result.beforeBlocks
      .filter((row) => !listedIds.has(row.id))
      .map((row) => row.id);
    return (
      <Dialog open onOpenChange={(open) => !open && onClose()}>
        <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>{t("report.applyTitle")}</DialogTitle>
            <DialogDescription>
              {t("report.applyDescription", {
                design: result.designName || "-",
                before: result.beforeCount,
                after: result.afterCount
              })}
            </DialogDescription>
          </DialogHeader>

          <div className="flex flex-wrap items-center gap-1.5">
            <Badge variant="secondary">
              {t("report.summary.updated", { count: result.updated.length })}
            </Badge>
            <Badge>{t("report.summary.created", { count: result.created.length })}</Badge>
            <Badge variant="outline">
              {t("report.summary.unchanged", { count: result.unchanged.length })}
            </Badge>
            <Badge variant={result.failed.length > 0 ? "destructive" : "outline"}>
              {t("report.summary.failed", { count: result.failed.length })}
            </Badge>
            <Badge variant="outline">
              {t("report.summary.currentCount", { count: result.afterCount })}
            </Badge>
          </div>

          <ScrollArea className="min-h-0" viewportClassName="max-h-[48vh] [&>div]:!block">
            <div className="flex flex-col gap-3 p-0.5">
              {result.failed.length > 0 ? (
                <div className="flex flex-col gap-1.5">
                  <SectionTitle>
                    {t("report.section.failed", { count: result.failed.length })}
                  </SectionTitle>
                  <ItemGroup>
                    {result.failed.map((failure, index) => (
                      <Item
                        key={`apply-fail-${failure.id}-${index}`}
                        variant="outline"
                      >
                        <ItemContent>
                          <ItemTitle>
                            #{failure.id} · {stageLabel(failure.stage, t)}
                          </ItemTitle>
                          <ItemDescription className="line-clamp-none whitespace-normal break-words text-destructive">
                            {failure.message}
                          </ItemDescription>
                        </ItemContent>
                        <ItemActions>
                          <Badge variant="destructive">{t("report.status.failed")}</Badge>
                        </ItemActions>
                      </Item>
                    ))}
                  </ItemGroup>
                </div>
              ) : null}

              {result.updated.length > 0 ? (
                <div className="flex flex-col gap-1.5">
                  <SectionTitle>
                    {t("report.section.updated", { count: result.updated.length })}
                  </SectionTitle>
                  <ItemGroup>
                    {result.updated.map((id) => (
                      <ResultBlockItem
                        key={`apply-update-${id}`}
                        id={id}
                        row={afterById.get(id) ?? beforeById.get(id)}
                        unit={unit}
                        badge={
                          <Badge variant="secondary">{t("report.status.updated")}</Badge>
                        }
                      />
                    ))}
                  </ItemGroup>
                </div>
              ) : null}

              {result.created.length > 0 ? (
                <div className="flex flex-col gap-1.5">
                  <SectionTitle>
                    {t("report.section.created", { count: result.created.length })}
                  </SectionTitle>
                  <ItemGroup>
                    {result.created.map((id) => (
                      <ResultBlockItem
                        key={`apply-create-${id}`}
                        id={id}
                        row={afterById.get(id)}
                        unit={unit}
                        badge={<Badge>{t("report.status.created")}</Badge>}
                      />
                    ))}
                  </ItemGroup>
                  <Alert>
                    <AlertTitle>{t("report.createdNoteTitle")}</AlertTitle>
                    <AlertDescription>
                      {t("report.createdNoteDescription", {
                        ids: formatIdList(result.created)
                      })}
                    </AlertDescription>
                  </Alert>
                </div>
              ) : null}

              {result.unchanged.length > 0 ? (
                <div className="flex flex-col gap-1.5">
                  <SectionTitle>
                    {t("report.section.unchanged", { count: result.unchanged.length })}
                  </SectionTitle>
                  <ItemGroup>
                    {result.unchanged.map((id) => (
                      <ResultBlockItem
                        key={`apply-unchanged-${id}`}
                        id={id}
                        row={afterById.get(id) ?? beforeById.get(id)}
                        unit={unit}
                        variant="muted"
                        badge={
                          <Badge variant="outline">{t("report.status.unchanged")}</Badge>
                        }
                      />
                    ))}
                  </ItemGroup>
                </div>
              ) : null}

              <p className="text-xs text-muted-foreground">
                {untouched.length > 0
                  ? t("report.untouchedSummary", {
                      count: untouched.length,
                      ids: formatIdList(untouched)
                    })
                  : t("report.untouchedNone")}
              </p>
            </div>
          </ScrollArea>

          <DialogFooter>
            {result.undoAvailable ? (
              <Button type="button" variant="outline" onClick={onRequestUndo}>
                <IconPlaceholder
                  lucide="Undo2"
                  hugeicons="Undo02Icon"
                  remixicon="RiArrowGoBackLine"
                />
                {t("report.undoButton")}
              </Button>
            ) : null}
            <Button type="button" onClick={onClose}>
              {t("actions.close")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    );
  }

  const result = report.result;
  const afterById = new Map(result.afterBlocks.map((row) => [row.id, row]));
  const beforeById = new Map(result.beforeBlocks.map((row) => [row.id, row]));
  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>{t("report.undoTitle")}</DialogTitle>
          <DialogDescription>
            {t("report.undoDescription", {
              design: result.designName || "-",
              count: result.count
            })}
          </DialogDescription>
        </DialogHeader>

        <div className="flex flex-wrap items-center gap-1.5">
          <Badge variant="secondary">
            {t("report.summary.restored", { count: result.updated.length })}
          </Badge>
          <Badge variant="outline">
            {t("report.summary.unchanged", { count: result.unchanged.length })}
          </Badge>
          <Badge variant={result.failed.length > 0 ? "destructive" : "outline"}>
            {t("report.summary.failed", { count: result.failed.length })}
          </Badge>
          <Badge variant="outline">
            {t("report.summary.currentCount", { count: result.count })}
          </Badge>
        </div>

        <ScrollArea className="min-h-0" viewportClassName="max-h-[48vh] [&>div]:!block">
          <div className="flex flex-col gap-3 p-0.5">
            {result.failed.length > 0 ? (
              <div className="flex flex-col gap-1.5">
                <SectionTitle>
                  {t("report.section.failed", { count: result.failed.length })}
                </SectionTitle>
                <ItemGroup>
                  {result.failed.map((failure, index) => (
                    <Item
                      key={`undo-fail-${failure.id}-${index}`}
                      variant="outline"
                    >
                      <ItemContent>
                        <ItemTitle>
                          #{failure.id} · {stageLabel(failure.stage, t)}
                        </ItemTitle>
                        <ItemDescription className="line-clamp-none whitespace-normal break-words text-destructive">
                          {failure.message}
                        </ItemDescription>
                      </ItemContent>
                      <ItemActions>
                        <Badge variant="destructive">{t("report.status.failed")}</Badge>
                      </ItemActions>
                    </Item>
                  ))}
                </ItemGroup>
              </div>
            ) : null}

            {result.updated.length > 0 ? (
              <div className="flex flex-col gap-1.5">
                <SectionTitle>
                  {t("report.section.restored", { count: result.updated.length })}
                </SectionTitle>
                <ItemGroup>
                  {result.updated.map((id) => (
                    <ResultBlockItem
                      key={`undo-restored-${id}`}
                      id={id}
                      row={afterById.get(id) ?? beforeById.get(id)}
                      unit={unit}
                      badge={
                        <Badge variant="secondary">
                          {t("report.status.restored")}
                        </Badge>
                      }
                    />
                  ))}
                </ItemGroup>
              </div>
            ) : null}

            {result.unchanged.length > 0 ? (
              <div className="flex flex-col gap-1.5">
                <SectionTitle>
                  {t("report.section.unchanged", { count: result.unchanged.length })}
                </SectionTitle>
                <ItemGroup>
                  {result.unchanged.map((id) => (
                    <ResultBlockItem
                      key={`undo-unchanged-${id}`}
                      id={id}
                      row={afterById.get(id) ?? beforeById.get(id)}
                      unit={unit}
                      variant="muted"
                      badge={
                        <Badge variant="outline">
                          {t("report.status.unchanged")}
                        </Badge>
                      }
                    />
                  ))}
                </ItemGroup>
              </div>
            ) : null}

            {result.createdBlockIds.length > 0 ? (
              <Alert>
                <AlertTitle>{t("report.undoRemainingTitle")}</AlertTitle>
                <AlertDescription>
                  {t("report.undoRemainingDescription", {
                    ids: formatIdList(result.createdBlockIds)
                  })}
                </AlertDescription>
              </Alert>
            ) : null}
          </div>
        </ScrollArea>

        <DialogFooter>
          {result.undoAvailable ? (
            <Button type="button" variant="outline" onClick={onRequestUndo}>
              <IconPlaceholder
                lucide="Undo2"
                hugeicons="Undo02Icon"
                remixicon="RiArrowGoBackLine"
              />
              {t("report.retryUndoButton")}
            </Button>
          ) : null}
          <Button type="button" onClick={onClose}>
            {t("actions.close")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
