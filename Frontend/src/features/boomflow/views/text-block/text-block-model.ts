import type {
  TextBlockApplyResult,
  TextBlockBoardState,
  TextBlockRow,
  TextBlockUndoResult
} from "@/features/boomflow/types";

export type TextBlockUnit = "mil" | "mm";
export const MIL_PER_MM = 1000 / 25.4;
export const TEXT_BLOCK_MAX_ID = 64;
export const TEXT_BLOCK_MAX_NAME_LENGTH = 14;
export const TEXT_BLOCK_MAX_TEMPLATE_NAME_LENGTH = 80;
export const TEXT_BLOCK_SCHEMA_VERSION = 1;
export const TEXT_BLOCK_MAX_IMPORT_BYTES = 1_000_000;
export const TEXT_BLOCK_UNIT_STORAGE_KEY = "boomflow-text-block-unit";
export const TEXT_BLOCK_PREFS_STORAGE_KEY = "boomflow-text-block-prefs";

export const NUMERIC_FIELDS = [
  "width",
  "height",
  "lineSpace",
  "charSpace",
  "photoWidth"
] as const;
export type TextBlockNumericField = (typeof NUMERIC_FIELDS)[number];
export type TextBlockField = "name" | TextBlockNumericField;

export const FIELD_LABEL_KEYS: Record<TextBlockField, string> = {
  name: "fields.name",
  width: "fields.width",
  height: "fields.height",
  lineSpace: "fields.lineSpace",
  charSpace: "fields.charSpace",
  photoWidth: "fields.photoWidth"
};

export interface EditableTextBlockRow extends TextBlockRow {
  key: string;
}

export interface TextBlockUiPrefs {
  unit: TextBlockUnit;
  selectedTemplateId: string | null;
}

export type TextBlockReport =
  | { kind: "apply"; result: TextBlockApplyResult }
  | { kind: "undo"; result: TextBlockUndoResult };

export interface TextBlockTemplateDocument {
  schemaVersion: number;
  name: string;
  baseUnit: "mil";
  rows: TextBlockRow[];
}

export interface TextBlockValidationIssue {
  rowKey: string;
  rowId: number;
  field: "id" | "name" | TextBlockNumericField;
  code: "idRange" | "idDuplicate" | "nameTooLong" | "numberInvalid" | "positive" | "nonNegative";
}

export interface TextBlockDiffEntry {
  id: number;
  status: "updated" | "created" | "unchanged";
  before: TextBlockRow | null;
  after: TextBlockRow;
  changedFields: TextBlockField[];
}

export interface TextBlockApplyPreview {
  designName: string;
  units: string;
  accuracy: number;
  beforeCount: number;
  afterCount: number;
  entries: TextBlockDiffEntry[];
  updated: TextBlockDiffEntry[];
  created: TextBlockDiffEntry[];
  unchanged: TextBlockDiffEntry[];
  untouchedIds: number[];
  missingIds: number[];
}

export type TextBlockParseErrorCode =
  | "columnCount"
  | "invalidId"
  | "invalidNumber"
  | "duplicateId"
  | "nameTooLong"
  | "positive"
  | "nonNegative"
  | "tooManyRows"
  | "empty"
  | "invalidJson"
  | "invalidSchemaVersion"
  | "invalidBaseUnit"
  | "invalidField";

export interface TextBlockParseError {
  line: number;
  code: TextBlockParseErrorCode;
  field?: string;
  value?: string;
  id?: number;
  max?: number;
  found?: number;
  detail?: string;
}

export interface TextBlockDelimitedParseResult {
  rows: TextBlockRow[];
  errors: TextBlockParseError[];
  detectedUnit: TextBlockUnit;
}

export interface TextBlockJsonParseResult {
  rows: TextBlockRow[];
  errors: TextBlockParseError[];
  templateName?: string;
}

export type Translate = (key: string, options?: Record<string, unknown>) => string;

const DEFAULT_ROWS: ReadonlyArray<
  readonly [number, number, number, number, number, number]
> = [
  [1, 16, 25, 31, 6, 0],
  [2, 23, 31, 39, 8, 0],
  [3, 38, 50, 63, 13, 0],
  [4, 47, 63, 79, 16, 0],
  [5, 56, 75, 96, 19, 0],
  [6, 60, 80, 100, 20, 0],
  [7, 69, 94, 117, 23, 0],
  [8, 75, 100, 125, 25, 0],
  [9, 93, 125, 156, 31, 0],
  [10, 117, 156, 195, 62, 0],
  [11, 131, 175, 219, 44, 0],
  [12, 141, 188, 235, 47, 0],
  [13, 150, 200, 250, 50, 0],
  [14, 167, 225, 281, 56, 0],
  [15, 189, 250, 313, 63, 0],
  [16, 375, 500, 625, 125, 0]
];

