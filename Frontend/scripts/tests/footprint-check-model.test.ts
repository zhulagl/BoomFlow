import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import path from "node:path";
import test from "node:test";

import type {
  FcComparison,
  FcFootprintGroup,
  FcGroupResult,
  FcInstance,
  FcParameter,
  FcPin,
  FcTemplate
} from "@/features/boomflow/types";

import {
  FC_BUILTIN_PARAM_KEYS,
  FC_BUILTIN_PARAM_META,
  FC_EN_BUILTIN_LABELS,
  FC_SOURCE_CATEGORIES,
  aggregateStatuses,
  buildProblemSummary,
  buildSyntheticFootprint,
  comparisonFacetSets,
  convertTemplateUnit,
  createNewTemplate,
  createParameterRow,
  defaultFcLayerVisibility,
  displayParameterLabel,
  effectivePinRoleOverrides,
  exposedPinLabelsFromPins,
  formatStandardRefText,
  inferParamModes,
  localizeCategory,
  localizeDatum,
  localizeReason,
  localizeStandardSource,
  localizeWarning,
  normalizeStandardRefs,
  normalizeTemplateLabelsForEditing,
  parameterDisplayUnit,
  pinEffectiveRole,
  rolePinLabels,
  standardRefsHaveContent,
  summarizeReportCategories,
  summarizeReportSources,
  validateTemplateDraft
} from "@/features/boomflow/views/footprint-check/footprint-check-model";

type LocaleTree = Record<string, unknown>;

function loadLocale(lang: "en" | "zh"): LocaleTree {
  const root = process.env.BF_FRONTEND_ROOT ?? process.cwd();
  const file = path.join(root, "src", "i18n", "locales", lang, "footprint-check.json");
  return JSON.parse(readFileSync(file, "utf8")) as LocaleTree;
}

function lookup(tree: LocaleTree, key: string): string | undefined {
  let current: unknown = tree;
  for (const part of key.split(".")) {
    if (!current || typeof current !== "object") return undefined;
    current = (current as Record<string, unknown>)[part];
  }
  return typeof current === "string" ? current : undefined;
}

function makeT(tree: LocaleTree) {
  return (key: string, options?: Record<string, unknown>): string => {
    const template = lookup(tree, key) ?? key;
    return template.replace(/\{\{(\w+)\}\}/g, (_match, name: string) => {
      const value = options?.[name];
      return value === undefined || value === null ? "" : String(value);
    });
  };
}

function flatten(tree: LocaleTree, prefix = ""): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [key, value] of Object.entries(tree)) {
    const next = prefix ? `${prefix}.${key}` : key;
    if (value && typeof value === "object") {
      Object.assign(out, flatten(value as LocaleTree, next));
    } else if (typeof value === "string") {
      out[next] = value;
    }
  }
  return out;
}

const en = loadLocale("en");
const zh = loadLocale("zh");
const tEn = makeT(en);
const tZh = makeT(zh);

function makePin(number: string, padClass: string, isMechanical = false): FcPin {
  return {
    number,
    padstack: `PS_${number}`,
    xMm: 0,
    yMm: 0,
    localXMm: 0,
    localYMm: 0,
    rotationDeg: 0,
    localRotationDeg: 0,
    isThrough: false,
    isMechanical,
    padClass,
    padWidthMm: 0.3,
    padHeightMm: 0.3,
    padFigure: "RECT",
    padShape: "rectangle",
    padValid: true,
    holeType: "NONE",
    drillDiameterMm: 0,
    drillWidthMm: 0,
    drillHeightMm: 0,
    plating: "",
    padstackUsage: ""
  };
}

