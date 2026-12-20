import { save } from "@tauri-apps/plugin-dialog";

import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import { coreApi } from "@/features/boomflow/api/core-api";
import { isTauriRuntime } from "@/features/boomflow/api/transport";
import type { FcEvaluationReport, FcReportFormat } from "@/features/boomflow/types";

export interface FcSaveFileResult {
  saved: boolean;
  path: string | null;
}

export async function saveFcExportFile(options: {
  content: string;
  defaultFileName: string;
  filterName: string;
  extensions: string[];
  mimeType: string;
}): Promise<FcSaveFileResult> {
  if (isTauriRuntime()) {
    const target = await save({
      defaultPath: options.defaultFileName,
      filters: [{ name: options.filterName, extensions: options.extensions }]
    });
    if (!target) {
      return { saved: false, path: null };
    }
    await coreApi.writeTextFile({ path: target, content: options.content });
    return { saved: true, path: target };
  }

  const blob = new Blob([options.content], { type: options.mimeType });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = options.defaultFileName;
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 1000);
  return { saved: true, path: options.defaultFileName };
}

export interface FcReportSaveResult {
  saved: boolean;
  path: string | null;
  bytesWritten: number;
}

export async function exportFcReportFile(options: {
  format: FcReportFormat;
  locale: string;
  report: FcEvaluationReport;
  defaultFileName: string;
  filterName: string;
}): Promise<FcReportSaveResult> {
  const extensions = options.format === "json" ? ["json"] : ["md", "markdown"];
  const backendFormat: "json" | "markdown" = options.format === "json" ? "json" : "markdown";
  if (isTauriRuntime()) {
    const target = await save({
      defaultPath: options.defaultFileName,
      filters: [{ name: options.filterName, extensions }]
    });
    if (!target) {
      return { saved: false, path: null, bytesWritten: 0 };
    }
    const result = await boomflowApi.fcExportReport({
      format: backendFormat,
      outputPath: target,
      locale: options.locale,
      report: options.report
    });
    return { saved: true, path: result.outputPath, bytesWritten: result.bytesWritten };
  }

  const result = await boomflowApi.fcExportReport({
    format: backendFormat,
    outputPath: options.defaultFileName,
    locale: options.locale,
    report: options.report
  });
  return {
    saved: true,
    path: result.outputPath || options.defaultFileName,
    bytesWritten: result.bytesWritten
  };
}

export async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // fall through to the legacy path
  }
  try {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "true");
    textarea.style.position = "fixed";
    textarea.style.opacity = "0";
    document.body.appendChild(textarea);
    textarea.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(textarea);
    return ok;
  } catch {
    return false;
  }
}
