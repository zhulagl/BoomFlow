import { useRef, useState, type ChangeEvent } from "react";

import { Alert, AlertDescription } from "@/components/ui/alert";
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
import { Checkbox } from "@/components/ui/checkbox";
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
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from "@/components/ui/empty";
import {
  Field,
  FieldDescription,
  FieldGroup,
  FieldLabel
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemTitle
} from "@/components/ui/item";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectSeparator,
  SelectTrigger,
  SelectValue
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import type {
  FcParameter,
  FcPinRoleOverrides,
  FcPointTarget,
  FcStandardRef,
  FcStandardRefs,
  FcStandardSource,
  FcTemplateSummary
} from "@/features/boomflow/types";
import {
  SHADCN_ITEM_RADIUS
} from "@/features/boomflow/constants";
import { cn } from "@/lib/utils";

import { FcIssuesAlert, FcNumberInput } from "./footprint-check-common";
import { useFootprintCheckWorkspace } from "./footprint-check-context";
import {
  FC_BUILTIN_PARAM_KEYS,
  FC_BUILTIN_PARAM_META,
  FC_CUSTOM_PARAM_DATASHEET_OPTION,
  FC_CUSTOM_PARAM_DESIGN_SPEC_OPTION,
  FC_CUSTOM_PARAM_OPTION,
  FC_DATUM_OPTIONS,
  FC_EMPTY_SELECT_VALUE,
  FC_MAX_MARKER_SELECTOR_CHARS,
  FC_MAX_PARAMETERS,
  FC_MAX_POINT_TARGETS,
  FC_MAX_STANDARD_REF_CHARS,
  FC_PIN_DATUM_OPTION,
  FC_SOURCE_CATEGORIES,
  builtinParamMeta,
  createEmptyPointTarget,
  displayParameterLabel,
  effectivePinRoleOverrides,
  exposedPinLabels,
  formatTimestamp,
  isBuiltinParamKey,
  isPointParamKey,
  isShapeParamKey,
  localizeCategory,
  localizeDatum,
  localizeParameterKind,
  localizeStandardSource,
  locatingHolePinLabels,
  measurementFor,
  mechanicalPinLabels,
  normalizeMountTypeValue,
  normalizeStandardRefs,
  parameterDisplayUnit,
  parsePinNumberList
} from "./footprint-check-model";
import { OverlayEditorSection } from "./footprint-check-overlay-editor";

function SpinnerIcon() {
  return (
    <IconPlaceholder
      lucide="Loader2"
      hugeicons="Loading03Icon"
      remixicon="RiLoader4Line"
      className="animate-spin"
    />
  );
}

function FcPinListInput({
  id,
  value,
  placeholder,
  disabled,
  onCommit
}: {
  id: string;
  value: string[];
  placeholder?: string;
  disabled?: boolean;
  onCommit: (next: string[]) => void;
}) {
  const [focused, setFocused] = useState(false);
  const [text, setText] = useState("");
  return (
    <Input
      id={id}
      className="min-w-0 flex-1 font-mono"
      value={focused ? text : value.join(", ")}
      placeholder={placeholder}
      disabled={disabled}
      onFocus={() => {
        setText(value.join(", "));
        setFocused(true);
      }}
      onChange={(event) => setText(event.target.value)}
      onBlur={(event) => {
        onCommit(parsePinNumberList(event.currentTarget.value));
        setFocused(false);
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") event.currentTarget.blur();
      }}
    />
  );
}