export const DEFAULT_TEXT_BLOCK_ROWS: TextBlockRow[] = DEFAULT_ROWS.map(
  ([id, width, height, lineSpace, charSpace, photoWidth]) => ({
    id,
    name: "",
    width,
    height,
    lineSpace,
    charSpace,
    photoWidth
  })
);

export const DEFAULT_NEW_ROW_VALUES: Omit<TextBlockRow, "id" | "name"> = {
  width: 16,
  height: 25,
  lineSpace: 31,
  charSpace: 6,
  photoWidth: 0
};

let rowKeySeq = 0;
export function nextRowKey(): string {
  rowKeySeq += 1;
  return `tb-row-${rowKeySeq}`;
}

export function roundCanonicalMil(value: number): number {
  if (!Number.isFinite(value)) return 0;
  const rounded = Math.round((value + Number.EPSILON) * 1_000_000) / 1_000_000;
  return rounded === 0 ? 0 : rounded;
}

export function charLength(value: string): number {
  return Array.from(value).length;
}

export function formatUnitValueFromMil(mil: number, unit: TextBlockUnit): string {
  if (!Number.isFinite(mil)) return "";
  const value = unit === "mm" ? mil / MIL_PER_MM : mil;
  const fixed = value.toFixed(6);
  const trimmed = fixed.replace(/\.?0+$/, "");
  if (trimmed === "" || trimmed === "-0") return "0";
  return trimmed;
}

export function parseDisplayDecimal(raw: string): number | null {
  const text = raw.trim();
  if (!/^[+-]?(?:\d+\.?\d*|\.\d+)$/.test(text)) return null;
  const value = Number(text);
  return Number.isFinite(value) ? value : null;
}

export function fromDisplayToMil(value: number, unit: TextBlockUnit): number {
  const mil = unit === "mm" ? value * MIL_PER_MM : value;
  return roundCanonicalMil(mil);
}

export function parseDisplayToMil(raw: string, unit: TextBlockUnit): number | null {
  const value = parseDisplayDecimal(raw);
  if (value === null) return null;
  return fromDisplayToMil(value, unit);
}

export function parseIntegerId(raw: string): number | null {
  const text = raw.trim();
  if (!/^\d+$/.test(text)) return null;
  const value = Number(text);
  return Number.isSafeInteger(value) ? value : null;
}

export function createEditableRow(row: TextBlockRow): EditableTextBlockRow {
  return {
    key: nextRowKey(),
    id: Math.trunc(row.id),
    name: row.name ?? "",
    width: roundCanonicalMil(row.width),
    height: roundCanonicalMil(row.height),
    lineSpace: roundCanonicalMil(row.lineSpace),
    charSpace: roundCanonicalMil(row.charSpace),
    photoWidth: roundCanonicalMil(row.photoWidth)
  };
}

export function createEditableRows(rows: readonly TextBlockRow[]): EditableTextBlockRow[] {
  return rows.map(createEditableRow);
}

export function createDefaultEditableRows(): EditableTextBlockRow[] {
  return createEditableRows(DEFAULT_TEXT_BLOCK_ROWS);
}

export function cloneCanonicalRows(rows: readonly TextBlockRow[]): TextBlockRow[] {
  return rows.map((row) => ({
    id: Math.trunc(row.id),
    name: (row.name ?? "").trim(),
    width: roundCanonicalMil(row.width),
    height: roundCanonicalMil(row.height),
    lineSpace: roundCanonicalMil(row.lineSpace),
    charSpace: roundCanonicalMil(row.charSpace),
    photoWidth: roundCanonicalMil(row.photoWidth)
  }));
}

export function buildCanonicalRows(rows: readonly TextBlockRow[]): TextBlockRow[] {
  return cloneCanonicalRows(rows).sort((a, b) => a.id - b.id);
}

export function buildTemplateDocument(
  name: string,
  rows: readonly TextBlockRow[]
): TextBlockTemplateDocument {
  return {
    schemaVersion: TEXT_BLOCK_SCHEMA_VERSION,
    name: name.trim(),
    baseUnit: "mil",
    rows: buildCanonicalRows(rows)
  };
}

export function serializeTemplateToJson(name: string, rows: readonly TextBlockRow[]): string {
  return `${JSON.stringify(buildTemplateDocument(name, rows), null, 2)}\n`;
}