function makeValidV2Template(): FcTemplate {
  const template = createNewTemplate({
    name: "QFN32 v2",
    footprintName: "QFN32",
    unit: "mm"
  });
  template.exposedPinNumbers = ["33"];
  template.pinRoleOverrides = {
    exposedPinNumbers: ["33"],
    mechanicalPinNumbers: [],
    locatingHolePinNumbers: []
  };
  template.standardRefs = normalizeStandardRefs({
    datasheet: { document: "TI QFN Datasheet", revision: "Rev B" },
    designSpec: { document: "Footprint Design Spec", version: "v1.2" }
  });
  const padWidth = createParameterRow("padWidth", "mm", []);
  padWidth.expected = 0.3;
  padWidth.tolerance = 0.05;
  const padShape = createParameterRow("padShape", "mm", []);
  padShape.expectedText = "rectangle, oblong";
  const placeBoundPresent = createParameterRow("placeBoundPresent", "mm", []);
  placeBoundPresent.expectedBool = true;
  const locatingHolePosition = createParameterRow("locatingHolePosition", "mm", []);
  locatingHolePosition.datum = "body_center";
  locatingHolePosition.targets = [
    {
      pinNumbers: ["H1"],
      expectedX: 1.5,
      expectedY: 2,
      toleranceX: 0.1,
      toleranceY: null,
      radialTolerance: null
    }
  ];
  const pin1MarkerType = createParameterRow("pin1MarkerType", "mm", [], "design_spec");
  pin1MarkerType.expectedText = "circle";
  pin1MarkerType.markerSelector = "id=g12;layer=SILKSCREEN_TOP;type=circle";
  const pin1MarkerPosition = createParameterRow("pin1MarkerPosition", "mm", [], "design_spec");
  pin1MarkerPosition.datum = "pin1";
  pin1MarkerPosition.markerSelector = pin1MarkerType.markerSelector;
  const custom = createParameterRow("custom_1", "mm", ["padWidth"], "design_spec");
  custom.label = "Custom body height";
  custom.expected = 1.2;
  custom.tolerance = 0.1;
  template.parameters = [
    padWidth,
    padShape,
    placeBoundPresent,
    locatingHolePosition,
    pin1MarkerType,
    pin1MarkerPosition,
    custom
  ];
  return template;
}

function validate(template: FcTemplate) {
  return validateTemplateDraft(template, {}, inferParamModes(template), tEn);
}

test("builtin parameter metadata covers all 66 keys with dual standard sources", () => {
  assert.equal(FC_BUILTIN_PARAM_KEYS.length, 66);
  assert.equal(Object.keys(FC_BUILTIN_PARAM_META).length, 66);
  const datasheetCategories = new Set(FC_SOURCE_CATEGORIES.datasheet);
  const designSpecCategories = new Set(FC_SOURCE_CATEGORIES.design_spec);
  for (const key of FC_BUILTIN_PARAM_KEYS) {
    const meta = FC_BUILTIN_PARAM_META[key];
    assert.ok(meta, key);
    assert.ok(FC_EN_BUILTIN_LABELS[key], key);
    if (meta.source === "datasheet") {
      assert.equal(datasheetCategories.has(meta.category), true, key);
    } else {
      assert.equal(meta.source, "design_spec", key);
      assert.equal(designSpecCategories.has(meta.category), true, key);
    }
  }
  assert.equal(FC_BUILTIN_PARAM_META.padWidth.source, "datasheet");
  assert.equal(FC_BUILTIN_PARAM_META.locatingHolePosition.kind, "point");
  assert.equal(FC_BUILTIN_PARAM_META.silkOutlinePresent.source, "design_spec");
  assert.equal(FC_BUILTIN_PARAM_META.pin1MarkerPosition.kind, "point");
  assert.equal(FC_BUILTIN_PARAM_META.refdesRotation.kind, "enum");
  assert.equal(FC_BUILTIN_PARAM_META.model3dEnvelopeZ.category, "model3d");
  assert.equal(Object.keys(FC_SOURCE_CATEGORIES.datasheet).length > 0, true);
});

