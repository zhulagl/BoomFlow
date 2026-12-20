import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger
} from "@/components/ui/collapsible";
import {
  Field,
  FieldDescription,
  FieldLabel
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import { Item } from "@/components/ui/item";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import type {
  XCrossDisplayUnit,
  XCrossImpedanceKind,
  XCrossImpedanceRow,
  XCrossLayer
} from "@/features/boomflow/types";

import {
  formatDisplayNumber,
  IMPEDANCE_KIND_OPTIONS,
  LAYER_TYPE_OPTIONS,
  MIL_TO_MM,
  STANDARD_MATERIALS
} from "./xcross-model";

const EMPTY_VALUE = "__EMPTY__";

export function NumericInput({
  id,
  value,
  factor = 1,
  integer = false,
  disabled,
  invalid,
  onChange
}: {
  id?: string;
  value: number;
  factor?: number;
  integer?: boolean;
  disabled?: boolean;
  invalid?: boolean;
  onChange: (value: number) => void;
}) {
  const format = (raw: number) => {
    const scaled = Number.isFinite(raw) ? raw * factor : 0;
    if (integer) return String(Math.round(scaled));
    return formatDisplayNumber(scaled, "mil");
  };
  const [text, setText] = useState(() => format(value));
  const focusedRef = useRef(false);
  const external = format(value);

  useEffect(() => {
    if (!focusedRef.current) {
      setText(external);
    }
  }, [external]);

  return (
    <Input
      id={id}
      type="number"
      step="any"
      inputMode="decimal"
      value={text}
      disabled={disabled}
      aria-invalid={invalid || undefined}
      onFocus={() => {
        focusedRef.current = true;
      }}
      onBlur={() => {
        focusedRef.current = false;
        setText(format(value));
      }}
      onChange={(event) => {
        const next = event.target.value;
        setText(next);
        if (next.trim() === "") {
          onChange(0);
          return;
        }
        const parsed = Number(next);
        if (!Number.isFinite(parsed)) return;
        const stored = parsed / factor;
        onChange(integer ? Math.trunc(stored) : stored);
      }}
    />
  );
}

function UnitNumericInput({
  value,
  unit,
  disabled,
  invalid,
  onChange
}: {
  value: number;
  unit: XCrossDisplayUnit;
  disabled?: boolean;
  invalid?: boolean;
  onChange: (value: number) => void;
}) {
  const factor = unit === "mm" ? MIL_TO_MM : 1;
  return (
    <NumericInput
      value={value}
      factor={factor}
      disabled={disabled}
      invalid={invalid}
      onChange={onChange}
    />
  );
}

function PatternsInput({
  values,
  disabled,
  onChange
}: {
  values: string[];
  disabled?: boolean;
  onChange: (values: string[]) => void;
}) {
  const joined = values.join("\n");
  const [text, setText] = useState(joined);
  const focusedRef = useRef(false);
  useEffect(() => {
    if (!focusedRef.current) setText(joined);
  }, [joined]);
  return (
    <Textarea
      value={text}
      disabled={disabled}
      placeholder={"CLK*\nDATA?\nGND"}
      className="min-h-[72px]"
      onFocus={() => {
        focusedRef.current = true;
      }}
      onBlur={() => {
        focusedRef.current = false;
        setText(joined);
      }}
      onChange={(event) => {
        const raw = event.target.value;
        setText(raw);
        const parsed = raw
          .split(/[\n,]+/)
          .map((item) => item.trim())
          .filter(Boolean);
        onChange(parsed);
      }}
    />
  );
}

function SentinelSelect({
  id,
  value,
  options,
  disabled,
  onChange
}: {
  id?: string;
  value: string;
  options: { value: string; label: string }[];
  disabled?: boolean;
  onChange: (value: string) => void;
}) {
  const current = value === "" ? EMPTY_VALUE : value;
  const hasCurrent = value === "" || options.some((option) => option.value === value);
  const items = hasCurrent ? options : [{ value, label: value }, ...options];
  return (
    <Select
      value={current}
      disabled={disabled}
      onValueChange={(next) => onChange(next === EMPTY_VALUE ? "" : next)}
    >
      <SelectTrigger id={id} className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent position="popper">
        {items.map((option) => (
          <SelectItem
            key={option.value === "" ? EMPTY_VALUE : option.value}
            value={option.value === "" ? EMPTY_VALUE : option.value}
          >
            {option.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function CheckboxField({
  id,
  checked,
  label,
  disabled,
  onChange
}: {
  id: string;
  checked: boolean;
  label: string;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="flex items-center gap-2 py-1">
      <Checkbox
        id={id}
        checked={checked}
        disabled={disabled}
        onCheckedChange={(value) => onChange(value === true)}
      />
      <FieldLabel htmlFor={id}>{label}</FieldLabel>
    </div>
  );
}

export function LayerEditor({
  layer,
  index,
  count,
  unit,
  materials,
  issues,
  disabled,
  open,
  onToggleOpen,
  onChange,
  onMoveUp,
  onMoveDown,
  onDuplicate,
  onDelete
}: {
  layer: XCrossLayer;
  index: number;
  count: number;
  unit: XCrossDisplayUnit;
  materials: string[];
  issues: string[];
  disabled: boolean;
  open: boolean;
  onToggleOpen: (open: boolean) => void;
  onChange: (patch: Partial<XCrossLayer>) => void;
  onMoveUp: () => void;
  onMoveDown: () => void;
  onDuplicate: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("xcross");
  const idPrefix = `xcross-layer-${index}`;
  const materialOptions = useMemo(() => {
    const values = [
      "",
      layer.material,
      ...materials,
      ...STANDARD_MATERIALS
    ]
      .map((value) => value.trim())
      .filter((value, position, list) => value !== "" && list.indexOf(value) === position);
    return [{ value: "", label: t("layer.materialKeep") }, ...values.map((value) => ({ value, label: value }))];
  }, [layer.material, materials, t]);

  const typeOptions = useMemo(() => {
    const values = Array.from(
      new Set([layer.layerType, ...LAYER_TYPE_OPTIONS].filter(Boolean))
    );
    return values.map((value) => ({ value, label: value }));
  }, [layer.layerType]);

  const layerTypeKey =
    layer.layerType.trim().toUpperCase() ||
    (layer.layerFunction.trim().toUpperCase() === "SURFACE" ? "SURFACE" : "");
  const nameOptional = layerTypeKey === "DIELECTRIC" || layerTypeKey === "SURFACE";

  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-0">
      <Collapsible open={open} onOpenChange={onToggleOpen} className="flex flex-col gap-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <CollapsibleTrigger asChild>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              disabled={disabled}
              className="min-w-0 flex-1 justify-start"
            >
              <IconPlaceholder
                lucide={open ? "ChevronDown" : "ChevronRight"}
                hugeicons={open ? "ArrowDown01Icon" : "ArrowRight01Icon"}
                remixicon={open ? "RiArrowDownSLine" : "RiArrowRightSLine"}
              />
              <span className="truncate">
                {t("layer.summary", {
                  index: index + 1,
                  name: layer.name || t("layer.unnamed"),
                  type: layer.layerType || "-",
                  material: layer.material || t("layer.materialKeep"),
                  thickness: formatDisplayNumber(layer.thicknessMil, unit),
                  unit
                })}
              </span>
            </Button>
          </CollapsibleTrigger>
          <div className="flex flex-wrap items-center gap-1">
            {layer.layerType === "CONDUCTOR" || layer.layerType === "PLANE" ? (
              <Badge variant="secondary">{t("layer.copperBadge")}</Badge>
            ) : null}
            {layerTypeKey === "MASK" ? (
              <Badge variant="outline">{t("layer.maskBadge")}</Badge>
            ) : null}
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              disabled={disabled || index === 0}
              aria-label={t("layer.moveUp")}
              title={t("layer.moveUp")}
              onClick={onMoveUp}
            >
              <IconPlaceholder lucide="ArrowUp" hugeicons="ArrowUp01Icon" remixicon="RiArrowUpSLine" />
            </Button>
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              disabled={disabled || index === count - 1}
              aria-label={t("layer.moveDown")}
              title={t("layer.moveDown")}
              onClick={onMoveDown}
            >
              <IconPlaceholder lucide="ArrowDown" hugeicons="ArrowDown01Icon" remixicon="RiArrowDownSLine" />
            </Button>
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              disabled={disabled}
              aria-label={t("layer.duplicate")}
              title={t("layer.duplicate")}
              onClick={onDuplicate}
            >
              <IconPlaceholder lucide="Copy" hugeicons="Copy01Icon" remixicon="RiFileCopyLine" />
            </Button>
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              disabled={disabled}
              aria-label={t("layer.delete")}
              title={t("layer.delete")}
              onClick={onDelete}
            >
              <IconPlaceholder lucide="Trash2" hugeicons="Delete02Icon" remixicon="RiDeleteBinLine" />
            </Button>
          </div>
        </div>

        <CollapsibleContent>
          <div className="flex flex-col gap-2 p-0.5">
            {issues.length > 0 ? (
              <Alert variant="destructive">
                <AlertDescription>
                  <ul className="list-disc space-y-0.5 pl-4 text-xs">
                    {issues.map((issue, issueIndex) => (
                      <li key={`${issueIndex}-${issue}`}>{issue}</li>
                    ))}
                  </ul>
                </AlertDescription>
              </Alert>
            ) : null}

            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-name`}>{t("layer.name")}</FieldLabel>
                <Input
                  id={`${idPrefix}-name`}
                  value={layer.name}
                  disabled={disabled}
                  placeholder={
                    nameOptional
                      ? t("layer.nameOptionalPlaceholder")
                      : t("layer.nameRequiredPlaceholder")
                  }
                  onChange={(event) => onChange({ name: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-type`}>{t("layer.type")}</FieldLabel>
                <SentinelSelect
                  id={`${idPrefix}-type`}
                  value={layer.layerType}
                  options={typeOptions}
                  disabled={disabled}
                  onChange={(value) => onChange({ layerType: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-function`}>{t("layer.function")}</FieldLabel>
                <Input
                  id={`${idPrefix}-function`}
                  value={layer.layerFunction}
                  disabled={disabled}
                  placeholder={
                    layerTypeKey === "MASK"
                      ? "SOLDER_MASK / SOLDER_PASTE"
                      : "SIGNAL / PLANE / CORE / PREPREG"
                  }
                  onChange={(event) => onChange({ layerFunction: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-material`}>{t("layer.material")}</FieldLabel>
                <SentinelSelect
                  id={`${idPrefix}-material`}
                  value={layer.material}
                  options={materialOptions}
                  disabled={disabled}
                  onChange={(value) => onChange({ material: value })}
                />
                <FieldDescription>{t("layer.materialHint")}</FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-thickness`}>
                  {t("layer.thickness", { unit })}
                </FieldLabel>
                <UnitNumericInput
                  value={layer.thicknessMil}
                  unit={unit}
                  disabled={disabled}
                  onChange={(value) => onChange({ thicknessMil: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-etch`}>{t("layer.etchFactor")}</FieldLabel>
                <NumericInput
                  value={layer.etchFactor}
                  integer
                  disabled={disabled}
                  onChange={(value) => onChange({ etchFactor: value })}
                />
                <FieldDescription>{t("layer.etchFactorHint")}</FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-tol-plus`}>
                  {t("layer.tolPlus", { unit })}
                </FieldLabel>
                <UnitNumericInput
                  value={layer.tolPlusMil}
                  unit={unit}
                  disabled={disabled}
                  onChange={(value) => onChange({ tolPlusMil: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-tol-minus`}>
                  {t("layer.tolMinus", { unit })}
                </FieldLabel>
                <UnitNumericInput
                  value={layer.tolMinusMil}
                  unit={unit}
                  disabled={disabled}
                  onChange={(value) => onChange({ tolMinusMil: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-dk`}>{t("layer.dk")}</FieldLabel>
                <Input
                  id={`${idPrefix}-dk`}
                  value={layer.dk}
                  disabled={disabled}
                  placeholder="4.2"
                  onChange={(event) => onChange({ dk: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-df`}>{t("layer.df")}</FieldLabel>
                <Input
                  id={`${idPrefix}-df`}
                  value={layer.df}
                  disabled={disabled}
                  placeholder="0.02"
                  onChange={(event) => onChange({ df: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-conductivity`}>
                  {t("layer.conductivity")}
                </FieldLabel>
                <Input
                  id={`${idPrefix}-conductivity`}
                  value={layer.conductivity}
                  disabled={disabled}
                  placeholder="20000"
                  onChange={(event) => onChange({ conductivity: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-layer-id`}>{t("layer.layerId")}</FieldLabel>
                <Input
                  id={`${idPrefix}-layer-id`}
                  value={layer.layerId}
                  maxLength={3}
                  disabled={disabled}
                  onChange={(event) => onChange({ layerId: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-width`}>
                  {t("layer.whatIfWidth", { unit })}
                </FieldLabel>
                <UnitNumericInput
                  value={layer.widthMil}
                  unit={unit}
                  disabled={disabled}
                  onChange={(value) => onChange({ widthMil: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-diff-spacing`}>
                  {t("layer.whatIfDiffSpacing", { unit })}
                </FieldLabel>
                <UnitNumericInput
                  value={layer.diffSpacingMil}
                  unit={unit}
                  disabled={disabled}
                  onChange={(value) => onChange({ diffSpacingMil: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-diff-coupling`}>
                  {t("layer.diffCoupling")}
                </FieldLabel>
                <SentinelSelect
                  id={`${idPrefix}-diff-coupling`}
                  value={layer.diffCouplingType}
                  options={[
                    { value: "", label: t("layer.couplingEmpty") },
                    { value: "EDGE", label: "EDGE" }
                  ]}
                  disabled={disabled}
                  onChange={(value) => onChange({ diffCouplingType: value })}
                />
              </Field>
            </div>

            <div className="flex flex-wrap items-center gap-4">
              <CheckboxField
                id={`${idPrefix}-negative`}
                checked={layer.negativeArtwork}
                label={t("layer.negativeArtwork")}
                disabled={disabled}
                onChange={(checked) => onChange({ negativeArtwork: checked })}
              />
              <CheckboxField
                id={`${idPrefix}-shield`}
                checked={layer.shield}
                label={t("layer.shield")}
                disabled={disabled}
                onChange={(checked) => onChange({ shield: checked })}
              />
              <CheckboxField
                id={`${idPrefix}-si-ignore`}
                checked={layer.siIgnore}
                label={t("layer.siIgnore")}
                disabled={disabled}
                onChange={(checked) => onChange({ siIgnore: checked })}
              />
            </div>
          </div>
        </CollapsibleContent>
      </Collapsible>
    </Item>
  );
}

export function ImpedanceEditor({
  row,
  index,
  layers,
  issues,
  disabled,
  open,
  unit,
  onToggleOpen,
  onChange,
  onDuplicate,
  onDelete
}: {
  row: XCrossImpedanceRow;
  index: number;
  layers: XCrossLayer[];
  issues: string[];
  disabled: boolean;
  open: boolean;
  unit: XCrossDisplayUnit;
  onToggleOpen: (open: boolean) => void;
  onChange: (patch: Partial<XCrossImpedanceRow>) => void;
  onDuplicate: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("xcross");
  const idPrefix = `xcross-row-${index}`;
  const layerNames = useMemo(
    () => Array.from(new Set(layers.map((layer) => layer.name.trim()).filter(Boolean))),
    [layers]
  );
  const signalOptions = useMemo(() => {
    const values = Array.from(new Set([row.signalLayer, ...layerNames].filter(Boolean)));
    return [
      { value: "", label: t("impedance.selectLayer") },
      ...values.map((value) => ({ value, label: value }))
    ];
  }, [layerNames, row.signalLayer, t]);
  const referenceOptions = useMemo(() => {
    const planeNames = layerNames.filter((name) =>
      layers.some(
        (layer) =>
          layer.name.trim().toUpperCase() === name.toUpperCase() &&
          layer.layerType.trim().toUpperCase() === "PLANE"
      )
    );
    const values = Array.from(
      new Set([row.referenceLayer, ...planeNames].filter(Boolean))
    );
    return [
      { value: "", label: t("impedance.selectReference") },
      ...values.map((value) => ({ value, label: value }))
    ];
  }, [layerNames, layers, row.referenceLayer, t]);

  const kindLabel = (kind: XCrossImpedanceKind) => {
    const found = IMPEDANCE_KIND_OPTIONS.find((item) => item.value === kind);
    return found ? t(found.labelKey) : kind;
  };

  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-0">
      <Collapsible open={open} onOpenChange={onToggleOpen} className="flex flex-col gap-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <CollapsibleTrigger asChild>
            <Button
              type="button"
              size="sm"
              variant="ghost"
              disabled={disabled}
              className="min-w-0 flex-1 justify-start"
            >
              <IconPlaceholder
                lucide={open ? "ChevronDown" : "ChevronRight"}
                hugeicons={open ? "ArrowDown01Icon" : "ArrowRight01Icon"}
                remixicon={open ? "RiArrowDownSLine" : "RiArrowRightSLine"}
              />
              <span className="truncate">
                {t("impedance.summary", {
                  id: row.id || t("impedance.unnamed"),
                  type: kindLabel(row.type),
                  signal: row.signalLayer || "-",
                  reference: row.referenceLayer || "-",
                  width: formatDisplayNumber(row.traceWidthMil, unit),
                  unit
                })}
              </span>
            </Button>
          </CollapsibleTrigger>
          <div className="flex flex-wrap items-center gap-1">
            {row.primary ? <Badge variant="secondary">{t("impedance.primaryBadge")}</Badge> : null}
            {!row.enabled ? <Badge variant="outline">{t("impedance.disabledBadge")}</Badge> : null}
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              disabled={disabled}
              aria-label={t("impedance.duplicate")}
              title={t("impedance.duplicate")}
              onClick={onDuplicate}
            >
              <IconPlaceholder lucide="Copy" hugeicons="Copy01Icon" remixicon="RiFileCopyLine" />
            </Button>
            <Button
              type="button"
              size="icon-sm"
              variant="ghost"
              disabled={disabled}
              aria-label={t("impedance.delete")}
              title={t("impedance.delete")}
              onClick={onDelete}
            >
              <IconPlaceholder lucide="Trash2" hugeicons="Delete02Icon" remixicon="RiDeleteBinLine" />
            </Button>
          </div>
        </div>

        <CollapsibleContent>
          <div className="flex flex-col gap-2 p-0.5">
            {issues.length > 0 ? (
              <Alert variant="destructive">
                <AlertDescription>
                  <ul className="list-disc space-y-0.5 pl-4 text-xs">
                    {issues.map((issue, issueIndex) => (
                      <li key={`${issueIndex}-${issue}`}>{issue}</li>
                    ))}
                  </ul>
                </AlertDescription>
              </Alert>
            ) : null}

            <div className="flex flex-wrap items-center gap-4">
              <CheckboxField
                id={`${idPrefix}-enabled`}
                checked={row.enabled}
                label={t("impedance.enabled")}
                disabled={disabled}
                onChange={(checked) => onChange({ enabled: checked })}
              />
              <CheckboxField
                id={`${idPrefix}-primary`}
                checked={row.primary}
                label={t("impedance.primary")}
                disabled={disabled}
                onChange={(checked) => onChange({ primary: checked })}
              />
            </div>
            <FieldDescription>{t("impedance.primaryHint")}</FieldDescription>

            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-id`}>{t("impedance.id")}</FieldLabel>
                <Input
                  id={`${idPrefix}-id`}
                  value={row.id}
                  disabled={disabled}
                  onChange={(event) => onChange({ id: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-type`}>{t("impedance.type")}</FieldLabel>
                <Select
                  value={row.type}
                  disabled={disabled}
                  onValueChange={(value) => {
                    if (value === "single_ended" || value === "coplanar" || value === "differential") {
                      onChange({
                        type: value,
                        couplingType: value === "differential" ? "EDGE" : "",
                        spacingMil: value === "single_ended" ? 0 : row.spacingMil
                      });
                    }
                  }}
                >
                  <SelectTrigger id={`${idPrefix}-type`} className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent position="popper">
                    {IMPEDANCE_KIND_OPTIONS.map((option) => (
                      <SelectItem key={option.value} value={option.value}>
                        {t(option.labelKey)}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-signal`}>{t("impedance.signalLayer")}</FieldLabel>
                <SentinelSelect
                  id={`${idPrefix}-signal`}
                  value={row.signalLayer}
                  options={signalOptions}
                  disabled={disabled}
                  onChange={(value) => onChange({ signalLayer: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-reference`}>
                  {t("impedance.referenceLayer")}
                </FieldLabel>
                <SentinelSelect
                  id={`${idPrefix}-reference`}
                  value={row.referenceLayer}
                  options={referenceOptions}
                  disabled={disabled}
                  onChange={(value) => onChange({ referenceLayer: value })}
                />
                <FieldDescription>{t("impedance.referenceHint")}</FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-trace-width`}>
                  {t("impedance.traceWidth", { unit })}
                </FieldLabel>
                <UnitNumericInput
                  value={row.traceWidthMil}
                  unit={unit}
                  disabled={disabled}
                  onChange={(value) => onChange({ traceWidthMil: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-spacing`}>
                  {row.type === "differential"
                    ? t("impedance.diffSpacing", { unit })
                    : row.type === "coplanar"
                      ? t("impedance.coplanarSpacing", { unit })
                      : t("impedance.spacingOptional", { unit })}
                </FieldLabel>
                <UnitNumericInput
                  value={row.spacingMil}
                  unit={unit}
                  disabled={disabled || row.type === "single_ended"}
                  onChange={(value) => onChange({ spacingMil: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-target`}>
                  {t("impedance.targetOhm")}
                </FieldLabel>
                <NumericInput
                  value={row.targetOhm}
                  disabled={disabled}
                  onChange={(value) => onChange({ targetOhm: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-tolerance`}>
                  {t("impedance.tolerancePercent")}
                </FieldLabel>
                <NumericInput
                  value={row.tolerancePercent}
                  disabled={disabled}
                  onChange={(value) => onChange({ tolerancePercent: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-coupling`}>
                  {t("impedance.couplingType")}
                </FieldLabel>
                <SentinelSelect
                  id={`${idPrefix}-coupling`}
                  value={row.couplingType}
                  options={[
                    { value: "", label: t("impedance.couplingEmpty") },
                    { value: "EDGE", label: "EDGE" }
                  ]}
                  disabled={disabled || row.type !== "differential"}
                  onChange={(value) => onChange({ couplingType: value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-diff-mode`}>
                  {t("impedance.diffPairMode")}
                </FieldLabel>
                <Input
                  id={`${idPrefix}-diff-mode`}
                  value={row.diffPairMode}
                  disabled={disabled}
                  onChange={(event) => onChange({ diffPairMode: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-ground`}>{t("impedance.groundNet")}</FieldLabel>
                <Input
                  id={`${idPrefix}-ground`}
                  value={row.groundNet}
                  disabled={disabled}
                  placeholder="GND"
                  onChange={(event) => onChange({ groundNet: event.target.value })}
                />
                <FieldDescription>{t("impedance.groundNetHint")}</FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor={`${idPrefix}-notes`}>{t("impedance.notes")}</FieldLabel>
                <Input
                  id={`${idPrefix}-notes`}
                  value={row.notes}
                  disabled={disabled}
                  onChange={(event) => onChange({ notes: event.target.value })}
                />
              </Field>
            </div>

            <Field>
              <FieldLabel htmlFor={`${idPrefix}-patterns`}>
                {t("impedance.networkPatterns")}
              </FieldLabel>
              <PatternsInput
                values={row.networkPatterns}
                disabled={disabled}
                onChange={(values) => onChange({ networkPatterns: values })}
              />
              <FieldDescription>{t("impedance.networkPatternsHint")}</FieldDescription>
            </Field>
          </div>
        </CollapsibleContent>
      </Collapsible>
    </Item>
  );
}