function csvEscape(value: string): string {
  if (/[",\r\n]/.test(value)) {
    return `"${value.replace(/"/g, '""')}"`;
  }
  return value;
}

export function serializeRowsToCsv(rows: readonly TextBlockRow[], unit: TextBlockUnit): string {
  const canonical = buildCanonicalRows(rows);
  const header = [
    "id",
    "name",
    `width (${unit})`,
    `height (${unit})`,
    `lineSpace (${unit})`,
    `charSpace (${unit})`,
    `photoWidth (${unit})`
  ].join(",");
  const lines = canonical.map((row) =>
    [
      String(row.id),
      csvEscape(row.name),
      formatUnitValueFromMil(row.width, unit),
      formatUnitValueFromMil(row.height, unit),
      formatUnitValueFromMil(row.lineSpace, unit),
      formatUnitValueFromMil(row.charSpace, unit),
      formatUnitValueFromMil(row.photoWidth, unit)
    ].join(",")
  );
  return `\uFEFF${[header, ...lines].join("\r\n")}\r\n`;
}

export function findNextAvailableId(rows: readonly TextBlockRow[]): number | null {
  const used = new Set(rows.map((row) => Math.trunc(row.id)));
  for (let id = 1; id <= TEXT_BLOCK_MAX_ID; id += 1) {
    if (!used.has(id)) return id;
  }
  return null;
}

export function validateTextBlockRows(
  rows: readonly EditableTextBlockRow[]
): TextBlockValidationIssue[] {
  const issues: TextBlockValidationIssue[] = [];
  const seen = new Set<number>();
  for (const row of rows) {
    if (!Number.isInteger(row.id) || row.id < 1 || row.id > TEXT_BLOCK_MAX_ID) {
      issues.push({ rowKey: row.key, rowId: row.id, field: "id", code: "idRange" });
    } else if (seen.has(row.id)) {
      issues.push({ rowKey: row.key, rowId: row.id, field: "id", code: "idDuplicate" });
    } else {
      seen.add(row.id);
    }
    if (charLength(row.name.trim()) > TEXT_BLOCK_MAX_NAME_LENGTH) {
      issues.push({ rowKey: row.key, rowId: row.id, field: "name", code: "nameTooLong" });
    }
    for (const field of NUMERIC_FIELDS) {
      const value = row[field];
      if (!Number.isFinite(value)) {
        issues.push({
          rowKey: row.key,
          rowId: row.id,
          field,
          code: "numberInvalid"
        });
      } else if ((field === "width" || field === "height") && value <= 0) {
        issues.push({ rowKey: row.key, rowId: row.id, field, code: "positive" });
      } else if (
        (field === "lineSpace" || field === "charSpace" || field === "photoWidth") &&
        value < 0
      ) {
        issues.push({ rowKey: row.key, rowId: row.id, field, code: "nonNegative" });
      }
    }
  }
  return issues;
}

export function formatValidationIssue(
  issue: TextBlockValidationIssue,
  t: Translate
): string {
  switch (issue.code) {
    case "idRange":
      return t("validation.idRange", { id: issue.rowId });
    case "idDuplicate":
      return t("validation.idDuplicate", { id: issue.rowId });
    case "nameTooLong":
      return t("validation.nameTooLong", {
        id: issue.rowId,
        max: TEXT_BLOCK_MAX_NAME_LENGTH
      });
    case "numberInvalid":
      return t("validation.numberInvalidRow", {
        id: issue.rowId,
        field: t(FIELD_LABEL_KEYS[issue.field as TextBlockNumericField])
      });
    case "positive":
      return t("validation.positive", {
        id: issue.rowId,
        field: t(FIELD_LABEL_KEYS[issue.field as TextBlockNumericField])
      });
    case "nonNegative":
      return t("validation.nonNegative", {
        id: issue.rowId,
        field: t(FIELD_LABEL_KEYS[issue.field as TextBlockNumericField])
      });
    default:
      return t("validation.numberInvalid");
  }
}

export function fieldLabelFromKey(field: string | undefined, t: Translate): string {
  if (!field) return t("fields.rows");
  const map: Record<string, string> = {
    id: "fields.id",
    name: "fields.name",
    width: "fields.width",
    height: "fields.height",
    lineSpace: "fields.lineSpace",
    charSpace: "fields.charSpace",
    photoWidth: "fields.photoWidth",
    schemaVersion: "fields.schemaVersion",
    baseUnit: "fields.baseUnit",
    rows: "fields.rows"
  };
  return map[field] ? t(map[field]) : field;
}

export function formatParseError(error: TextBlockParseError, t: Translate): string {
  switch (error.code) {
    case "columnCount":
      return t("importErrors.columnCount", { line: error.line, found: error.found ?? 0 });
    case "invalidId":
      return t("importErrors.invalidId", { line: error.line, value: error.value ?? "" });
    case "invalidNumber":
      return t("importErrors.invalidNumber", {
        line: error.line,
        field: fieldLabelFromKey(error.field, t),
        value: error.value ?? ""
      });
    case "duplicateId":
      return t("importErrors.duplicateId", { line: error.line, id: error.id ?? 0 });
    case "nameTooLong":
      return t("importErrors.nameTooLong", {
        line: error.line,
        id: error.id ?? 0,
        max: error.max ?? TEXT_BLOCK_MAX_NAME_LENGTH
      });
    case "positive":
      return t("importErrors.positive", {
        line: error.line,
        id: error.id ?? 0,
        field: fieldLabelFromKey(error.field, t)
      });
    case "nonNegative":
      return t("importErrors.nonNegative", {
        line: error.line,
        id: error.id ?? 0,
        field: fieldLabelFromKey(error.field, t)
      });
    case "tooManyRows":
      return t("importErrors.tooManyRows", {
        line: error.line,
        max: error.max ?? TEXT_BLOCK_MAX_ID
      });
    case "empty":
      return t("importErrors.empty");
    case "invalidJson":
      return t("importErrors.invalidJson", { detail: error.detail ?? "" });
    case "invalidSchemaVersion":
      return t("importErrors.invalidSchemaVersion", { value: error.value ?? "" });
    case "invalidBaseUnit":
      return t("importErrors.invalidBaseUnit", { value: error.value ?? "" });
    case "invalidField":
      return t("importErrors.invalidField", {
        line: error.line,
        field: fieldLabelFromKey(error.field, t),
        idSuffix:
          error.id !== undefined ? t("importErrors.idSuffix", { id: error.id }) : ""
      });
    default:
      return t("importErrors.invalidJson", { detail: "" });
  }
}

export function milPerDesignUnit(units: string): number {
  const key = (units || "").trim().toLowerCase();
  if (key.startsWith("millimeter") || key === "mm") return MIL_PER_MM;
  if (key.startsWith("mil")) return 1;
  if (key.startsWith("inch")) return 1000;
  if (key.startsWith("centimeter") || key === "cm") return MIL_PER_MM * 10;
  if (key.startsWith("micron") || key === "um" || key === "µm") return MIL_PER_MM / 1000;
  if (key.startsWith("meter") || key === "m") return MIL_PER_MM * 1000;
  return 1;
}

export function designStepMil(units: string, accuracy: number): number {
  const digits = Number.isFinite(accuracy)
    ? Math.min(9, Math.max(0, Math.trunc(accuracy)))
    : 6;
  return Math.pow(10, -digits) * milPerDesignUnit(units);
}

export function roundMilToDesignAccuracy(
  mil: number,
  units: string,
  accuracy: number
): number {
  if (!Number.isFinite(mil)) return mil;
  const unitMil = milPerDesignUnit(units);
  const digits = Number.isFinite(accuracy)
    ? Math.min(9, Math.max(0, Math.trunc(accuracy)))
    : 6;
  const factor = Math.pow(10, digits);
  const designUnits = mil / unitMil;
  const roundedDesign = Math.round(designUnits * factor) / factor;
  return roundCanonicalMil(roundedDesign * unitMil);
}

export function buildApplyPreview(
  targetRows: readonly TextBlockRow[],
  board: TextBlockBoardState
): TextBlockApplyPreview {
  const ordered = buildCanonicalRows(targetRows);
  const beforeById = new Map(board.blocks.map((row) => [Math.trunc(row.id), row]));
  const targetIds = new Set(ordered.map((row) => row.id));
  const beforeCount = Number.isFinite(board.count)
    ? Math.max(0, Math.trunc(board.count))
    : board.blocks.length;
  const maxId = ordered.reduce((value, row) => Math.max(value, row.id), 0);
  const afterCount = Math.max(beforeCount, maxId);
  const missingIds: number[] = [];
  for (let id = beforeCount + 1; id <= maxId; id += 1) {
    if (!targetIds.has(id)) missingIds.push(id);
  }
  const tolerance = Math.max(
    1e-6,
    designStepMil(board.units, board.accuracy) * 0.25
  );

  const entries: TextBlockDiffEntry[] = ordered.map((row) => {
    const after: TextBlockRow = {
      id: Math.trunc(row.id),
      name: row.name.trim(),
      width: roundMilToDesignAccuracy(roundCanonicalMil(row.width), board.units, board.accuracy),
      height: roundMilToDesignAccuracy(roundCanonicalMil(row.height), board.units, board.accuracy),
      lineSpace: roundMilToDesignAccuracy(
        roundCanonicalMil(row.lineSpace),
        board.units,
        board.accuracy
      ),
      charSpace: roundMilToDesignAccuracy(
        roundCanonicalMil(row.charSpace),
        board.units,
        board.accuracy
      ),
      photoWidth: roundMilToDesignAccuracy(
        roundCanonicalMil(row.photoWidth),
        board.units,
        board.accuracy
      )
    };
    if (row.id > beforeCount) {
      return {
        id: row.id,
        status: "created",
        before: null,
        after,
        changedFields: ["name", ...NUMERIC_FIELDS]
      };
    }
    const rawBefore = beforeById.get(row.id);
    if (!rawBefore) {
      return {
        id: row.id,
        status: "updated",
        before: null,
        after,
        changedFields: ["name", ...NUMERIC_FIELDS]
      };
    }
    const before: TextBlockRow = {
      ...rawBefore,
      id: Math.trunc(rawBefore.id),
      width: roundCanonicalMil(rawBefore.width),
      height: roundCanonicalMil(rawBefore.height),
      lineSpace: roundCanonicalMil(rawBefore.lineSpace),
      charSpace: roundCanonicalMil(rawBefore.charSpace),
      photoWidth: roundCanonicalMil(rawBefore.photoWidth)
    };
    const changedFields: TextBlockField[] = [];
    if ((rawBefore.name ?? "").trim() !== after.name) changedFields.push("name");
    for (const field of NUMERIC_FIELDS) {
      if (Math.abs(after[field] - before[field]) > tolerance) {
        changedFields.push(field);
      }
    }
    return {
      id: row.id,
      status: changedFields.length > 0 ? "updated" : "unchanged",
      before,
      after,
      changedFields
    };
  });

  const untouchedIds: number[] = [];
  for (let id = 1; id <= beforeCount; id += 1) {
    if (!targetIds.has(id)) untouchedIds.push(id);
  }

  return {
    designName: board.designName,
    units: board.units,
    accuracy: board.accuracy,
    beforeCount,
    afterCount,
    entries,
    updated: entries.filter((entry) => entry.status === "updated"),
    created: entries.filter((entry) => entry.status === "created"),
    unchanged: entries.filter((entry) => entry.status === "unchanged"),
    untouchedIds,
    missingIds
  };
}

function parseDelimitedLine(line: string, delimiter: string): string[] {
  const cells: string[] = [];
  let current = "";
  let inQuotes = false;
  let index = 0;
  while (index < line.length) {
    const ch = line[index];
    if (inQuotes) {
      if (ch === '"') {
        if (line[index + 1] === '"') {
          current += '"';
          index += 2;
        } else {
          inQuotes = false;
          index += 1;
        }
      } else {
        current += ch;
        index += 1;
      }
    } else if (ch === '"' && current.trim() === "") {
      inQuotes = true;
      current = "";
      index += 1;
    } else if (ch === delimiter) {
      cells.push(current);
      current = "";
      index += 1;
    } else {
      current += ch;
      index += 1;
    }
  }
  cells.push(current);
  return cells;
}

const HEADER_WORDS = new Set([
  "id",
  "block",
  "blockid",
  "no",
  "name",
  "width",
  "height",
  "linespace",
  "charspace",
  "photowidth",
  "photo",
  "块号",
  "编号",
  "名称",
  "宽",
  "宽度",
  "高",
  "高度",
  "行距",
  "字距",
  "字符间距",
  "照片宽",
  "照片宽度"
]);

function normalizeHeaderCell(cell: string): string {
  return cell
    .trim()
    .toLowerCase()
    .replace(/\([^)]*\)|（[^）]*）|\[[^\]]*\]/g, "")
    .replace(/[\s_-]+/g, "");
}

