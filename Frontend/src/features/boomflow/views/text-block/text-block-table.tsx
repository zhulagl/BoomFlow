import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "@/components/ui/button";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow
} from "@/components/ui/table";
import type { TextBlockRow } from "@/features/boomflow/types";

import {
  FIELD_LABEL_KEYS,
  NUMERIC_FIELDS,
  TEXT_BLOCK_MAX_NAME_LENGTH,
  formatUnitValueFromMil,
  parseDisplayToMil,
  parseIntegerId,
  type EditableTextBlockRow,
  type TextBlockNumericField,
  type TextBlockUnit
} from "./text-block-model";

interface DraftNumberCellProps {
  cellKey: string;
  formattedValue: string;
  parse: (raw: string) => number | null;
  invalid: boolean;
  disabled?: boolean;
  ariaLabel: string;
  issueMessage: string;
  inputMode: "numeric" | "decimal";
  className?: string;
  onCommit: (value: number) => void;
  onCellIssue: (cellKey: string, message: string | null) => void;
}

function DraftNumberCell({
  cellKey,
  formattedValue,
  parse,
  invalid,
  disabled,
  ariaLabel,
  issueMessage,
  inputMode,
  className,
  onCommit,
  onCellIssue
}: DraftNumberCellProps) {
  const [draft, setDraft] = useState(formattedValue);
  const focusedRef = useRef(false);
  const formattedRef = useRef(formattedValue);
  formattedRef.current = formattedValue;

  useEffect(() => {
    if (!focusedRef.current) {
      setDraft(formattedValue);
    }
  }, [formattedValue]);

  return (
    <Input
      value={draft}
      inputMode={inputMode}
      autoComplete="off"
      spellCheck={false}
      className={className}
      disabled={disabled}
      aria-label={ariaLabel}
      aria-invalid={invalid || undefined}
      onFocus={() => {
        focusedRef.current = true;
      }}
      onChange={(event) => {
        const raw = event.target.value;
        setDraft(raw);
        const parsed = parse(raw);
        if (parsed === null) {
          onCellIssue(cellKey, issueMessage);
        } else {
          onCellIssue(cellKey, null);
          onCommit(parsed);
        }
      }}
      onBlur={() => {
        focusedRef.current = false;
        const parsed = parse(draft);
        if (parsed === null) {
          onCellIssue(cellKey, issueMessage);
          return;
        }
        onCellIssue(cellKey, null);
        setDraft(formattedRef.current);
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          event.currentTarget.blur();
        } else if (event.key === "Escape") {
          onCellIssue(cellKey, null);
          setDraft(formattedRef.current);
          event.currentTarget.blur();
        }
      }}
    />
  );
}

export interface TextBlockTableProps {
  rows: EditableTextBlockRow[];
  unit: TextBlockUnit;
  invalidCells: Record<string, boolean>;
  disabled?: boolean;
  onRowChange: (rowKey: string, patch: Partial<TextBlockRow>) => void;
  onCellIssue: (cellKey: string, message: string | null) => void;
  onCopyRow: (row: EditableTextBlockRow) => void;
  onDeleteRow: (row: EditableTextBlockRow) => void;
}

export function TextBlockTable({
  rows,
  unit,
  invalidCells,
  disabled,
  onRowChange,
  onCellIssue,
  onCopyRow,
  onDeleteRow
}: TextBlockTableProps) {
  const { t } = useTranslation("text-block");
  const numberIssue = t("validation.numberInvalid");
  const idIssue = t("validation.idInvalid");
  const numericHeaders = useMemo(
    () =>
      NUMERIC_FIELDS.map((field) => ({
        field,
        label: t("table.columns.fieldWithUnit", {
          field: t(FIELD_LABEL_KEYS[field]),
          unit
        })
      })),
    [t, unit]
  );

  return (
    <Table className="min-w-[820px]">
      <TableHeader>
        <TableRow>
          <TableHead className="w-20">{t("table.columns.id")}</TableHead>
          <TableHead className="w-36">{t("table.columns.name")}</TableHead>
          {numericHeaders.map(({ field, label }) => (
            <TableHead key={field} className="w-24">
              {label}
            </TableHead>
          ))}
          <TableHead className="w-24 text-right">{t("table.columns.actions")}</TableHead>
        </TableRow>
      </TableHeader>
      <TableBody>
        {rows.map((row) => {
          const idCellKey = `${row.key}:id`;
          const nameCellKey = `${row.key}:name`;
          return (
            <TableRow key={row.key}>
              <TableCell>
                <DraftNumberCell
                  cellKey={idCellKey}
                  formattedValue={String(row.id)}
                  parse={parseIntegerId}
                  invalid={Boolean(invalidCells[idCellKey])}
                  disabled={disabled}
                  ariaLabel={t("table.aria.id")}
                  issueMessage={idIssue}
                  inputMode="numeric"
                  className="w-16"
                  onCommit={(value) => onRowChange(row.key, { id: value })}
                  onCellIssue={onCellIssue}
                />
              </TableCell>
              <TableCell>
                <Input
                  value={row.name}
                  maxLength={TEXT_BLOCK_MAX_NAME_LENGTH}
                  disabled={disabled}
                  placeholder={t("table.namePlaceholder")}
                  aria-label={t("table.aria.name", { id: row.id })}
                  aria-invalid={Boolean(invalidCells[nameCellKey]) || undefined}
                  className="w-32"
                  onChange={(event) =>
                    onRowChange(row.key, { name: event.target.value })
                  }
                />
              </TableCell>
              {NUMERIC_FIELDS.map((field: TextBlockNumericField) => {
                const cellKey = `${row.key}:${field}`;
                return (
                  <TableCell key={field}>
                    <DraftNumberCell
                      cellKey={cellKey}
                      formattedValue={formatUnitValueFromMil(row[field], unit)}
                      parse={(raw) => parseDisplayToMil(raw, unit)}
                      invalid={Boolean(invalidCells[cellKey])}
                      disabled={disabled}
                      ariaLabel={t("table.aria.field", {
                        field: t(FIELD_LABEL_KEYS[field]),
                        id: row.id
                      })}
                      issueMessage={numberIssue}
                      inputMode="decimal"
                      className="w-20"
                      onCommit={(value) => onRowChange(row.key, { [field]: value })}
                      onCellIssue={onCellIssue}
                    />
                  </TableCell>
                );
              })}
              <TableCell className="text-right">
                <div className="flex items-center justify-end gap-1">
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    disabled={disabled}
                    aria-label={t("table.copyRowAria", { id: row.id })}
                    title={t("table.copyRow")}
                    onClick={() => onCopyRow(row)}
                  >
                    <IconPlaceholder
                      lucide="Copy"
                      hugeicons="Copy01Icon"
                      remixicon="RiFileCopyLine"
                    />
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="icon-sm"
                    disabled={disabled}
                    aria-label={t("table.deleteRowAria", { id: row.id })}
                    title={t("table.deleteRow")}
                    onClick={() => onDeleteRow(row)}
                  >
                    <IconPlaceholder
                      lucide="Trash2"
                      hugeicons="Delete02Icon"
                      remixicon="RiDeleteBinLine"
                    />
                  </Button>
                </div>
              </TableCell>
            </TableRow>
          );
        })}
      </TableBody>
    </Table>
  );
}
