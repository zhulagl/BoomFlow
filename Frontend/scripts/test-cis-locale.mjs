import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(scriptDir, "..");
const load = (lang) =>
  JSON.parse(
    fs.readFileSync(path.join(root, "src", "i18n", "locales", lang, "cis-db.json"), "utf8")
  );

function flatten(value, prefix = "") {
  const out = {};
  for (const [key, child] of Object.entries(value)) {
    const next = prefix ? `${prefix}.${key}` : key;
    if (child && typeof child === "object" && !Array.isArray(child)) {
      Object.assign(out, flatten(child, next));
    } else {
      out[next] = child;
    }
  }
  return out;
}

const zh = flatten(load("zh"));
const en = flatten(load("en"));
assert.deepEqual(Object.keys(en).sort(), Object.keys(zh).sort(), "zh/en key sets must match");

const placeholderPattern = /\{\{(\w+)\}\}/g;
for (const key of Object.keys(zh)) {
  const zhText = zh[key];
  const enText = en[key];
  assert.equal(typeof zhText, "string", `${key} must be a string (zh)`);
  assert.equal(typeof enText, "string", `${key} must be a string (en)`);
  assert.ok(zhText.trim().length > 0, `${key} must be non-empty (zh)`);
  assert.ok(enText.trim().length > 0, `${key} must be non-empty (en)`);
  const zhVars = [...zhText.matchAll(placeholderPattern)].map((m) => m[1]).sort();
  const enVars = [...enText.matchAll(placeholderPattern)].map((m) => m[1]).sort();
  assert.deepEqual(enVars, zhVars, `${key} placeholders must match`);
}

for (const key of [
  "classificationRemark",
  "entry.installLegacyOption",
  "entry.autofill.sourceLcsc",
  "entry.installBlank"
]) {
  assert.ok(zh[key], `missing zh key ${key}`);
  assert.ok(en[key], `missing en key ${key}`);
}

console.log(`cis-db locale parity passed (${Object.keys(zh).length} keys)`);