function looksLikeHeaderRow(cells: readonly string[]): boolean {
  let matches = 0;
  for (const cell of cells) {
    const normalized = normalizeHeaderCell(cell);
    if (!normalized) continue;
    if (HEADER_WORDS.has(normalized)) {
      matches += 1;
    } else if (/^(width|height|linespace|charspace|photowidth)(in|mm|mil)/.test(normalized)) {
      matches += 1;
    }
  }
  return matches >= 2;
}

function detectUnitFromHeader(cells: readonly string[]): TextBlockUnit | null {
  const joined = cells.join(" ").toLowerCase();
  if (/\(mm\)|（mm）|\[mm\]|\bmm\b|millimeter|毫米/.test(joined)) return "mm";
  if (/\(mil\)|（mil）|\[mil\]|\bmil\b|\bmils\b|milli-?inch|密耳/.test(joined)) return "mil";
  return null;
}

export function parseTextBlockDelimited(
  text: string,
  options: { delimiter?: "auto" | "\t" | ","; unit: TextBlockUnit }
): TextBlockDelimitedParseResult {
  const source = (text ?? "").replace(/^\uFEFF/, "");
  if (!source.trim()) {
    return { rows: [], errors: [], detectedUnit: options.unit };
  }
  const entries = source
    .split(/\r\n|\n|\r/)
    .map((raw, index) => ({ line: index + 1, raw }))
    .filter((entry) => entry.raw.trim() !== "");
  if (entries.length === 0) {
    return { rows: [], errors: [], detectedUnit: options.unit };
  }
  const firstRaw = entries[0].raw;
  const delimiter =
    options.delimiter && options.delimiter !== "auto"
      ? options.delimiter
      : firstRaw.includes("\t")
        ? "\t"
        : firstRaw.includes(",")
          ? ","
          : "\t";
  const parsedLines = entries.map((entry) => ({
    line: entry.line,
    cells: parseDelimitedLine(entry.raw, delimiter)
  }));

  let detectedUnit: TextBlockUnit = options.unit;
  let startIndex = 0;
  if (looksLikeHeaderRow(parsedLines[0].cells)) {
    detectedUnit = detectUnitFromHeader(parsedLines[0].cells) ?? options.unit;
    startIndex = 1;
  }
  const dataLines = parsedLines.slice(startIndex);
  if (dataLines.length === 0) {
    return {
      rows: [],
      errors: [{ line: parsedLines[0].line, code: "empty" }],
      detectedUnit
    };
  }
  if (dataLines.length > TEXT_BLOCK_MAX_ID) {
    return {
      rows: [],
      errors: [
        {
          line: dataLines[0].line,
          code: "tooManyRows",
          max: TEXT_BLOCK_MAX_ID
        }
      ],
      detectedUnit
    };
  }

  const modeLine = dataLines.find(
    (entry) => entry.cells.length === 6 || entry.cells.length === 7
  );
  if (!modeLine) {
    return {
      rows: [],
      errors: dataLines.map((entry) => ({
        line: entry.line,
        code: "columnCount" as const,
        found: entry.cells.length
      })),
      detectedUnit
    };
  }
  const expectedColumns = modeLine.cells.length;
  const withId = expectedColumns === 7;
  const errors: TextBlockParseError[] = [];
  const rows: TextBlockRow[] = [];
  const seenIds = new Set<number>();

  dataLines.forEach((entry, dataIndex) => {
    if (entry.cells.length !== expectedColumns) {
      errors.push({
        line: entry.line,
        code: "columnCount",
        found: entry.cells.length
      });
      return;
    }
    const cells = entry.cells.map((cell) => cell.trim());
    const localErrors: TextBlockParseError[] = [];
    let id: number | undefined;
    if (withId) {
      const rawId = cells[0];
      if (!/^\d+$/.test(rawId)) {
        localErrors.push({ line: entry.line, code: "invalidId", value: rawId });
      } else {
        const parsedId = Number(rawId);
        if (!Number.isSafeInteger(parsedId) || parsedId < 1 || parsedId > TEXT_BLOCK_MAX_ID) {
          localErrors.push({ line: entry.line, code: "invalidId", value: rawId });
        } else {
          id = parsedId;
        }
      }
    } else {
      id = dataIndex + 1;
    }

    if (id !== undefined) {
      if (seenIds.has(id)) {
        localErrors.push({ line: entry.line, code: "duplicateId", id });
      } else {
        seenIds.add(id);
      }
    }

    const offset = withId ? 1 : 0;
    const name = cells[offset] ?? "";
    if (charLength(name) > TEXT_BLOCK_MAX_NAME_LENGTH) {
      localErrors.push({
        line: entry.line,
        code: "nameTooLong",
        id,
        max: TEXT_BLOCK_MAX_NAME_LENGTH
      });
    }

    const values: Record<TextBlockNumericField, number> = {
      width: 0,
      height: 0,
      lineSpace: 0,
      charSpace: 0,
      photoWidth: 0
    };
    NUMERIC_FIELDS.forEach((field, fieldIndex) => {
      const rawValue = cells[offset + 1 + fieldIndex] ?? "";
      const parsed = parseDisplayDecimal(rawValue);
      if (parsed === null) {
        localErrors.push({
          line: entry.line,
          code: "invalidNumber",
          field,
          value: rawValue,
          id
        });
        return;
      }
      if ((field === "width" || field === "height") && parsed <= 0) {
        localErrors.push({ line: entry.line, code: "positive", field, id });
      } else if (
        (field === "lineSpace" || field === "charSpace" || field === "photoWidth") &&
        parsed < 0
      ) {
        localErrors.push({ line: entry.line, code: "nonNegative", field, id });
      }
      values[field] = fromDisplayToMil(parsed, detectedUnit);
    });

    if (localErrors.length > 0) {
      errors.push(...localErrors);
      return;
    }
    rows.push({
      id: id as number,
      name,
      width: values.width,
      height: values.height,
      lineSpace: values.lineSpace,
      charSpace: values.charSpace,
      photoWidth: values.photoWidth
    });
  });

  return {
    rows: errors.length > 0 ? [] : rows,
    errors,
    detectedUnit
  };
}