test("v1 templates normalize to schemaVersion 2 with sources, roles, and standard refs", () => {
  const v1 = {
    schemaVersion: 1,
    id: "legacy-1",
    name: "Legacy QFN",
    footprintName: "QFN32",
    description: "",
    mountType: "SMD",
    pinCountExpected: 32,
    exposedPinNumbers: ["33"],
    unit: "mm",
    parameters: [
      {
        key: "padWidth",
        label: "",
        expected: 0.3,
        tolerance: 0.05,
        min: null,
        max: null,
        expectedText: "",
        unit: "mm",
        enabled: true,
        notes: ""
      },
      {
        key: "padShape",
        label: "Peripheral Pad Shape",
        expectedText: "rectangle",
        unit: "",
        enabled: true,
        notes: ""
      },
      {
        key: "custom_1",
        label: "Custom",
        expected: 1,
        tolerance: 0.1,
        unit: "mm",
        enabled: true,
        notes: ""
      }
    ],
    referenceImages: [],
    createdAt: 1,
    updatedAt: 2
  } as unknown as FcTemplate;
  const migrated = normalizeTemplateLabelsForEditing(v1);
  assert.equal(migrated.schemaVersion, 2);
  assert.deepEqual(migrated.pinRoleOverrides, {
    exposedPinNumbers: ["33"],
    mechanicalPinNumbers: [],
    locatingHolePinNumbers: []
  });
  assert.equal(standardRefsHaveContent(migrated.standardRefs), false);
  const [padWidth, padShape, custom] = migrated.parameters;
  assert.equal(padWidth.source, "datasheet");
  assert.equal(padWidth.kind, "numeric");
  assert.equal(padWidth.unit, "mm");
  assert.equal(padShape.kind, "enum");
  assert.equal(padShape.source, "datasheet");
  assert.equal(padShape.label, "");
  assert.equal(custom.source, "datasheet");
  assert.equal(custom.kind, "numeric");
  assert.deepEqual(custom.targets, []);
  assert.equal(displayParameterLabel(padShape, tEn), "Peripheral Pad Shape");
});

test("pin role overrides follow locating > mechanical > exposed priority", () => {
  const pins = [
    makePin("1", "peripheral"),
    makePin("2", "exposed"),
    makePin("3", "mechanical", true),
    makePin("4", "peripheral"),
    makePin("EP", "exposed")
  ];
  const overrides = {
    exposedPinNumbers: ["1"],
    mechanicalPinNumbers: ["2"],
    locatingHolePinNumbers: ["2", "3"]
  };
  assert.equal(pinEffectiveRole(pins[0], 0, overrides), "exposed");
  assert.equal(pinEffectiveRole(pins[1], 1, overrides), "locating_hole");
  assert.equal(pinEffectiveRole(pins[2], 2, overrides), "locating_hole");
  assert.equal(pinEffectiveRole(pins[3], 3, overrides), "peripheral");
  assert.equal(pinEffectiveRole(pins[4], 4, overrides), "peripheral");
  assert.equal(pinEffectiveRole(pins[0], 0, null), "peripheral");
  assert.equal(pinEffectiveRole(pins[1], 1, null), "exposed");
  assert.equal(pinEffectiveRole(pins[2], 2, null), "mechanical");

  const indexOverride = effectivePinRoleOverrides({
    exposedPinNumbers: [],
    pinRoleOverrides: {
      exposedPinNumbers: [],
      mechanicalPinNumbers: [],
      locatingHolePinNumbers: ["#5"]
    }
  } as unknown as FcTemplate);
  assert.equal(pinEffectiveRole(pins[4], 4, indexOverride), "locating_hole");

  assert.deepEqual(exposedPinLabelsFromPins(pins, overrides), ["1"]);
  assert.deepEqual(rolePinLabels(pins, "locating_hole", overrides), ["2", "3"]);
  assert.deepEqual(rolePinLabels(pins, "mechanical", overrides), []);
});

test("v2 template validation accepts a complete dual-source draft", () => {
  const template = makeValidV2Template();
  const result = validate(template);
  assert.equal(result.valid, true);
  assert.deepEqual(result.global, []);
  assert.deepEqual(result.parameterIssues, template.parameters.map(() => []));
  assert.equal(parameterDisplayUnit(template.parameters[0], "mm"), "mm");
});

