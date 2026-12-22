import assert from "node:assert/strict";
import test from "node:test";

import type { CisColumnMeta, CisExportTableResponse } from "@/features/boomflow/types";
import {
  buildCisExportFileData,
  buildCisExportFileName,
  buildCisExportMatrix
} from "@/features/boomflow/views/cis-db/cis-db-export";

function column(name: string): CisColumnMeta {
  return {
    name,
    columnType: "varchar(255)",
    dataType: "varchar",
    maxLength: 255,
    nullable: true,
    defaultValue: null,
    extra: "",
    columnKey: "",
    enumValues: [],
    characterSet: "gbk",
    comment: null
  };
}

function sampleResponse(): CisExportTableResponse {
  return {
    table: "二极管",
    charset: "gbk",
    columns: [column("ID"), column("原厂料号"), column("备注")],
    rows: [
      { ID: "1", 原厂料号: 'MMSZ4702, "A"', 备注: "line1\nline2" },
      { ID: "2", 原厂料号: "BZT52C5V1", 备注: null }
    ],
    total: 2
  };
}

test("buildCisExportMatrix maps columns in schema order and converts null to blank", () => {
  const matrix = buildCisExportMatrix(sampleResponse());
  assert.deepEqual(matrix.headers, ["ID", "原厂料号", "备注"]);
  assert.deepEqual(matrix.rows, [
    ["1", 'MMSZ4702, "A"', "line1\nline2"],
    ["2", "BZT52C5V1", ""]
  ]);
});

test("buildCisExportFileName sanitizes unsafe characters and timestamps", () => {
  const now = new Date(2026, 11, 22, 15, 30, 45);
  assert.equal(
    buildCisExportFileName("二极管", "xlsx", now),
    "cis_二极管_20261222_153045.xlsx"
  );
  const unsafe = buildCisExportFileName(' a/b:c*? . ', "csv", now);
  assert.equal(unsafe, "cis_a_b_c__20261222_153045.csv");
  assert.equal(buildCisExportFileName("...", "csv", now), "cis_cis_table_20261222_153045.csv");
});

test("CSV export uses UTF-8 BOM and RFC4180 escaping", () => {
  const now = new Date(2026, 11, 22, 15, 30, 45);
  const file = buildCisExportFileData(sampleResponse(), "csv", now);
  assert.equal(file.format, "csv");
  assert.equal(file.defaultFileName, "cis_二极管_20261222_153045.csv");
  assert.equal(file.mimeType, "text/csv;charset=utf-8");
  assert.ok(file.format === "csv");
  assert.ok(file.csvContent.startsWith("\uFEFF"));
  assert.equal(
    file.csvContent,
    '\uFEFFID,原厂料号,备注\r\n1,"MMSZ4702, ""A""","line1\nline2"\r\n2,BZT52C5V1,'
  );
});

test("XLSX export produces a ZIP workbook honoring the response columns", () => {
  const now = new Date(2026, 11, 22, 15, 30, 45);
  const file = buildCisExportFileData(sampleResponse(), "xlsx", now);
  assert.equal(file.format, "xlsx");
  assert.equal(file.defaultFileName, "cis_二极管_20261222_153045.xlsx");
  assert.equal(
    file.mimeType,
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
  );
  assert.ok(file.format === "xlsx");
  assert.equal(file.bytes[0], 0x50);
  assert.equal(file.bytes[1], 0x4b);
  const decoded = new TextDecoder().decode(file.bytes);
  assert.ok(decoded.includes("原厂料号"));
  assert.ok(decoded.includes("BZT52C5V1"));
});
