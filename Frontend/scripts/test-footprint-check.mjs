import { existsSync, mkdtempSync, rmSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { spawnSync } from "node:child_process";

import { rolldown } from "rolldown";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const frontendRoot = path.resolve(scriptDir, "..");
const entry = path.join(scriptDir, "tests", "footprint-check-model.test.ts");
const testResolve = {
  name: "test-resolve",
  resolveId(source) {
    if (source === "@/features/boomflow/utils") {
      return path.join(scriptDir, "tests", "stub-utils.ts");
    }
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
const outDir = mkdtempSync(path.join(os.tmpdir(), "bf-fc-test-"));
const outFile = path.join(outDir, "footprint-check-model.test.mjs");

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
    entryFileNames: "footprint-check-model.test.mjs",
    codeSplitting: false
  });
  await bundle.close();
  const result = spawnSync(process.execPath, ["--test", outFile], {
    stdio: "inherit",
    cwd: frontendRoot,
    env: { ...process.env, BF_FRONTEND_ROOT: frontendRoot }
  });
  exitCode = result.status ?? 1;
} finally {
  rmSync(outDir, { recursive: true, force: true });
}

process.exit(exitCode);