test("v2 template validation rejects invalid custom, boolean, point, marker, role, and ref rules", () => {
  const clone = () => makeValidV2Template();

  const customNonNumeric = clone();
  const custom = customNonNumeric.parameters[6];
  custom.kind = "point";
  assert.ok(
    validate(customNonNumeric).parameterIssues[6].includes(
      "Custom parameters only support the numeric kind."
    )
  );

  const customNoSource = clone();
  customNoSource.parameters[6].source = "unspecified";
  assert.ok(
    validate(customNoSource).parameterIssues[6].includes(
      "Custom parameters must specify a standard source."
    )
  );

  const booleanMissing = clone();
  booleanMissing.parameters[2].expectedBool = null;
  assert.ok(
    validate(booleanMissing).parameterIssues[2].includes(
      "Expected value must be true or false."
    )
  );

  const badDatum = clone();
  badDatum.parameters[3].datum = "unknown_datum";
  assert.ok(
    validate(badDatum).parameterIssues[3].some((msg) =>
      msg.includes("Datum is invalid.")
    )
  );

  const missingPinNumbers = clone();
  missingPinNumbers.parameters[3].targets[0].pinNumbers = [];
  assert.ok(
    validate(missingPinNumbers).parameterIssues[3].some((msg) =>
      msg.includes("require pin numbers on each target")
    )
  );

  const badSelector = clone();
  badSelector.parameters[4].markerSelector = "foo=bar";
  badSelector.parameters[5].markerSelector = "foo=bar";
  assert.ok(
    validate(badSelector).parameterIssues[4].some((msg) =>
      msg.includes("Marker selector syntax is invalid")
    )
  );

  const selectorMismatch = clone();
  selectorMismatch.parameters[5].markerSelector =
    "id=g13;layer=SILKSCREEN_TOP;type=marker";
  assert.ok(
    validate(selectorMismatch).parameterIssues[5].includes(
      "All Pin 1 marker rules must use the same marker selector."
    )
  );

  const selectorWrongKey = clone();
  selectorWrongKey.parameters[0].markerSelector = "id=g1";
  assert.ok(
    validate(selectorWrongKey).parameterIssues[0].includes(
      "Marker selector is only valid for Pin 1 marker rules."
    )
  );

  const roleConflict = clone();
  roleConflict.pinRoleOverrides.mechanicalPinNumbers = ["33"];
  assert.ok(
    validate(roleConflict).global.includes(
      "Pin 33 is assigned to multiple roles: Exposed Pad Pins / Mechanical Pins."
    )
  );

  const longRef = clone();
  longRef.standardRefs.datasheet.document = "X".repeat(301);
  assert.ok(
    validate(longRef).global.some((msg) =>
      msg.includes("Document must be at most 300 characters.")
    )
  );
});

test("unit conversion converts numeric and point coordinates but not scale", () => {
  const template = createNewTemplate({ name: "Conv", footprintName: "QFN", unit: "mm" });
  const padWidth = createParameterRow("padWidth", "mm", []);
  padWidth.expected = 1;
  padWidth.tolerance = 0.1;
  const position = createParameterRow("locatingHolePosition", "mm", []);
  position.datum = "body_center";
  position.targets = [
    {
      pinNumbers: ["H1"],
      expectedX: 1,
      expectedY: 2,
      toleranceX: 0.1,
      toleranceY: null,
      radialTolerance: 0.2
    }
  ];
  const scale = createParameterRow("model3dScale", "mm", []);
  scale.expected = 1;
  template.parameters = [padWidth, position, scale];
  const converted = convertTemplateUnit(template, "mil");
  assert.equal(converted.unit, "mil");
  assert.ok(Math.abs((converted.parameters[0].expected ?? 0) - 39.3700787) < 1e-4);
  assert.ok(Math.abs((converted.parameters[0].tolerance ?? 0) - 3.937) < 0.01);
  const convertedPoint = converted.parameters[1];
  assert.equal(convertedPoint.unit, "mil");
  assert.ok(Math.abs((convertedPoint.targets[0].expectedX ?? 0) - 39.3700787) < 1e-4);
  assert.ok(Math.abs((convertedPoint.targets[0].radialTolerance ?? 0) - 7.874) < 0.01);
  assert.equal(converted.parameters[2].expected, 1);
  assert.equal(converted.parameters[2].unit, "");
  assert.equal(formatStandardRefText(normalizeStandardRefs({ datasheet: { document: "A" } }).datasheet), "A");
});

