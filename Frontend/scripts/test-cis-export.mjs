import { existsSync, mkdtempSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

import { rolldown } from "rolldown";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const frontendRoot = path.resolve(scriptDir, "..");
const entry = path.join(scriptDir, "tests", "cis-db-export.test.ts");
const stubs = {
  "@/features/boomflow/api/core-api": path.join(
    scriptDir,
    "tests",
    "stub-cis-export-core-api.ts"
  ),
  "@/features/boomflow/api/transport": path.join(
    scriptDir,
    "tests",
    "stub-cis-export-transport.ts"
  ),
  "@tauri-apps/plugin-dialog": path.join(scriptDir, "tests", "stub-cis-export-dialog.ts")
};
const testResolve = {
  name: "test-resolve",
  resolveId(source) {
    if (stubs[source]) return stubs[source];
    if (!source.startsWith("@/")) return null;
    const base = path.join(frontendRoot, "src", source.slice(2));
    for (const candidate of [
      base,
      `${base}.ts`,
      `${base}.tsx`,
      path.join(base, "index.ts"),
      path.join(base, "index.tsx")
    ]) {
      if (existsSync(candidate)) return candidate;
    }
    return null;
  }
};
const outDir = mkdtempSync(path.join(os.tmpdir(), "bf-cis-export-test-"));
const outFile = path.join(outDir, "cis-db-export.test.mjs");

let exitCode = 1;
try {
  const bundle = await rolldown({
    input: entry,
    platform: "node",
    plugins: [testResolve]
  });
  await bundle.write({
    dir: outDir,
    format: "esm",
    entryFileNames: "cis-db-export.test.mjs",
    codeSplitting: false
  });
  await bundle.close();
  const result = spawnSync(process.execPath, ["--test", outFile], {
    stdio: "inherit",
    cwd: frontendRoot
  });
  exitCode = result.status ?? 1;
} finally {
  rmSync(outDir, { recursive: true, force: true });
}

process.exit(exitCode);