export function parseTextBlockJson(content: string): TextBlockJsonParseResult {
  const source = (content ?? "").replace(/^\uFEFF/, "").trim();
  if (!source) {
    return { rows: [], errors: [{ line: 1, code: "empty" }] };
  }
  let parsed: unknown;
  try {
    parsed = JSON.parse(source);
  } catch (error) {
    return {
      rows: [],
      errors: [
        {
          line: 1,
          code: "invalidJson",
          detail: error instanceof Error ? error.message : String(error)
        }
      ]
    };
  }

  let rowsValue: unknown;
  let templateName: string | undefined;
  if (Array.isArray(parsed)) {
    rowsValue = parsed;
  } else if (parsed && typeof parsed === "object") {
    const object = parsed as Record<string, unknown>;
    if (object.schemaVersion !== undefined && object.schemaVersion !== 1) {
      return {
        rows: [],
        errors: [
          {
            line: 1,
            code: "invalidSchemaVersion",
            value: String(object.schemaVersion)
          }
        ]
      };
    }
    if (object.baseUnit !== undefined) {
      if (
        typeof object.baseUnit !== "string" ||
        object.baseUnit.trim().toLowerCase() !== "mil"
      ) {
        return {
          rows: [],
          errors: [
            {
              line: 1,
              code: "invalidBaseUnit",
              value: String(object.baseUnit)
            }
          ]
        };
      }
    }
    if (typeof object.name === "string") {
      templateName = object.name.trim();
    }
    rowsValue = object.rows;
  } else {
    return {
      rows: [],
      errors: [{ line: 1, code: "invalidField", field: "rows" }]
    };
  }

  if (!Array.isArray(rowsValue)) {
    return {
      rows: [],
      errors: [{ line: 1, code: "invalidField", field: "rows" }],
      templateName
    };
  }
  if (rowsValue.length === 0) {
    return {
      rows: [],
      errors: [{ line: 1, code: "empty" }],
      templateName
    };
  }
  if (rowsValue.length > TEXT_BLOCK_MAX_ID) {
    return {
      rows: [],
      errors: [{ line: 1, code: "tooManyRows", max: TEXT_BLOCK_MAX_ID }],
      templateName
    };
  }

  const errors: TextBlockParseError[] = [];
  const rows: TextBlockRow[] = [];
  const seenIds = new Set<number>();

  rowsValue.forEach((entry, index) => {
    const line = index + 1;
    if (!entry || typeof entry !== "object" || Array.isArray(entry)) {
      errors.push({ line, code: "invalidField", field: "rows" });
      return;
    }
    const object = entry as Record<string, unknown>;
    const localErrors: TextBlockParseError[] = [];

    const rawId = object.id;
    let id: number | undefined;
    if (
      typeof rawId === "number" &&
      Number.isInteger(rawId) &&
      rawId >= 1 &&
      rawId <= TEXT_BLOCK_MAX_ID
    ) {
      id = rawId;
    } else {
      localErrors.push({
        line,
        code: "invalidId",
        value: rawId === undefined ? "" : String(rawId)
      });
    }
    if (id !== undefined) {
      if (seenIds.has(id)) {
        localErrors.push({ line, code: "duplicateId", id });
      } else {
        seenIds.add(id);
      }
    }

    let name = "";
    if (object.name !== undefined && object.name !== null) {
      if (typeof object.name !== "string") {
        localErrors.push({ line, code: "invalidField", field: "name", id });
      } else {
        name = object.name.trim();
      }
    }
    if (charLength(name) > TEXT_BLOCK_MAX_NAME_LENGTH) {
      localErrors.push({
        line,
        code: "nameTooLong",
        id,
        max: TEXT_BLOCK_MAX_NAME_LENGTH
      });
    }

    const values: Record<TextBlockNumericField, number> = {
      width: 0,
      height: 0,
      lineSpace: 0,
      charSpace: 0,
      photoWidth: 0
    };
    for (const field of NUMERIC_FIELDS) {
      const rawValue = object[field];
      if (typeof rawValue !== "number" || !Number.isFinite(rawValue)) {
        localErrors.push({ line, code: "invalidField", field, id });
        continue;
      }
      if ((field === "width" || field === "height") && rawValue <= 0) {
        localErrors.push({ line, code: "positive", field, id });
      } else if (
        (field === "lineSpace" || field === "charSpace" || field === "photoWidth") &&
        rawValue < 0
      ) {
        localErrors.push({ line, code: "nonNegative", field, id });
      }
      values[field] = roundCanonicalMil(rawValue);
    }

    if (localErrors.length > 0) {
      errors.push(...localErrors);
      return;
    }
    rows.push({
      id: id as number,
      name,
      width: values.width,
      height: values.height,
      lineSpace: values.lineSpace,
      charSpace: values.charSpace,
      photoWidth: values.photoWidth
    });
  });

  return {
    rows: errors.length > 0 ? [] : rows,
    errors,
    templateName
  };
}