test("filtering facets, status aggregation, and report summaries group by source and category", () => {
  const comparisons: Array<Pick<FcComparison, "standardSource" | "category" | "status">> = [
    { standardSource: "datasheet", category: "electrical", status: "pass" },
    { standardSource: "datasheet", category: "locating_hole", status: "review" },
    { standardSource: "design_spec", category: "refdes", status: "fail" },
    { standardSource: "design_spec", category: "pin1_marker", status: "not_checked" }
  ];
  const facets = comparisonFacetSets(comparisons);
  assert.deepEqual([...facets.sources].sort(), ["datasheet", "design_spec"]);
  assert.deepEqual(
    [...facets.categories].sort(),
    ["electrical", "locating_hole", "pin1_marker", "refdes"]
  );

  const groups = [
    {
      bound: true,
      comparisons,
      warnings: [
        {
          code: "unconfigured_category",
          category: "locating_hole",
          pins: ["H1"],
          detail: ""
        }
      ]
    },
    { bound: false, comparisons: [], warnings: [] }
  ] as unknown as Array<Pick<FcGroupResult, "bound" | "comparisons" | "warnings">>;

  assert.deepEqual(summarizeReportSources(groups), [
    { source: "datasheet", total: 2, pass: 1, fail: 0, review: 1, unable: 0, notChecked: 0 },
    { source: "design_spec", total: 2, pass: 0, fail: 1, review: 0, unable: 0, notChecked: 1 }
  ]);
  assert.deepEqual(summarizeReportCategories(groups), [
    { category: "electrical", configured: 1, issues: 0, warnings: 0 },
    { category: "locating_hole", configured: 1, issues: 1, warnings: 1 },
    { category: "refdes", configured: 1, issues: 1, warnings: 0 },
    { category: "pin1_marker", configured: 1, issues: 0, warnings: 0 }
  ]);

  assert.equal(aggregateStatuses(["pass", "unable", "review"]), "review");
  assert.equal(aggregateStatuses(["pass", "not_checked", "unable"]), "unable");
  assert.equal(aggregateStatuses(["pass"]), "pass");
  assert.equal(aggregateStatuses([]), "not_checked");

  assert.equal(localizeStandardSource("datasheet", tEn), "Datasheet");
  assert.equal(localizeStandardSource("design_spec", tZh), "封装设计规范");
  assert.equal(localizeCategory("pin1_marker", tEn), "Pin 1 Marker");
  assert.equal(localizeDatum("pin:3", tEn), "Pin 3");
  assert.equal(localizeDatum("body_center", tZh), "本体中心");
  assert.equal(
    localizeWarning(
      { code: "unconfigured_category", category: "locating_hole", pins: ["H1"], detail: "" },
      tEn
    ),
    "Locating Holes (H1) detected, but no checks are configured for this category."
  );
  assert.equal(
    localizeReason("position_out_of_tolerance", "dx=0.12", tEn),
    "Position is outside the allowed tolerance. dx=0.12"
  );
});

test("problem summary includes status, standard reason text, and manual override", () => {
  const group = {
    footprintName: "QFN32",
    refdes: ["U10", "U11"]
  } as unknown as FcFootprintGroup;
  const comparison = {
    key: "refdesRotation",
    label: "Refdes Rotation",
    kind: "enum",
    source: "auto",
    expectedDisplay: "90",
    measuredDisplay: "0",
    measuredText: "",
    status: "fail",
    autoStatus: "fail",
    reasonCode: "refdes_rotation_mismatch",
    reasonDetail: "",
    overridden: null
  } as unknown as FcComparison;
  const summary = buildProblemSummary(
    group,
    { status: "fail", specName: "Spec A", comparisons: [comparison] },
    tEn
  );
  assert.ok(summary.includes("QFN32 [Fail]"));
  assert.ok(summary.includes("- Refdes Rotation: Fail | Expected 90 | Measured 0 | Refdes rotation does not match the expected value."));
});