export function FootprintCheckTemplatesPanel() {
  const ws = useFootprintCheckWorkspace();
  const {
    t,
    lang,
    isWide,
    draft,
    draftDirty,
    paramModes,
    validation,
    templates,
    libraryLoading,
    libraryError,
    refreshTemplates,
    working,
    updateDraft,
    setParamMode,
    addParameter,
    removeParameter,
    updateParameter,
    updatePinRoleOverrides,
    changeTemplateUnit,
    backfillParameter,
    backfillPinCount,
    backfillMountType,
    matchedGroupForDraft,
    newTemplate,
    requestOpenTemplate,
    saveTemplate,
    duplicateTemplate,
    exportTemplate,
    importTemplateFile,
    requestDeleteTemplate,
    narrowTemplateTab,
    setNarrowTemplateTab
  } = ws;

  const editorLocked =
    working.savingTemplate ||
    working.loadingTemplate ||
    working.importingTemplate ||
    working.duplicatingTemplate ||
    working.deletingTemplate;

  const [search, setSearch] = useState("");
  const [addParamKey, setAddParamKey] = useState("");
  const [paramZone, setParamZone] = useState<"datasheet" | "design_spec">("datasheet");
  const [exportOpen, setExportOpen] = useState(false);
  const [exportIncludeImages, setExportIncludeImages] = useState(false);
  const [rolePinFocused, setRolePinFocused] = useState<keyof FcPinRoleOverrides | null>(null);
  const [rolePinText, setRolePinText] = useState("");
  const importInputRef = useRef<HTMLInputElement | null>(null);

  const query = search.trim().toLowerCase();
  const filteredTemplates = templates.filter((item) => {
    if (!query) return true;
    return (
      item.name.toLowerCase().includes(query) ||
      item.footprintName.toLowerCase().includes(query) ||
      item.description.toLowerCase().includes(query)
    );
  });

  const existingBuiltins = new Set(
    draft.parameters.map((parameter) => parameter.key.toLowerCase())
  );
  const missingBuiltins = FC_BUILTIN_PARAM_KEYS.filter(
    (key) => !existingBuiltins.has(key.toLowerCase())
  );
  const parameterZoneOf = (parameter: FcParameter): "datasheet" | "design_spec" => {
    const meta = builtinParamMeta(parameter.key);
    if (meta) return meta.source;
    return parameter.source === "design_spec" ? "design_spec" : "datasheet";
  };
  const datasheetParamCount = draft.parameters.filter(
    (parameter) => parameterZoneOf(parameter) === "datasheet"
  ).length;
  const designSpecParamCount = draft.parameters.length - datasheetParamCount;

  const matched = matchedGroupForDraft;
  const detectedExposedPins = matched ? exposedPinLabels(matched) : [];
  const detectedMechanicalPins = matched ? mechanicalPinLabels(matched) : [];
  const detectedLocatingHoles = matched ? locatingHolePinLabels(matched) : [];
  const overrides = effectivePinRoleOverrides(draft);
  const roleInputValue = (role: keyof FcPinRoleOverrides): string =>
    rolePinFocused === role ? rolePinText : overrides[role].join(", ");
  const commitRolePins = (role: keyof FcPinRoleOverrides, raw: string) => {
    const parsed = parsePinNumberList(raw);
    setRolePinText(parsed.join(", "));
    updatePinRoleOverrides(role, parsed);
  };
  const useDetectedRolePins = (role: keyof FcPinRoleOverrides, labels: string[]) => {
    if (labels.length === 0) return;
    setRolePinText(labels.join(", "));
    updatePinRoleOverrides(role, labels);
  };
  const pinCountMeasurable = (() => {
    if (!matched) return false;
    const measurement = measurementFor(matched, "pinCount");
    return Boolean(
      measurement &&
        measurement.available &&
        (measurement.min !== null || measurement.median !== null)
    );
  })();
  const mountTypeMeasurable = (() => {
    if (!matched) return false;
    const measurement = measurementFor(matched, "mountType");
    return Boolean(
      measurement &&
        measurement.available &&
        (measurement.valueText.trim() || matched.mountType.trim())
    );
  })();

  const canBackfillParameter = (parameter: FcParameter): boolean => {
    if (!matched || !isBuiltinParamKey(parameter.key)) return false;
    const meta = builtinParamMeta(parameter.key);
    if (!meta || meta.kind === "point") return false;
    const measurement = measurementFor(matched, parameter.key);
    if (!measurement || !measurement.available) return false;
    if (meta.kind === "enum" || meta.kind === "boolean") {
      return Boolean(measurement.valueText.trim());
    }
    return measurement.min !== null || measurement.median !== null;
  };

  const handleAddParameter = () => {
    if (!addParamKey || draft.parameters.length >= FC_MAX_PARAMETERS) return;
    if (
      addParamKey === FC_CUSTOM_PARAM_OPTION ||
      addParamKey === FC_CUSTOM_PARAM_DATASHEET_OPTION ||
      addParamKey === FC_CUSTOM_PARAM_DESIGN_SPEC_OPTION
    ) {
      const source: FcStandardSource =
        addParamKey === FC_CUSTOM_PARAM_DESIGN_SPEC_OPTION
          ? "design_spec"
          : addParamKey === FC_CUSTOM_PARAM_DATASHEET_OPTION
            ? "datasheet"
            : paramZone;
      addParameter(FC_CUSTOM_PARAM_OPTION, { source });
      setAddParamKey("");
      return;
    }
    addParameter(addParamKey);
    setAddParamKey("");
  };

  const openTemplate = (item: FcTemplateSummary) => {
    if (editorLocked) return;
    requestOpenTemplate(item.id);
  };

  const handleImportInput = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    importTemplateFile(file);
  };

  const saveDisabled =
    (draft.id !== "" && !draftDirty) ||
    !validation.valid ||
    working.savingTemplate ||
    working.loadingTemplate ||
    working.importingTemplate ||
    working.duplicatingTemplate ||
    working.deletingTemplate;
  const duplicateDisabled =
    !draft.id ||
    draftDirty ||
    !validation.valid ||
    working.duplicatingTemplate ||
    working.savingTemplate ||
    working.loadingTemplate ||
    working.importingTemplate ||
    working.deletingTemplate;
  const exportDisabled =
    !draft.id ||
    draftDirty ||
    working.exportingTemplate ||
    working.savingTemplate ||
    working.loadingTemplate ||
    working.importingTemplate ||
    working.duplicatingTemplate ||
    working.deletingTemplate;
  const deleteDisabled =
    !draft.id ||
    working.deletingTemplate ||
    working.savingTemplate ||
    working.loadingTemplate ||
    working.importingTemplate ||
    working.duplicatingTemplate;

  const cardClass = cn(
    "flex min-h-0 flex-col",
    isWide ? "h-full" : "flex-1"
  );

  const libraryCard = (
    <Card className={cardClass}>
      <CardHeader>
        <CardTitle>{t("templates.library.title")}</CardTitle>
        <CardDescription>{t("templates.library.description")}</CardDescription>
        <CardAction>
          <Badge variant="secondary">
            {t("templates.library.count", { count: templates.length })}
          </Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2">
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            onClick={() => newTemplate({ open: true })}
            disabled={editorLocked}
          >
            <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
            {t("templates.library.new")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={editorLocked}
            onClick={() => importInputRef.current?.click()}
          >
            {working.importingTemplate ? (
              <SpinnerIcon />
            ) : (
              <IconPlaceholder
                lucide="Upload"
                hugeicons="Upload01Icon"
                remixicon="RiUploadLine"
              />
            )}
            {t("templates.library.import")}
          </Button>
          <Button
            type="button"
            size="icon-sm"
            variant="outline"
            title={t("templates.library.refresh")}
            aria-label={t("templates.library.refresh")}
            disabled={libraryLoading}
            onClick={refreshTemplates}
          >
            {libraryLoading ? (
              <SpinnerIcon />
            ) : (
              <IconPlaceholder
                lucide="RefreshCw"
                hugeicons="RefreshIcon"
                remixicon="RiRefreshLine"
              />
            )}
          </Button>
          <input
            ref={importInputRef}
            type="file"
            accept=".json,application/json"
            className="hidden"
            onChange={handleImportInput}
          />
        </div>
        <Input
          value={search}
          placeholder={t("templates.library.searchPlaceholder")}
          aria-label={t("templates.library.searchPlaceholder")}
          onChange={(event) => setSearch(event.target.value)}
        />
        {libraryError ? (
          <Alert variant="destructive">
            <AlertDescription>{libraryError.text}</AlertDescription>
          </Alert>
        ) : null}
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="p-1">
            {libraryLoading && templates.length === 0 ? (
              <div className="flex items-center justify-center gap-2 p-6 text-xs text-muted-foreground">
                <SpinnerIcon />
                {t("templates.library.loading")}
              </div>
            ) : templates.length === 0 ? (
              <Empty className="p-4">
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <IconPlaceholder
                      lucide="FileSearch"
                      hugeicons="FileSearchIcon"
                      remixicon="RiFileSearchLine"
                    />
                  </EmptyMedia>
                  <EmptyTitle>{t("templates.library.emptyTitle")}</EmptyTitle>
                  <EmptyDescription>
                    {t("templates.library.emptyDescription")}
                  </EmptyDescription>
                </EmptyHeader>
                <EmptyContent>
                  <div className="flex flex-wrap items-center justify-center gap-1.5">
                    <Button
                      type="button"
                      size="sm"
                      disabled={editorLocked}
                      onClick={() => newTemplate({ open: true })}
                    >
                      {t("templates.library.new")}
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={editorLocked}
                      onClick={() => importInputRef.current?.click()}
                    >
                      {t("templates.library.import")}
                    </Button>
                  </div>
                </EmptyContent>
              </Empty>
            ) : filteredTemplates.length === 0 ? (
              <Empty className="p-4">
                <EmptyHeader>
                  <EmptyTitle>{t("templates.library.noMatchTitle")}</EmptyTitle>
                  <EmptyDescription>
                    {t("templates.library.noMatchDescription")}
                  </EmptyDescription>
                </EmptyHeader>
              </Empty>
            ) : (
              <ItemGroup className="gap-2">
                {filteredTemplates.map((item) => {
                  const selected = draft.id === item.id;
                  return (
                    <Item
                      key={item.id}
                      variant={selected ? "muted" : "outline"}
                      role="button"
                      tabIndex={0}
                      className="cursor-pointer"
                      onClick={() => openTemplate(item)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          openTemplate(item);
                        }
                      }}
                    >
                      <ItemContent className="min-w-0 gap-1">
                        <ItemTitle className="flex flex-wrap items-center gap-1.5">
                          <span className="truncate">{item.name}</span>
                          <Badge variant="secondary">{item.unit}</Badge>
                        </ItemTitle>
                        <ItemDescription className="break-all font-mono text-[11px]">
                          {item.footprintName || "—"}
                        </ItemDescription>
                        <div className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[10px] text-muted-foreground">
                          <span>
                            {t("templates.library.itemParams", {
                              enabled: item.enabledParameterCount,
                              total: item.parameterCount
                            })}
                          </span>
                          <span>
                            {t("templates.library.itemImages", {
                              count: item.referenceImageCount
                            })}
                          </span>
                          <span>{formatTimestamp(item.updatedAt, lang)}</span>
                        </div>
                      </ItemContent>
                    </Item>
                  );
                })}
              </ItemGroup>
            )}
          </div>
        </ScrollArea>
      </CardContent>
    </Card>
  );

  const editorCard = (
    <Card className={cardClass}>
      <CardHeader>
        <CardTitle>{t("templates.editor.title")}</CardTitle>
        <CardDescription>{t("templates.editor.description")}</CardDescription>
        <CardAction>
          <Badge variant={draftDirty ? "secondary" : "outline"}>
            {!draft.id
              ? t("templates.editor.stateNew")
              : draftDirty
                ? t("templates.editor.stateDirty")
                : t("templates.editor.stateSaved")}
          </Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2.5">
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <fieldset
            disabled={editorLocked}
            aria-busy={editorLocked}
            className={cn(
              "m-0 flex min-w-0 flex-col gap-4 border-0 p-0.5 pb-2",
              editorLocked && "pointer-events-none select-none"
            )}
          >
            <FcIssuesAlert issues={validation.global} />

            <section className="flex flex-col gap-2.5">
              <div className="flex flex-wrap items-baseline justify-between gap-2">
                <h3 className="text-sm font-medium">{t("templates.fields.sectionTitle")}</h3>
                <span className="text-[11px] text-muted-foreground">
                  {draft.id
                    ? t("templates.editor.idLabel", { id: draft.id })
                    : t("templates.editor.idUnassigned")}
                </span>
              </div>
              <FieldGroup className="gap-3">
                <div className="grid gap-3 sm:grid-cols-2">
                  <Field>
                    <FieldLabel htmlFor="fc-template-name">
                      {t("templates.fields.name")} *
                    </FieldLabel>
                    <Input
                      id="fc-template-name"
                      value={draft.name}
                      placeholder={t("templates.fields.namePlaceholder")}
                      onChange={(event) =>
                        updateDraft((prev) => ({ ...prev, name: event.target.value }))
                      }
                    />
                  </Field>
                  <Field>
                    <FieldLabel htmlFor="fc-template-footprint">
                      {t("templates.fields.footprintName")} *
                    </FieldLabel>
                    <Input
                      id="fc-template-footprint"
                      value={draft.footprintName}
                      className="font-mono"
                      placeholder={t("templates.fields.footprintPlaceholder")}
                      onChange={(event) =>
                        updateDraft((prev) => ({
                          ...prev,
                          footprintName: event.target.value
                        }))
                      }
                    />
                  </Field>
                  <Field>
                    <FieldLabel htmlFor="fc-template-pincount">
                      {t("templates.fields.pinCountExpected")}
                    </FieldLabel>
                    <FcNumberInput
                      id="fc-template-pincount"
                      value={draft.pinCountExpected}
                      placeholder={t("templates.fields.pinCountPlaceholder")}
                      onChange={(value) =>
                        updateDraft((prev) => ({
                          ...prev,
                          pinCountExpected: value === null ? null : value
                        }))
                      }
                    />
                    <FieldDescription>
                      {t("templates.fields.pinCountHint")}
                    </FieldDescription>
                  </Field>
                  <Field>
                    <FieldLabel>{t("templates.fields.mountType")}</FieldLabel>
                    <Select
                      value={draft.mountType || FC_EMPTY_SELECT_VALUE}
                      onValueChange={(value) =>
                        updateDraft((prev) => ({
                          ...prev,
                          mountType: normalizeMountTypeValue(
                            value === FC_EMPTY_SELECT_VALUE ? "" : value
                          )
                        }))
                      }
                    >
                      <SelectTrigger className="w-full">
                        <SelectValue placeholder={t("templates.fields.mountTypeUnset")} />
                      </SelectTrigger>
                      <SelectContent position="popper">
                        <SelectItem value={FC_EMPTY_SELECT_VALUE}>
                          {t("templates.fields.mountTypeNone")}
                        </SelectItem>
                        <SelectItem value="SMD">SMD</SelectItem>
                        <SelectItem value="PTH">PTH</SelectItem>
                        <SelectItem value="MIX">MIX</SelectItem>
                      </SelectContent>
                    </Select>
                    <FieldDescription>
                      {t("templates.fields.mountTypeHint")}
                    </FieldDescription>
                  </Field>
                  <Field>
                    <FieldLabel>{t("templates.fields.unit")}</FieldLabel>
                    <Select
                      value={draft.unit}
                      onValueChange={(value) =>
                        changeTemplateUnit(value === "mil" ? "mil" : "mm")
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
                    <FieldDescription>{t("templates.fields.unitHint")}</FieldDescription>
                  </Field>
                  <Field className="sm:col-span-2">
                    <FieldLabel htmlFor="fc-template-description">
                      {t("templates.fields.description")}
                    </FieldLabel>
                    <Textarea
                      id="fc-template-description"
                      value={draft.description}
                      className="min-h-[72px]"
                      placeholder={t("templates.fields.descriptionPlaceholder")}
                      onChange={(event) =>
                        updateDraft((prev) => ({
                          ...prev,
                          description: event.target.value
                        }))
                      }
                    />
                  </Field>
                </div>
                <div className="flex flex-col gap-1.5">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <span className="text-[11px] text-muted-foreground">
                      {matched
                        ? t("templates.editor.matchedBoard", {
                            footprint: matched.footprintName,
                            refs: matched.refdes.slice(0, 4).join(", "),
                            count: matched.refdes.length
                          })
                        : t("templates.editor.noMatchedBoard")}
                    </span>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={!pinCountMeasurable}
                      title={t("templates.editor.backfillPinCountHint")}
                      onClick={() => backfillPinCount()}
                    >
                      <IconPlaceholder
                        lucide="Download"
                        hugeicons="Download01Icon"
                        remixicon="RiDownloadLine"
                      />
                      {t("templates.editor.backfillPinCount")}
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={!mountTypeMeasurable}
                      title={t("templates.editor.backfillMountTypeHint")}
                      onClick={() => backfillMountType()}
                    >
                      <IconPlaceholder
                        lucide="Download"
                        hugeicons="Download01Icon"
                        remixicon="RiDownloadLine"
                      />
                      {t("templates.editor.backfillMountType")}
                    </Button>
                  </div>
                  <p className="text-[11px] text-muted-foreground">
                    {t("templates.editor.backfillHint")}
                  </p>
                </div>
              </FieldGroup>
            </section>

            <Separator />

            <section className="flex flex-col gap-2.5">
              <div className="flex flex-col gap-1">
                <h3 className="text-sm font-medium">
                  {t("templates.fields.pinRoleOverridesTitle")}
                </h3>
                <p className="text-[11px] text-muted-foreground">
                  {t("templates.fields.pinRoleOverridesHint")}
                </p>
              </div>
              <FieldGroup className="gap-3">
                <div className="grid gap-3 sm:grid-cols-2">
                  <Field className="sm:col-span-2">
                    <FieldLabel htmlFor="fc-template-exposed-pins">
                      {t("templates.fields.exposedPinNumbers")}
                    </FieldLabel>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Input
                        id="fc-template-exposed-pins"
                        className="min-w-0 flex-1 font-mono"
                        value={roleInputValue("exposedPinNumbers")}
                        placeholder={t("templates.fields.exposedPinNumbersPlaceholder")}
                        onFocus={() => {
                          setRolePinText(overrides.exposedPinNumbers.join(", "));
                          setRolePinFocused("exposedPinNumbers");
                        }}
                        onChange={(event) => setRolePinText(event.target.value)}
                        onBlur={(event) => {
                          commitRolePins("exposedPinNumbers", event.currentTarget.value);
                          setRolePinFocused(null);
                        }}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") event.currentTarget.blur();
                        }}
                      />
                      <Button
                        type="button"
                        size="default"
                        variant="outline"
                        disabled={detectedExposedPins.length === 0}
                        title={t("templates.editor.backfillExposedPinsHint")}
                        onClick={() =>
                          useDetectedRolePins("exposedPinNumbers", detectedExposedPins)
                        }
                      >
                        <IconPlaceholder
                          lucide="Download"
                          hugeicons="Download01Icon"
                          remixicon="RiDownloadLine"
                        />
                        {t("templates.editor.backfillExposedPins")}
                      </Button>
                    </div>
                    <FieldDescription>
                      {t("templates.fields.exposedPinNumbersHint")}
                    </FieldDescription>
                    {matched ? (
                      <FieldDescription>
                        {detectedExposedPins.length > 0
                          ? t("templates.editor.exposedPinsAuto", {
                              pins: detectedExposedPins.join(", ")
                            })
                          : t("templates.editor.exposedPinsAutoNone")}
                      </FieldDescription>
                    ) : null}
                  </Field>
                  <Field>
                    <FieldLabel htmlFor="fc-template-mechanical-pins">
                      {t("templates.fields.mechanicalPinNumbers")}
                    </FieldLabel>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Input
                        id="fc-template-mechanical-pins"
                        className="min-w-0 flex-1 font-mono"
                        value={roleInputValue("mechanicalPinNumbers")}
                        placeholder={t("templates.fields.rolePinNumbersPlaceholder")}
                        onFocus={() => {
                          setRolePinText(overrides.mechanicalPinNumbers.join(", "));
                          setRolePinFocused("mechanicalPinNumbers");
                        }}
                        onChange={(event) => setRolePinText(event.target.value)}
                        onBlur={(event) => {
                          commitRolePins("mechanicalPinNumbers", event.currentTarget.value);
                          setRolePinFocused(null);
                        }}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") event.currentTarget.blur();
                        }}
                      />
                      <Button
                        type="button"
                        size="default"
                        variant="outline"
                        disabled={detectedMechanicalPins.length === 0}
                        title={t("templates.editor.backfillMechanicalPinsHint")}
                        onClick={() =>
                          useDetectedRolePins("mechanicalPinNumbers", detectedMechanicalPins)
                        }
                      >
                        <IconPlaceholder
                          lucide="Download"
                          hugeicons="Download01Icon"
                          remixicon="RiDownloadLine"
                        />
                        {t("templates.editor.backfillMechanicalPins")}
                      </Button>
                    </div>
                    <FieldDescription>
                      {t("templates.fields.mechanicalPinNumbersHint")}
                    </FieldDescription>
                    {matched ? (
                      <FieldDescription>
                        {detectedMechanicalPins.length > 0
                          ? t("templates.editor.mechanicalPinsAuto", {
                              pins: detectedMechanicalPins.join(", ")
                            })
                          : t("templates.editor.mechanicalPinsAutoNone")}
                      </FieldDescription>
                    ) : null}
                  </Field>
                  <Field>
                    <FieldLabel htmlFor="fc-template-locating-pins">
                      {t("templates.fields.locatingHolePinNumbers")}
                    </FieldLabel>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <Input
                        id="fc-template-locating-pins"
                        className="min-w-0 flex-1 font-mono"
                        value={roleInputValue("locatingHolePinNumbers")}
                        placeholder={t("templates.fields.rolePinNumbersPlaceholder")}
                        onFocus={() => {
                          setRolePinText(overrides.locatingHolePinNumbers.join(", "));
                          setRolePinFocused("locatingHolePinNumbers");
                        }}
                        onChange={(event) => setRolePinText(event.target.value)}
                        onBlur={(event) => {
                          commitRolePins("locatingHolePinNumbers", event.currentTarget.value);
                          setRolePinFocused(null);
                        }}
                        onKeyDown={(event) => {
                          if (event.key === "Enter") event.currentTarget.blur();
                        }}
                      />
                      <Button
                        type="button"
                        size="default"
                        variant="outline"
                        disabled={detectedLocatingHoles.length === 0}
                        title={t("templates.editor.backfillLocatingHolesHint")}
                        onClick={() =>
                          useDetectedRolePins(
                            "locatingHolePinNumbers",
                            detectedLocatingHoles
                          )
                        }
                      >
                        <IconPlaceholder
                          lucide="Download"
                          hugeicons="Download01Icon"
                          remixicon="RiDownloadLine"
                        />
                        {t("templates.editor.backfillLocatingHoles")}
                      </Button>
                    </div>
                    <FieldDescription>
                      {t("templates.fields.locatingHolePinNumbersHint")}
                    </FieldDescription>
                    {matched ? (
                      <FieldDescription>
                        {detectedLocatingHoles.length > 0
                          ? t("templates.editor.locatingHolesAuto", {
                              pins: detectedLocatingHoles.join(", ")
                            })
                          : t("templates.editor.locatingHolesAutoNone")}
                      </FieldDescription>
                    ) : null}
                  </Field>
                </div>
              </FieldGroup>
            </section>

            <Separator />

            <section className="flex flex-col gap-2.5">
              <div className="flex flex-col gap-1">
                <div className="flex flex-wrap items-baseline justify-between gap-2">
                  <h3 className="text-sm font-medium">{t("templates.params.title")}</h3>
                  <span className="text-[11px] text-muted-foreground">
                    {t("templates.params.count", {
                      count: draft.parameters.length,
                      max: FC_MAX_PARAMETERS
                    })}
                  </span>
                </div>
                <p className="text-[11px] text-muted-foreground">
                  {t("templates.params.description")}
                </p>
              </div>
              <Tabs
                value={paramZone}
                onValueChange={(value) => {
                  setParamZone(value === "design_spec" ? "design_spec" : "datasheet");
                  setAddParamKey("");
                }}
                className="flex flex-col"
              >
                <TabsList className="grid w-full shrink-0 grid-cols-2">
                  <TabsTrigger value="datasheet">
                    {t("sources.datasheet")} ({datasheetParamCount})
                  </TabsTrigger>
                  <TabsTrigger value="design_spec">
                    {t("sources.design_spec")} ({designSpecParamCount})
                  </TabsTrigger>
                </TabsList>
                {(["datasheet", "design_spec"] as const).map((zone) => {
                  const zoneParams = draft.parameters.filter(
                    (parameter) => parameterZoneOf(parameter) === zone
                  );
                  const zoneMissingGroups = FC_SOURCE_CATEGORIES[zone]
                    .map((category) => ({
                      category,
                      keys: missingBuiltins.filter(
                        (key) => FC_BUILTIN_PARAM_META[key].category === category
                      )
                    }))
                    .filter((group) => group.keys.length > 0);
                  const zoneRefKey = zone === "datasheet" ? "datasheet" : "designSpec";
                  const zoneRefs = normalizeStandardRefs(draft.standardRefs);
                  const zoneRef = zoneRefs[zoneRefKey];
                  const updateZoneRef = (field: keyof FcStandardRef, value: string) => {
                    updateDraft((prev) => {
                      const refs = normalizeStandardRefs(prev.standardRefs);
                      const nextRef: FcStandardRef = { ...refs[zoneRefKey], [field]: value };
                      const nextRefs: FcStandardRefs =
                        zoneRefKey === "datasheet"
                          ? { ...refs, datasheet: nextRef }
                          : { ...refs, designSpec: nextRef };
                      return { ...prev, standardRefs: nextRefs };
                    });
                  };
                  const customOptionValue =
                    zone === "datasheet"
                      ? FC_CUSTOM_PARAM_DATASHEET_OPTION
                      : FC_CUSTOM_PARAM_DESIGN_SPEC_OPTION;
                  const customOptionLabel = t("templates.params.customOptionSource", {
                    source: t(zone === "datasheet" ? "sources.datasheet" : "sources.design_spec")
                  });
                  return (
                    <TabsContent
                      key={zone}
                      value={zone}
                      className="mt-2.5 flex flex-col gap-2.5 outline-none"
                    >
                      <div
                        className={cn(
                          "flex flex-col gap-2.5 border border-border/70 bg-muted/20 p-3",
                          SHADCN_ITEM_RADIUS
                        )}
                      >
                        <div className="flex flex-col gap-0.5">
                          <h4 className="text-xs font-medium">
                            {t("templates.standardRefs.title", {
                              source: t(
                                zone === "datasheet" ? "sources.datasheet" : "sources.design_spec"
                              )
                            })}
                          </h4>
                          <p className="text-[11px] text-muted-foreground">
                            {t("templates.standardRefs.description")}
                          </p>
                        </div>
                        <div className="grid gap-3 sm:grid-cols-2">
                          <Field className="sm:col-span-2">
                            <FieldLabel htmlFor={`fc-ref-${zone}-document`}>
                              {t(`templates.standardRefs.${zone}.document`)}
                            </FieldLabel>
                            <Input
                              id={`fc-ref-${zone}-document`}
                              value={zoneRef.document}
                              maxLength={FC_MAX_STANDARD_REF_CHARS}
                              placeholder={t("templates.standardRefs.documentPlaceholder")}
                              onChange={(event) =>
                                updateZoneRef("document", event.target.value)
                              }
                            />
                          </Field>
                          {zone === "datasheet" ? (
                            <Field>
                              <FieldLabel htmlFor={`fc-ref-${zone}-revision`}>
                                {t(`templates.standardRefs.${zone}.revision`)}
                              </FieldLabel>
                              <Input
                                id={`fc-ref-${zone}-revision`}
                                value={zoneRef.revision}
                                maxLength={FC_MAX_STANDARD_REF_CHARS}
                                placeholder={t("templates.standardRefs.revisionPlaceholder")}
                                onChange={(event) =>
                                  updateZoneRef("revision", event.target.value)
                                }
                              />
                            </Field>
                          ) : (
                            <Field>
                              <FieldLabel htmlFor={`fc-ref-${zone}-version`}>
                                {t(`templates.standardRefs.${zone}.version`)}
                              </FieldLabel>
                              <Input
                                id={`fc-ref-${zone}-version`}
                                value={zoneRef.version}
                                maxLength={FC_MAX_STANDARD_REF_CHARS}
                                placeholder={t("templates.standardRefs.versionPlaceholder")}
                                onChange={(event) =>
                                  updateZoneRef("version", event.target.value)
                                }
                              />
                            </Field>
                          )}
                          <Field>
                            <FieldLabel htmlFor={`fc-ref-${zone}-section`}>
                              {t(`templates.standardRefs.${zone}.section`)}
                            </FieldLabel>
                            <Input
                              id={`fc-ref-${zone}-section`}
                              value={zoneRef.section}
                              maxLength={FC_MAX_STANDARD_REF_CHARS}
                              placeholder={t("templates.standardRefs.sectionPlaceholder")}
                              onChange={(event) =>
                                updateZoneRef("section", event.target.value)
                              }
                            />
                          </Field>
                          <Field>
                            <FieldLabel htmlFor={`fc-ref-${zone}-page`}>
                              {t(`templates.standardRefs.${zone}.page`)}
                            </FieldLabel>
                            <Input
                              id={`fc-ref-${zone}-page`}
                              value={zoneRef.page}
                              maxLength={FC_MAX_STANDARD_REF_CHARS}
                              placeholder={t("templates.standardRefs.pagePlaceholder")}
                              onChange={(event) => updateZoneRef("page", event.target.value)}
                            />
                          </Field>
                          <Field>
                            <FieldLabel htmlFor={`fc-ref-${zone}-date`}>
                              {t(`templates.standardRefs.${zone}.date`)}
                            </FieldLabel>
                            <Input
                              id={`fc-ref-${zone}-date`}
                              value={zoneRef.date}
                              maxLength={FC_MAX_STANDARD_REF_CHARS}
                              placeholder={t("templates.standardRefs.datePlaceholder")}
                              onChange={(event) => updateZoneRef("date", event.target.value)}
                            />
                          </Field>
                          <Field className="sm:col-span-2">
                            <FieldLabel htmlFor={`fc-ref-${zone}-notes`}>
                              {t(`templates.standardRefs.${zone}.notes`)}
                            </FieldLabel>
                            <Input
                              id={`fc-ref-${zone}-notes`}
                              value={zoneRef.notes}
                              maxLength={FC_MAX_STANDARD_REF_CHARS}
                              placeholder={t("templates.standardRefs.notesPlaceholder")}
                              onChange={(event) => updateZoneRef("notes", event.target.value)}
                            />
                          </Field>
                        </div>
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5">
                        <Select
                          value={addParamKey || FC_EMPTY_SELECT_VALUE}
                          onValueChange={(value) =>
                            setAddParamKey(value === FC_EMPTY_SELECT_VALUE ? "" : value)
                          }
                        >
                          <SelectTrigger className="w-[220px] max-w-full">
                            <SelectValue placeholder={t("templates.params.addPlaceholder")} />
                          </SelectTrigger>
                          <SelectContent position="popper">
                            <SelectItem value={FC_EMPTY_SELECT_VALUE}>
                              {t("templates.params.addPlaceholder")}
                            </SelectItem>
                            {zoneMissingGroups.map((group) => (
                              <SelectGroup key={group.category}>
                                <SelectLabel>
                                  {localizeCategory(group.category, t)}
                                </SelectLabel>
                                {group.keys.map((key) => (
                                  <SelectItem key={key} value={key}>
                                    {t(`params.${key}`)} · {key}
                                  </SelectItem>
                                ))}
                              </SelectGroup>
                            ))}
                            <SelectSeparator />
                            <SelectGroup>
                              <SelectLabel>{t("templates.params.customGroup")}</SelectLabel>
                              <SelectItem value={customOptionValue}>
                                {customOptionLabel}
                              </SelectItem>
                            </SelectGroup>
                          </SelectContent>
                        </Select>
                        <Button
                          type="button"
                          size="default"
                          variant="outline"
                          disabled={
                            !addParamKey || draft.parameters.length >= FC_MAX_PARAMETERS
                          }
                          onClick={handleAddParameter}
                        >
                          <IconPlaceholder
                            lucide="Plus"
                            hugeicons="PlusSignIcon"
                            remixicon="RiAddLine"
                          />
                          {t("templates.params.add")}
                        </Button>
                      </div>

                      {zoneParams.length === 0 ? (
                        <Empty className="border border-dashed border-border p-4">
                          <EmptyHeader>
                            <EmptyMedia variant="icon">
                              <IconPlaceholder
                                lucide="Ruler"
                                hugeicons="RulerIcon"
                                remixicon="RiRulerLine"
                              />
                            </EmptyMedia>
                            <EmptyTitle>{t("templates.params.emptyTitle")}</EmptyTitle>
                            <EmptyDescription>
                              {t("templates.params.emptyDescription")}
                            </EmptyDescription>
                          </EmptyHeader>
                        </Empty>
                      ) : (
                        <ItemGroup className="gap-2">
                          {zoneParams.map((parameter) => {
                            const originalIndex = draft.parameters.indexOf(parameter);
                            const builtin = isBuiltinParamKey(parameter.key);
                            const meta = builtinParamMeta(parameter.key);
                            const kind = meta?.kind ?? parameter.kind;
                            const isShape = isShapeParamKey(parameter.key);
                            const isEnum = kind === "enum";
                            const isBoolean = kind === "boolean";
                            const isPoint = isPointParamKey(parameter.key) || kind === "point";
                            const isNumeric = kind === "numeric";
                            const isTextLike = kind === "text" || kind === "model3d";
                            const mode = paramModes[parameter.key] ?? "nominal";
                            const issues = validation.parameterIssues[originalIndex] ?? [];
                            const backfillable = canBackfillParameter(parameter);
                            const source = meta?.source ?? parameter.source;
                            const category = meta?.category ?? "custom";
                            const unitLabel = parameterDisplayUnit(parameter, draft.unit);
                            const labelPlaceholder = builtin
                              ? t(`params.${parameter.key}`)
                              : t("templates.params.labelPlaceholder");
                            const enumLabelKey = isShape
                              ? "templates.params.expectedShape"
                              : parameter.key === "mechanicalPinShape"
                                ? "templates.params.expectedShape"
                                : parameter.key === "originConvention"
                                  ? "templates.params.expectedOriginConvention"
                                  : parameter.key === "pin1MarkerType"
                                    ? "templates.params.expectedMarkerType"
                                    : parameter.key === "refdesPlacement"
                                      ? "templates.params.expectedRefdesPlacement"
                                      : parameter.key === "refdesRotation"
                                        ? "templates.params.expectedRefdesRotation"
                                        : "templates.params.expectedValue";
                            const enumHintKey = isShape
                              ? "templates.params.padShapeHint"
                              : parameter.key === "mechanicalPinShape"
                                ? "templates.params.padShapeHint"
                                : parameter.key === "originConvention"
                                  ? "templates.params.originConventionHint"
                                  : parameter.key === "pin1MarkerType"
                                    ? "templates.params.markerTypeHint"
                                    : parameter.key === "refdesPlacement"
                                      ? "templates.params.refdesPlacementHint"
                                      : parameter.key === "refdesRotation"
                                        ? "templates.params.refdesRotationHint"
                                        : "templates.params.valueHint";
                            const enumPlaceholderKey = isShape
                              ? "templates.params.padShapePlaceholder"
                              : parameter.key === "mechanicalPinShape"
                                ? "templates.params.padShapePlaceholder"
                                : parameter.key === "originConvention"
                                  ? "templates.params.originConventionPlaceholder"
                                  : parameter.key === "pin1MarkerType"
                                    ? "templates.params.markerTypePlaceholder"
                                    : parameter.key === "refdesPlacement"
                                      ? "templates.params.refdesPlacementPlaceholder"
                                      : parameter.key === "refdesRotation"
                                        ? "templates.params.refdesRotationPlaceholder"
                                        : "templates.params.valuePlaceholder";
                            const datumValue = parameter.datum.trim();
                            const datumSelectValue = datumValue.startsWith("pin:")
                              ? FC_PIN_DATUM_OPTION
                              : datumValue || FC_EMPTY_SELECT_VALUE;
                            const targets = Array.isArray(parameter.targets)
                              ? parameter.targets
                              : [];
                            const updateTarget = (
                              targetIndex: number,
                              patch: Partial<FcPointTarget>
                            ) =>
                              updateParameter(parameter.key, {
                                targets: targets.map((target, index) =>
                                  index === targetIndex ? { ...target, ...patch } : target
                                )
                              });
                            return (
                              <Item
                                key={parameter.key}
                                variant="outline"
                                className="flex flex-col items-stretch gap-2.5"
                              >
                                <div className="flex flex-wrap items-center justify-between gap-2">
                                  <div className="flex min-w-0 flex-wrap items-center gap-1.5">
                                    <ItemTitle className="truncate">
                                      {displayParameterLabel(parameter, t)}
                                    </ItemTitle>
                                    <Badge variant="outline" className="font-mono">
                                      {parameter.key}
                                    </Badge>
                                    <Badge variant="secondary">
                                      {localizeStandardSource(source, t)}
                                    </Badge>
                                    <Badge variant="outline">
                                      {localizeCategory(category, t)}
                                    </Badge>
                                    <Badge variant="outline">
                                      {localizeParameterKind(kind, t)}
                                    </Badge>
                                  </div>
                                  <div className="flex flex-wrap items-center gap-1.5">
                                    <div className="flex items-center gap-1.5">
                                      <span className="text-[11px] text-muted-foreground">
                                        {t("templates.params.enabled")}
                                      </span>
                                      <Switch
                                        checked={parameter.enabled}
                                        aria-label={t("templates.params.enabled")}
                                        onCheckedChange={(checked) =>
                                          updateParameter(parameter.key, {
                                            enabled: checked
                                          })
                                        }
                                      />
                                    </div>
                                    {builtin ? (
                                      <Button
                                        type="button"
                                        size="sm"
                                        variant="outline"
                                        disabled={!backfillable}
                                        title={
                                          backfillable
                                            ? t("templates.editor.backfillParaHint")
                                            : t("templates.editor.backfillParaUnavailable")
                                        }
                                        onClick={() => backfillParameter(parameter)}
                                      >
                                        <IconPlaceholder
                                          lucide="Download"
                                          hugeicons="Download01Icon"
                                          remixicon="RiDownloadLine"
                                        />
                                        {t("templates.editor.backfill")}
                                      </Button>
                                    ) : null}
                                    <Button
                                      type="button"
                                      size="icon-sm"
                                      variant="ghost"
                                      className="text-destructive hover:text-destructive"
                                      title={t("templates.params.remove")}
                                      aria-label={t("templates.params.remove")}
                                      onClick={() => removeParameter(parameter.key)}
                                    >
                                      <IconPlaceholder
                                        lucide="Trash2"
                                        hugeicons="Delete02Icon"
                                        remixicon="RiDeleteBinLine"
                                      />
                                    </Button>
                                  </div>
                                </div>

                                <FcIssuesAlert issues={issues} />

                                {isNumeric ? (
                                  <>
                                    <div className="flex flex-wrap items-center justify-between gap-2">
                                      <span className="text-xs text-muted-foreground">
                                        {t("templates.params.modeLabel")}
                                      </span>
                                      <div className="flex items-center gap-1">
                                        <Button
                                          type="button"
                                          size="sm"
                                          variant={
                                            mode === "nominal" ? "default" : "outline"
                                          }
                                          onClick={() =>
                                            setParamMode(parameter.key, "nominal")
                                          }
                                        >
                                          {t("templates.params.modeNominal")}
                                        </Button>
                                        <Button
                                          type="button"
                                          size="sm"
                                          variant={mode === "range" ? "default" : "outline"}
                                          onClick={() => setParamMode(parameter.key, "range")}
                                        >
                                          {t("templates.params.modeRange")}
                                        </Button>
                                      </div>
                                    </div>
                                    <div className="grid gap-3 sm:grid-cols-2">
                                      {mode === "nominal" ? (
                                        <>
                                          <Field>
                                            <FieldLabel
                                              htmlFor={`fc-param-${parameter.key}-expected`}
                                            >
                                              {unitLabel
                                                ? t("templates.params.expected", {
                                                    unit: unitLabel
                                                  })
                                                : t("templates.params.expectedNoUnit")}
                                            </FieldLabel>
                                            <FcNumberInput
                                              id={`fc-param-${parameter.key}-expected`}
                                              value={parameter.expected}
                                              placeholder={t(
                                                "templates.params.blankPlaceholder"
                                              )}
                                              onChange={(value) =>
                                                updateParameter(parameter.key, {
                                                  expected: value
                                                })
                                              }
                                            />
                                            <FieldDescription>
                                              {builtin
                                                ? t("templates.params.expectedHint")
                                                : t("templates.params.customValueHint", {
                                                    unit: draft.unit
                                                  })}
                                            </FieldDescription>
                                          </Field>
                                          <Field>
                                            <FieldLabel
                                              htmlFor={`fc-param-${parameter.key}-tolerance`}
                                            >
                                              {unitLabel
                                                ? t("templates.params.tolerance", {
                                                    unit: unitLabel
                                                  })
                                                : t("templates.params.toleranceNoUnit")}
                                            </FieldLabel>
                                            <FcNumberInput
                                              id={`fc-param-${parameter.key}-tolerance`}
                                              value={parameter.tolerance}
                                              placeholder={t(
                                                "templates.params.blankPlaceholder"
                                              )}
                                              onChange={(value) =>
                                                updateParameter(parameter.key, {
                                                  tolerance: value
                                                })
                                              }
                                            />
                                            <FieldDescription>
                                              {t("templates.params.toleranceHint")}
                                            </FieldDescription>
                                          </Field>
                                        </>
                                      ) : (
                                        <>
                                          <Field>
                                            <FieldLabel
                                              htmlFor={`fc-param-${parameter.key}-min`}
                                            >
                                              {unitLabel
                                                ? t("templates.params.min", {
                                                    unit: unitLabel
                                                  })
                                                : t("templates.params.minNoUnit")}
                                            </FieldLabel>
                                            <FcNumberInput
                                              id={`fc-param-${parameter.key}-min`}
                                              value={parameter.min}
                                              placeholder={t(
                                                "templates.params.blankPlaceholder"
                                              )}
                                              onChange={(value) =>
                                                updateParameter(parameter.key, {
                                                  min: value
                                                })
                                              }
                                            />
                                          </Field>
                                          <Field>
                                            <FieldLabel
                                              htmlFor={`fc-param-${parameter.key}-max`}
                                            >
                                              {unitLabel
                                                ? t("templates.params.max", {
                                                    unit: unitLabel
                                                  })
                                                : t("templates.params.maxNoUnit")}
                                            </FieldLabel>
                                            <FcNumberInput
                                              id={`fc-param-${parameter.key}-max`}
                                              value={parameter.max}
                                              placeholder={t(
                                                "templates.params.blankPlaceholder"
                                              )}
                                              onChange={(value) =>
                                                updateParameter(parameter.key, {
                                                  max: value
                                                })
                                              }
                                            />
                                          </Field>
                                        </>
                                      )}
                                    </div>
                                    {parameter.key === "originOffsetX" ||
                                    parameter.key === "originOffsetY" ? (
                                      <Field>
                                        <FieldLabel>
                                          {t("templates.params.datumLabel")}
                                        </FieldLabel>
                                        <Select
                                          value={datumSelectValue}
                                          onValueChange={(value) =>
                                            updateParameter(parameter.key, {
                                              datum:
                                                value === FC_EMPTY_SELECT_VALUE ||
                                                value === FC_PIN_DATUM_OPTION
                                                  ? ""
                                                  : value
                                            })
                                          }
                                        >
                                          <SelectTrigger className="w-full">
                                            <SelectValue />
                                          </SelectTrigger>
                                          <SelectContent position="popper">
                                            <SelectItem value={FC_EMPTY_SELECT_VALUE}>
                                              {t("templates.params.datumFollowConvention")}
                                            </SelectItem>
                                            {FC_DATUM_OPTIONS.map((datum) => (
                                              <SelectItem key={datum} value={datum}>
                                                {localizeDatum(datum, t)}
                                              </SelectItem>
                                            ))}
                                          </SelectContent>
                                        </Select>
                                        <FieldDescription>
                                          {t("templates.params.originDatumHint")}
                                        </FieldDescription>
                                      </Field>
                                    ) : null}
                                    <p className="text-[11px] text-muted-foreground">
                                      {t("templates.params.blankHint")}
                                    </p>
                                  </>
                                ) : null}

                                {isEnum ? (
                                  <Field>
                                    <FieldLabel htmlFor={`fc-param-${parameter.key}-text`}>
                                      {t(enumLabelKey)}
                                    </FieldLabel>
                                    <Input
                                      id={`fc-param-${parameter.key}-text`}
                                      value={parameter.expectedText}
                                      placeholder={t(enumPlaceholderKey)}
                                      onChange={(event) =>
                                        updateParameter(parameter.key, {
                                          expectedText: event.target.value
                                        })
                                      }
                                    />
                                    <FieldDescription>{t(enumHintKey)}</FieldDescription>
                                  </Field>
                                ) : null}

                                {isBoolean ? (
                                  <Field>
                                    <FieldLabel htmlFor={`fc-param-${parameter.key}-bool`}>
                                      {t("templates.params.expectedBool")}
                                    </FieldLabel>
                                    <Select
                                      value={
                                        parameter.expectedBool === null
                                          ? FC_EMPTY_SELECT_VALUE
                                          : parameter.expectedBool
                                            ? "true"
                                            : "false"
                                      }
                                      onValueChange={(value) =>
                                        updateParameter(parameter.key, {
                                          expectedBool:
                                            value === "true"
                                              ? true
                                              : value === "false"
                                                ? false
                                                : null
                                        })
                                      }
                                    >
                                      <SelectTrigger
                                        id={`fc-param-${parameter.key}-bool`}
                                        className="w-full"
                                      >
                                        <SelectValue
                                          placeholder={t(
                                            "templates.params.expectedBoolUnset"
                                          )}
                                        />
                                      </SelectTrigger>
                                      <SelectContent position="popper">
                                        <SelectItem value={FC_EMPTY_SELECT_VALUE}>
                                          {t("templates.params.expectedBoolUnset")}
                                        </SelectItem>
                                        <SelectItem value="true">
                                          {t("templates.params.booleanTrue")}
                                        </SelectItem>
                                        <SelectItem value="false">
                                          {t("templates.params.booleanFalse")}
                                        </SelectItem>
                                      </SelectContent>
                                    </Select>
                                    <FieldDescription>
                                      {t("templates.params.booleanHint")}
                                    </FieldDescription>
                                  </Field>
                                ) : null}

                                {isPoint ? (
                                  <>
                                    <div className="grid gap-3 sm:grid-cols-2">
                                      <Field>
                                        <FieldLabel
                                          htmlFor={`fc-param-${parameter.key}-datum`}
                                        >
                                          {t("templates.params.datumLabel")} *
                                        </FieldLabel>
                                        <Select
                                          value={datumSelectValue}
                                          onValueChange={(value) =>
                                            updateParameter(parameter.key, {
                                              datum:
                                                value === FC_EMPTY_SELECT_VALUE
                                                  ? ""
                                                  : value === FC_PIN_DATUM_OPTION
                                                    ? "pin:"
                                                    : value
                                            })
                                          }
                                        >
                                          <SelectTrigger
                                            id={`fc-param-${parameter.key}-datum`}
                                            className="w-full"
                                          >
                                            <SelectValue
                                              placeholder={t(
                                                "templates.params.datumPlaceholder"
                                              )}
                                            />
                                          </SelectTrigger>
                                          <SelectContent position="popper">
                                            <SelectItem value={FC_EMPTY_SELECT_VALUE}>
                                              {t("templates.params.datumPlaceholder")}
                                            </SelectItem>
                                            {FC_DATUM_OPTIONS.map((datum) => (
                                              <SelectItem key={datum} value={datum}>
                                                {localizeDatum(datum, t)}
                                              </SelectItem>
                                            ))}
                                            <SelectItem value={FC_PIN_DATUM_OPTION}>
                                              {t("templates.params.datumPinOption")}
                                            </SelectItem>
                                          </SelectContent>
                                        </Select>
                                        <FieldDescription>
                                          {t("templates.params.datumHint")}
                                        </FieldDescription>
                                      </Field>
                                      {datumValue.startsWith("pin:") ? (
                                        <Field>
                                          <FieldLabel
                                            htmlFor={`fc-param-${parameter.key}-datum-pin`}
                                          >
                                            {t("templates.params.datumPinLabel")}
                                          </FieldLabel>
                                          <Input
                                            id={`fc-param-${parameter.key}-datum-pin`}
                                            className="font-mono"
                                            value={datumValue.slice(4)}
                                            placeholder={t(
                                              "templates.params.datumPinPlaceholder"
                                            )}
                                            onChange={(event) =>
                                              updateParameter(parameter.key, {
                                                datum: `pin:${event.target.value}`
                                              })
                                            }
                                          />
                                        </Field>
                                      ) : null}
                                    </div>
                                    <div className="flex flex-col gap-2">
                                      <div className="flex flex-wrap items-center justify-between gap-2">
                                        <span className="text-xs font-medium">
                                          {t("templates.params.targetsTitle", {
                                            count: targets.length,
                                            max: FC_MAX_POINT_TARGETS
                                          })}
                                        </span>
                                        <Button
                                          type="button"
                                          size="sm"
                                          variant="outline"
                                          disabled={targets.length >= FC_MAX_POINT_TARGETS}
                                          onClick={() =>
                                            updateParameter(parameter.key, {
                                              targets: [...targets, createEmptyPointTarget()]
                                            })
                                          }
                                        >
                                          <IconPlaceholder
                                            lucide="Plus"
                                            hugeicons="PlusSignIcon"
                                            remixicon="RiAddLine"
                                          />
                                          {t("templates.params.addTarget")}
                                        </Button>
                                      </div>
                                      {targets.length === 0 ? (
                                        <p className="text-[11px] text-muted-foreground">
                                          {parameter.key === "pin1MarkerPosition"
                                            ? t("templates.params.pointTargetsOptional")
                                            : t("templates.params.pointTargetsRequired")}
                                        </p>
                                      ) : (
                                        <div className="flex flex-col gap-2">
                                          {targets.map((target, targetIndex) => (
                                            <div
                                              key={`${parameter.key}-target-${targetIndex}`}
                                              className={cn(
                                                "flex flex-col gap-2 border border-border/70 bg-muted/20 p-2.5",
                                                SHADCN_ITEM_RADIUS
                                              )}
                                            >
                                              <div className="flex flex-wrap items-center justify-between gap-2">
                                                <Badge variant="outline">
                                                  {t("templates.params.targetBadge", {
                                                    index: targetIndex + 1
                                                  })}
                                                </Badge>
                                                <Button
                                                  type="button"
                                                  size="icon-sm"
                                                  variant="ghost"
                                                  className="text-destructive hover:text-destructive"
                                                  title={t("templates.params.removeTarget")}
                                                  aria-label={t(
                                                    "templates.params.removeTarget"
                                                  )}
                                                  onClick={() =>
                                                    updateParameter(parameter.key, {
                                                      targets: targets.filter(
                                                        (_item, idx) =>
                                                          idx !== targetIndex
                                                      )
                                                    })
                                                  }
                                                >
                                                  <IconPlaceholder
                                                    lucide="Trash2"
                                                    hugeicons="Delete02Icon"
                                                    remixicon="RiDeleteBinLine"
                                                  />
                                                </Button>
                                              </div>
                                              {parameter.key === "locatingHolePosition" ||
                                              parameter.key === "mechanicalPinPosition" ? (
                                                <Field>
                                                  <FieldLabel
                                                    htmlFor={`fc-target-${parameter.key}-${targetIndex}-pins`}
                                                  >
                                                    {t("templates.params.targetPinNumbers")}
                                                  </FieldLabel>
                                                  <FcPinListInput
                                                    id={`fc-target-${parameter.key}-${targetIndex}-pins`}
                                                    value={target.pinNumbers ?? []}
                                                    placeholder={t(
                                                      "templates.params.targetPinNumbersPlaceholder"
                                                    )}
                                                    onCommit={(next) =>
                                                      updateTarget(targetIndex, {
                                                        pinNumbers: next
                                                      })
                                                    }
                                                  />
                                                  <FieldDescription>
                                                    {t(
                                                      "templates.params.targetPinNumbersHint"
                                                    )}
                                                  </FieldDescription>
                                                </Field>
                                              ) : null}
                                              <div className="grid gap-3 sm:grid-cols-2">
                                                <Field>
                                                  <FieldLabel
                                                    htmlFor={`fc-target-${parameter.key}-${targetIndex}-ex`}
                                                  >
                                                    {t("templates.params.expectedX", {
                                                      unit: draft.unit
                                                    })}
                                                  </FieldLabel>
                                                  <FcNumberInput
                                                    id={`fc-target-${parameter.key}-${targetIndex}-ex`}
                                                    value={target.expectedX}
                                                    placeholder={t(
                                                      "templates.params.blankPlaceholder"
                                                    )}
                                                    onChange={(value) =>
                                                      updateTarget(targetIndex, {
                                                        expectedX: value
                                                      })
                                                    }
                                                  />
                                                </Field>
                                                <Field>
                                                  <FieldLabel
                                                    htmlFor={`fc-target-${parameter.key}-${targetIndex}-ey`}
                                                  >
                                                    {t("templates.params.expectedY", {
                                                      unit: draft.unit
                                                    })}
                                                  </FieldLabel>
                                                  <FcNumberInput
                                                    id={`fc-target-${parameter.key}-${targetIndex}-ey`}
                                                    value={target.expectedY}
                                                    placeholder={t(
                                                      "templates.params.blankPlaceholder"
                                                    )}
                                                    onChange={(value) =>
                                                      updateTarget(targetIndex, {
                                                        expectedY: value
                                                      })
                                                    }
                                                  />
                                                </Field>
                                              </div>
                                              <div className="grid gap-3 sm:grid-cols-3">
                                                <Field>
                                                  <FieldLabel
                                                    htmlFor={`fc-target-${parameter.key}-${targetIndex}-tx`}
                                                  >
                                                    {t("templates.params.toleranceX", {
                                                      unit: draft.unit
                                                    })}
                                                  </FieldLabel>
                                                  <FcNumberInput
                                                    id={`fc-target-${parameter.key}-${targetIndex}-tx`}
                                                    value={target.toleranceX}
                                                    placeholder={t(
                                                      "templates.params.blankPlaceholder"
                                                    )}
                                                    onChange={(value) =>
                                                      updateTarget(targetIndex, {
                                                        toleranceX: value
                                                      })
                                                    }
                                                  />
                                                </Field>
                                                <Field>
                                                  <FieldLabel
                                                    htmlFor={`fc-target-${parameter.key}-${targetIndex}-ty`}
                                                  >
                                                    {t("templates.params.toleranceY", {
                                                      unit: draft.unit
                                                    })}
                                                  </FieldLabel>
                                                  <FcNumberInput
                                                    id={`fc-target-${parameter.key}-${targetIndex}-ty`}
                                                    value={target.toleranceY}
                                                    placeholder={t(
                                                      "templates.params.blankPlaceholder"
                                                    )}
                                                    onChange={(value) =>
                                                      updateTarget(targetIndex, {
                                                        toleranceY: value
                                                      })
                                                    }
                                                  />
                                                </Field>
                                                <Field>
                                                  <FieldLabel
                                                    htmlFor={`fc-target-${parameter.key}-${targetIndex}-tr`}
                                                  >
                                                    {t("templates.params.radialTolerance", {
                                                      unit: draft.unit
                                                    })}
                                                  </FieldLabel>
                                                  <FcNumberInput
                                                    id={`fc-target-${parameter.key}-${targetIndex}-tr`}
                                                    value={target.radialTolerance}
                                                    placeholder={t(
                                                      "templates.params.blankPlaceholder"
                                                    )}
                                                    onChange={(value) =>
                                                      updateTarget(targetIndex, {
                                                        radialTolerance: value
                                                      })
                                                    }
                                                  />
                                                </Field>
                                              </div>
                                              <p className="text-[11px] text-muted-foreground">
                                                {t("templates.params.targetToleranceHint")}
                                              </p>
                                            </div>
                                          ))}
                                        </div>
                                      )}
                                      <p className="text-[11px] text-muted-foreground">
                                        {parameter.key === "pin1MarkerPosition"
                                          ? t("templates.params.pin1PositionHint")
                                          : t("templates.params.pointHint")}
                                      </p>
                                    </div>
                                  </>
                                ) : null}

                                {isTextLike ? (
                                  <Field>
                                    <FieldLabel htmlFor={`fc-param-${parameter.key}-text`}>
                                      {t("templates.params.expectedValue")}
                                    </FieldLabel>
                                    <Input
                                      id={`fc-param-${parameter.key}-text`}
                                      value={parameter.expectedText}
                                      onChange={(event) =>
                                        updateParameter(parameter.key, {
                                          expectedText: event.target.value
                                        })
                                      }
                                    />
                                  </Field>
                                ) : null}

                                {parameter.key.startsWith("pin1Marker") ? (
                                  <Field>
                                    <FieldLabel htmlFor={`fc-param-${parameter.key}-selector`}>
                                      {t("templates.params.markerSelector")}
                                    </FieldLabel>
                                    <Input
                                      id={`fc-param-${parameter.key}-selector`}
                                      className="font-mono"
                                      value={parameter.markerSelector}
                                      maxLength={FC_MAX_MARKER_SELECTOR_CHARS}
                                      placeholder={t(
                                        "templates.params.markerSelectorPlaceholder"
                                      )}
                                      onChange={(event) =>
                                        updateParameter(parameter.key, {
                                          markerSelector: event.target.value
                                        })
                                      }
                                    />
                                    <FieldDescription>
                                      {t("templates.params.markerSelectorHint")}
                                    </FieldDescription>
                                  </Field>
                                ) : null}

                                <div className="grid gap-3 sm:grid-cols-2">
                                  {!builtin ? (
                                    <Field className="sm:col-span-2">
                                      <FieldLabel
                                        htmlFor={`fc-param-${parameter.key}-source`}
                                      >
                                        {t("templates.params.sourceLabel")} *
                                      </FieldLabel>
                                      <Select
                                        value={
                                          parameter.source === "design_spec"
                                            ? "design_spec"
                                            : "datasheet"
                                        }
                                        onValueChange={(value) =>
                                          updateParameter(parameter.key, {
                                            source:
                                              value === "design_spec"
                                                ? "design_spec"
                                                : "datasheet"
                                          })
                                        }
                                      >
                                        <SelectTrigger
                                          id={`fc-param-${parameter.key}-source`}
                                          className="w-full"
                                        >
                                          <SelectValue />
                                        </SelectTrigger>
                                        <SelectContent position="popper">
                                          <SelectItem value="datasheet">
                                            {t("sources.datasheet")}
                                          </SelectItem>
                                          <SelectItem value="design_spec">
                                            {t("sources.design_spec")}
                                          </SelectItem>
                                        </SelectContent>
                                      </Select>
                                      <FieldDescription>
                                        {t("templates.params.sourceHintCustom")}
                                      </FieldDescription>
                                    </Field>
                                  ) : null}
                                  <Field>
                                    <FieldLabel htmlFor={`fc-param-${parameter.key}-label`}>
                                      {t("templates.params.label")}
                                    </FieldLabel>
                                    <Input
                                      id={`fc-param-${parameter.key}-label`}
                                      value={parameter.label}
                                      placeholder={labelPlaceholder}
                                      onChange={(event) =>
                                        updateParameter(parameter.key, {
                                          label: event.target.value
                                        })
                                      }
                                    />
                                    <FieldDescription>
                                      {builtin
                                        ? t("templates.params.labelBuiltinHint")
                                        : t("templates.params.labelCustomHint")}
                                    </FieldDescription>
                                  </Field>
                                  <Field>
                                    <FieldLabel htmlFor={`fc-param-${parameter.key}-notes`}>
                                      {t("templates.params.notes")}
                                    </FieldLabel>
                                    <Input
                                      id={`fc-param-${parameter.key}-notes`}
                                      value={parameter.notes}
                                      placeholder={t("templates.params.notesPlaceholder")}
                                      onChange={(event) =>
                                        updateParameter(parameter.key, {
                                          notes: event.target.value
                                        })
                                      }
                                    />
                                  </Field>
                                </div>
                              </Item>
                            );
                          })}
                        </ItemGroup>
                      )}
                    </TabsContent>
                  );
                })}
              </Tabs>
            </section>

            <Separator />

