import { save } from "@tauri-apps/plugin-dialog";

import { coreApi } from "@/features/boomflow/api/core-api";
import { isTauriRuntime } from "@/features/boomflow/api/transport";

export interface TextBlockSaveFileResult {
  saved: boolean;
  path: string | null;
}

export async function saveTextBlockExportFile(options: {
  content: string;
  defaultFileName: string;
  filterName: string;
  extensions: string[];
  mimeType: string;
}): Promise<TextBlockSaveFileResult> {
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