export function formatIdList(ids: readonly number[]): string {
  const sorted = Array.from(new Set(ids.filter((id) => Number.isFinite(id)))).sort(
    (a, b) => a - b
  );
  if (sorted.length === 0) return "-";
  const parts: string[] = [];
  let start = sorted[0];
  let prev = sorted[0];
  const flush = () => {
    parts.push(start === prev ? `#${start}` : `#${start}-#${prev}`);
  };
  for (let index = 1; index < sorted.length; index += 1) {
    const current = sorted[index];
    if (current === prev + 1) {
      prev = current;
    } else {
      flush();
      start = current;
      prev = current;
    }
  }
  flush();
  return parts.join(", ");
}

export function formatBlockName(name: string | undefined, t: Translate): string {
  const trimmed = (name ?? "").trim();
  return trimmed ? `"${trimmed}"` : t("diff.emptyName");
}

export function formatRowValues(row: TextBlockRow, unit: TextBlockUnit): string {
  return [
    `${formatUnitValueFromMil(row.width, unit)}`,
    `${formatUnitValueFromMil(row.height, unit)}`,
    `${formatUnitValueFromMil(row.lineSpace, unit)}`,
    `${formatUnitValueFromMil(row.charSpace, unit)}`,
    `${formatUnitValueFromMil(row.photoWidth, unit)}`
  ].join(" / ");
}

