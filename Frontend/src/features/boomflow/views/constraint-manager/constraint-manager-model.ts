import type {
  CmClassClassRule,
  CmConstraintValue,
  CmCurrentContext,
  CmDiffPairAutoRule,
  CmDiffPairExplicit,
  CmElectricalCset,
  CmLayerConstraints,
  CmNetClass,
  CmPhysicalCset,
  CmSnapshotInfo,
  CmSpacingCset,
  CmTemplate
} from "@/features/boomflow/types";

export const CM_SCHEMA_VERSION = 1;
export const CM_MAX_NAME_CHARS = 80;
export const CM_MAX_IMPORT_BYTES = 4_000_000;

export const CM_DOMAIN_OPTIONS = ["physical", "spacing", "electrical"] as const;

const OBJECT_NAME_RE = /^[A-Za-z0-9_-]+$/;
const NUMBER_RE = /^[-+]?[0-9]+([.][0-9]+)?([eE][-+]?[0-9]+)?$/;
const RUST_TRIM_RE =
  /^[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+|[\t\n\v\f\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+$/g;
const CM_DOMAIN_SET = new Set<string>(CM_DOMAIN_OPTIONS);

function trimRustText(value: string): string {
  return value.replace(RUST_TRIM_RE, "");
}

function hasControlCharacters(value: string): boolean {
  for (const ch of value) {
    const code = ch.codePointAt(0)!;
    if (code <= 0x1f || (code >= 0x7f && code <= 0x9f)) return true;
  }
  return false;
}

export function createNewTemplate(name = "New CM Template"): CmTemplate {
  return {
    schemaVersion: CM_SCHEMA_VERSION,
    id: "",
    name,
    description: "",
    source: "custom",
    sourceDesign: "",
    netClasses: [],
    physicalCsets: [],
    spacingCsets: [],
    electricalCsets: [],
    classClassRules: [],
    diffPairAuto: [],
    diffPairExplicit: [],
    createdAt: 0,
    updatedAt: 0
  };
}

export function cloneCmTemplate(template: CmTemplate): CmTemplate {
  return JSON.parse(JSON.stringify(template)) as CmTemplate;
}

export function templateFingerprint(template: CmTemplate): string {
  return JSON.stringify({
    name: template.name.trim(),
    description: template.description.trim(),
    netClasses: template.netClasses,
    physicalCsets: template.physicalCsets,
    spacingCsets: template.spacingCsets,
    electricalCsets: template.electricalCsets,
    classClassRules: template.classClassRules,
    diffPairAuto: template.diffPairAuto,
    diffPairExplicit: template.diffPairExplicit
  });
}

export function templateToImportJson(template: CmTemplate): string {
  return JSON.stringify(template, null, 2);
}

export function patternsToText(patterns: string[]): string {
  return patterns.join("\n");
}

export function textToPatterns(text: string): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const raw of text.split(/\r?\n/)) {
    const value = trimRustText(raw);
    if (!value) continue;
    const key = value.toUpperCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(value);
  }
  return out;
}

export function viasToText(vias: string[]): string {
  return vias.join(", ");
}

export function textToVias(text: string): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const raw of text.split(/[\r\n,;]+/)) {
    const value = trimRustText(raw);
    if (!value) continue;
    const key = value.toUpperCase();
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(value);
  }
  return out;
}

export function createConstraintValue(
  overrides: Partial<CmConstraintValue> = {}
): CmConstraintValue {
  return { name: "", value: "", ...overrides };
}

export function createLayerConstraints(
  layer = "TOP",
  overrides: Partial<CmLayerConstraints> = {}
): CmLayerConstraints {
  return {
    layer,
    values: [createConstraintValue({ name: "width_min", value: "5" })],
    ...overrides
  };
}

export function createNetClass(overrides: Partial<CmNetClass> = {}): CmNetClass {
  return {
    name: "NEW_CLASS",
    domains: ["spacing"],
    memberPatterns: [],
    physicalCset: "",
    spacingCset: "",
    electricalCset: "",
    ...overrides
  };
}

export function createPhysicalCset(overrides: Partial<CmPhysicalCset> = {}): CmPhysicalCset {
  return {
    name: "NEW_PHYSICAL",
    layers: [createLayerConstraints("TOP")],
    vias: [],
    ...overrides
  };
}