test("synthetic footprint includes package geometry paths and refdes texts", () => {
  const group = {
    footprintName: "TEST",
    symbolName: "PACKAGE",
    pins: [makePin("1", "peripheral")],
    instances: [
      {
        refdes: "U1",
        layer: "TOP",
        xMm: 0,
        yMm: 0,
        rotationDeg: 0,
        mirrored: false,
        texts: [
          {
            refdes: "U1",
            layer: "REF DES/SILKSCREEN_TOP",
            text: "U1",
            xMm: 0,
            yMm: 1,
            rotationDeg: 0,
            mirrored: false,
            bbox: { minXMm: -0.6, minYMm: 0.5, maxXMm: 0.6, maxYMm: 1.5 },
            hasBbox: true,
            heightMm: 1,
            lineWidthMm: 0.15,
            widthMm: 1.2,
            charSpaceMm: 0,
            metricsValid: true
          }
        ]
      }
    ],
    packageGeometry: [
      {
        id: "g1",
        layer: "PACKAGE GEOMETRY/SILKSCREEN_TOP",
        side: "TOP",
        objectKind: "LINE",
        bbox: { minXMm: -2, minYMm: -2, maxXMm: 2, maxYMm: 2 },
        segments: [
          {
            kind: "LINE",
            x1Mm: -2,
            y1Mm: -2,
            x2Mm: 2,
            y2Mm: -2,
            widthMm: 0.15,
            isCircle: false,
            centerXMm: null,
            centerYMm: null,
            radiusMm: null
          }
        ],
        segmentCount: 1,
        truncated: false,
        shapeOnly: false,
        isCircle: false
      }
    ]
  } as unknown as FcFootprintGroup;
  const footprint = buildSyntheticFootprint(group);
  assert.equal(footprint.paths.length, 1);
  assert.equal(footprint.paths[0].group, "silk");
  assert.equal(footprint.texts.length, 1);
  assert.equal(footprint.texts[0].text, "U1");
  assert.equal(footprint.texts[0].isSilk, true);
  assert.ok(footprint.counts.silk >= 1);
  assert.ok(footprint.counts.text >= 1);
  const visibility = defaultFcLayerVisibility();
  assert.equal(visibility.placeBound, true);
  assert.equal(visibility.assembly, true);
  assert.equal(visibility.silk, true);
  assert.equal(visibility.text, true);
});

test("English and Chinese locales have identical keys and interpolation placeholders", () => {
  const flatEn = flatten(en);
  const flatZh = flatten(zh);
  assert.deepEqual(Object.keys(flatEn).sort(), Object.keys(flatZh).sort());
  const placeholderPattern = /\{\{(\w+)\}\}/g;
  for (const key of Object.keys(flatEn)) {
    const enVars = [...flatEn[key].matchAll(placeholderPattern)].map((m) => m[1]).sort();
    const zhVars = [...flatZh[key].matchAll(placeholderPattern)].map((m) => m[1]).sort();
    assert.deepEqual(enVars, zhVars, key);
  }
  for (const key of FC_BUILTIN_PARAM_KEYS) {
    assert.ok(flatEn[`params.${key}`], `params.${key}`);
    assert.ok(flatZh[`params.${key}`], `params.${key}`);
  }
  for (const key of [
    "electrical",
    "exposed",
    "locating_hole",
    "mechanical_pin",
    "body",
    "model3d",
    "silk_outline",
    "pin1_marker",
    "refdes",
    "origin",
    "custom",
    "mount"
  ]) {
    assert.ok(flatEn[`categories.${key}`], `categories.${key}`);
    assert.ok(flatZh[`categories.${key}`], `categories.${key}`);
  }
});