export function formatRowValuesLabeled(
  row: TextBlockRow,
  unit: TextBlockUnit,
  t: Translate
): string {
  return [
    `${t("fields.width")} ${formatUnitValueFromMil(row.width, unit)}`,
    `${t("fields.height")} ${formatUnitValueFromMil(row.height, unit)}`,
    `${t("fields.lineSpace")} ${formatUnitValueFromMil(row.lineSpace, unit)}`,
    `${t("fields.charSpace")} ${formatUnitValueFromMil(row.charSpace, unit)}`,
    `${t("fields.photoWidth")} ${formatUnitValueFromMil(row.photoWidth, unit)}`
  ].join(" · ") + ` ${unit}`;
}

export function formatDiffLine(
  entry: TextBlockDiffEntry,
  field: TextBlockField,
  unit: TextBlockUnit,
  t: Translate
): string {
  if (field === "name") {
    return t("diff.nameChange", {
      before: formatBlockName(entry.before?.name, t),
      after: formatBlockName(entry.after.name, t)
    });
  }
  const before = entry.before ? formatUnitValueFromMil(entry.before[field], unit) : "-";
  const after = formatUnitValueFromMil(entry.after[field], unit);
  return t("diff.fieldChange", {
    field: t(FIELD_LABEL_KEYS[field]),
    before,
    after,
    unit
  });
}

