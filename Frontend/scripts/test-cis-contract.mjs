import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(scriptDir, "..");
const read = (...parts) => fs.readFileSync(path.join(root, ...parts), "utf8");

const apiText = read("src", "features", "boomflow", "api", "cis-db-api.ts");
const libText = read("src-tauri", "src", "lib.rs");
const modText = read("src-tauri", "src", "cis_db", "mod.rs");
const autofillText = read("src-tauri", "src", "cis_db", "autofill.rs");

const frontendCommands = [
  ...new Set([...apiText.matchAll(/command:\s*"([^"]+)"/g)].map((match) => match[1]))
].sort();
const registeredCommands = [
  ...new Set([...libText.matchAll(/cis_db::(cis_db_[a-z_]+)/g)].map((match) => match[1]))
].sort();
assert.deepEqual(
  frontendCommands,
  registeredCommands,
  "frontend CIS API commands must match lib.rs invoke_handler registrations"
);
assert.equal(frontendCommands.length, 16, "expected 16 CIS Tauri commands");

for (const command of frontendCommands) {
  assert.ok(
    new RegExp(`pub\\s+async\\s+fn\\s+${command}\\b`).test(modText),
    `missing #[tauri::command] function ${command} in cis_db/mod.rs`
  );
}

assert.ok(
  apiText.includes('"cis-db-autofill-progress"'),
  "frontend autofill progress listener must use the backend event name"
);
assert.ok(
  /pub const AUTOFILL_PROGRESS_EVENT: &str = "cis-db-autofill-progress";/.test(autofillText),
  "backend autofill progress event name must match"
);

console.log(`cis command contract passed (${frontendCommands.length} commands)`);