export function createSpacingCset(overrides: Partial<CmSpacingCset> = {}): CmSpacingCset {
  return {
    name: "NEW_SPACING",
    layers: [
      createLayerConstraints("TOP", {
        values: [createConstraintValue({ name: "line_line", value: "5" })]
      })
    ],
    ...overrides
  };
}

export function createElectricalCset(
  overrides: Partial<CmElectricalCset> = {}
): CmElectricalCset {
  return {
    name: "NEW_ELECTRICAL",
    values: [createConstraintValue({ name: "IMPEDANCE_RULE", value: "ALL:ALL:50:10%" })],
    ...overrides
  };
}

export function createClassClassRule(overrides: Partial<CmClassClassRule> = {}): CmClassClassRule {
  return { class1: "", class2: "", spacingCset: "", ...overrides };
}

export function createDiffPairAutoRule(
  overrides: Partial<CmDiffPairAutoRule> = {}
): CmDiffPairAutoRule {
  return {
    prefix: "",
    posSuffix: "+",
    negSuffix: "-",
    physicalCset: "",
    spacingCset: "",
    ...overrides
  };
}

export function createDiffPairExplicit(
  overrides: Partial<CmDiffPairExplicit> = {}
): CmDiffPairExplicit {
  return {
    name: "",
    posNet: "",
    negNet: "",
    physicalCset: "",
    spacingCset: "",
    ...overrides
  };
}

export interface CmValidation {
  nameError: string | null;
  templateErrors: string[];
  netClassIssues: Record<number, string[]>;
  physicalIssues: Record<number, string[]>;
  spacingIssues: Record<number, string[]>;
  electricalIssues: Record<number, string[]>;
  classClassIssues: Record<number, string[]>;
  diffAutoIssues: Record<number, string[]>;
  diffExplicitIssues: Record<number, string[]>;
  valid: boolean;
}

type Translate = (key: string, options?: Record<string, unknown>) => string;

function pushIssue(map: Record<number, string[]>, index: number, message: string) {
  const list = map[index];
  if (list) list.push(message);
  else map[index] = [message];
}

function isObjectName(value: string): boolean {
  return OBJECT_NAME_RE.test(value) && value.length <= 64;
}

function isDEFAULT(value: string): boolean {
  return trimRustText(value).toUpperCase() === "DEFAULT";
}

function isNumericOrBool(value: string): boolean {
  const trimmed = trimRustText(value);
  if (NUMBER_RE.test(trimmed)) return Number.isFinite(Number(trimmed));
  return ["true", "false", "t", "nil"].includes(trimmed.toLowerCase());
}

function isBoundedAscii(value: string, maxChars: number): boolean {
  let count = 0;
  for (const ch of value) {
    count += 1;
    if (count > maxChars || ch.codePointAt(0)! > 0x7f) return false;
  }
  return true;
}

function isValidConstraintName(value: string): boolean {
  return value.length > 0 && isBoundedAscii(value, 128);
}

function isValidConstraintValueText(value: string): boolean {
  return value.length > 0 && isBoundedAscii(value, 256);
}

function isValidPatternToken(value: string): boolean {
  const trimmed = trimRustText(value);
  let count = 0;
  for (const ch of trimmed) {
    const code = ch.codePointAt(0)!;
    if (code > 0x7f || code < 0x20 || code === 0x7f) return false;
    count += 1;
    if (count > 160) return false;
  }
  return count > 0;
}

function validateCsetName(
  name: string,
  kind: "physical" | "spacing" | "electrical",
  map: Record<number, string[]>,
  index: number,
  t: Translate
) {
  const trimmed = trimRustText(name);
  if (!trimmed) {
    pushIssue(map, index, t(`validation.${kind}.nameRequired`));
  } else if (!isObjectName(trimmed)) {
    pushIssue(map, index, t(`validation.${kind}.nameInvalid`));
  } else if (isDEFAULT(trimmed)) {
    pushIssue(map, index, t(`validation.${kind}.nameDefault`));
  }
}

