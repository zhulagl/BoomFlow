import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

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
  FieldContent,
  FieldDescription,
  FieldGroup,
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
  ItemMedia,
  ItemTitle
} from "@/components/ui/item";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow
} from "@/components/ui/table";
import { Textarea } from "@/components/ui/textarea";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import {
  SHADCN_ITEM_RADIUS,
  SHADCN_PANEL_RADIUS
} from "@/features/boomflow/constants";
import type {
  CisAutofillBatchResponse,
  CisAutofillCandidate,
  CisAutofillFieldSource,
  CisAutofillRowResult,
  CisClassificationRow,
  CisColumnMeta,
  CisDatasheetPlan,
  CisEntriesCommitResponse,
  CisEntriesPreviewResponse,
  CisEntryDuplicateInfo,
  CisEntryRowPayload,
  CisEntryRowResult,
  CisExistingMatch,
  CisFootprintConfigPayload,
  CisFootprintMatch,
  CisModelInputKind,
  CisParseModelsResponse,
  CisProfileInfo,
  CisRowIssue,
  CisSuggestMaterialCodesResponse
} from "@/features/boomflow/types";
import { formatResolvedError, resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

import {
  EntryField,
  EntryValueControl,
  ENTRY_BATCH_LIMIT,
  entryCreateBaseFields,
  isEntryPlaceholderValue,
  isEntryWritableColumn
} from "./entry-fields";

interface CisEntryDialogProps {
  profile: CisProfileInfo;
  classification: CisClassificationRow;
  table: string;
  onOpenChange: (open: boolean) => void;
  onCommitted: () => void;
}

interface EntryDraftRow {
  key: string;
  sourceToken: string | null;
  sourceKind: CisModelInputKind | string | null;
  fields: Record<string, string | null>;
  fieldSources: Record<string, CisAutofillFieldSource>;
  clearedFields: string[];
  skip: boolean;
  skipUserOverride: boolean;
  autoSkipped: boolean;
  materialCodeAuto: boolean;
  schematicAuto: boolean;
  autofill: CisAutofillRowResult | null;
  selectedCandidateId: string | null;
  errors: CisRowIssue[];
  warnings: CisRowIssue[];
  duplicates: CisEntryDuplicateInfo;
  suggestedSkip: boolean;
  datasheetPlan: CisDatasheetPlan | null;
}

const FOOTPRINT_HUB_CONFIG_STORAGE_KEY = "boomflow.footprintHub.config.v1";

function readFootprintHubConfig(): CisFootprintConfigPayload | null {
  try {
    const raw = localStorage.getItem(FOOTPRINT_HUB_CONFIG_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as {
      draDirs?: unknown;
      psmDirs?: unknown;
      includeSubdirs?: unknown;
    };
    const draDirs = Array.isArray(parsed.draDirs)
      ? parsed.draDirs.filter((value): value is string => typeof value === "string")
      : [];
    const psmDirs = Array.isArray(parsed.psmDirs)
      ? parsed.psmDirs.filter((value): value is string => typeof value === "string")
      : [];
    if (draDirs.length === 0 && psmDirs.length === 0) return null;
    return { draDirs, psmDirs, includeSubdirs: Boolean(parsed.includeSubdirs) };
  } catch {
    return null;
  }
}

const INLINE_FIELD_WIDTHS: Record<string, string> = {
  原厂料号: "w-44",
  厂家: "w-36",
  物料编码: "w-40",
  Part_Type: "w-36",
  立创料号: "w-32",
  安装方式: "w-36",
  Schematic_Part: "w-52"
};

const INLINE_FIELD_ORDER = [
  "原厂料号",
  "厂家",
  "物料编码",
  "Part_Type",
  "立创料号",
  "安装方式",
  "Schematic_Part"
];

const DUPLICATE_KEY_FIELDS = new Set([
  "原厂料号",
  "厂家",
  "物料编码",
  "Schematic_Part"
]);

const BATCH_DUPLICATE_LABEL_KEYS: Record<string, string> = {
  pair: "entry.batchDupPair",
  mpn: "entry.batchDupMpn",
  material_code: "entry.batchDupCode",
  schematic_part: "entry.batchDupSchematic"
};

function emptyDuplicates(): CisEntryDuplicateInfo {
  return {
    mpnMatches: [],
    pairMatches: [],
    materialCodeMatches: [],
    schematicPartMatches: [],
    batchDuplicateFields: []
  };
}

function fieldString(row: EntryDraftRow, columnName: string): string {
  const value = row.fields[columnName];
  return typeof value === "string" ? value : "";
}

function hasDuplicateMatches(info: CisEntryDuplicateInfo): boolean {
  return (
    info.mpnMatches.length > 0 ||
    info.pairMatches.length > 0 ||
    info.materialCodeMatches.length > 0 ||
    info.schematicPartMatches.length > 0 ||
    info.batchDuplicateFields.length > 0
  );
}

function buildFieldsPayload(
  row: EntryDraftRow,
  columns: CisColumnMeta[]
): Record<string, string | null> {
  const fields: Record<string, string | null> = {};
  for (const column of columns) {
    const value = row.fields[column.name];
    fields[column.name] = value === undefined ? column.defaultValue ?? null : value;
  }
  return fields;
}

function toPayloadRows(
  rows: EntryDraftRow[],
  columns: CisColumnMeta[]
): CisEntryRowPayload[] {
  return rows.map((row) => ({
    fields: buildFieldsPayload(row, columns),
    skip: row.skip,
    clientId: row.key,
    clearedFields: row.clearedFields
  }));
}

function assignFieldIfPresent(
  fields: Record<string, string | null>,
  columnName: string,
  value: string
) {
  if (columnName in fields) {
    fields[columnName] = value;
  }
}

function kindLabel(kind: string, t: (key: string) => string): string {
  if (kind === "mpn") return t("entry.kindMpn");
  if (kind === "lcsc_code") return t("entry.kindLcsc");
  return t("entry.kindSpec");
}

function kindHint(kind: string, t: (key: string) => string): string {
  if (kind === "mpn") return t("entry.kindHintMpn");
  if (kind === "lcsc_code") return t("entry.kindHintLcsc");
  return t("entry.kindHintSpec");
}

function kindBadgeVariant(kind: string): "default" | "secondary" | "outline" {
  if (kind === "mpn") return "default";
  if (kind === "lcsc_code") return "secondary";
  return "outline";
}

function makeFieldSource(
  field: string,
  origin: string,
  basis: string,
  label: string
): CisAutofillFieldSource {
  return {
    field,
    origin,
    basis,
    label,
    requiresDatasheetConfirmation: false
  };
}

function inputFieldSource(field: string): CisAutofillFieldSource {
  return makeFieldSource(field, "input", "S4", "输入");
}

function manualFieldSource(field: string): CisAutofillFieldSource {
  return makeFieldSource(field, "manual", "S4", "手工");
}

function internalFieldSource(field: string, label: string): CisAutofillFieldSource {
  return makeFieldSource(field, "internal", "I", label);
}

function sourceOriginKey(origin: string): string {
  if (origin === "lcsc") return "entry.autofill.sourceLcsc";
  if (origin === "internal") return "entry.autofill.sourceInternal";
  if (origin === "local") return "entry.autofill.sourceLocal";
  if (origin === "boomflow") return "entry.autofill.sourceBoomflow";
  if (origin === "manual") return "entry.autofill.sourceManual";
  if (origin === "input") return "entry.autofill.sourceInput";
  return "entry.autofill.sourceUnknown";
}

function sourceBasisKey(source: CisAutofillFieldSource): string {
  if (source.origin === "input") return "entry.autofill.basisInput";
  if (source.origin === "manual") return "entry.autofill.basisManual";
  if (source.basis === "S2") return "entry.autofill.basisPrefill";
  if (source.basis === "T") return "entry.autofill.basisSnapshot";
  if (source.basis === "I") return "entry.autofill.basisInternal";
  return source.basis;
}

function formatSourceLabel(
  source: CisAutofillFieldSource,
  t: (key: string, options?: Record<string, unknown>) => string
): string {
  return t("entry.autofill.sourceLine", {
    origin: t(sourceOriginKey(source.origin)),
    basis: t(sourceBasisKey(source))
  });
}

function formatUnixTime(unix: number | null | undefined): string {
  if (!unix) return "";
  try {
    return new Date(unix * 1000).toLocaleString();
  } catch {
    return "";
  }
}

function removeFieldSource(
  sources: Record<string, CisAutofillFieldSource>,
  fieldName: string
): Record<string, CisAutofillFieldSource> {
  if (!(fieldName in sources)) return sources;
  const next = { ...sources };
  delete next[fieldName];
  return next;
}

function mergeCandidateIntoRow(
  row: EntryDraftRow,
  candidate: CisAutofillCandidate
): EntryDraftRow {
  const fields = { ...row.fields };
  const fieldSources = { ...row.fieldSources };
  let clearedFields = row.clearedFields;
  let schematicAuto = row.schematicAuto;
  let duplicateKeyChanged = false;

  const previousCandidate =
    row.selectedCandidateId && row.autofill
      ? row.autofill.candidates.find(
          (item) => item.candidateId === row.selectedCandidateId
        ) ?? null
      : null;

  if (
    previousCandidate &&
    previousCandidate.candidateId !== candidate.candidateId
  ) {
    for (const [fieldName, previousValue] of Object.entries(
      previousCandidate.fields
    )) {
      if (fieldName in candidate.fields) continue;
      if (!(fieldName in fields)) continue;
      if (clearedFields.includes(fieldName)) continue;
      const currentSource = fieldSources[fieldName];
      if (
        !currentSource ||
        currentSource.origin === "manual" ||
        currentSource.origin === "input"
      ) {
        continue;
      }
      if (fields[fieldName] !== previousValue) continue;
      fields[fieldName] = "";
      delete fieldSources[fieldName];
      if (DUPLICATE_KEY_FIELDS.has(fieldName)) {
        duplicateKeyChanged = true;
      }
      if (fieldName === "Schematic_Part") {
        schematicAuto = false;
      }
    }
  }

  for (const [fieldName, rawValue] of Object.entries(candidate.fields)) {
    if (!(fieldName in fields)) continue;
    if (clearedFields.includes(fieldName)) continue;
    const currentSource = fieldSources[fieldName];
    if (currentSource?.origin === "manual") continue;
    if (fields[fieldName] !== rawValue) {
      if (DUPLICATE_KEY_FIELDS.has(fieldName)) {
        duplicateKeyChanged = true;
      }
      fields[fieldName] = rawValue;
    }
    fieldSources[fieldName] =
      candidate.fieldSources[fieldName] ??
      makeFieldSource(fieldName, "lcsc", "S2", "立创 · S2 预填");
    if (fieldName === "Schematic_Part") {
      schematicAuto = true;
      clearedFields = clearedFields.filter((field) => field !== "Schematic_Part");
    }
  }

  const unskipAutoRow = duplicateKeyChanged && row.autoSkipped && !row.skipUserOverride;
  return {
    ...row,
    fields,
    fieldSources,
    clearedFields,
    schematicAuto,
    selectedCandidateId: candidate.candidateId,
    autofill: row.autofill
      ? {
          ...row.autofill,
          status: "matched",
          message: null,
          fields: { ...candidate.fields },
          fieldSources: { ...candidate.fieldSources },
          datasheetSuggestion: candidate.datasheetSuggestion ?? null,
          warnings: candidate.warnings
        }
      : null,
    skip: unskipAutoRow ? false : row.skip,
    autoSkipped: unskipAutoRow ? false : row.autoSkipped,
    errors: [],
    warnings: candidate.warnings,
    duplicates: duplicateKeyChanged ? emptyDuplicates() : row.duplicates,
    suggestedSkip: duplicateKeyChanged ? false : row.suggestedSkip
  };
}

function applyAutofillResult(
  row: EntryDraftRow,
  result: CisAutofillRowResult
): EntryDraftRow {
  if (result.status === "matched" && result.autoSelectedCandidateId) {
    const candidate = result.candidates.find(
      (item) => item.candidateId === result.autoSelectedCandidateId
    );
    if (candidate) {
      return mergeCandidateIntoRow({ ...row, autofill: result }, candidate);
    }
  }
  return {
    ...row,
    autofill: result,
    selectedCandidateId: null
  };
}

function applyAutofillResults(
  rows: EntryDraftRow[],
  response: CisAutofillBatchResponse
): EntryDraftRow[] {
  const byIndex = new Map<number, CisAutofillRowResult>();
  for (const result of response.rows) {
    byIndex.set(result.index, result);
  }
  return rows.map((row, index) => {
    const result = byIndex.get(index);
    return result ? applyAutofillResult(row, result) : row;
  });
}

function autofillStatusLabelKey(status: string): string {
  if (status === "matched") return "entry.autofill.statusMatched";
  if (status === "needs_selection") return "entry.autofill.statusNeedsSelection";
  if (status === "no_match") return "entry.autofill.statusNoMatch";
  if (status === "error") return "entry.autofill.statusError";
  return "entry.autofill.statusNoMatch";
}

function autofillStatusVariant(
  status: string
): "secondary" | "outline" | "destructive" | "default" {
  if (status === "matched") return "secondary";
  if (status === "error") return "destructive";
  if (status === "needs_selection") return "default";
  return "outline";
}

const FOOTPRINT_STATUS_LABEL_KEYS: Record<string, string> = {
  reused_exact: "entry.footprint.statusReusedExact",
  reused_alias: "entry.footprint.statusReusedAlias",
  needs_confirmation: "entry.footprint.statusNeedsConfirmation",
  name_conflict: "entry.footprint.statusNameConflict",
  not_configured: "entry.footprint.statusNotConfigured",
  no_match: "entry.footprint.statusNoMatch"
};

function footprintStatusLabelKey(status: string): string {
  return FOOTPRINT_STATUS_LABEL_KEYS[status] ?? "entry.footprint.statusNoMatch";
}

function footprintStatusVariant(
  status: string
): "secondary" | "outline" | "destructive" | "default" {
  if (status === "reused_exact" || status === "reused_alias") return "secondary";
  if (status === "name_conflict") return "destructive";
  if (status === "needs_confirmation") return "default";
  return "outline";
}

const DATASHEET_PLAN_STATUS_LABEL_KEYS: Record<string, string> = {
  ready: "entry.datasheetPlan.statusReady",
  manual_kept: "entry.datasheetPlan.statusManualKept",
  missing_nas_dir: "entry.datasheetPlan.statusMissingNasDir",
  missing_identity: "entry.datasheetPlan.statusMissingIdentity",
  path_too_long: "entry.datasheetPlan.statusPathTooLong",
  invalid_path: "entry.datasheetPlan.statusInvalidPath"
};

function datasheetPlanStatusLabelKey(status: string): string {
  return (
    DATASHEET_PLAN_STATUS_LABEL_KEYS[status] ?? "entry.datasheetPlan.statusMissingIdentity"
  );
}

function isDatasheetPlanManualStatus(status: string): boolean {
  return !["ready", "manual_kept"].includes(status);
}

function datasheetPlanStatusVariant(
  status: string
): "secondary" | "outline" | "destructive" | "default" {
  if (status === "ready") return "secondary";
  if (status === "manual_kept") return "outline";
  return "destructive";
}

const DATASHEET_ARCHIVE_STATUS_LABEL_KEYS: Record<string, string> = {
  archived: "entry.datasheetArchive.statusArchived",
  reused: "entry.datasheetArchive.statusReused",
  manual_kept: "entry.datasheetArchive.statusManualKept",
  no_channel: "entry.datasheetArchive.statusNoChannel",
  download_failed: "entry.datasheetArchive.statusDownloadFailed",
  archive_failed: "entry.datasheetArchive.statusArchiveFailed",
  nas_unavailable: "entry.datasheetArchive.statusNasUnavailable",
  missing_nas_dir: "entry.datasheetArchive.statusMissingNasDir",
  missing_identity: "entry.datasheetArchive.statusMissingIdentity",
  path_too_long: "entry.datasheetArchive.statusPathTooLong",
  invalid_path: "entry.datasheetArchive.statusInvalidPath"
};

function datasheetArchiveStatusLabelKey(status: string): string {
  return (
    DATASHEET_ARCHIVE_STATUS_LABEL_KEYS[status] ??
    "entry.datasheetArchive.statusDownloadFailed"
  );
}

function isDatasheetArchiveFailure(status: string): boolean {
  return !["archived", "reused", "manual_kept"].includes(status);
}

function datasheetArchiveStatusVariant(
  status: string
): "secondary" | "outline" | "destructive" | "default" {
  if (status === "archived" || status === "reused") return "secondary";
  if (status === "manual_kept") return "outline";
  return "destructive";
}

export function CisEntryDialog({
  profile,
  classification,
  table,
  onOpenChange,
  onCommitted
}: CisEntryDialogProps) {
  const { t } = useTranslation("cis-db");

  const [allColumns, setAllColumns] = useState<CisColumnMeta[]>([]);
  const [tableCharset, setTableCharset] = useState("");
  const [columnsLoading, setColumnsLoading] = useState(true);
  const [columnsError, setColumnsError] = useState<string | null>(null);

  const [modelText, setModelText] = useState("");
  const [parseResponse, setParseResponse] = useState<CisParseModelsResponse | null>(null);
  const [parseError, setParseError] = useState<string | null>(null);
  const [generating, setGenerating] = useState(false);
  const [autofillRunning, setAutofillRunning] = useState(false);
  const [autofillProgress, setAutofillProgress] = useState<{
    completed: number;
    total: number;
  } | null>(null);
  const [autofillError, setAutofillError] = useState<string | null>(null);

  const [rows, setRows] = useState<EntryDraftRow[]>([]);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [codePrefix, setCodePrefix] = useState(classification.codePrefix);
  const [suggestWarnings, setSuggestWarnings] = useState<string[]>([]);
  const [suggestError, setSuggestError] = useState<string | null>(null);

  const [duplicateChecking, setDuplicateChecking] = useState(false);
  const [duplicateError, setDuplicateError] = useState<string | null>(null);

  const [preview, setPreview] = useState<CisEntriesPreviewResponse | null>(null);
  const [previewStale, setPreviewStale] = useState(false);
  const [previewing, setPreviewing] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const [committing, setCommitting] = useState(false);
  const [commitError, setCommitError] = useState<string | null>(null);
  const [commitResult, setCommitResult] = useState<CisEntriesCommitResponse | null>(null);

  const rowIdRef = useRef(0);
  const dupRequestRef = useRef(0);
  const autofillRunRef = useRef<string | null>(null);
  const rowsRef = useRef<EntryDraftRow[]>([]);

  useEffect(() => {
    rowsRef.current = rows;
  }, [rows]);

  useEffect(() => {
    let unlisten: (() => void) | null = null;
    try {
      unlisten = boomflowApi.onCisDbAutofillProgress((event) => {
        if (!event || !event.runId || event.runId !== autofillRunRef.current) return;
        setAutofillProgress({ completed: event.completed, total: event.total });
        setRows((prev) => {
          if (event.row.index < 0 || event.row.index >= prev.length) return prev;
          const updated = prev.map((row, index) =>
            index === event.row.index ? applyAutofillResult(row, event.row) : row
          );
          rowsRef.current = updated;
          return updated;
        });
      });
    } catch {
      // Browser/non-Tauri preview falls back to the final batch response.
    }
    return () => {
      autofillRunRef.current = null;
      if (unlisten) unlisten();
    };
  }, []);

  useEffect(() => {
    let cancelled = false;
    setColumnsLoading(true);
    setColumnsError(null);
    boomflowApi
      .cisDbListTableColumns({ profileId: profile.id, table })
      .then((response) => {
        if (cancelled) return;
        setAllColumns(response.columns);
        setTableCharset(response.charset);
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

  const writableColumns = useMemo(
    () => allColumns.filter(isEntryWritableColumn),
    [allColumns]
  );
  const columnByName = useMemo(() => {
    const map = new Map<string, CisColumnMeta>();
    for (const column of writableColumns) {
      map.set(column.name, column);
    }
    return map;
  }, [writableColumns]);

  const selectedRow = useMemo(
    () => rows.find((row) => row.key === selectedKey) ?? null,
    [rows, selectedKey]
  );
  const selectedIndex = useMemo(
    () => rows.findIndex((row) => row.key === selectedKey),
    [rows, selectedKey]
  );

  const activeCount = useMemo(() => rows.filter((row) => !row.skip).length, [rows]);
  const skippedCount = rows.length - activeCount;
  const errorEntries = useMemo(
    () =>
      rows.flatMap((row, index) =>
        row.skip
          ? []
          : row.errors.map((issue) => ({ rowNumber: index + 1, issue }))
      ),
    [rows]
  );

  const autofillStats = useMemo(() => {
    let matched = 0;
    let select = 0;
    let none = 0;
    let errors = 0;
    for (const row of rows) {
      const status = row.autofill?.status;
      if (status === "matched") matched += 1;
      else if (status === "needs_selection") select += 1;
      else if (status === "no_match") none += 1;
      else if (status === "error") errors += 1;
    }
    return {
      matched,
      select,
      none,
      errors,
      total: matched + select + none + errors
    };
  }, [rows]);

  const combinedWarnings = useMemo(() => {
    const messages = [
      ...suggestWarnings,
      ...(preview?.warnings.map((warning) => warning.message) ?? [])
    ];
    return Array.from(new Set(messages.filter(Boolean)));
  }, [suggestWarnings, preview]);

  const hasSpecToken =
    parseResponse?.tokens.some((token) => token.kind === "spec_description") ?? false;
  const exceedsLimit = Boolean(
    parseResponse &&
      (parseResponse.exceedsLimit || parseResponse.uniqueCount > ENTRY_BATCH_LIMIT)
  );

  const busy = generating || autofillRunning || previewing || committing;
  const readOnlyBlocked = profile.readOnly;
  const controlsDisabled = busy || Boolean(commitResult) || readOnlyBlocked;
  const closeDisabled = committing || previewing || generating || autofillRunning;
  const previewDisabled =
    rows.length === 0 ||
    exceedsLimit ||
    busy ||
    columnsLoading ||
    Boolean(columnsError) ||
    Boolean(commitResult) ||
    readOnlyBlocked;
  const commitEnabled =
    Boolean(
      parseResponse &&
        parseResponse.tokens.length > 0 &&
        !parseError &&
        preview &&
        preview.canCommit &&
        !previewStale
    ) &&
    activeCount > 0 &&
    errorEntries.length === 0 &&
    !exceedsLimit &&
    !busy &&
    !readOnlyBlocked &&
    !commitResult;

  const duplicateSignature = useMemo(
    () =>
      rows
        .map((row) =>
          [
            row.key,
            row.skip ? "1" : "0",
            fieldString(row, "原厂料号"),
            fieldString(row, "厂家"),
            fieldString(row, "物料编码"),
            fieldString(row, "Schematic_Part")
          ].join("\u001f")
        )
        .join("\u001e"),
    [rows]
  );

  useEffect(() => {
    if (
      commitResult ||
      readOnlyBlocked ||
      rows.length === 0 ||
      writableColumns.length === 0
    ) {
      dupRequestRef.current += 1;
      setDuplicateChecking(false);
      return;
    }
    const requestId = ++dupRequestRef.current;
    setDuplicateChecking(true);
    setDuplicateError(null);
    const timer = window.setTimeout(() => {
      if (requestId !== dupRequestRef.current) return;
      const snapshot = rowsRef.current;
      if (snapshot.length === 0) {
        setDuplicateChecking(false);
        return;
      }
      const payloadRows = toPayloadRows(snapshot, writableColumns);
      boomflowApi
        .cisDbCheckDuplicates({
          profileId: profile.id,
          table,
          rows: payloadRows
        })
        .then((response) => {
          if (requestId !== dupRequestRef.current) return;
          const byKey = new Map<string, CisEntryDuplicateInfo>();
          for (const item of response.rows) {
            const key = item.clientId ?? snapshot[item.index]?.key;
            if (key) byKey.set(key, item.duplicates);
          }
          const autoSkipKeys = new Set<string>();
          let autoSkipStateChanged = false;
          for (const row of snapshot) {
            const duplicates = byKey.get(row.key);
            if (!duplicates) continue;
            const suggested =
              duplicates.mpnMatches.length > 0 || duplicates.pairMatches.length > 0;
            if (suggested && !row.skip && !row.skipUserOverride) {
              autoSkipKeys.add(row.key);
              autoSkipStateChanged = true;
            } else if (!suggested && row.autoSkipped && !row.skipUserOverride) {
              autoSkipStateChanged = true;
            }
          }
          setRows((prev) =>
            prev.map((row) => {
              const duplicates = byKey.get(row.key);
              if (!duplicates) return row;
              const suggested =
                duplicates.mpnMatches.length > 0 || duplicates.pairMatches.length > 0;
              let next: EntryDraftRow = {
                ...row,
                duplicates,
                suggestedSkip: suggested
              };
              const shouldAutoSkip =
                suggested && !row.skip && !row.skipUserOverride;
              const shouldUnskip =
                !suggested && row.autoSkipped && !row.skipUserOverride;
              if (shouldAutoSkip) {
                next = {
                  ...next,
                  skip: true,
                  autoSkipped: true,
                  errors: [],
                  materialCodeAuto: false,
                  fields: row.materialCodeAuto
                    ? { ...row.fields, 物料编码: "" }
                    : row.fields,
                  fieldSources: row.materialCodeAuto
                    ? removeFieldSource(row.fieldSources, "物料编码")
                    : row.fieldSources
                };
              } else if (shouldUnskip) {
                next = {
                  ...next,
                  skip: false,
                  autoSkipped: false
                };
              } else if (autoSkipKeys.size > 0 && row.materialCodeAuto) {
                next = {
                  ...next,
                  materialCodeAuto: false,
                  fields: { ...row.fields, 物料编码: "" },
                  fieldSources: removeFieldSource(row.fieldSources, "物料编码")
                };
              }
              return next;
            })
          );
          if (autoSkipStateChanged || autoSkipKeys.size > 0) {
            setPreviewStale(true);
          }
        })
        .catch((error) => {
          if (requestId !== dupRequestRef.current) return;
          setDuplicateError(
            formatResolvedError(resolveError(error, "CIS_DB_DUP_CHECK_FAILED"))
          );
        })
        .finally(() => {
          if (requestId === dupRequestRef.current) {
            setDuplicateChecking(false);
          }
        });
    }, 500);
    return () => {
      window.clearTimeout(timer);
      dupRequestRef.current += 1;
    };
  }, [
    duplicateSignature,
    profile.id,
    readOnlyBlocked,
    table,
    writableColumns,
    commitResult
  ]);

  const updateRowField = (key: string, columnName: string, value: string | null) => {
    setSelectedKey(key);
    const duplicateKeyChanged = DUPLICATE_KEY_FIELDS.has(columnName);
    setRows((prev) =>
      prev.map((row) => {
        const clearSchematicAuto =
          row.schematicAuto &&
          (columnName === "原厂料号" || columnName === "Part_Type");
        if (row.key !== key) {
          if (columnName === "物料编码" && row.materialCodeAuto) {
            return {
              ...row,
              fields: { ...row.fields, 物料编码: "" },
              fieldSources: removeFieldSource(row.fieldSources, "物料编码"),
              materialCodeAuto: false,
              errors: [],
              warnings: [],
              duplicates: emptyDuplicates(),
              suggestedSkip: false
            };
          }
          return row;
        }
        const fields = { ...row.fields, [columnName]: value };
        const fieldSources = { ...row.fieldSources };
        const blank = value === null || value.trim() === "";
        if (blank) {
          delete fieldSources[columnName];
        } else {
          fieldSources[columnName] = manualFieldSource(columnName);
        }
        if (clearSchematicAuto) {
          fields["Schematic_Part"] = "";
          delete fieldSources["Schematic_Part"];
        }
        const clearedFields = blank
          ? Array.from(new Set([...row.clearedFields, columnName]))
          : row.clearedFields.filter((field) => field !== columnName);
        const unskipAutoRow =
          duplicateKeyChanged && row.autoSkipped && !row.skipUserOverride;
        return {
          ...row,
          fields,
          fieldSources,
          clearedFields,
          skip: unskipAutoRow ? false : row.skip,
          autoSkipped: unskipAutoRow ? false : row.autoSkipped,
          materialCodeAuto:
            columnName === "物料编码" ? false : row.materialCodeAuto,
          schematicAuto:
            columnName === "Schematic_Part" || clearSchematicAuto
              ? false
              : row.schematicAuto,
          errors: [],
          warnings: [],
          duplicates: duplicateKeyChanged ? emptyDuplicates() : row.duplicates,
          suggestedSkip: duplicateKeyChanged ? false : row.suggestedSkip,
          datasheetPlan: null
        };
      })
    );
    if (preview) setPreviewStale(true);
  };

  const handleToggleSkip = (key: string, skip: boolean) => {
    setSelectedKey(key);
    setRows((prev) =>
      prev.map((row) => {
        const next: EntryDraftRow = {
          ...row,
          errors: [],
          warnings: [],
          duplicates: emptyDuplicates(),
          suggestedSkip: false
        };
        if (row.materialCodeAuto) {
          next.fields = { ...row.fields, 物料编码: "" };
          next.fieldSources = removeFieldSource(row.fieldSources, "物料编码");
          next.materialCodeAuto = false;
        }
        if (row.key === key) {
          next.skip = skip;
          next.skipUserOverride = true;
          next.autoSkipped = false;
          next.datasheetPlan = null;
        }
        return next;
      })
    );
    if (preview) setPreviewStale(true);
  };

  const handleRemoveRow = (key: string) => {
    const snapshot = rows;
    const removedIndex = snapshot.findIndex((row) => row.key === key);
    if (removedIndex < 0) return;
    const remaining = snapshot.filter((row) => row.key !== key);
    const updated = remaining.map((row) =>
      row.materialCodeAuto
        ? {
            ...row,
            materialCodeAuto: false,
            fields: { ...row.fields, 物料编码: "" },
            fieldSources: removeFieldSource(row.fieldSources, "物料编码")
          }
        : row
    );
    setRows(updated);
    if (selectedKey === key) {
      const nextSelected = remaining[Math.min(removedIndex, remaining.length - 1)];
      setSelectedKey(nextSelected?.key ?? null);
    }
    setPreview(null);
    setPreviewStale(false);
    setPreviewError(null);
    setCommitError(null);
  };

  const invalidateGeneratedBatch = () => {
    dupRequestRef.current += 1;
    setDuplicateChecking(false);
    setDuplicateError(null);
    setRows([]);
    rowsRef.current = [];
    setSelectedKey(null);
    setCodePrefix(classification.codePrefix);
    setSuggestWarnings([]);
    setSuggestError(null);
    setAutofillRunning(false);
    setAutofillError(null);
    setPreview(null);
    setPreviewStale(false);
    setPreviewError(null);
    setCommitError(null);
  };

  const handleParseAndGenerate = async () => {
    if (generating || autofillRunning || previewing || committing) return;
    const trimmed = modelText.trim();
    if (!trimmed) {
      setParseResponse(null);
      setParseError(t("entry.noTokens"));
      invalidateGeneratedBatch();
      return;
    }
    if (writableColumns.length === 0) return;

    setGenerating(true);
    setParseResponse(null);
    setParseError(null);
    invalidateGeneratedBatch();
    try {
      const parsed = await boomflowApi.cisDbParseModelInput({ text: modelText });
      setParseResponse(parsed);
      if (parsed.tokens.length === 0) {
        setParseError(t("entry.noTokens"));
        return;
      }
      if (parsed.exceedsLimit || parsed.tokens.length > ENTRY_BATCH_LIMIT) {
        return;
      }

      setCommitResult(null);
      setCodePrefix(classification.codePrefix);

      let nextRows: EntryDraftRow[] = parsed.tokens.map((token) => {
        const fields = entryCreateBaseFields(writableColumns);
        if ("物料编码" in fields) {
          fields["物料编码"] = "";
        }
        if ("Schematic_Part" in fields) {
          fields["Schematic_Part"] = "";
        }
        const fieldSources: Record<string, CisAutofillFieldSource> = {};
        if (token.kind === "mpn" && "原厂料号" in fields) {
          assignFieldIfPresent(fields, "原厂料号", token.raw);
          fieldSources["原厂料号"] = inputFieldSource("原厂料号");
        } else if (token.kind === "lcsc_code" && "立创料号" in fields) {
          assignFieldIfPresent(fields, "立创料号", token.raw);
          fieldSources["立创料号"] = inputFieldSource("立创料号");
        }
        rowIdRef.current += 1;
        return {
          key: `entry-row-${rowIdRef.current}`,
          sourceToken: token.raw,
          sourceKind: token.kind,
          fields,
          fieldSources,
          clearedFields: [],
          skip: false,
          skipUserOverride: false,
          autoSkipped: false,
          materialCodeAuto: false,
          schematicAuto: false,
          autofill: null,
          selectedCandidateId: null,
          errors: [],
          warnings: [],
          duplicates: emptyDuplicates(),
          suggestedSkip: false,
          datasheetPlan: null
        };
      });

      try {
        const suggestion: CisSuggestMaterialCodesResponse =
          await boomflowApi.cisDbSuggestMaterialCodes({
            profileId: profile.id,
            table,
            classificationId: classification.id,
            count: nextRows.length
          });
        setCodePrefix(suggestion.codePrefix || classification.codePrefix);
        setSuggestWarnings(suggestion.warnings);
        nextRows = nextRows.map((row, index) => {
          const fields = { ...row.fields };
          const fieldSources = { ...row.fieldSources };
          let materialCodeAuto = false;
          let schematicAuto = false;
          if ("物料编码" in fields) {
            const code = suggestion.codes[index] ?? null;
            if (code) {
              fields["物料编码"] = code;
              materialCodeAuto = true;
              fieldSources["物料编码"] = internalFieldSource(
                "物料编码",
                "物料编码规则"
              );
            }
          }
          if ("Part_Type" in fields && suggestion.partTypeDefault) {
            const current = fields["Part_Type"];
            if (current === null || current.trim() === "" || isEntryPlaceholderValue(current)) {
              fields["Part_Type"] = suggestion.partTypeDefault;
              fieldSources["Part_Type"] = internalFieldSource(
                "Part_Type",
                "物料编码分类默认"
              );
            }
          }
          if ("Schematic_Part" in fields && suggestion.schematicPrefix) {
            const mpnRaw =
              typeof fields["原厂料号"] === "string" ? fields["原厂料号"].trim() : "";
            const mpn =
              mpnRaw && !isEntryPlaceholderValue(mpnRaw) && mpnRaw.toUpperCase() !== "NULL"
                ? mpnRaw
                : "";
            const currentSchematic = fields["Schematic_Part"];
            const blank =
              currentSchematic === null || currentSchematic.trim() === "";
            if (mpn && blank) {
              fields["Schematic_Part"] = `${suggestion.schematicPrefix}\\${mpn}`;
              schematicAuto = true;
              fieldSources["Schematic_Part"] = internalFieldSource(
                "Schematic_Part",
                "库路径前缀"
              );
            }
          }
          return {
            ...row,
            fields,
            fieldSources,
            materialCodeAuto,
            schematicAuto
          };
        });
      } catch (error) {
        setSuggestError(
          formatResolvedError(resolveError(error, "CIS_DB_SUGGEST_FAILED"))
        );
      }

      setRows(nextRows);
      rowsRef.current = nextRows;
      setSelectedKey(nextRows[0]?.key ?? null);
      const runId = `autofill-${Date.now()}-${Math.random().toString(36).slice(2)}`;
      autofillRunRef.current = runId;
      setAutofillRunning(true);
      setAutofillProgress({ completed: 0, total: parsed.tokens.length });
      setAutofillError(null);
      try {
        const footprintConfig = readFootprintHubConfig();
        const autofill = await boomflowApi.cisDbAutofillBatch({
          profileId: profile.id,
          table,
          classificationId: classification.id,
          queries: parsed.tokens.map((token) => token.raw),
          footprintConfig,
          runId
        });
        if (autofillRunRef.current !== runId) return;
        setRows((prev) => {
          const updated = applyAutofillResults(prev, autofill);
          rowsRef.current = updated;
          return updated;
        });
      } catch (error) {
        if (autofillRunRef.current !== runId) return;
        setAutofillError(
          formatResolvedError(resolveError(error, "CIS_DB_AUTOFILL_FAILED"))
        );
      } finally {
        if (autofillRunRef.current === runId) {
          setAutofillRunning(false);
          setAutofillProgress(null);
          autofillRunRef.current = null;
        }
      }
    } catch (error) {
      setParseResponse(null);
      setParseError(
        formatResolvedError(resolveError(error, "CIS_DB_PARSE_FAILED"))
      );
    } finally {
      setGenerating(false);
    }
  };

  const applyPreviewResponse = (
    response: CisEntriesPreviewResponse,
    snapshot: EntryDraftRow[]
  ): { updated: EntryDraftRow[]; autoSkipped: boolean; autoStateChanged: boolean } => {
    const resultByKey = new Map<string, CisEntryRowResult>();
    for (const item of response.rowResults) {
      const key = item.clientId ?? snapshot[item.index]?.key;
      if (key) resultByKey.set(key, item);
    }
    let autoSkipped = false;
    let autoStateChanged = false;
    const merged = snapshot.map((row) => {
      const result = resultByKey.get(row.key);
      if (!result) return row;
      const fields = { ...row.fields, ...result.fields };
      const fieldSources = { ...row.fieldSources };
      if (result.materialCodeSuggested && "物料编码" in fields) {
        fieldSources["物料编码"] = internalFieldSource(
          "物料编码",
          "物料编码规则"
        );
      }
      if (result.schematicPartSuggested && "Schematic_Part" in fields) {
        fieldSources["Schematic_Part"] = internalFieldSource(
          "Schematic_Part",
          "库路径前缀"
        );
      }
      let next: EntryDraftRow = {
        ...row,
        fields,
        fieldSources,
        clearedFields: result.schematicPartSuggested
          ? row.clearedFields.filter((field) => field !== "Schematic_Part")
          : row.clearedFields,
        errors: result.errors,
        warnings: result.warnings,
        duplicates: result.duplicates,
        suggestedSkip: result.suggestedSkip,
        materialCodeAuto: result.materialCodeSuggested
          ? true
          : row.materialCodeAuto,
        schematicAuto: result.schematicPartSuggested
          ? true
          : row.schematicAuto,
        datasheetPlan: result.datasheetPlan ?? null
      };
      if (result.suggestedSkip && !row.skip && !row.skipUserOverride) {
        next = {
          ...next,
          skip: true,
          autoSkipped: true,
          errors: []
        };
        autoSkipped = true;
        autoStateChanged = true;
      } else if (!result.suggestedSkip && row.autoSkipped && !row.skipUserOverride) {
        next = {
          ...next,
          skip: false,
          autoSkipped: false
        };
        autoStateChanged = true;
      }
      return next;
    });
    const updated =
      autoSkipped || autoStateChanged
        ? merged.map((row) =>
            row.materialCodeAuto
              ? {
                  ...row,
                  materialCodeAuto: false,
                  fields: { ...row.fields, 物料编码: "" },
                  fieldSources: removeFieldSource(row.fieldSources, "物料编码")
                }
              : row
          )
        : merged;
    return { updated, autoSkipped, autoStateChanged };
  };

  const handlePreview = async () => {
    if (previewing || committing || generating || autofillRunning || commitResult) return;
    if (readOnlyBlocked) {
      setPreviewError(t("entry.readOnlyBlocked"));
      return;
    }
    if (rows.length === 0) return;
    const snapshot = rows;
    setPreviewing(true);
    setPreviewError(null);
    setCommitError(null);
    dupRequestRef.current += 1;
    setDuplicateChecking(false);
    try {
      const response = await boomflowApi.cisDbPreviewEntries({
        profileId: profile.id,
        table,
        classificationId: classification.id,
        rows: toPayloadRows(snapshot, writableColumns)
      });
      const { updated, autoSkipped, autoStateChanged } = applyPreviewResponse(
        response,
        snapshot
      );
      setRows(updated);
      rowsRef.current = updated;
      setPreview(response);
      setPreviewStale(autoStateChanged);
      if (autoSkipped) {
        toast.info(t("entry.toast.autoSkipped"));
      }
    } catch (error) {
      setPreview(null);
      setPreviewStale(false);
      setPreviewError(
        formatResolvedError(resolveError(error, "CIS_DB_PREVIEW_FAILED"))
      );
    } finally {
      setPreviewing(false);
    }
  };

  const handleCommit = async () => {
    if (committing || previewing || generating || autofillRunning || commitResult) return;
    if (readOnlyBlocked) {
      setCommitError(t("entry.readOnlyBlocked"));
      return;
    }
    if (!preview || previewStale || !preview.canCommit) return;
    if (
      !parseResponse ||
      parseResponse.tokens.length === 0 ||
      parseError ||
      exceedsLimit
    ) {
      return;
    }
    const snapshot = rows;
    if (snapshot.some((row) => !row.skip && row.errors.length > 0)) return;
    setCommitting(true);
    setCommitError(null);
    dupRequestRef.current += 1;
    setDuplicateChecking(false);
    try {
      const result = await boomflowApi.cisDbCommitEntries({
        profileId: profile.id,
        table,
        classificationId: classification.id,
        rows: toPayloadRows(snapshot, writableColumns)
      });
      setCommitResult(result);
      setPreviewStale(false);
      onCommitted();
      toast.success(t("entry.toast.commitSuccess", { count: result.insertedCount }));
    } catch (error) {
      setCommitError(
        formatResolvedError(resolveError(error, "CIS_DB_COMMIT_FAILED"))
      );
      setPreviewStale(true);
      toast.error(t("entry.toast.commitFailed"));
    } finally {
      setCommitting(false);
    }
  };

  const resetForNextBatch = () => {
    invalidateGeneratedBatch();
    setModelText("");
    setParseResponse(null);
    setParseError(null);
    setGenerating(false);
    setAutofillRunning(false);
    setAutofillError(null);
    setPreviewing(false);
    setCommitResult(null);
    setCommitting(false);
  };

  const handleSelectCandidate = (key: string, candidateId: string) => {
    if (!candidateId || controlsDisabled) return;
    setSelectedKey(key);
    setRows((prev) =>
      prev.map((row) => {
        if (row.key !== key) return row;
        const candidate = row.autofill?.candidates.find(
          (item) => item.candidateId === candidateId
        );
        if (!candidate) return row;
        return mergeCandidateIntoRow(row, candidate);
      })
    );
    if (preview) setPreviewStale(true);
  };

  const handleAdoptFootprintCandidate = (
    rowKey: string,
    candidateName: string,
    evidence: string | null
  ) => {
    if (controlsDisabled) return;
    setSelectedKey(rowKey);
    setRows((prev) =>
      prev.map((row) => {
        if (row.key !== rowKey) return row;
        const columnName = Object.keys(row.fields).find(
          (name) => name.toLowerCase() === "pcb_footprint"
        );
        if (!columnName) return row;
        return {
          ...row,
          fields: { ...row.fields, [columnName]: candidateName },
          fieldSources: {
            ...row.fieldSources,
            [columnName]: {
              field: columnName,
              origin: "local",
              basis: "I",
              label: t("entry.autofill.localReuseLabel"),
              evidence,
              requiresDatasheetConfirmation: false
            }
          },
          clearedFields: row.clearedFields.filter((field) => field !== columnName),
          errors: row.errors.filter(
            (issue) =>
              issue.column !== columnName &&
              !issue.code.startsWith("CIS_AUTOFILL_FOOTPRINT_")
          ),
          warnings: row.warnings.filter(
            (issue) => !issue.code.startsWith("CIS_AUTOFILL_FOOTPRINT_")
          ),
          datasheetPlan: null
        };
      })
    );
    if (preview) setPreviewStale(true);
  };

  const handleRequestClose = (nextOpen: boolean) => {
    if (!nextOpen && closeDisabled) return;
    onOpenChange(nextOpen);
  };

  const renderInlineField = (
    row: EntryDraftRow,
    rowIndex: number,
    columnName: string,
    placeholder?: string
  ) => {
    const column = columnByName.get(columnName);
    if (!column) {
      return <span className="text-xs text-muted-foreground">{t("browseNull")}</span>;
    }
    const value = row.fields[columnName] ?? null;
    const columnErrors = row.errors.filter((issue) => issue.column === columnName);
    return (
      <div className={INLINE_FIELD_WIDTHS[columnName] ?? "w-36"}>
        <EntryValueControl
          column={column}
          value={value}
          onChange={(next) => updateRowField(row.key, columnName, next)}
          disabled={controlsDisabled}
          ariaLabel={`${t("entry.rowNumber", { index: rowIndex + 1 })} ${columnName}`}
          ariaInvalid={columnErrors.length > 0 || isEntryPlaceholderValue(value)}
          placeholder={placeholder}
        />
      </div>
    );
  };

  const renderMatchGroup = (labelKey: string, matches: CisExistingMatch[]) => {
    if (matches.length === 0) return null;
    return (
      <div className="flex flex-col gap-1.5">
        <span className="text-xs font-medium">{t(labelKey)}</span>
        <ItemGroup className="gap-1.5">
          {matches.map((match, index) => (
            <Item key={`${match.id}-${index}`} variant="muted" size="sm">
              <ItemContent className="min-w-0">
                <ItemTitle className="flex flex-wrap gap-x-3 gap-y-1 font-mono text-xs">
                  <span>{t("entry.existingId", { id: match.id })}</span>
                  <span>
                    {t("entry.existingCode", { code: match.materialCode ?? "-" })}
                  </span>
                  <span>{t("entry.existingMpn", { mpn: match.mpn ?? "-" })}</span>
                  <span>
                    {t("entry.existingManufacturer", {
                      manufacturer: match.manufacturer ?? "-"
                    })}
                  </span>
                  {match.schematicPart ? (
                    <span>
                      {t("entry.existingSchematic", {
                        schematic: match.schematicPart
                      })}
                    </span>
                  ) : null}
                </ItemTitle>
              </ItemContent>
            </Item>
          ))}
        </ItemGroup>
      </div>
    );
  };

  const detailWarnings = selectedRow
    ? selectedRow.warnings.filter(
        (warning) => warning.code !== "CIS_DB_PLACEHOLDER_VALUE"
      )
    : [];

  const selectedCandidate = useMemo(() => {
    if (!selectedRow?.selectedCandidateId || !selectedRow.autofill) return null;
    return (
      selectedRow.autofill.candidates.find(
        (candidate) => candidate.candidateId === selectedRow.selectedCandidateId
      ) ?? null
    );
  }, [selectedRow]);

  const datasheetSuggestion =
    selectedCandidate?.datasheetSuggestion ??
    selectedRow?.autofill?.datasheetSuggestion ??
    null;

  const selectedFootprintMatch: CisFootprintMatch | null =
    selectedCandidate?.footprintMatch ?? null;
  const selectedFootprintColumn = selectedRow
    ? Object.keys(selectedRow.fields).find(
        (name) => name.toLowerCase() === "pcb_footprint"
      ) ?? null
    : null;
  const currentFootprintValue =
    selectedRow && selectedFootprintColumn
      ? selectedRow.fields[selectedFootprintColumn] ?? ""
      : "";
  const currentFootprintOrigin =
    selectedRow && selectedFootprintColumn
      ? selectedRow.fieldSources[selectedFootprintColumn]?.origin ?? null
      : null;
  const visibleDatasheetPlan =
    selectedRow?.datasheetPlan && !previewStale ? selectedRow.datasheetPlan : null;

  const fieldSourceEntries = useMemo(() => {
    if (!selectedRow) return [];
    return Object.entries(selectedRow.fieldSources).filter(
      ([fieldName, source]) =>
        source &&
        source.origin !== "manual" &&
        source.origin !== "input" &&
        Boolean(selectedRow.fields[fieldName])
    );
  }, [selectedRow]);

  const renderAutofillStatusBadge = (row: EntryDraftRow): ReactNode => {
    if (autofillRunning && !row.autofill) {
      return (
        <Badge variant="outline">
          <IconPlaceholder
            lucide="Loader2"
            hugeicons="Loading03Icon"
            remixicon="RiLoader4Line"
            className="animate-spin"
          />
          {t("entry.autofill.statusQuerying")}
        </Badge>
      );
    }
    if (!row.autofill) return null;
    return (
      <Badge variant={autofillStatusVariant(row.autofill.status)}>
        {t(autofillStatusLabelKey(row.autofill.status))}
      </Badge>
    );
  };

  const renderFieldBadges = (
    row: EntryDraftRow,
    columnName: string
  ): ReactNode => {
    const badges: ReactNode[] = [];
    if (columnName === "物料编码" && row.materialCodeAuto) {
      badges.push(
        <Badge key="auto-code" variant="secondary">
          {t("entry.autoCodeBadge")}
        </Badge>
      );
    }
    if (columnName === "Schematic_Part" && row.schematicAuto) {
      badges.push(
        <Badge key="auto-schematic" variant="secondary">
          {t("entry.autoSchematicBadge")}
        </Badge>
      );
    }
    const source = row.fieldSources[columnName];
    if (source) {
      badges.push(
        <Badge
          key="source"
          variant="outline"
          title={source.evidence ?? formatSourceLabel(source, t)}
        >
          {formatSourceLabel(source, t)}
        </Badge>
      );
      if (source.requiresDatasheetConfirmation) {
        badges.push(
          <Badge key="pending-datasheet" variant="outline">
            {t("entry.autofill.pendingDatasheet")}
          </Badge>
        );
      }
    }
    return badges.length > 0 ? <>{badges}</> : null;
  };

  return (
    <Dialog open onOpenChange={handleRequestClose}>
      <DialogContent className="flex max-h-[90vh] flex-col sm:max-w-6xl">
        <DialogHeader className="shrink-0">
          <DialogTitle className="flex flex-wrap items-center gap-2">
            <IconPlaceholder
              lucide="Plus"
              hugeicons="PlusSignIcon"
              remixicon="RiAddLine"
            />
            {t("entry.title", { table })}
            <Badge variant="secondary">{t("entry.writableHint")}</Badge>
          </DialogTitle>
          <DialogDescription>{t("entry.description")}</DialogDescription>
        </DialogHeader>

        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block p-1">
          <FieldGroup className="gap-4">
            {readOnlyBlocked ? (
              <Alert variant="destructive">
                <AlertTitle>{t("entry.readOnlyTitle")}</AlertTitle>
                <AlertDescription>{t("entry.readOnlyBlocked")}</AlertDescription>
              </Alert>
            ) : null}

            <div className="flex flex-col gap-1.5">
              <div className="flex flex-wrap items-center gap-1.5">
                <Badge variant="outline">
                  {t("entry.classificationBadge", {
                    category: `${classification.majorCategory} / ${classification.minorCategory}`,
                    material: classification.materialName
                  })}
                </Badge>
                <Badge variant="secondary">
                  {t("entry.prefixBadge", { prefix: codePrefix || classification.codePrefix })}
                </Badge>
                <Badge variant="outline">
                  {t("entry.charsetBadge", {
                    table,
                    charset: (preview?.charset || tableCharset || "?").toUpperCase()
                  })}
                </Badge>
              </div>
              <p className="break-words text-xs text-muted-foreground">
                {t("entry.nasLabel", {
                  path: classification.nasDir || t("classificationNoNas")
                })}
              </p>
            </div>

            {commitResult ? (
              <Alert>
                <AlertTitle>{t("entry.commitSuccessTitle")}</AlertTitle>
                <AlertDescription className="flex flex-col gap-1.5">
                  <span>
                    {t("entry.commitSuccessDescription", {
                      inserted: commitResult.insertedCount,
                      skipped: commitResult.skippedCount
                    })}
                  </span>
                  <div className="flex flex-wrap gap-1.5">
                    {commitResult.inserted.map((item) => (
                      <Badge key={item.clientId ?? item.index} variant="secondary">
                        {t("entry.commitInsertedRow", {
                          index: item.index + 1,
                          id: item.id ?? "-"
                        })}
                      </Badge>
                    ))}
                  </div>
                  {commitResult.datasheetResults.length > 0 ? (
                    <div className="flex flex-col gap-1.5">
                      <span className="text-xs font-medium">
                        {t("entry.datasheetArchive.title")}
                      </span>
                      <ItemGroup className="gap-1.5">
                        {commitResult.datasheetResults.map((item) => (
                          <Item
                            key={item.clientId ?? `datasheet-${item.index}`}
                            variant="muted"
                            size="sm"
                          >
                            <ItemContent className="min-w-0">
                              <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 text-xs">
                                <span>
                                  {t("entry.rowNumber", { index: item.index + 1 })}
                                </span>
                                <Badge
                                  variant={datasheetArchiveStatusVariant(item.status)}
                                >
                                  {t(datasheetArchiveStatusLabelKey(item.status))}
                                </Badge>
                                {isDatasheetArchiveFailure(item.status) ? (
                                  <Badge variant="destructive">
                                    {t("entry.datasheetArchive.manualNeeded")}
                                  </Badge>
                                ) : null}
                              </ItemTitle>
                              <ItemDescription className="line-clamp-none break-words text-xs">
                                {item.message}
                              </ItemDescription>
                              {item.fieldValue ? (
                                <code className="break-all font-mono text-xs">
                                  {item.fieldValue}
                                </code>
                              ) : null}
                              {item.detail ? (
                                <span className="break-all text-xs text-muted-foreground">
                                  {item.detail}
                                </span>
                              ) : null}
                            </ItemContent>
                          </Item>
                        ))}
                      </ItemGroup>
                    </div>
                  ) : null}
                </AlertDescription>
              </Alert>
            ) : null}

            {columnsLoading ? (
              <div className="flex items-center gap-2 text-sm text-muted-foreground">
                <IconPlaceholder
                  lucide="Loader2"
                  hugeicons="Loading03Icon"
                  remixicon="RiLoader4Line"
                  className="animate-spin"
                />
                {t("entry.columnsLoading")}
              </div>
            ) : null}

            {columnsError ? (
              <Alert variant="destructive">
                <AlertTitle>{t("entry.columnsErrorTitle")}</AlertTitle>
                <AlertDescription className="break-words text-xs">
                  {columnsError}
                </AlertDescription>
              </Alert>
            ) : null}

            {combinedWarnings.length > 0 ? (
              <Alert>
                <AlertTitle>{t("entry.classificationWarningTitle")}</AlertTitle>
                <AlertDescription>
                  <ul className="list-disc space-y-1 pl-4 text-xs">
                    {combinedWarnings.map((message) => (
                      <li key={message} className="break-words">
                        {message}
                      </li>
                    ))}
                  </ul>
                </AlertDescription>
              </Alert>
            ) : null}

            {suggestError ? (
              <Alert variant="destructive">
                <AlertTitle>{t("entry.suggestErrorTitle")}</AlertTitle>
                <AlertDescription className="break-words text-xs">
                  {suggestError}
                </AlertDescription>
              </Alert>
            ) : null}

            <FieldSet className="gap-3">
              <FieldLegend variant="legend">{t("entry.pasteTitle")}</FieldLegend>
              <FieldDescription>{t("entry.pasteDescription")}</FieldDescription>
              <Textarea
                id="cis-entry-model-text"
                value={modelText}
                disabled={controlsDisabled || columnsLoading}
                aria-label={t("entry.pasteTitle")}
                placeholder={t("entry.pastePlaceholder")}
                className="min-h-28 font-mono text-xs"
                onChange={(event) => setModelText(event.target.value)}
              />
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  disabled={
                    busy ||
                    columnsLoading ||
                    Boolean(columnsError) ||
                    Boolean(commitResult) ||
                    readOnlyBlocked ||
                    modelText.trim().length === 0
                  }
                  onClick={() => void handleParseAndGenerate()}
                >
                  {generating ? (
                    <IconPlaceholder
                      lucide="Loader2"
                      hugeicons="Loading03Icon"
                      remixicon="RiLoader4Line"
                      className="animate-spin"
                    />
                  ) : (
                    <IconPlaceholder
                      lucide="ClipboardPaste"
                      hugeicons="ClipboardIcon"
                      remixicon="RiClipboardLine"
                    />
                  )}
                  {generating ? t("entry.parsing") : t("entry.parseButton")}
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  disabled={busy || Boolean(commitResult)}
                  onClick={() => {
                    setModelText("");
                    setParseResponse(null);
                    setParseError(null);
                    invalidateGeneratedBatch();
                  }}
                >
                  <IconPlaceholder
                    lucide="Eraser"
                    hugeicons="EraserIcon"
                    remixicon="RiEraserLine"
                  />
                  {t("entry.clearPaste")}
                </Button>
              </div>

              {parseError ? (
                <Alert variant="destructive">
                  <AlertTitle>{t("entry.parseErrorTitle")}</AlertTitle>
                  <AlertDescription className="break-words text-xs">
                    {parseError}
                  </AlertDescription>
                </Alert>
              ) : null}

              {parseResponse ? (
                <div className="flex flex-col gap-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Badge variant="secondary">
                      {t("entry.parsedSummary", {
                        raw: parseResponse.tokenCount,
                        unique: parseResponse.uniqueCount,
                        duplicates: parseResponse.duplicateCount
                      })}
                    </Badge>
                    <Badge variant="outline">
                      {t("entry.maxRowsHint", { limit: ENTRY_BATCH_LIMIT })}
                    </Badge>
                  </div>
                  {exceedsLimit ? (
                    <Alert variant="destructive">
                      <AlertTitle>{t("entry.exceedsLimitTitle")}</AlertTitle>
                      <AlertDescription className="break-words text-xs">
                        {t("entry.exceedsLimitDescription", {
                          limit: ENTRY_BATCH_LIMIT,
                          count: parseResponse.uniqueCount
                        })}
                      </AlertDescription>
                    </Alert>
                  ) : null}
                  <div className={cn("border border-border", SHADCN_ITEM_RADIUS)}>
                    <ScrollArea
                      viewportClassName="max-h-32 [&>div]:!block p-1"
                    >
                      <div className="flex flex-wrap gap-1.5">
                        {parseResponse.tokens.map((token) => (
                          <Badge
                            key={`${token.index}-${token.raw}`}
                            variant={kindBadgeVariant(token.kind)}
                            title={kindHint(token.kind, t)}
                          >
                            {token.raw} · {kindLabel(token.kind, t)}
                          </Badge>
                        ))}
                      </div>
                    </ScrollArea>
                  </div>
                  {hasSpecToken ? (
                    <Alert>
                      <AlertTitle>{t("entry.specWarningTitle")}</AlertTitle>
                      <AlertDescription className="text-xs">
                        {t("entry.specWarning")}
                      </AlertDescription>
                    </Alert>
                  ) : null}
                </div>
              ) : null}
            </FieldSet>

            <FieldSet className="gap-3">
              <FieldLegend variant="legend">
                {t("entry.rowsTitle", { active: activeCount, skipped: skippedCount })}
              </FieldLegend>
              <div className="flex flex-wrap items-center gap-1.5">
                {autofillRunning ? (
                  <Badge variant="outline">
                    <IconPlaceholder
                      lucide="Loader2"
                      hugeicons="Loading03Icon"
                      remixicon="RiLoader4Line"
                      className="animate-spin"
                    />
                    {autofillProgress
                      ? t("entry.autofill.progress", {
                          completed: autofillProgress.completed,
                          total: autofillProgress.total
                        })
                      : t("entry.autofill.statusQuerying")}
                  </Badge>
                ) : null}
                {autofillStats.total > 0 ? (
                  <Badge variant={autofillStats.errors > 0 ? "destructive" : "secondary"}>
                    {autofillStats.errors > 0
                      ? t("entry.autofill.summaryWithErrors", {
                          matched: autofillStats.matched,
                          select: autofillStats.select,
                          none: autofillStats.none,
                          errors: autofillStats.errors
                        })
                      : t("entry.autofill.summary", {
                          matched: autofillStats.matched,
                          select: autofillStats.select,
                          none: autofillStats.none
                        })}
                  </Badge>
                ) : null}
                {duplicateChecking ? (
                  <Badge variant="outline">
                    <IconPlaceholder
                      lucide="Loader2"
                      hugeicons="Loading03Icon"
                      remixicon="RiLoader4Line"
                      className="animate-spin"
                    />
                    {t("entry.duplicateCheckLoading")}
                  </Badge>
                ) : null}
                {duplicateError ? (
                  <Badge variant="destructive">{t("entry.duplicateCheckErrorTitle")}</Badge>
                ) : null}
                {exceedsLimit ? (
                  <Badge variant="destructive">
                    {t("entry.overLimitBadge", { limit: ENTRY_BATCH_LIMIT })}
                  </Badge>
                ) : null}
              </div>

              {duplicateError ? (
                <Alert variant="destructive">
                  <AlertTitle>{t("entry.duplicateCheckErrorTitle")}</AlertTitle>
                  <AlertDescription className="break-words text-xs">
                    {duplicateError}
                  </AlertDescription>
                </Alert>
              ) : null}

              {autofillError ? (
                <Alert variant="destructive">
                  <AlertTitle>{t("entry.autofill.errorTitle")}</AlertTitle>
                  <AlertDescription className="break-words text-xs">
                    {autofillError}
                  </AlertDescription>
                </Alert>
              ) : null}

              {errorEntries.length > 0 ? (
                <Alert variant="destructive">
                  <AlertTitle>
                    {t("entry.errorsTitle", { count: errorEntries.length })}
                  </AlertTitle>
                  <AlertDescription>
                    <ul className="list-disc space-y-1 pl-4 text-xs">
                      {errorEntries.map((entry, index) => (
                        <li
                          key={`${entry.rowNumber}-${entry.issue.code}-${index}`}
                          className="break-words"
                        >
                          {t("entry.rowNumber", { index: entry.rowNumber })} ·{" "}
                          {entry.issue.message}
                        </li>
                      ))}
                    </ul>
                  </AlertDescription>
                </Alert>
              ) : null}

              {rows.length === 0 ? (
                <p className="text-sm text-muted-foreground">{t("entry.rowsEmpty")}</p>
              ) : (
                <div className={cn("min-w-0 border border-border", SHADCN_PANEL_RADIUS)}>
                  <ScrollArea orientation="both" viewportClassName="[&>div]:!block p-1">
                    <Table className="w-max min-w-full">
                      <TableHeader>
                        <TableRow>
                          <TableHead className="whitespace-nowrap">#</TableHead>
                          <TableHead className="whitespace-nowrap">
                            {t("entry.skipColumn")}
                          </TableHead>
                          {INLINE_FIELD_ORDER.map((columnName) => (
                            <TableHead key={columnName} className="whitespace-nowrap">
                              {columnName}
                            </TableHead>
                          ))}
                          <TableHead className="whitespace-nowrap">
                            {t("entry.statusColumn")}
                          </TableHead>
                          <TableHead className="whitespace-nowrap">
                            {t("entry.actionsColumn")}
                          </TableHead>
                        </TableRow>
                      </TableHeader>
                      <TableBody>
                        {rows.map((row, index) => {
                          const selected = row.key === selectedKey;
                          return (
                            <TableRow
                              key={row.key}
                              data-state={selected ? "selected" : undefined}
                              className={cn(selected && "bg-muted/50")}
                            >
                              <TableCell>
                                <Button
                                  type="button"
                                  variant={selected ? "secondary" : "outline"}
                                  size="icon"
                                  disabled={controlsDisabled}
                                  aria-label={t("entry.editRowAria", { index: index + 1 })}
                                  title={
                                    row.sourceToken
                                      ? `${t("entry.sourceLabel")}: ${row.sourceToken} (${kindLabel(
                                          row.sourceKind ?? "",
                                          t
                                        )})`
                                      : t("entry.editRowAria", { index: index + 1 })
                                  }
                                  onClick={() => setSelectedKey(row.key)}
                                >
                                  {index + 1}
                                </Button>
                              </TableCell>
                              <TableCell>
                                <Checkbox
                                  checked={row.skip}
                                  disabled={controlsDisabled}
                                  aria-label={t("entry.skipRow", { index: index + 1 })}
                                  onCheckedChange={(checked) =>
                                    handleToggleSkip(row.key, checked === true)
                                  }
                                />
                              </TableCell>
                              {INLINE_FIELD_ORDER.map((columnName) => (
                                <TableCell key={columnName} className="align-top">
                                  {renderInlineField(
                                    row,
                                    index,
                                    columnName,
                                    columnName === "物料编码"
                                      ? t("entry.autoCodePlaceholder")
                                      : undefined
                                  )}
                                </TableCell>
                              ))}
                              <TableCell className="align-top">
                                <div className="flex max-w-64 flex-wrap gap-1">
                                  {renderAutofillStatusBadge(row)}
                                  {row.sourceKind === "spec_description" ? (
                                    <Badge
                                      variant="outline"
                                      title={row.sourceToken ?? undefined}
                                    >
                                      {t("entry.kindSpec")}
                                    </Badge>
                                  ) : null}
                                  {row.skip ? (
                                    <Badge variant="outline">
                                      {row.suggestedSkip
                                        ? t("entry.existingSkippedBadge")
                                        : t("entry.skippedBadge")}
                                    </Badge>
                                  ) : null}
                                  {!row.skip && row.suggestedSkip ? (
                                    <Badge variant="secondary">
                                      {t("entry.overrideBadge")}
                                    </Badge>
                                  ) : null}
                                  {row.duplicates.pairMatches.length > 0 ? (
                                    <Badge variant="destructive">
                                      {t("entry.duplicatePair")}
                                    </Badge>
                                  ) : row.duplicates.mpnMatches.length > 0 ? (
                                    <Badge variant="secondary">
                                      {t("entry.duplicateMpn")}
                                    </Badge>
                                  ) : null}
                                  {row.duplicates.materialCodeMatches.length > 0 ? (
                                    <Badge variant="destructive">
                                      {t("entry.duplicateCode")}
                                    </Badge>
                                  ) : null}
                                  {row.duplicates.schematicPartMatches.length > 0 ? (
                                    <Badge variant="destructive">
                                      {t("entry.duplicateSchematic")}
                                    </Badge>
                                  ) : null}
                                  {row.duplicates.batchDuplicateFields.map((field) => (
                                    <Badge key={field} variant="destructive">
                                      {t(
                                        BATCH_DUPLICATE_LABEL_KEYS[field] ??
                                          "entry.duplicateBatch"
                                      )}
                                    </Badge>
                                  ))}
                                  {row.errors.length > 0 && !row.skip ? (
                                    <Badge variant="destructive">
                                      {t("entry.errorCount", { count: row.errors.length })}
                                    </Badge>
                                  ) : null}
                                  {row.warnings.length > 0 && !row.skip ? (
                                    <Badge variant="outline">
                                      {t("entry.warningCount", {
                                        count: row.warnings.length
                                      })}
                                    </Badge>
                                  ) : null}
                                </div>
                              </TableCell>
                              <TableCell className="align-top">
                                <div className="flex items-center gap-1">
                                  <Button
                                    type="button"
                                    variant="outline"
                                    size="icon"
                                    disabled={controlsDisabled}
                                    aria-label={t("entry.editRow", {
                                      index: index + 1
                                    })}
                                    title={t("entry.editRowTitle", {
                                      index: index + 1
                                    })}
                                    onClick={() => setSelectedKey(row.key)}
                                  >
                                    <IconPlaceholder
                                      lucide="Pencil"
                                      hugeicons="PencilEdit01Icon"
                                      remixicon="RiEditLine"
                                    />
                                  </Button>
                                  <Button
                                    type="button"
                                    variant="outline"
                                    size="icon"
                                    disabled={controlsDisabled}
                                    aria-label={t("entry.removeRow", {
                                      index: index + 1
                                    })}
                                    title={t("entry.removeRow", { index: index + 1 })}
                                    onClick={() => handleRemoveRow(row.key)}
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
                  </ScrollArea>
                </div>
              )}
            </FieldSet>

            {selectedRow ? (
              <FieldSet className="gap-3">
                <FieldLegend variant="legend">
                  {t("entry.detailTitle", { index: selectedIndex + 1 })}
                </FieldLegend>
                <div className="flex flex-wrap items-center gap-1.5">
                  {selectedRow.sourceToken ? (
                    <Badge variant="outline">
                      {t("entry.sourceBadge", {
                        raw: selectedRow.sourceToken,
                        kind: kindLabel(selectedRow.sourceKind ?? "", t)
                      })}
                    </Badge>
                  ) : null}
                  {selectedRow.skip ? (
                    <Badge variant="outline">{t("entry.skippedBadge")}</Badge>
                  ) : null}
                  {selectedRow.materialCodeAuto ? (
                    <Badge variant="secondary">{t("entry.autoCodeBadge")}</Badge>
                  ) : null}
                  {selectedRow.schematicAuto ? (
                    <Badge variant="secondary">{t("entry.autoSchematicBadge")}</Badge>
                  ) : null}
                  {renderAutofillStatusBadge(selectedRow)}
                </div>
                <FieldDescription>{t("entry.detailHint")}</FieldDescription>
                <Field orientation="horizontal">
                  <Switch
                    id="cis-entry-selected-skip"
                    checked={selectedRow.skip}
                    disabled={controlsDisabled}
                    onCheckedChange={(checked) =>
                      handleToggleSkip(selectedRow.key, checked)
                    }
                  />
                  <FieldContent>
                    <FieldTitle>{t("entry.skipFieldTitle")}</FieldTitle>
                    <FieldDescription>
                      {t("entry.skipFieldDescription")}
                    </FieldDescription>
                  </FieldContent>
                </Field>

                {selectedRow.autofill?.message ? (
                  <Alert
                    variant={
                      selectedRow.autofill.status === "error"
                        ? "destructive"
                        : "default"
                    }
                  >
                    <AlertTitle>
                      {t(autofillStatusLabelKey(selectedRow.autofill.status))}
                    </AlertTitle>
                    <AlertDescription className="break-words text-xs">
                      {selectedRow.autofill.message}
                    </AlertDescription>
                  </Alert>
                ) : null}

                {selectedRow.autofill &&
                selectedRow.autofill.candidates.length > 0 ? (
                  <div className="flex flex-col gap-2">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-sm font-medium">
                        {t("entry.autofill.candidateTitle", {
                          count: selectedRow.autofill.candidates.length
                        })}
                      </span>
                      {selectedRow.autofill.queriedAtUnix ? (
                        <Badge variant="outline">
                          {t("entry.autofill.queriedAt", {
                            time: formatUnixTime(selectedRow.autofill.queriedAtUnix)
                          })}
                        </Badge>
                      ) : null}
                    </div>
                    <p className="text-xs text-muted-foreground">
                      {t("entry.autofill.candidateHint")}
                    </p>
                    <RadioGroup
                      value={selectedRow.selectedCandidateId ?? undefined}
                      disabled={controlsDisabled}
                      onValueChange={(value) =>
                        handleSelectCandidate(selectedRow.key, value)
                      }
                      className="flex flex-col gap-2"
                    >
                      <ItemGroup className="gap-1.5">
                        {selectedRow.autofill.candidates.map(
                          (candidate, candidateIndex) => {
                            const selected =
                              selectedRow.selectedCandidateId ===
                              candidate.candidateId;
                            const radioId = `cis-autofill-${selectedRow.key}-${candidateIndex}`;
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
                                      aria-label={t(
                                        "entry.autofill.candidateSelectAria",
                                        {
                                          lcsc: candidate.lcscCode || "-",
                                          mpn: candidate.mpn || "-"
                                        }
                                      )}
                                    />
                                  </ItemMedia>
                                  <ItemContent className="min-w-0">
                                    <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 font-mono text-xs">
                                      <span>{candidate.lcscCode || "-"}</span>
                                      <span>{candidate.mpn || "-"}</span>
                                      {candidate.manufacturer ? (
                                        <span className="font-sans text-muted-foreground">
                                          {candidate.manufacturer}
                                        </span>
                                      ) : null}
                                      {selected ? (
                                        <Badge variant="secondary">
                                          {t("entry.autofill.candidateSelected")}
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
                                          ? t("entry.autofill.candidateExact")
                                          : t("entry.autofill.candidateNear")}
                                      </Badge>
                                    </ItemTitle>
                                    <ItemDescription className="line-clamp-none break-words text-xs">
                                      {[candidate.name, candidate.description]
                                        .filter(Boolean)
                                        .join(" · ") || "-"}
                                    </ItemDescription>
                                    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
                                      {candidate.packageName ? (
                                        <span>
                                          {t("entry.autofill.candidatePackage", {
                                            value: candidate.packageName
                                          })}
                                        </span>
                                      ) : null}
                                      {typeof candidate.price === "number" ? (
                                        <span>
                                          {t("entry.autofill.candidatePrice", {
                                            value: `¥${candidate.price}`
                                          })}
                                        </span>
                                      ) : null}
                                      {typeof candidate.stock === "number" ? (
                                        <span>
                                          {t("entry.autofill.candidateStock", {
                                            value: candidate.stock
                                          })}
                                        </span>
                                      ) : null}
                                      {candidate.installMethod ? (
                                        <span>
                                          {t("entry.autofill.candidateInstall", {
                                            value: candidate.installMethod
                                          })}
                                        </span>
                                      ) : null}
                                    </div>
                                    {candidate.warnings.length > 0 ? (
                                      <ul className="list-disc space-y-0.5 pl-4 text-xs text-destructive">
                                        {candidate.warnings.map(
                                          (warning, warningIndex) => (
                                            <li
                                              key={`${warning.code}-${warningIndex}`}
                                              className="break-words"
                                            >
                                              {warning.message}
                                            </li>
                                          )
                                        )}
                                      </ul>
                                    ) : null}
                                  </ItemContent>
                                </label>
                              </Item>
                            );
                          }
                        )}
                      </ItemGroup>
                    </RadioGroup>
                  </div>
                ) : null}

                {selectedFootprintMatch ? (
                  <div
                    className={cn(
                      "flex flex-col gap-2 border border-border p-3",
                      SHADCN_ITEM_RADIUS
                    )}
                  >
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-sm font-medium">
                        {t("entry.footprint.title")}
                      </span>
                      <Badge variant={footprintStatusVariant(selectedFootprintMatch.status)}>
                        {t(footprintStatusLabelKey(selectedFootprintMatch.status))}
                      </Badge>
                      {typeof selectedFootprintMatch.expectedPinCount === "number" ? (
                        <Badge variant="outline">
                          {t("entry.footprint.expectedPins", {
                            count: selectedFootprintMatch.expectedPinCount
                          })}
                        </Badge>
                      ) : null}
                    </div>
                    <p className="break-words text-xs text-muted-foreground">
                      {selectedFootprintMatch.message}
                    </p>
                    {selectedFootprintMatch.generatedName ? (
                      <span className="break-all text-xs text-muted-foreground">
                        {t("entry.footprint.generatedName", {
                          value: selectedFootprintMatch.generatedName
                        })}
                      </span>
                    ) : null}
                    {selectedFootprintMatch.candidates.length > 0 ? (
                      <ItemGroup className="gap-1.5">
                        {selectedFootprintMatch.candidates.map((item, index) => {
                          const isCurrent =
                            currentFootprintOrigin === "local" &&
                            currentFootprintValue === item.name;
                          const evidence = [item.draPath, item.psmPath]
                            .filter(Boolean)
                            .join(" | ");
                          return (
                            <Item
                              key={`${item.nameKey}-${index}`}
                              variant={isCurrent ? "outline" : "muted"}
                              size="sm"
                              className={cn(isCurrent && "ring-1 ring-primary")}
                            >
                              <ItemContent className="min-w-0">
                                <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 font-mono text-xs">
                                  <span>{item.name}</span>
                                  <Badge variant="outline">
                                    {item.matchKind === "exact"
                                      ? t("entry.footprint.matchExact")
                                      : t("entry.footprint.matchAlias")}
                                  </Badge>
                                  {item.geometryConfirmed ? (
                                    <Badge variant="secondary">
                                      {t("entry.footprint.geometryConfirmed")}
                                    </Badge>
                                  ) : null}
                                  {typeof item.pinCount === "number" ? (
                                    <span className="font-sans text-muted-foreground">
                                      {t("entry.footprint.pinCount", {
                                        count: item.pinCount
                                      })}
                                    </span>
                                  ) : null}
                                  {isCurrent ? (
                                    <Badge variant="secondary">
                                      {t("entry.footprint.adopted")}
                                    </Badge>
                                  ) : null}
                                </ItemTitle>
                                <ItemDescription className="line-clamp-none break-all text-xs">
                                  {evidence || "-"}
                                </ItemDescription>
                              </ItemContent>
                              {selectedFootprintMatch.status ===
                              "needs_confirmation" ? (
                                <ItemActions>
                                  <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    disabled={
                                      controlsDisabled || isCurrent || !evidence
                                    }
                                    onClick={() =>
                                      handleAdoptFootprintCandidate(
                                        selectedRow.key,
                                        item.name,
                                        evidence || null
                                      )
                                    }
                                  >
                                    {isCurrent
                                      ? t("entry.footprint.adopted")
                                      : t("entry.footprint.adopt")}
                                  </Button>
                                </ItemActions>
                              ) : null}
                            </Item>
                          );
                        })}
                      </ItemGroup>
                    ) : null}
                  </div>
                ) : null}

                {hasDuplicateMatches(selectedRow.duplicates) ||
                selectedRow.suggestedSkip ? (
                  <div
                    className={cn(
                      "flex flex-col gap-2 border border-border p-3",
                      SHADCN_ITEM_RADIUS
                    )}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span className="text-sm font-medium">
                        {t("entry.duplicatesTitle")}
                      </span>
                      {selectedRow.suggestedSkip && selectedRow.skip ? (
                        <Button
                          type="button"
                          variant="outline"
                          disabled={controlsDisabled}
                          onClick={() => handleToggleSkip(selectedRow.key, false)}
                        >
                          {t("entry.overrideKeep")}
                        </Button>
                      ) : null}
                      {selectedRow.suggestedSkip && !selectedRow.skip ? (
                        <Button
                          type="button"
                          variant="outline"
                          disabled={controlsDisabled}
                          onClick={() => handleToggleSkip(selectedRow.key, true)}
                        >
                          {t("entry.reSkip")}
                        </Button>
                      ) : null}
                    </div>
                    <p className="text-xs text-muted-foreground">
                      {t("entry.duplicateOverrideHint")}
                    </p>
                    {selectedRow.duplicates.batchDuplicateFields.length > 0 ? (
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="text-xs font-medium">
                          {t("entry.batchDupTitle")}
                        </span>
                        {selectedRow.duplicates.batchDuplicateFields.map((field) => (
                          <Badge key={field} variant="destructive">
                            {t(
                              BATCH_DUPLICATE_LABEL_KEYS[field] ??
                                "entry.duplicateBatch"
                            )}
                          </Badge>
                        ))}
                      </div>
                    ) : null}
                    {renderMatchGroup("entry.matchPair", selectedRow.duplicates.pairMatches)}
                    {renderMatchGroup("entry.matchMpn", selectedRow.duplicates.mpnMatches)}
                    {renderMatchGroup(
                      "entry.matchMaterialCode",
                      selectedRow.duplicates.materialCodeMatches
                    )}
                    {renderMatchGroup(
                      "entry.matchSchematic",
                      selectedRow.duplicates.schematicPartMatches
                    )}
                  </div>
                ) : null}

                {selectedRow.errors.length > 0 ? (
                  <Alert variant="destructive">
                    <AlertTitle>{t("entry.detailErrorsTitle")}</AlertTitle>
                    <AlertDescription>
                      <ul className="list-disc space-y-1 pl-4 text-xs">
                        {selectedRow.errors.map((issue, index) => (
                          <li
                            key={`${issue.code}-${index}`}
                            className="break-words"
                          >
                            {issue.column ? `${issue.column}：` : ""}
                            {issue.message}
                          </li>
                        ))}
                      </ul>
                    </AlertDescription>
                  </Alert>
                ) : null}

                {detailWarnings.length > 0 ? (
                  <Alert>
                    <AlertTitle>{t("entry.detailWarningsTitle")}</AlertTitle>
                    <AlertDescription>
                      <ul className="list-disc space-y-1 pl-4 text-xs">
                        {detailWarnings.map((issue, index) => (
                          <li
                            key={`${issue.code}-${index}`}
                            className="break-words"
                          >
                            {issue.column ? `${issue.column}：` : ""}
                            {issue.message}
                          </li>
                        ))}
                      </ul>
                    </AlertDescription>
                  </Alert>
                ) : null}

                <FieldGroup className="grid gap-3 sm:grid-cols-2 xl:grid-cols-3">
                  {writableColumns.map((column) => (
                    <EntryField
                      key={column.name}
                      column={column}
                      value={selectedRow.fields[column.name] ?? null}
                      onChange={(value) =>
                        updateRowField(selectedRow.key, column.name, value)
                      }
                      errors={selectedRow.errors.filter(
                        (issue) => issue.column === column.name
                      )}
                      warnings={selectedRow.warnings.filter(
                        (issue) => issue.column === column.name
                      )}
                      disabled={controlsDisabled}
                      placeholder={
                        column.name === "物料编码"
                          ? t("entry.autoCodePlaceholder")
                          : undefined
                      }
                      badges={renderFieldBadges(selectedRow, column.name)}
                    />
                  ))}
                </FieldGroup>

                {datasheetSuggestion ? (
                  <div
                    className={cn(
                      "flex flex-col gap-1.5 border border-border p-3",
                      SHADCN_ITEM_RADIUS
                    )}
                  >
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-sm font-medium">
                        {t("entry.autofill.datasheetTitle")}
                      </span>
                      {typeof datasheetSuggestion.length === "number" &&
                      typeof datasheetSuggestion.maxLength === "number" ? (
                        <Badge variant="outline">
                          {t("entry.autofill.datasheetLength", {
                            length: datasheetSuggestion.length,
                            max: datasheetSuggestion.maxLength
                          })}
                        </Badge>
                      ) : null}
                    </div>
                    <p className="break-words text-xs text-muted-foreground">
                      {datasheetSuggestion.message}
                    </p>
                    {datasheetSuggestion.fieldValue ? (
                      <code className="break-all font-mono text-xs">
                        {datasheetSuggestion.fieldValue}
                      </code>
                    ) : null}
                  </div>
                ) : null}

                {visibleDatasheetPlan ? (
                  <div
                    className={cn(
                      "flex flex-col gap-1.5 border border-border p-3",
                      SHADCN_ITEM_RADIUS
                    )}
                  >
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="text-sm font-medium">
                        {t("entry.datasheetPlan.title")}
                      </span>
                      <Badge variant={datasheetPlanStatusVariant(visibleDatasheetPlan.status)}>
                        {t(datasheetPlanStatusLabelKey(visibleDatasheetPlan.status))}
                      </Badge>
                      {typeof visibleDatasheetPlan.length === "number" &&
                      typeof visibleDatasheetPlan.maxLength === "number" ? (
                        <Badge variant="outline">
                          {t("entry.autofill.datasheetLength", {
                            length: visibleDatasheetPlan.length,
                            max: visibleDatasheetPlan.maxLength
                          })}
                        </Badge>
                      ) : null}
                    </div>
                    <p className="break-words text-xs text-muted-foreground">
                      {visibleDatasheetPlan.message}
                    </p>
                    {visibleDatasheetPlan.fieldValue ? (
                      <code className="break-all font-mono text-xs">
                        {visibleDatasheetPlan.fieldValue}
                      </code>
                    ) : null}
                    {isDatasheetPlanManualStatus(visibleDatasheetPlan.status) ? (
                      <p className="text-xs text-destructive">
                        {t("entry.datasheetPlan.manualHint")}
                      </p>
                    ) : null}
                  </div>
                ) : null}

                {fieldSourceEntries.length > 0 ? (
                  <div className="flex flex-col gap-2">
                    <span className="text-sm font-medium">
                      {t("entry.autofill.sourcesTitle")}
                    </span>
                    <ItemGroup className="gap-1.5">
                      {fieldSourceEntries.map(([fieldName, source]) => (
                        <Item key={fieldName} variant="muted" size="sm">
                          <ItemContent className="min-w-0">
                            <ItemTitle className="line-clamp-none flex w-full flex-wrap items-center gap-1.5 text-xs">
                              <span className="font-mono">{fieldName}</span>
                              <Badge variant="outline">
                                {formatSourceLabel(source, t)}
                              </Badge>
                              {source.requiresDatasheetConfirmation ? (
                                <Badge variant="outline">
                                  {t("entry.autofill.pendingDatasheet")}
                                </Badge>
                              ) : null}
                            </ItemTitle>
                            <ItemDescription className="line-clamp-none break-words text-xs">
                              {source.evidence
                                ? t("entry.autofill.evidence", {
                                    value: source.evidence
                                  })
                                : formatSourceLabel(source, t)}
                            </ItemDescription>
                          </ItemContent>
                        </Item>
                      ))}
                    </ItemGroup>
                  </div>
                ) : null}
              </FieldSet>
            ) : rows.length > 0 ? (
              <p className="text-sm text-muted-foreground">{t("entry.noRowSelected")}</p>
            ) : null}

            {preview ? (
              <Alert
                variant={preview.canCommit && !previewStale ? "default" : "destructive"}
              >
                <AlertTitle>{t("entry.previewTitle")}</AlertTitle>
                <AlertDescription className="break-words">
                  {previewStale
                    ? t("entry.previewStale")
                    : preview.canCommit
                      ? t("entry.previewReady", {
                          active: preview.activeCount,
                          skipped: preview.skippedCount
                        })
                      : activeCount === 0
                        ? t("entry.noActiveRows")
                        : t("entry.previewBlocked", {
                            active: preview.activeCount,
                            skipped: preview.skippedCount
                          })}
                </AlertDescription>
              </Alert>
            ) : null}
          </FieldGroup>
        </ScrollArea>

        {previewError || commitError ? (
          <Alert variant="destructive" className="shrink-0">
            <AlertTitle>
              {previewError ? t("entry.previewErrorTitle") : t("entry.commitErrorTitle")}
            </AlertTitle>
            <AlertDescription className="whitespace-pre-wrap break-words text-xs">
              {previewError ?? commitError}
            </AlertDescription>
          </Alert>
        ) : null}

        <DialogFooter className="shrink-0">
          <div className="flex flex-1 flex-wrap items-center gap-2">
            {commitResult ? (
              <Badge variant="secondary">
                {t("entry.commitSummary", {
                  inserted: commitResult.insertedCount,
                  skipped: commitResult.skippedCount
                })}
              </Badge>
            ) : (
              <span className="text-xs text-muted-foreground">
                {t("entry.footerHint", {
                  active: activeCount,
                  skipped: skippedCount
                })}
              </span>
            )}
          </div>
          <div className="flex flex-wrap justify-end gap-2">
            {commitResult ? (
              <>
                <Button type="button" variant="outline" onClick={resetForNextBatch}>
                  <IconPlaceholder
                    lucide="Plus"
                    hugeicons="PlusSignIcon"
                    remixicon="RiAddLine"
                  />
                  {t("entry.continueEntry")}
                </Button>
                <Button type="button" onClick={() => onOpenChange(false)}>
                  {t("entry.close")}
                </Button>
              </>
            ) : (
              <>
                <Button
                  type="button"
                  variant="outline"
                  disabled={closeDisabled}
                  onClick={() => onOpenChange(false)}
                >
                  {t("entry.cancel")}
                </Button>
                <Button
                  type="button"
                  variant="outline"
                  disabled={previewDisabled}
                  onClick={() => void handlePreview()}
                >
                  {previewing ? (
                    <IconPlaceholder
                      lucide="Loader2"
                      hugeicons="Loading03Icon"
                      remixicon="RiLoader4Line"
                      className="animate-spin"
                    />
                  ) : (
                    <IconPlaceholder
                      lucide="CheckCircle2"
                      hugeicons="CheckmarkCircle01Icon"
                      remixicon="RiCheckboxCircleLine"
                    />
                  )}
                  {previewing ? t("entry.previewing") : t("entry.previewButton")}
                </Button>
                <Button
                  type="button"
                  disabled={!commitEnabled}
                  title={!commitEnabled ? t("entry.commitDisabledHint") : undefined}
                  onClick={() => void handleCommit()}
                >
                  {committing ? (
                    <IconPlaceholder
                      lucide="Loader2"
                      hugeicons="Loading03Icon"
                      remixicon="RiLoader4Line"
                      className="animate-spin"
                    />
                  ) : (
                    <IconPlaceholder
                      lucide="Database"
                      hugeicons="DatabaseIcon"
                      remixicon="RiDatabase2Line"
                    />
                  )}
                  {committing
                    ? t("entry.committing")
                    : t("entry.commitButton", { count: activeCount })}
                </Button>
              </>
            )}
          </div>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
