import { useId, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { Badge } from "@/components/ui/badge";
import { Field, FieldDescription, FieldError, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import type { CisColumnMeta, CisRowIssue } from "@/features/boomflow/types";

export const ENTRY_BATCH_LIMIT = 10;
export const ENTRY_INSTALL_COLUMN = "安装方式";
export const ENTRY_INSTALL_SMT = "SMT";
export const ENTRY_INSTALL_THROUGH_HOLE = "插件";
export const ENTRY_INSTALL_BLANK_VALUE = "__cis_install_blank__";
export const ENTRY_ENUM_BLANK_VALUE = "__cis_enum_blank__";

const REQUIRED_COLUMN_NAMES = ["原厂料号", "厂家", "物料编码", "part_type"];

export function isEntryIdColumn(column: CisColumnMeta): boolean {
  return column.name.toUpperCase() === "ID";
}

export function isEntryGeneratedColumn(column: CisColumnMeta): boolean {
  const extra = column.extra.toUpperCase();
  return (
    extra.includes("AUTO_INCREMENT") ||
    extra.includes("VIRTUAL GENERATED") ||
    extra.includes("STORED GENERATED")
  );
}

export function isEntryWritableColumn(column: CisColumnMeta): boolean {
  return !isEntryIdColumn(column) && !isEntryGeneratedColumn(column);
}

export function isEntryRequiredColumn(columnName: string): boolean {
  return REQUIRED_COLUMN_NAMES.includes(columnName.trim().toLowerCase());
}

export function isEntryPlaceholderValue(value: string | null | undefined): boolean {
  return value?.trim() === "必填";
}

const ENTRY_INSTALL_TEMPLATE_DEFAULT = "表贴 / 插件 / 人工";

export function entryInitialFieldValue(column: CisColumnMeta): string | null {
  if (
    column.name === ENTRY_INSTALL_COLUMN &&
    column.defaultValue?.trim() === ENTRY_INSTALL_TEMPLATE_DEFAULT
  ) {
    return column.nullable ? null : "";
  }
  return column.defaultValue !== null ? column.defaultValue : null;
}

export function entryCreateBaseFields(
  columns: CisColumnMeta[]
): Record<string, string | null> {
  const fields: Record<string, string | null> = {};
  for (const column of columns) {
    fields[column.name] = entryInitialFieldValue(column);
  }
  return fields;
}

interface EntryValueControlProps {
  column: CisColumnMeta;
  value: string | null;
  onChange: (value: string | null) => void;
  id?: string;
  ariaLabel?: string;
  ariaInvalid?: boolean;
  disabled?: boolean;
  placeholder?: string;
}

export function EntryValueControl({
  column,
  value,
  onChange,
  id,
  ariaLabel,
  ariaInvalid,
  disabled,
  placeholder
}: EntryValueControlProps) {
  const { t } = useTranslation("cis-db");
  const isInstallColumn = column.name === ENTRY_INSTALL_COLUMN;
  const isEnumColumn = !isInstallColumn && column.enumValues.length > 0;

  if (isInstallColumn) {
    const raw = value ?? "";
    const isLegacy = raw !== "" && raw !== ENTRY_INSTALL_SMT && raw !== ENTRY_INSTALL_THROUGH_HOLE;
    return (
      <Select
        value={raw === "" ? ENTRY_INSTALL_BLANK_VALUE : raw}
        disabled={disabled}
        onValueChange={(next) =>
          onChange(
            next === ENTRY_INSTALL_BLANK_VALUE
              ? column.nullable
                ? null
                : ""
              : next
          )
        }
      >
        <SelectTrigger
          id={id}
          className="w-full"
          aria-label={ariaLabel ?? column.name}
          aria-invalid={ariaInvalid}
        >
          <SelectValue placeholder={t("entry.selectPlaceholder")} />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={ENTRY_INSTALL_BLANK_VALUE}>{t("entry.installBlank")}</SelectItem>
          <SelectItem value={ENTRY_INSTALL_SMT}>{ENTRY_INSTALL_SMT}</SelectItem>
          <SelectItem value={ENTRY_INSTALL_THROUGH_HOLE}>{ENTRY_INSTALL_THROUGH_HOLE}</SelectItem>
          {isLegacy ? (
            <SelectItem value={raw}>
              {t("entry.installLegacyOption", { value: raw })}
            </SelectItem>
          ) : null}
        </SelectContent>
      </Select>
    );
  }

  if (isEnumColumn) {
    const raw = value ?? "";
    const isBlank = raw === "";
    const isLegacy = raw !== "" && !column.enumValues.includes(raw);
    return (
      <Select
        value={column.nullable && isBlank ? ENTRY_ENUM_BLANK_VALUE : raw}
        disabled={disabled}
        onValueChange={(next) =>
          onChange(next === ENTRY_ENUM_BLANK_VALUE ? null : next)
        }
      >
        <SelectTrigger
          id={id}
          className="w-full"
          aria-label={ariaLabel ?? column.name}
          aria-invalid={ariaInvalid}
        >
          <SelectValue placeholder={t("entry.selectPlaceholder")} />
        </SelectTrigger>
        <SelectContent>
          {column.nullable ? (
            <SelectItem value={ENTRY_ENUM_BLANK_VALUE}>
              {t("entry.enumBlank")}
            </SelectItem>
          ) : null}
          {column.enumValues.map((option) => (
            <SelectItem key={option} value={option}>
              {option}
            </SelectItem>
          ))}
          {isLegacy ? (
            <SelectItem value={raw}>
              {t("entry.enumLegacyOption", { value: raw })}
            </SelectItem>
          ) : null}
        </SelectContent>
      </Select>
    );
  }

  const numeric = /^(tinyint|smallint|mediumint|int|integer|bigint)$/i.test(column.dataType);
  const decimal = /^(decimal|numeric|float|double|real)$/i.test(column.dataType);

  return (
    <Input
      id={id}
      value={value ?? ""}
      disabled={disabled}
      aria-label={ariaLabel ?? column.name}
      aria-invalid={ariaInvalid}
      inputMode={numeric ? "numeric" : decimal ? "decimal" : undefined}
      placeholder={placeholder}
      title={column.columnType}
      onChange={(event) => {
        const next = event.target.value;
        onChange(next === "" && column.nullable ? null : next);
      }}
    />
  );
}

interface EntryFieldProps {
  column: CisColumnMeta;
  value: string | null;
  onChange: (value: string | null) => void;
  errors: CisRowIssue[];
  warnings: CisRowIssue[];
  disabled?: boolean;
  placeholder?: string;
  badges?: ReactNode;
}

export function EntryField({
  column,
  value,
  onChange,
  errors,
  warnings,
  disabled,
  placeholder,
  badges
}: EntryFieldProps) {
  const { t } = useTranslation("cis-db");
  const id = useId();
  const required = isEntryRequiredColumn(column.name);
  const placeholderValue = isEntryPlaceholderValue(value);
  const invalid = errors.length > 0 || placeholderValue;
  const fieldWarnings = warnings.filter(
    (warning) => warning.code !== "CIS_DB_PLACEHOLDER_VALUE"
  );

  return (
    <Field data-invalid={invalid || undefined} className="min-w-0">
      <FieldLabel htmlFor={id} className="flex flex-wrap items-center gap-1.5">
        <span className="break-all">{column.name}</span>
        {required ? <Badge variant="secondary">{t("entry.requiredBadge")}</Badge> : null}
        {placeholderValue ? (
          <Badge variant="destructive">{t("entry.placeholderBadge")}</Badge>
        ) : null}
        {badges}
      </FieldLabel>
      <EntryValueControl
        column={column}
        id={id}
        value={value}
        onChange={onChange}
        disabled={disabled}
        ariaInvalid={invalid}
        placeholder={placeholder}
      />
      <FieldDescription className="break-words">
        {column.columnType}
        {column.defaultValue !== null
          ? ` · ${t("entry.defaultHint", { value: column.defaultValue })}`
          : ""}
        {column.nullable ? "" : ` · ${t("entry.notNullHint")}`}
        {column.name === ENTRY_INSTALL_COLUMN &&
        (value === null || value.trim() === "")
          ? ` · ${t("entry.installBlankHint")}`
          : ""}
        {column.comment ? ` · ${column.comment}` : ""}
      </FieldDescription>
      {errors.length > 0 ? (
        <FieldError>{errors.map((issue) => issue.message).join("；")}</FieldError>
      ) : null}
      {fieldWarnings.length > 0 ? (
        <FieldDescription className="break-words">
          {fieldWarnings.map((warning) => warning.message).join("；")}
        </FieldDescription>
      ) : null}
    </Field>
  );
}