function validateLayers(
  layers: CmLayerConstraints[],
  kind: "physical" | "spacing",
  map: Record<number, string[]>,
  index: number,
  t: Translate
) {
  const seenLayers = new Set<string>();
  layers.forEach((layer, layerIndex) => {
    const name = trimRustText(layer.layer);
    if (!name) {
      pushIssue(map, index, t(`validation.${kind}.layerNameRequired`, { index: layerIndex + 1 }));
    } else if (!isValidConstraintName(name)) {
      pushIssue(map, index, t(`validation.${kind}.layerNameInvalid`, { layer: name }));
    }
    if (name && !seenLayers.has(name.toUpperCase())) {
      seenLayers.add(name.toUpperCase());
    } else if (name) {
      pushIssue(map, index, t(`validation.${kind}.layerDuplicate`, { name }));
    }
    if (layer.values.length === 0) {
      pushIssue(map, index, t(`validation.${kind}.layerValuesRequired`, { layer: name || layerIndex + 1 }));
    }
    const seenValues = new Set<string>();
    layer.values.forEach((value, valueIndex) => {
      const vName = trimRustText(value.name);
      const vValue = trimRustText(value.value);
      if (!vName) {
        pushIssue(
          map,
          index,
          t(`validation.${kind}.valueNameRequired`, { layer: name || layerIndex + 1, index: valueIndex + 1 })
        );
      } else {
        if (!isValidConstraintName(vName)) {
          pushIssue(
            map,
            index,
            t(`validation.${kind}.valueNameInvalid`, {
              layer: name || layerIndex + 1,
              index: valueIndex + 1,
              name: vName
            })
          );
        }
        if (vName.toLowerCase() === "vias") {
          pushIssue(
            map,
            index,
            t(`validation.${kind}.valueViasReserved`, { layer: name || layerIndex + 1 })
          );
        } else if (seenValues.has(vName.toUpperCase())) {
          pushIssue(
            map,
            index,
            t(`validation.${kind}.valueDuplicate`, { layer: name || layerIndex + 1, name: vName })
          );
        } else {
          seenValues.add(vName.toUpperCase());
        }
      }
      if (!vValue) {
        pushIssue(map, index, t(`validation.${kind}.valueRequired`, { name: vName || valueIndex + 1 }));
      } else if (!isValidConstraintValueText(vValue)) {
        pushIssue(
          map,
          index,
          t(`validation.${kind}.valueAsciiInvalid`, { name: vName || valueIndex + 1 })
        );
      } else if (!isNumericOrBool(vValue)) {
        pushIssue(map, index, t(`validation.${kind}.valueInvalid`, { name: vName || valueIndex + 1 }));
      }
    });
  });
}