<OverlayEditorSection />
          </fieldset>
        </ScrollArea>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-2.5">
          <p className="min-w-0 flex-1 text-[11px] text-muted-foreground">
            {t("templates.editor.footerHint")}
          </p>
          <div className="flex flex-wrap items-center gap-1.5">
            <Button
              type="button"
              size="sm"
              disabled={saveDisabled}
              onClick={() => saveTemplate()}
            >
              {working.savingTemplate ? (
                <SpinnerIcon />
              ) : (
                <IconPlaceholder
                  lucide="Save"
                  hugeicons="FloppyDiskIcon"
                  remixicon="RiSave3Line"
                />
              )}
              {t("templates.actions.save")}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={duplicateDisabled}
              title={
                duplicateDisabled
                  ? t("templates.actions.duplicateDisabledHint")
                  : t("templates.actions.duplicate")
              }
              onClick={() => duplicateTemplate()}
            >
              {working.duplicatingTemplate ? (
                <SpinnerIcon />
              ) : (
                <IconPlaceholder
                  lucide="Copy"
                  hugeicons="Copy01Icon"
                  remixicon="RiFileCopyLine"
                />
              )}
              {t("templates.actions.duplicate")}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={exportDisabled}
              title={
                exportDisabled
                  ? t("templates.actions.exportDisabledHint")
                  : t("templates.actions.export")
              }
              onClick={() => {
                setExportIncludeImages(false);
                setExportOpen(true);
              }}
            >
              <IconPlaceholder
                lucide="FileDown"
                hugeicons="FileExportIcon"
                remixicon="RiFileDownloadLine"
              />
              {t("templates.actions.export")}
            </Button>
            <Button
              type="button"
              size="sm"
              variant="outline"
              className="text-destructive hover:text-destructive"
              disabled={deleteDisabled}
              onClick={() =>
                requestDeleteTemplate(draft.id, draft.name || draft.footprintName)
              }
            >
              {working.deletingTemplate ? (
                <SpinnerIcon />
              ) : (
                <IconPlaceholder
                  lucide="Trash2"
                  hugeicons="Delete02Icon"
                  remixicon="RiDeleteBinLine"
                />
              )}
              {t("templates.actions.delete")}
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>
  );

  return (
    <>
      {isWide ? (
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(260px,0.36fr)_minmax(0,1fr)] grid-rows-[minmax(0,1fr)] gap-3">
          {libraryCard}
          {editorCard}
        </div>
      ) : (
        <Tabs
          value={narrowTemplateTab}
          onValueChange={(value) =>
            setNarrowTemplateTab(value === "library" ? "library" : "editor")
          }
          className="flex min-h-0 flex-1 flex-col"
        >
          <TabsList className="grid w-full shrink-0 grid-cols-2">
            <TabsTrigger value="library">{t("tabs.templatesLibrary")}</TabsTrigger>
            <TabsTrigger value="editor">{t("tabs.templatesEditor")}</TabsTrigger>
          </TabsList>
          <TabsContent
            value="library"
            forceMount
            className="mt-2.5 min-h-0 flex-1 flex-col data-[state=inactive]:hidden data-[state=active]:flex"
          >
            {libraryCard}
          </TabsContent>
          <TabsContent
            value="editor"
            forceMount
            className="mt-2.5 min-h-0 flex-1 flex-col data-[state=inactive]:hidden data-[state=active]:flex"
          >
            {editorCard}
          </TabsContent>
        </Tabs>
      )}

      <Dialog open={exportOpen} onOpenChange={setExportOpen}>
        <DialogContent className="w-[calc(100vw-2rem)] max-w-md">
          <DialogHeader>
            <DialogTitle>{t("templates.export.title")}</DialogTitle>
            <DialogDescription>{t("templates.export.description")}</DialogDescription>
          </DialogHeader>
          <div className="flex flex-col gap-3">
            <div className="flex items-start gap-2">
              <Checkbox
                id="fc-export-include-images"
                checked={exportIncludeImages}
                disabled={draft.referenceImages.length === 0}
                onCheckedChange={(checked) =>
                  setExportIncludeImages(checked === true)
                }
              />
              <div className="flex flex-col gap-0.5">
                <label
                  htmlFor="fc-export-include-images"
                  className="cursor-pointer text-sm leading-none font-medium"
                >
                  {t("templates.export.includeImages")}
                </label>
                <span className="text-xs text-muted-foreground">
                  {draft.referenceImages.length === 0
                    ? t("templates.export.noImagesHint")
                    : t("templates.export.includeImagesHint", {
                        count: draft.referenceImages.length
                      })}
                </span>
              </div>
            </div>
            {exportIncludeImages && draft.referenceImages.length > 0 ? (
              <Alert>
                <AlertDescription>
                  {t("templates.export.containsImagesWarning", {
                    count: draft.referenceImages.length
                  })}
                </AlertDescription>
              </Alert>
            ) : null}
          </div>
          <DialogFooter>
            <DialogClose asChild>
              <Button type="button" size="sm" variant="outline">
                {t("templates.export.cancel")}
              </Button>
            </DialogClose>
            <Button
              type="button"
              size="sm"
              disabled={working.exportingTemplate}
              onClick={() => {
                setExportOpen(false);
                exportTemplate(exportIncludeImages);
              }}
            >
              {working.exportingTemplate ? (
                <SpinnerIcon />
              ) : (
                <IconPlaceholder
                  lucide="FileDown"
                  hugeicons="FileExportIcon"
                  remixicon="RiFileDownloadLine"
                />
              )}
              {t("templates.export.confirm")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
