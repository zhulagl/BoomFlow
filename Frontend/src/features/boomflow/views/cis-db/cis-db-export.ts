import { save } from "@tauri-apps/plugin-dialog";

import { coreApi } from "@/features/boomflow/api/core-api";
import { isTauriRuntime } from "@/features/boomflow/api/transport";
import { buildCsvContent, buildXlsxBytes } from "@/features/boomflow/lib/bom-export";
import type { CisExportTableResponse } from "@/features/boomflow/types";

export type CisExportFormat = "csv" | "xlsx";

export interface CisExportMatrix {
  headers: string[];
  rows: string[][];
}

export type CisExportFileData =
  | {
      format: "csv";
      mimeType: string;
      defaultFileName: string;
      csvContent: string;
    }
  | {
      format: "xlsx";
      mimeType: string;
      defaultFileName: string;
      bytes: Uint8Array;
    };

export interface CisExportFileResult {
  saved: boolean;
  path: string | null;
  fileName: string;
  rowCount: number;
}

const CSV_MIME_TYPE = "text/csv;charset=utf-8";
const XLSX_MIME_TYPE =
  "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

export function buildCisExportMatrix(
  response: Pick<CisExportTableResponse, "columns" | "rows">
): CisExportMatrix {
  const headers = response.columns.map((column) => column.name);
  const rows = response.rows.map((row) =>
    response.columns.map((column) => row[column.name] ?? "")
  );
  return { headers, rows };
}

function replaceUnsafeFileNameChars(raw: string): string {
  let out = "";
  let lastWasReplacement = false;
  for (const ch of raw) {
    const code = ch.codePointAt(0) ?? 0;
    const unsafe = code <= 0x1f || '<>:"/\\|?*'.includes(ch);
    if (unsafe) {
      if (!lastWasReplacement) out += "_";
      lastWasReplacement = true;
    } else {
      out += ch;
      lastWasReplacement = false;
    }
  }
  return out;
}

function sanitizeFileNameSegment(raw: string): string {
  const cleaned = replaceUnsafeFileNameChars(raw)
    .replace(/\s+/g, " ")
    .trim()
    .replace(/[. ]+$/g, "");
  const bounded = Array.from(cleaned)
    .slice(0, 80)
    .join("")
    .trim()
    .replace(/[. ]+$/g, "");
  return bounded || "cis_table";
}

function formatTimestamp(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return [
    `${date.getFullYear()}${pad(date.getMonth() + 1)}${pad(date.getDate())}`,
    `${pad(date.getHours())}${pad(date.getMinutes())}${pad(date.getSeconds())}`
  ].join("_");
}

export function buildCisExportFileName(
  table: string,
  format: CisExportFormat,
  now: Date = new Date()
): string {
  return `cis_${sanitizeFileNameSegment(table)}_${formatTimestamp(now)}.${format}`;
}

export function buildCisExportFileData(
  response: CisExportTableResponse,
  format: CisExportFormat,
  now: Date = new Date()
): CisExportFileData {
  const { headers, rows } = buildCisExportMatrix(response);
  const defaultFileName = buildCisExportFileName(response.table, format, now);
  if (format === "csv") {
    return {
      format,
      mimeType: CSV_MIME_TYPE,
      defaultFileName,
      csvContent: buildCsvContent(headers, rows)
    };
  }
  return {
    format,
    mimeType: XLSX_MIME_TYPE,
    defaultFileName,
    bytes: buildXlsxBytes(response.table, headers, rows)
  };
}

export async function exportCisTableFile(options: {
  response: CisExportTableResponse;
  format: CisExportFormat;
  now?: Date;
}): Promise<CisExportFileResult> {
  const file = buildCisExportFileData(options.response, options.format, options.now);
  const rowCount = options.response.rows.length;

  if (isTauriRuntime()) {
    const target = await save({
      defaultPath: file.defaultFileName,
      filters: [
        {
          name: file.format === "csv" ? "CSV" : "Excel",
          extensions: [file.format]
        }
      ]
    });
    if (!target) {
      return {
        saved: false,
        path: null,
        fileName: file.defaultFileName,
        rowCount
      };
    }
    if (file.format === "csv") {
      await coreApi.writeTextFile({ path: target, content: file.csvContent });
    } else {
      await coreApi.writeBinaryFile({ path: target, bytes: file.bytes });
    }
    return { saved: true, path: target, fileName: file.defaultFileName, rowCount };
  }

  const blobPart: BlobPart =
    file.format === "csv" ? file.csvContent : new Uint8Array(file.bytes);
  const blob = new Blob([blobPart], { type: file.mimeType });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = file.defaultFileName;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  return {
    saved: true,
    path: file.defaultFileName,
    fileName: file.defaultFileName,
    rowCount
  };
}