export function validateTemplate(template: CmTemplate, t: Translate): CmValidation {
  const netClassIssues: Record<number, string[]> = {};
  const physicalIssues: Record<number, string[]> = {};
  const spacingIssues: Record<number, string[]> = {};
  const electricalIssues: Record<number, string[]> = {};
  const classClassIssues: Record<number, string[]> = {};
  const diffAutoIssues: Record<number, string[]> = {};
  const diffExplicitIssues: Record<number, string[]> = {};
  const templateErrors: string[] = [];
  let nameError: string | null = null;

  const name = trimRustText(template.name);
  if (!name) nameError = t("validation.nameRequired");
  else if (Array.from(name).length > CM_MAX_NAME_CHARS) {
    nameError = t("validation.nameTooLong", { max: CM_MAX_NAME_CHARS });
  } else if (hasControlCharacters(name)) {
    nameError = t("validation.nameInvalid");
  }

  if (template.schemaVersion !== CM_SCHEMA_VERSION) {
    templateErrors.push(t("validation.schemaUnsupported", { version: template.schemaVersion }));
  }
  const description = trimRustText(template.description);
  if (Array.from(description).length > 2000) {
    templateErrors.push(t("validation.descriptionTooLong", { max: 2000 }));
  }
  if (hasControlCharacters(description)) {
    templateErrors.push(t("validation.descriptionInvalid"));
  }
  if (template.netClasses.length > 200) {
    templateErrors.push(t("validation.netClass.tooMany"));
  }
  if (template.physicalCsets.length > 200) {
    templateErrors.push(t("validation.physical.tooMany"));
  }
  if (template.spacingCsets.length > 200) {
    templateErrors.push(t("validation.spacing.tooMany"));
  }
  if (template.electricalCsets.length > 200) {
    templateErrors.push(t("validation.electrical.tooMany"));
  }
  if (template.classClassRules.length > 500) {
    templateErrors.push(t("validation.classClass.tooMany"));
  }
  if (template.diffPairAuto.length > 300) {
    templateErrors.push(t("validation.diffAuto.tooMany"));
  }
  if (template.diffPairExplicit.length > 500) {
    templateErrors.push(t("validation.diffExplicit.tooMany"));
  }

  const netClassSeen = new Map<string, number>();
  template.netClasses.forEach((item, index) => {
    const trimmed = trimRustText(item.name);
    if (!trimmed) pushIssue(netClassIssues, index, t("validation.netClass.nameRequired"));
    else if (!isObjectName(trimmed)) pushIssue(netClassIssues, index, t("validation.netClass.nameInvalid"));
    else {
      const key = trimmed.toUpperCase();
      const first = netClassSeen.get(key);
      if (first === undefined) netClassSeen.set(key, index);
      else pushIssue(netClassIssues, index, t("validation.netClass.nameDuplicate", { name: trimmed }));
    }
    const validDomains = new Set<string>();
    let unknownDomain = "";
    for (const raw of item.domains) {
      const domain = trimRustText(raw);
      if (!domain) continue;
      const lower = domain.toLowerCase();
      if (CM_DOMAIN_SET.has(lower)) validDomains.add(lower);
      else unknownDomain = domain;
    }
    if (unknownDomain) {
      pushIssue(netClassIssues, index, t("validation.netClass.domainInvalid", { domain: unknownDomain }));
    }
    if (validDomains.size === 0 && !unknownDomain) {
      pushIssue(netClassIssues, index, t("validation.netClass.domainsRequired"));
    }
    for (const [key, value] of [
      ["physical", item.physicalCset],
      ["spacing", item.spacingCset],
      ["electrical", item.electricalCset]
    ] as const) {
      const label = t(`domains.${key}`);
      const ref = trimRustText(value);
      if (!ref) continue;
      if (!isObjectName(ref)) {
        pushIssue(netClassIssues, index, t("validation.netClass.csetInvalid", { label, value: ref }));
      } else if (isDEFAULT(ref)) {
        pushIssue(netClassIssues, index, t("validation.netClass.csetDefault", { label }));
      }
    }
    if (item.memberPatterns.length > 300) {
      pushIssue(netClassIssues, index, t("validation.netClass.patternsTooMany"));
    }
    for (const pattern of item.memberPatterns) {
      const trimmedPattern = trimRustText(pattern);
      if (Array.from(trimmedPattern).length > 160) {
        pushIssue(netClassIssues, index, t("validation.netClass.patternTooLong"));
      } else if (!isValidPatternToken(trimmedPattern)) {
        pushIssue(netClassIssues, index, t("validation.netClass.patternInvalid", { pattern: trimmedPattern }));
      }
    }
  });

  const physicalSeen = new Map<string, number>();
  template.physicalCsets.forEach((item, index) => {
    validateCsetName(item.name, "physical", physicalIssues, index, t);
    const key = trimRustText(item.name).toUpperCase();
    if (key) {
      const first = physicalSeen.get(key);
      if (first === undefined) physicalSeen.set(key, index);
      else if (key !== "DEFAULT") pushIssue(physicalIssues, index, t("validation.physical.nameDuplicate", { name: trimRustText(item.name) }));
    }
    const hasVias = item.vias.some((raw) => trimRustText(raw).length > 0);
    if (item.layers.length === 0 && !hasVias) {
      pushIssue(physicalIssues, index, t("validation.physical.contentRequired"));
    }
    validateLayers(item.layers, "physical", physicalIssues, index, t);
    const seenVias = new Set<string>();
    for (const raw of item.vias) {
      const via = trimRustText(raw);
      if (!via) continue;
      const viaKey = via.toUpperCase();
      if (seenVias.has(viaKey)) {
        pushIssue(physicalIssues, index, t("validation.physical.viaDuplicate", { name: via }));
      } else if (!isValidPatternToken(via)) {
        pushIssue(physicalIssues, index, t("validation.physical.viaInvalid", { name: via }));
      }
      seenVias.add(viaKey);
    }
    if (seenVias.size > 200) {
      pushIssue(physicalIssues, index, t("validation.physical.viasTooMany"));
    }
  });

  const spacingSeen = new Map<string, number>();
  template.spacingCsets.forEach((item, index) => {
    validateCsetName(item.name, "spacing", spacingIssues, index, t);
    const key = trimRustText(item.name).toUpperCase();
    if (key) {
      const first = spacingSeen.get(key);
      if (first === undefined) spacingSeen.set(key, index);
      else if (key !== "DEFAULT") pushIssue(spacingIssues, index, t("validation.spacing.nameDuplicate", { name: trimRustText(item.name) }));
    }
    if (item.layers.length === 0) {
      pushIssue(spacingIssues, index, t("validation.spacing.layersRequired"));
    }
    validateLayers(item.layers, "spacing", spacingIssues, index, t);
  });

  const elecSeen = new Map<string, number>();
  template.electricalCsets.forEach((item, index) => {
    validateCsetName(item.name, "electrical", electricalIssues, index, t);
    const key = trimRustText(item.name).toUpperCase();
    if (key) {
      const first = elecSeen.get(key);
      if (first === undefined) elecSeen.set(key, index);
      else if (key !== "DEFAULT") pushIssue(electricalIssues, index, t("validation.electrical.nameDuplicate", { name: trimRustText(item.name) }));
    }
    if (item.values.length === 0) {
      pushIssue(electricalIssues, index, t("validation.electrical.valuesRequired"));
    }
    const seenValues = new Set<string>();
    item.values.forEach((value, valueIndex) => {
      const vName = trimRustText(value.name);
      const vValue = trimRustText(value.value);
      if (!vName) {
        pushIssue(electricalIssues, index, t("validation.electrical.valueNameRequired", { index: valueIndex + 1 }));
      } else {
        if (!isValidConstraintName(vName)) {
          pushIssue(
            electricalIssues,
            index,
            t("validation.electrical.valueNameInvalid", { index: valueIndex + 1, name: vName })
          );
        }
        if (vName.toLowerCase() === "vias") {
          pushIssue(
            electricalIssues,
            index,
            t("validation.electrical.valueViasReserved", { index: valueIndex + 1 })
          );
        } else if (seenValues.has(vName.toUpperCase())) {
          pushIssue(electricalIssues, index, t("validation.electrical.valueDuplicate", { name: vName }));
        } else {
          seenValues.add(vName.toUpperCase());
        }
      }
      if (!vValue) {
        pushIssue(electricalIssues, index, t("validation.electrical.valueRequired", { name: vName || valueIndex + 1 }));
      } else if (!isValidConstraintValueText(vValue)) {
        pushIssue(
          electricalIssues,
          index,
          t("validation.electrical.valueAsciiInvalid", { name: vName || valueIndex + 1 })
        );
      }
    });
  });

  const ccSeen = new Set<string>();
  template.classClassRules.forEach((item, index) => {
    const c1 = trimRustText(item.class1);
    const c2 = trimRustText(item.class2);
    const cset = trimRustText(item.spacingCset);
    if (!c1 || !isObjectName(c1)) pushIssue(classClassIssues, index, t("validation.classClass.class1Required"));
    if (!c2 || !isObjectName(c2)) pushIssue(classClassIssues, index, t("validation.classClass.class2Required"));
    if (c1 && c2 && c1.toUpperCase() === c2.toUpperCase()) {
      pushIssue(classClassIssues, index, t("validation.classClass.sameClass"));
    }
    if (!cset || !isObjectName(cset) || isDEFAULT(cset)) {
      pushIssue(classClassIssues, index, t("validation.classClass.spacingRequired"));
    }
    if (c1 && c2 && c1.toUpperCase() !== c2.toUpperCase()) {
      const key = [c1.toUpperCase(), c2.toUpperCase()].sort().join("|");
      if (ccSeen.has(key)) pushIssue(classClassIssues, index, t("validation.classClass.duplicate"));
      ccSeen.add(key);
    }
  });

  const autoSeen = new Set<string>();
  template.diffPairAuto.forEach((item, index) => {
    const prefix = trimRustText(item.prefix);
    const pos = trimRustText(item.posSuffix);
    const neg = trimRustText(item.negSuffix);
    const prefixInvalid =
      prefix.length > 80 ||
      Array.from(prefix).some((ch) => {
        const code = ch.charCodeAt(0);
        return code > 0x7f || code < 0x20 || code === 0x7f;
      });
    if (prefixInvalid) pushIssue(diffAutoIssues, index, t("validation.diffAuto.prefixInvalid"));
    if (!pos) pushIssue(diffAutoIssues, index, t("validation.diffAuto.posRequired"));
    else if (!isValidPatternToken(pos)) {
      pushIssue(diffAutoIssues, index, t("validation.diffAuto.posInvalid"));
    }
    if (!neg) pushIssue(diffAutoIssues, index, t("validation.diffAuto.negRequired"));
    else if (!isValidPatternToken(neg)) {
      pushIssue(diffAutoIssues, index, t("validation.diffAuto.negInvalid"));
    }
    if (pos && neg && pos.toUpperCase() === neg.toUpperCase()) {
      pushIssue(diffAutoIssues, index, t("validation.diffAuto.suffixSame"));
    }
    for (const [key, value] of [
      ["physical", item.physicalCset],
      ["spacing", item.spacingCset]
    ] as const) {
      const ref = trimRustText(value);
      if (ref && (!isObjectName(ref) || isDEFAULT(ref))) {
        pushIssue(
          diffAutoIssues,
          index,
          t("validation.diffAuto.csetInvalid", { label: t(`domains.${key}`), value: ref })
        );
      }
    }
    if (pos && neg) {
      const key = `${trimRustText(item.prefix).toUpperCase()}|${pos.toUpperCase()}|${neg.toUpperCase()}`;
      if (autoSeen.has(key)) pushIssue(diffAutoIssues, index, t("validation.diffAuto.duplicate"));
      autoSeen.add(key);
    }
  });

  const explicitSeen = new Set<string>();
  template.diffPairExplicit.forEach((item, index) => {
    const pairName = trimRustText(item.name);
    const pos = trimRustText(item.posNet);
    const neg = trimRustText(item.negNet);
    if (!pairName) pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.nameRequired"));
    else if (!isObjectName(pairName)) pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.nameInvalid"));
    else if (explicitSeen.has(pairName.toUpperCase())) {
      pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.nameDuplicate", { name: pairName }));
    } else explicitSeen.add(pairName.toUpperCase());
    if (!pos) pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.posRequired"));
    else if (!isValidPatternToken(pos)) {
      pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.posInvalid"));
    }
    if (!neg) pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.negRequired"));
    else if (!isValidPatternToken(neg)) {
      pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.negInvalid"));
    }
    if (pos && neg && pos.toUpperCase() === neg.toUpperCase()) {
      pushIssue(diffExplicitIssues, index, t("validation.diffExplicit.netSame"));
    }
    for (const [key, value] of [
      ["physical", item.physicalCset],
      ["spacing", item.spacingCset]
    ] as const) {
      const ref = trimRustText(value);
      if (ref && (!isObjectName(ref) || isDEFAULT(ref))) {
        pushIssue(
          diffExplicitIssues,
          index,
          t("validation.diffExplicit.csetInvalid", { label: t(`domains.${key}`), value: ref })
        );
      }
    }
  });

  const valid =
    !nameError &&
    templateErrors.length === 0 &&
    Object.keys(netClassIssues).length === 0 &&
    Object.keys(physicalIssues).length === 0 &&
    Object.keys(spacingIssues).length === 0 &&
    Object.keys(electricalIssues).length === 0 &&
    Object.keys(classClassIssues).length === 0 &&
    Object.keys(diffAutoIssues).length === 0 &&
    Object.keys(diffExplicitIssues).length === 0;

  return {
    nameError,
    templateErrors,
    netClassIssues,
    physicalIssues,
    spacingIssues,
    electricalIssues,
    classClassIssues,
    diffAutoIssues,
    diffExplicitIssues,
    valid
  };
}

export function sanitizeCmFileName(name: string): string {
  const cleaned = name
    .trim()
    .replace(/[\\/:*?"<>|]+/g, "-")
    .replace(/\s+/g, "_")
    .replace(/^[-_.]+|[-_.]+$/g, "");
  return cleaned || "constraint-manager-template";
}

export function formatCmTimestamp(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "-";
  try {
    return new Date(value).toLocaleString();
  } catch {
    return "-";
  }
}

export function snapshotMatchesContext(
  snapshot: CmSnapshotInfo,
  context: CmCurrentContext | null
): boolean {
  if (!context) return false;
  const snapshotPath = snapshot.designPath.trim();
  const currentPath = context.designPath.trim();
  if (snapshotPath && currentPath) {
    return snapshotPath.toLowerCase() === currentPath.toLowerCase();
  }
  const snapshotName = snapshot.designName.trim();
  const currentName = context.designName.trim();
  return (
    snapshotName.length > 0 &&
    currentName.length > 0 &&
    snapshotName.toLowerCase() === currentName.toLowerCase()
  );
}
