import { useState } from "react";
import { useTranslation } from "react-i18next";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import {
  Field,
  FieldDescription,
  FieldLabel
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import {
  Item,
  ItemTitle
} from "@/components/ui/item";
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
  CmClassClassRule,
  CmConstraintValue,
  CmDiffPairAutoRule,
  CmDiffPairExplicit,
  CmElectricalCset,
  CmLayerConstraints,
  CmMatchResponse,
  CmNetClass,
  CmPhysicalCset,
  CmSpacingCset
} from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

import {
  CM_DOMAIN_OPTIONS,
  textToPatterns,
  textToVias,
  viasToText
} from "./constraint-manager-model";

const EMPTY_VALUE = "__CM_EMPTY__";

export interface CmMatchState {
  loading: boolean;
  error: string | null;
  data: CmMatchResponse | null;
}

function CmSelect({
  id,
  value,
  options,
  disabled,
  onChange
}: {
  id?: string;
  value: string;
  options: string[];
  disabled?: boolean;
  onChange: (value: string) => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const current = value.trim();
  const values = Array.from(
    new Set([current, ...options.map((item) => item.trim())].filter(Boolean))
  );
  return (
    <Select
      value={current === "" ? EMPTY_VALUE : current}
      disabled={disabled}
      onValueChange={(next) => onChange(next === EMPTY_VALUE ? "" : next)}
    >
      <SelectTrigger id={id} className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent position="popper">
        <SelectItem value={EMPTY_VALUE}>{t("select.unset")}</SelectItem>
        {values.map((item) => (
          <SelectItem key={item} value={item}>
            {item}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

function TokensInput({
  id,
  formatted,
  disabled,
  placeholder,
  parse,
  ariaLabel,
  onChange
}: {
  id?: string;
  formatted: string;
  disabled?: boolean;
  placeholder?: string;
  parse: (raw: string) => string[];
  ariaLabel?: string;
  onChange: (values: string[]) => void;
}) {
  const [text, setText] = useState<string | null>(null);

  return (
    <Input
      id={id}
      value={text ?? formatted}
      disabled={disabled}
      placeholder={placeholder}
      aria-label={ariaLabel}
      onFocus={() => setText(formatted)}
      onBlur={() => setText(null)}
      onChange={(event) => {
        const raw = event.target.value;
        setText(raw);
        onChange(parse(raw));
      }}
    />
  );
}

function PatternsTextarea({
  id,
  values,
  disabled,
  onChange
}: {
  id?: string;
  values: string[];
  disabled?: boolean;
  onChange: (values: string[]) => void;
}) {
  const joined = values.join("\n");
  const [text, setText] = useState<string | null>(null);

  return (
    <Textarea
      id={id}
      value={text ?? joined}
      disabled={disabled}
      placeholder={"CLK*\nDATA?\nGND"}
      className="min-h-[72px]"
      onFocus={() => setText(joined)}
      onBlur={() => setText(null)}
      onChange={(event) => {
        const raw = event.target.value;
        setText(raw);
        onChange(textToPatterns(raw));
      }}
    />
  );
}

function IssuesAlert({ issues }: { issues: string[] }) {
  if (issues.length === 0) return null;
  return (
    <Alert variant="destructive">
      <AlertDescription>
        <ul className="list-disc space-y-0.5 pl-4 text-xs">
          {issues.map((issue, index) => (
            <li key={`${index}-${issue}`} className="break-words">
              {issue}
            </li>
          ))}
        </ul>
      </AlertDescription>
    </Alert>
  );
}

function ConstraintValueRows({
  values,
  disabled,
  onChange
}: {
  values: CmConstraintValue[];
  disabled?: boolean;
  onChange: (values: CmConstraintValue[]) => void;
}) {
  const { t } = useTranslation("constraint-manager");

  const updateAt = (index: number, patch: Partial<CmConstraintValue>) => {
    onChange(
      values.map((item, position) =>
        position === index ? { ...item, ...patch } : item
      )
    );
  };

  return (
    <div className="flex flex-col gap-2">
      {values.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("values.empty")}</p>
      ) : (
        values.map((item, index) => (
          <div
            key={index}
            className="flex flex-wrap items-center gap-2 sm:flex-nowrap"
          >
            <Input
              value={item.name}
              disabled={disabled}
              placeholder={t("values.namePlaceholder")}
              aria-label={t("values.name")}
              onChange={(event) => updateAt(index, { name: event.target.value })}
            />
            <Input
              value={item.value}
              disabled={disabled}
              placeholder={t("values.valuePlaceholder")}
              aria-label={t("values.value")}
              onChange={(event) => updateAt(index, { value: event.target.value })}
            />
            <Button
              type="button"
              size="icon"
              variant="ghost"
              disabled={disabled}
              aria-label={t("values.remove")}
              title={t("values.remove")}
              onClick={() => onChange(values.filter((_, position) => position !== index))}
            >
              <IconPlaceholder
                lucide="Trash2"
                hugeicons="Delete02Icon"
                remixicon="RiDeleteBinLine"
              />
            </Button>
          </div>
        ))
      )}
      <div className="flex items-center">
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={disabled}
          onClick={() => onChange([...values, { name: "", value: "" }])}
        >
          <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
          {t("values.add")}
        </Button>
      </div>
    </div>
  );
}

function LayerConstraintsBlock({
  layers,
  disabled,
  onChange
}: {
  layers: CmLayerConstraints[];
  disabled?: boolean;
  onChange: (layers: CmLayerConstraints[]) => void;
}) {
  const { t } = useTranslation("constraint-manager");

  const updateLayer = (index: number, patch: Partial<CmLayerConstraints>) => {
    onChange(
      layers.map((layer, position) =>
        position === index ? { ...layer, ...patch } : layer
      )
    );
  };

  return (
    <div className="flex flex-col gap-2">
      {layers.length === 0 ? (
        <p className="text-xs text-muted-foreground">{t("layers.empty")}</p>
      ) : (
        layers.map((layer, index) => (
          <div
            key={index}
            className={cn(
              "flex flex-col gap-2 border border-border bg-muted/20 p-2.5",
              SHADCN_ITEM_RADIUS
            )}
          >
            <div className="flex flex-wrap items-center gap-2 sm:flex-nowrap">
              <Input
                value={layer.layer}
                disabled={disabled}
                placeholder={t("layers.layerPlaceholder")}
                aria-label={t("layers.layer")}
                onChange={(event) => updateLayer(index, { layer: event.target.value })}
              />
              <Button
                type="button"
                size="icon"
                variant="ghost"
                disabled={disabled}
                aria-label={t("layers.removeLayer")}
                title={t("layers.removeLayer")}
                onClick={() => onChange(layers.filter((_, position) => position !== index))}
              >
                <IconPlaceholder
                  lucide="Trash2"
                  hugeicons="Delete02Icon"
                  remixicon="RiDeleteBinLine"
                />
              </Button>
            </div>
            <ConstraintValueRows
              values={layer.values}
              disabled={disabled}
              onChange={(values) => updateLayer(index, { values })}
            />
          </div>
        ))
      )}
      <div className="flex items-center">
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={disabled}
          onClick={() =>
            onChange([...layers, { layer: "", values: [{ name: "", value: "" }] }])
          }
        >
          <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
          {t("layers.addLayer")}
        </Button>
      </div>
    </div>
  );
}

function ItemHeaderActions({
  disabled,
  duplicateDisabled,
  duplicateLabel,
  onDuplicate,
  onDelete
}: {
  disabled?: boolean;
  duplicateDisabled?: boolean;
  duplicateLabel?: string;
  onDuplicate?: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  return (
    <div className="flex items-center gap-1">
      {onDuplicate ? (
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          disabled={disabled || duplicateDisabled}
          aria-label={duplicateLabel ?? t("item.duplicate")}
          title={duplicateLabel ?? t("item.duplicate")}
          onClick={onDuplicate}
        >
          <IconPlaceholder lucide="Copy" hugeicons="Copy01Icon" remixicon="RiFileCopyLine" />
        </Button>
      ) : null}
      <Button
        type="button"
        size="icon-sm"
        variant="ghost"
        disabled={disabled}
        aria-label={t("item.delete")}
        title={t("item.delete")}
        onClick={onDelete}
      >
        <IconPlaceholder
          lucide="Trash2"
          hugeicons="Delete02Icon"
          remixicon="RiDeleteBinLine"
        />
      </Button>
    </div>
  );
}

export function PhysicalCsetEditor({
  cset,
  index,
  issues,
  disabled,
  duplicateDisabled,
  onChange,
  onDuplicate,
  onDelete
}: {
  cset: CmPhysicalCset;
  index: number;
  issues: string[];
  disabled: boolean;
  duplicateDisabled?: boolean;
  onChange: (patch: Partial<CmPhysicalCset>) => void;
  onDuplicate: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const idPrefix = `cm-physical-${index}`;
  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <ItemTitle className="truncate">
            {cset.name.trim() || t("physical.unnamed")}
          </ItemTitle>
          <Badge variant="outline">{index + 1}</Badge>
        </div>
        <ItemHeaderActions
          disabled={disabled}
          duplicateDisabled={duplicateDisabled}
          onDuplicate={onDuplicate}
          onDelete={onDelete}
        />
      </div>

      <IssuesAlert issues={issues} />

      <Field>
        <FieldLabel htmlFor={`${idPrefix}-name`}>{t("csets.name")}</FieldLabel>
        <Input
          id={`${idPrefix}-name`}
          value={cset.name}
          disabled={disabled}
          placeholder="POWER_5MIL"
          onChange={(event) => onChange({ name: event.target.value })}
        />
      </Field>

      <Field>
        <FieldLabel htmlFor={`${idPrefix}-vias`}>{t("physical.vias")}</FieldLabel>
        <TokensInput
          id={`${idPrefix}-vias`}
          formatted={viasToText(cset.vias)}
          disabled={disabled}
          placeholder="VIA_STD, VIA_HDI"
          ariaLabel={t("physical.vias")}
          parse={textToVias}
          onChange={(vias) => onChange({ vias })}
        />
        <FieldDescription>{t("physical.viasHint")}</FieldDescription>
      </Field>

      <div className="flex flex-col gap-2">
        <span className="text-xs font-medium text-foreground">
          {t("physical.layersTitle")}
        </span>
        <LayerConstraintsBlock
          layers={cset.layers}
          disabled={disabled}
          onChange={(layers) => onChange({ layers })}
        />
      </div>
    </Item>
  );
}

export function SpacingCsetEditor({
  cset,
  index,
  issues,
  disabled,
  duplicateDisabled,
  onChange,
  onDuplicate,
  onDelete
}: {
  cset: CmSpacingCset;
  index: number;
  issues: string[];
  disabled: boolean;
  duplicateDisabled?: boolean;
  onChange: (patch: Partial<CmSpacingCset>) => void;
  onDuplicate: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const idPrefix = `cm-spacing-${index}`;
  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <ItemTitle className="truncate">
            {cset.name.trim() || t("spacing.unnamed")}
          </ItemTitle>
          <Badge variant="outline">{index + 1}</Badge>
        </div>
        <ItemHeaderActions
          disabled={disabled}
          duplicateDisabled={duplicateDisabled}
          onDuplicate={onDuplicate}
          onDelete={onDelete}
        />
      </div>

      <IssuesAlert issues={issues} />

      <Field>
        <FieldLabel htmlFor={`${idPrefix}-name`}>{t("csets.name")}</FieldLabel>
        <Input
          id={`${idPrefix}-name`}
          value={cset.name}
          disabled={disabled}
          placeholder="DEFAULT_SPACING"
          onChange={(event) => onChange({ name: event.target.value })}
        />
      </Field>

      <div className="flex flex-col gap-2">
        <span className="text-xs font-medium text-foreground">
          {t("spacing.layersTitle")}
        </span>
        <LayerConstraintsBlock
          layers={cset.layers}
          disabled={disabled}
          onChange={(layers) => onChange({ layers })}
        />
      </div>
    </Item>
  );
}

export function ElectricalCsetEditor({
  cset,
  index,
  issues,
  disabled,
  duplicateDisabled,
  onChange,
  onDuplicate,
  onDelete
}: {
  cset: CmElectricalCset;
  index: number;
  issues: string[];
  disabled: boolean;
  duplicateDisabled?: boolean;
  onChange: (patch: Partial<CmElectricalCset>) => void;
  onDuplicate: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const idPrefix = `cm-electrical-${index}`;
  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <ItemTitle className="truncate">
            {cset.name.trim() || t("electrical.unnamed")}
          </ItemTitle>
          <Badge variant="outline">{index + 1}</Badge>
        </div>
        <ItemHeaderActions
          disabled={disabled}
          duplicateDisabled={duplicateDisabled}
          onDuplicate={onDuplicate}
          onDelete={onDelete}
        />
      </div>

      <IssuesAlert issues={issues} />

      <Field>
        <FieldLabel htmlFor={`${idPrefix}-name`}>{t("csets.name")}</FieldLabel>
        <Input
          id={`${idPrefix}-name`}
          value={cset.name}
          disabled={disabled}
          placeholder="DIFF_90OHM"
          onChange={(event) => onChange({ name: event.target.value })}
        />
      </Field>

      <div className="flex flex-col gap-2">
        <span className="text-xs font-medium text-foreground">
          {t("electrical.valuesTitle")}
        </span>
        <ConstraintValueRows
          values={cset.values}
          disabled={disabled}
          onChange={(values) => onChange({ values })}
        />
        <FieldDescription>{t("electrical.valuesHint")}</FieldDescription>
      </div>
    </Item>
  );
}

function MatchResultsBlock({ state }: { state: CmMatchState }) {
  const { t } = useTranslation("constraint-manager");
  const [expanded, setExpanded] = useState<Record<number, boolean>>({});
  if (state.loading) {
    return (
      <p className="text-xs text-muted-foreground">{t("netClass.matching")}</p>
    );
  }
  if (state.error) {
    return <p className="break-words text-xs text-destructive">{state.error}</p>;
  }
  if (!state.data) return null;
  return (
    <div className="flex flex-col gap-1">
      <p className="text-xs text-muted-foreground">
        {t("netClass.matchSummary", {
          count: state.data.count,
          patterns: state.data.patterns.length
        })}
      </p>
      {state.data.patterns.length > 0 ? (
        <ul className="list-disc space-y-0.5 pl-4 text-xs text-muted-foreground">
          {state.data.patterns.map((match, index) => {
            const isExpanded = Boolean(expanded[index]);
            const limit = 8;
            const hidden = Math.max(0, match.matchedNets.length - limit);
            const shown = isExpanded
              ? match.matchedNets
              : match.matchedNets.slice(0, limit);
            return (
              <li key={`${match.pattern}-${index}`} className="flex flex-col gap-0.5">
                <span className="break-all">
                  {t("netClass.matchLine", {
                    pattern: match.pattern,
                    count: match.count,
                    nets: shown.join(", ") || "-",
                    more:
                      !isExpanded && hidden > 0
                        ? t("netClass.matchMore", { count: hidden })
                        : ""
                  })}
                </span>
                {hidden > 0 ? (
                  <Button
                    type="button"
                    size="xs"
                    variant="link"
                    className="self-start"
                    onClick={() =>
                      setExpanded((previous) => ({
                        ...previous,
                        [index]: !previous[index]
                      }))
                    }
                  >
                    {isExpanded
                      ? t("preview.showLess")
                      : t("preview.showAll", { count: match.matchedNets.length })}
                  </Button>
                ) : null}
              </li>
            );
          })}
        </ul>
      ) : null}
    </div>
  );
}

export function NetClassEditor({
  netClass,
  index,
  issues,
  disabled,
  duplicateDisabled,
  physicalOptions,
  spacingOptions,
  electricalOptions,
  matchState,
  matchAvailable = true,
  onChange,
  onDuplicate,
  onDelete,
  onMatch
}: {
  netClass: CmNetClass;
  index: number;
  issues: string[];
  disabled: boolean;
  duplicateDisabled?: boolean;
  physicalOptions: string[];
  spacingOptions: string[];
  electricalOptions: string[];
  matchState?: CmMatchState;
  matchAvailable?: boolean;
  onChange: (patch: Partial<CmNetClass>) => void;
  onDuplicate: () => void;
  onDelete: () => void;
  onMatch: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const idPrefix = `cm-netclass-${index}`;
  const matching = Boolean(matchState?.loading);

  const toggleDomain = (domain: string, checked: boolean) => {
    const next = checked
      ? CM_DOMAIN_OPTIONS.filter((item) =>
          item === domain || netClass.domains.includes(item)
        )
      : netClass.domains.filter((item) => item !== domain);
    onChange({ domains: next });
  };

  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <ItemTitle className="truncate">
            {netClass.name.trim() || t("netClass.unnamed")}
          </ItemTitle>
          {netClass.domains.map((domain) => (
            <Badge key={domain} variant="secondary">
              {t(`domains.${domain}`, { defaultValue: domain })}
            </Badge>
          ))}
          <Badge variant="outline">{index + 1}</Badge>
        </div>
        <ItemHeaderActions
          disabled={disabled}
          duplicateDisabled={duplicateDisabled}
          onDuplicate={onDuplicate}
          onDelete={onDelete}
        />
      </div>

      <IssuesAlert issues={issues} />

      <Field>
        <FieldLabel htmlFor={`${idPrefix}-name`}>{t("netClass.name")}</FieldLabel>
        <Input
          id={`${idPrefix}-name`}
          value={netClass.name}
          disabled={disabled}
          placeholder="DDR_DATA"
          onChange={(event) => onChange({ name: event.target.value })}
        />
      </Field>

      <Field>
        <FieldLabel>{t("netClass.domains")}</FieldLabel>
        <div className="flex flex-wrap items-center gap-x-4 gap-y-2">
          {CM_DOMAIN_OPTIONS.map((domain) => (
            <div key={domain} className="flex items-center gap-2">
              <Checkbox
                id={`${idPrefix}-domain-${domain}`}
                checked={netClass.domains.includes(domain)}
                disabled={disabled}
                onCheckedChange={(value) => toggleDomain(domain, value === true)}
              />
              <FieldLabel htmlFor={`${idPrefix}-domain-${domain}`}>
                {t(`domains.${domain}`)}
              </FieldLabel>
            </div>
          ))}
        </div>
        <FieldDescription>{t("netClass.domainsHint")}</FieldDescription>
      </Field>

      <Field>
        <FieldLabel htmlFor={`${idPrefix}-patterns`}>
          {t("netClass.patterns")}
        </FieldLabel>
        <PatternsTextarea
          id={`${idPrefix}-patterns`}
          values={netClass.memberPatterns}
          disabled={disabled}
          onChange={(memberPatterns) => onChange({ memberPatterns })}
        />
        <FieldDescription>{t("netClass.patternsHint")}</FieldDescription>
      </Field>

      <div className="flex flex-wrap items-center gap-2">
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={
            disabled ||
            !matchAvailable ||
            matching ||
            netClass.memberPatterns.length === 0
          }
          onClick={onMatch}
        >
          <IconPlaceholder
            lucide={matching ? "Loader2" : "RotateCw"}
            hugeicons={matching ? "Loading03Icon" : "Refresh01Icon"}
            remixicon={matching ? "RiLoader4Line" : "RiRefreshLine"}
            className={matching ? "animate-spin" : undefined}
          />
          {matching ? t("netClass.matching") : t("netClass.match")}
        </Button>
        <FieldDescription>{t("netClass.matchHint")}</FieldDescription>
      </div>
      {matchState ? <MatchResultsBlock state={matchState} /> : null}

      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-physical`}>
            {t("netClass.physicalCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-physical`}
            value={netClass.physicalCset}
            options={physicalOptions}
            disabled={disabled}
            onChange={(physicalCset) => onChange({ physicalCset })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-spacing`}>
            {t("netClass.spacingCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-spacing`}
            value={netClass.spacingCset}
            options={spacingOptions}
            disabled={disabled}
            onChange={(spacingCset) => onChange({ spacingCset })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-electrical`}>
            {t("netClass.electricalCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-electrical`}
            value={netClass.electricalCset}
            options={electricalOptions}
            disabled={disabled}
            onChange={(electricalCset) => onChange({ electricalCset })}
          />
        </Field>
      </div>
    </Item>
  );
}

export function ClassClassEditor({
  rule,
  index,
  issues,
  disabled,
  spacingOptions,
  onChange,
  onDelete
}: {
  rule: CmClassClassRule;
  index: number;
  issues: string[];
  disabled: boolean;
  spacingOptions: string[];
  onChange: (patch: Partial<CmClassClassRule>) => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const idPrefix = `cm-classclass-${index}`;
  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <ItemTitle className="truncate">
            {t("classClass.summary", {
              class1: rule.class1.trim() || t("classClass.unnamed"),
              class2: rule.class2.trim() || t("classClass.unnamed")
            })}
          </ItemTitle>
          {rule.spacingCset.trim() ? (
            <Badge variant="outline">{rule.spacingCset.trim()}</Badge>
          ) : null}
        </div>
        <ItemHeaderActions disabled={disabled} onDelete={onDelete} />
      </div>

      <IssuesAlert issues={issues} />

      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-class1`}>{t("classClass.class1")}</FieldLabel>
          <Input
            id={`${idPrefix}-class1`}
            value={rule.class1}
            disabled={disabled}
            placeholder="POWER"
            onChange={(event) => onChange({ class1: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-class2`}>{t("classClass.class2")}</FieldLabel>
          <Input
            id={`${idPrefix}-class2`}
            value={rule.class2}
            disabled={disabled}
            placeholder="GND"
            onChange={(event) => onChange({ class2: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-spacing`}>
            {t("classClass.spacingCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-spacing`}
            value={rule.spacingCset}
            options={spacingOptions}
            disabled={disabled}
            onChange={(spacingCset) => onChange({ spacingCset })}
          />
        </Field>
      </div>
      <FieldDescription>{t("classClass.hint")}</FieldDescription>
    </Item>
  );
}

export function DiffPairAutoEditor({
  rule,
  index,
  issues,
  disabled,
  physicalOptions,
  spacingOptions,
  onChange,
  onDelete
}: {
  rule: CmDiffPairAutoRule;
  index: number;
  issues: string[];
  disabled: boolean;
  physicalOptions: string[];
  spacingOptions: string[];
  onChange: (patch: Partial<CmDiffPairAutoRule>) => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const idPrefix = `cm-diffauto-${index}`;
  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <ItemTitle className="truncate">
            {t("diffAuto.summary", {
              prefix: rule.prefix.trim(),
              pos: rule.posSuffix.trim() || "?",
              neg: rule.negSuffix.trim() || "?"
            })}
          </ItemTitle>
          <Badge variant="outline">{index + 1}</Badge>
        </div>
        <ItemHeaderActions disabled={disabled} onDelete={onDelete} />
      </div>

      <IssuesAlert issues={issues} />

      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-prefix`}>{t("diffAuto.prefix")}</FieldLabel>
          <Input
            id={`${idPrefix}-prefix`}
            value={rule.prefix}
            disabled={disabled}
            placeholder="e.g. USB_ (optional)"
            onChange={(event) => onChange({ prefix: event.target.value })}
          />
          <FieldDescription>{t("diffAuto.prefixHint")}</FieldDescription>
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-pos`}>{t("diffAuto.posSuffix")}</FieldLabel>
          <Input
            id={`${idPrefix}-pos`}
            value={rule.posSuffix}
            disabled={disabled}
            placeholder="+"
            onChange={(event) => onChange({ posSuffix: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-neg`}>{t("diffAuto.negSuffix")}</FieldLabel>
          <Input
            id={`${idPrefix}-neg`}
            value={rule.negSuffix}
            disabled={disabled}
            placeholder="-"
            onChange={(event) => onChange({ negSuffix: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-physical`}>
            {t("diffAuto.physicalCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-physical`}
            value={rule.physicalCset}
            options={physicalOptions}
            disabled={disabled}
            onChange={(physicalCset) => onChange({ physicalCset })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-spacing`}>
            {t("diffAuto.spacingCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-spacing`}
            value={rule.spacingCset}
            options={spacingOptions}
            disabled={disabled}
            onChange={(spacingCset) => onChange({ spacingCset })}
          />
        </Field>
      </div>
      <FieldDescription>{t("diffAuto.hint")}</FieldDescription>
    </Item>
  );
}

export function DiffPairExplicitEditor({
  pair,
  index,
  issues,
  disabled,
  duplicateDisabled,
  physicalOptions,
  spacingOptions,
  onChange,
  onDuplicate,
  onDelete
}: {
  pair: CmDiffPairExplicit;
  index: number;
  issues: string[];
  disabled: boolean;
  duplicateDisabled?: boolean;
  physicalOptions: string[];
  spacingOptions: string[];
  onChange: (patch: Partial<CmDiffPairExplicit>) => void;
  onDuplicate: () => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  const idPrefix = `cm-diffexplicit-${index}`;
  return (
    <Item variant="outline" className="flex flex-col items-stretch gap-2.5">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex min-w-0 items-center gap-2">
          <ItemTitle className="truncate">
            {pair.name.trim() || t("diffExplicit.unnamed")}
          </ItemTitle>
          <Badge variant="outline">{index + 1}</Badge>
        </div>
        <ItemHeaderActions
          disabled={disabled}
          duplicateDisabled={duplicateDisabled}
          onDuplicate={onDuplicate}
          onDelete={onDelete}
        />
      </div>

      <IssuesAlert issues={issues} />

      <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2 xl:grid-cols-3">
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-name`}>{t("diffExplicit.name")}</FieldLabel>
          <Input
            id={`${idPrefix}-name`}
            value={pair.name}
            disabled={disabled}
            placeholder="USB_D"
            onChange={(event) => onChange({ name: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-pos`}>{t("diffExplicit.posNet")}</FieldLabel>
          <Input
            id={`${idPrefix}-pos`}
            value={pair.posNet}
            disabled={disabled}
            placeholder="USB_DP"
            onChange={(event) => onChange({ posNet: event.target.value })}
          />
          <FieldDescription>{t("diffExplicit.netHint")}</FieldDescription>
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-neg`}>{t("diffExplicit.negNet")}</FieldLabel>
          <Input
            id={`${idPrefix}-neg`}
            value={pair.negNet}
            disabled={disabled}
            placeholder="USB_DN"
            onChange={(event) => onChange({ negNet: event.target.value })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-physical`}>
            {t("diffExplicit.physicalCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-physical`}
            value={pair.physicalCset}
            options={physicalOptions}
            disabled={disabled}
            onChange={(physicalCset) => onChange({ physicalCset })}
          />
        </Field>
        <Field>
          <FieldLabel htmlFor={`${idPrefix}-spacing`}>
            {t("diffExplicit.spacingCset")}
          </FieldLabel>
          <CmSelect
            id={`${idPrefix}-spacing`}
            value={pair.spacingCset}
            options={spacingOptions}
            disabled={disabled}
            onChange={(spacingCset) => onChange({ spacingCset })}
          />
        </Field>
      </div>
    </Item>
  );
}