export function stageLabel(stage: string, t: Translate): string {
  const key = `report.stages.${stage}`;
  const translated = t(key);
  return translated === key ? stage : translated;
}

export function sanitizeFileName(name: string): string {
  const cleaned = name
    .trim()
    .replace(/[<>:"/\\|?*\x00-\x1f]/g, "_")
    .replace(/[. ]+$/g, "")
    .slice(0, 60);
  return cleaned || "text-block";
}

export function loadUiPrefs(): TextBlockUiPrefs {
  const fallback: TextBlockUiPrefs = { unit: "mil", selectedTemplateId: null };
  if (typeof window === "undefined") return fallback;
  try {
    const raw = localStorage.getItem(TEXT_BLOCK_PREFS_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<TextBlockUiPrefs>;
      return {
        unit: parsed.unit === "mm" ? "mm" : "mil",
        selectedTemplateId:
          typeof parsed.selectedTemplateId === "string" && parsed.selectedTemplateId
            ? parsed.selectedTemplateId
            : null
      };
    }
    const legacyUnit = localStorage.getItem(TEXT_BLOCK_UNIT_STORAGE_KEY);
    return { unit: legacyUnit === "mm" ? "mm" : "mil", selectedTemplateId: null };
  } catch {
    return fallback;
  }
}

export function saveUiPrefs(prefs: TextBlockUiPrefs): void {
  if (typeof window === "undefined") return;
  try {
    localStorage.setItem(TEXT_BLOCK_PREFS_STORAGE_KEY, JSON.stringify(prefs));
    localStorage.setItem(TEXT_BLOCK_UNIT_STORAGE_KEY, prefs.unit);
  } catch {
    // ignore localStorage failures
  }
}

export function formatTimestamp(timestamp: number, language: string): string {
  if (!Number.isFinite(timestamp) || timestamp <= 0) return "-";
  try {
    return new Intl.DateTimeFormat(language === "zh" ? "zh-CN" : "en-US", {
      month: "2-digit",
      day: "2-digit",
      hour: "2-digit",
      minute: "2-digit"
    }).format(new Date(timestamp));
  } catch {
    return new Date(timestamp).toLocaleString();
  }
}
