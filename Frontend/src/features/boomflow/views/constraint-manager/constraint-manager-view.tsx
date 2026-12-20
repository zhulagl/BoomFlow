import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ChangeEvent
} from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle
} from "@/components/ui/alert-dialog";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle
} from "@/components/ui/card";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from "@/components/ui/empty";
import {
  Field,
  FieldDescription,
  FieldError,
  FieldLabel
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemTitle
} from "@/components/ui/item";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Separator } from "@/components/ui/separator";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import {
  SHADCN_ITEM_RADIUS,
  SHADCN_PANEL_RADIUS
} from "@/features/boomflow/constants";
import { useToolAction } from "@/features/boomflow/hooks/use-tool-action";
import { useAppStore } from "@/features/boomflow/store";
import type {
  CmApplyResult,
  CmClassClassRule,
  CmCurrentContext,
  CmDiffPairAutoRule,
  CmDiffPairExplicit,
  CmElectricalCset,
  CmMatchResponse,
  CmNetClass,
  CmPhysicalCset,
  CmPreview,
  CmRollbackResult,
  CmSnapshotInfoResponse,
  CmSpacingCset,
  CmTemplate,
  CmTemplateSummary
} from "@/features/boomflow/types";
import { resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

import {
  ClassClassEditor,
  DiffPairAutoEditor,
  DiffPairExplicitEditor,
  ElectricalCsetEditor,
  NetClassEditor,
  PhysicalCsetEditor,
  SpacingCsetEditor,
  type CmMatchState
} from "./cm-editors";
import { saveCmExportFile } from "./constraint-manager-files";
import { ConstraintManagerPreviewPanel } from "./constraint-manager-preview";
import {
  cloneCmTemplate,
  CM_MAX_IMPORT_BYTES,
  CM_MAX_NAME_CHARS,
  createClassClassRule,
  createDiffPairAutoRule,
  createDiffPairExplicit,
  createElectricalCset,
  createLayerConstraints,
  createNetClass,
  createNewTemplate,
  createPhysicalCset,
  createSpacingCset,
  formatCmTimestamp,
  sanitizeCmFileName,
  snapshotMatchesContext,
  templateFingerprint,
  templateToImportJson,
  validateTemplate
} from "./constraint-manager-model";

const WIDE_BREAKPOINT_PX = 768;
const UNSAVED_SNAPSHOT = "__boomflow_unsaved__";
const MAX_ITEMS_PER_CATEGORY = 200;

type LibraryTab = "library" | "editor";
type EditorTab =
  | "netclass"
  | "physical"
  | "spacing"
  | "electrical"
  | "classclass"
  | "diffpair"
  | "preview";

function describeError(error: unknown): string {
  const resolved = resolveError(error, "CM_FAILED");
  return resolved.detail.trim() || resolved.message.trim();
}

function deepClone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function insertAfter<T>(list: T[], index: number, item: T): T[] {
  const next = [...list];
  next.splice(index + 1, 0, item);
  return next;
}

function collectNames(...groups: string[][]): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const group of groups) {
    for (const raw of group) {
      const value = raw.trim();
      if (!value) continue;
      const key = value.toUpperCase();
      if (seen.has(key)) continue;
      seen.add(key);
      out.push(value);
    }
  }
  return out;
}

function uniqueObjectName(base: string, existing: string[]): string {
  const used = new Set(existing.map((name) => name.trim().toUpperCase()));
  const clean =
    base
      .trim()
      .toUpperCase()
      .replace(/[^A-Z0-9_-]+/g, "_")
      .replace(/^[_-]+|[_-]+$/g, "") || "ITEM";
  if (!used.has(clean)) return clean;
  let counter = 2;
  let candidate = `${clean}_${counter}`;
  while (used.has(candidate)) {
    counter += 1;
    candidate = `${clean}_${counter}`;
  }
  return candidate;
}

function copyObjectName(base: string, existing: string[]): string {
  const clean =
    base
      .trim()
      .toUpperCase()
      .replace(/[^A-Z0-9_-]+/g, "_")
      .replace(/^[_-]+|[_-]+$/g, "") || "ITEM";
  const head = clean.slice(0, 56);
  return uniqueObjectName(`${head}_COPY`, existing);
}

function buildCopyName(base: string, suffixText: string, fallback: string): string {
  const suffix = ` ${suffixText}`;
  const suffixLength = Array.from(suffix).length;
  const source = Array.from(base.trim() || fallback);
  const head = source.slice(0, Math.max(1, CM_MAX_NAME_CHARS - suffixLength)).join("");
  return `${head}${suffix}`;
}

function EmptyAddState({
  titleKey,
  descriptionKey,
  labelKey,
  disabled,
  onAdd
}: {
  titleKey: string;
  descriptionKey: string;
  labelKey: string;
  disabled: boolean;
  onAdd: () => void;
}) {
  const { t } = useTranslation("constraint-manager");
  return (
    <Empty className={cn("border border-dashed border-border py-6", SHADCN_ITEM_RADIUS)}>
      <EmptyHeader>
        <EmptyTitle>{t(titleKey)}</EmptyTitle>
        <EmptyDescription>{t(descriptionKey)}</EmptyDescription>
      </EmptyHeader>
      <EmptyContent>
        <Button type="button" size="sm" variant="outline" disabled={disabled} onClick={onAdd}>
          <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
          {t(labelKey)}
        </Button>
      </EmptyContent>
    </Empty>
  );
}

export function ConstraintManagerView() {
  const { t } = useTranslation("constraint-manager");
  const busy = useAppStore((s) => s.busy);
  const bridgeAvailable = useAppStore((s) => s.bridgeAvailable);
  const runToolAction = useToolAction();

  const [isWide, setIsWide] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= WIDE_BREAKPOINT_PX : true
  );
  const [narrowTab, setNarrowTab] = useState<LibraryTab>("editor");
  const [editorTab, setEditorTab] = useState<EditorTab>("netclass");

  const [templates, setTemplates] = useState<CmTemplateSummary[]>([]);
  const [libraryError, setLibraryError] = useState<string | null>(null);
  const [loadingLibrary, setLoadingLibrary] = useState(false);
  const [bootstrapping, setBootstrapping] = useState(true);
  const [loadingTemplate, setLoadingTemplate] = useState(false);
  const [importingLibrary, setImportingLibrary] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [saving, setSaving] = useState(false);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [capturing, setCapturing] = useState(false);
  const [captureWarnings, setCaptureWarnings] = useState<string[]>([]);

  const [draft, setDraft] = useState<CmTemplate | null>(null);
  const [pristineSnapshot, setPristineSnapshot] = useState<string | null>(null);

  const [context, setContext] = useState<CmCurrentContext | null>(null);
  const [contextError, setContextError] = useState<string | null>(null);
  const [loadingContext, setLoadingContext] = useState(false);

  const [preview, setPreview] = useState<CmPreview | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewKeyAtRun, setPreviewKeyAtRun] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [applying, setApplying] = useState(false);
  const [applyResult, setApplyResult] = useState<CmApplyResult | null>(null);
  const [applyError, setApplyError] = useState<string | null>(null);
  const [refreshDrc, setRefreshDrc] = useState(false);

  const [snapshot, setSnapshot] = useState<CmSnapshotInfoResponse | null>(null);
  const [snapshotLoading, setSnapshotLoading] = useState(false);
  const [snapshotError, setSnapshotError] = useState<string | null>(null);
  const [rollingBack, setRollingBack] = useState(false);
  const [rollbackResult, setRollbackResult] = useState<CmRollbackResult | null>(null);
  const [rollbackError, setRollbackError] = useState<string | null>(null);

  const [matchResults, setMatchResults] = useState<Record<number, CmMatchState>>({});

  const [confirmApplyOpen, setConfirmApplyOpen] = useState(false);
  const [confirmRollbackOpen, setConfirmRollbackOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<CmTemplateSummary | null>(null);
  const [pendingAction, setPendingAction] = useState<(() => void) | null>(null);

  const importInputRef = useRef<HTMLInputElement | null>(null);
  const bootstrappedRef = useRef(false);
  const snapshotSeqRef = useRef(0);
  const contextSeqRef = useRef(0);
  const matchSeqRef = useRef<Record<number, number>>({});
  const bridgeAvailableRef = useRef(bridgeAvailable);
  const tRef = useRef(t);
  bridgeAvailableRef.current = bridgeAvailable;
  tRef.current = t;

  const translate = useCallback(
    (key: string, options?: Record<string, unknown>) =>
      (t as unknown as (k: string, o?: Record<string, unknown>) => string)(key, options),
    [t]
  );

  useEffect(() => {
    const handleResize = () => {
      setIsWide(window.innerWidth >= WIDE_BREAKPOINT_PX);
    };
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

  const validation = useMemo(
    () => (draft ? validateTemplate(draft, translate) : null),
    [draft, translate]
  );

  const isDirty = useMemo(() => {
    if (!draft) return false;
    if (pristineSnapshot === null) return true;
    return templateFingerprint(draft) !== pristineSnapshot;
  }, [draft, pristineSnapshot]);

  const previewKey = useMemo(
    () =>
      draft
        ? JSON.stringify({
            name: draft.name,
            description: draft.description,
            netClasses: draft.netClasses,
            physicalCsets: draft.physicalCsets,
            spacingCsets: draft.spacingCsets,
            electricalCsets: draft.electricalCsets,
            classClassRules: draft.classClassRules,
            diffPairAuto: draft.diffPairAuto,
            diffPairExplicit: draft.diffPairExplicit
          })
        : "",
    [draft]
  );

  const previewMatchesActive = useMemo(() => {
    if (!preview || !context) return false;
    const previewPath = preview.designPath.trim();
    const contextPath = context.designPath.trim();
    const hasBothPaths = previewPath.length > 0 && contextPath.length > 0;
    let locationMatch: boolean;
    if (hasBothPaths) {
      locationMatch = previewPath.toLowerCase() === contextPath.toLowerCase();
    } else {
      const previewName = preview.designName.trim();
      const contextName = context.designName.trim();
      locationMatch =
        previewName.length > 0 &&
        contextName.length > 0 &&
        previewName.toLowerCase() === contextName.toLowerCase();
    }
    if (!locationMatch) return false;
    if (preview.designModified !== context.designModified) return false;
    if (context.saved !== undefined && preview.saved !== context.saved) return false;
    return true;
  }, [context, preview]);

  const previewStale = Boolean(
    preview && (previewKeyAtRun !== previewKey || !previewMatchesActive)
  );

  const snapshotMatchesActive = useMemo(() => {
    const info = snapshot?.hasSnapshot ? snapshot.snapshot : null;
    return info ? snapshotMatchesContext(info, context) : false;
  }, [context, snapshot]);

  const physicalOptions = useMemo(
    () =>
      collectNames(
        (draft?.physicalCsets ?? []).map((cset) => cset.name),
        (context?.physicalCsets ?? []).map((cset) => cset.name)
      ).filter((name) => name.trim().toUpperCase() !== "DEFAULT"),
    [context?.physicalCsets, draft?.physicalCsets]
  );

  const spacingOptions = useMemo(
    () =>
      collectNames(
        (draft?.spacingCsets ?? []).map((cset) => cset.name),
        (context?.spacingCsets ?? []).map((cset) => cset.name)
      ).filter((name) => name.trim().toUpperCase() !== "DEFAULT"),
    [context?.spacingCsets, draft?.spacingCsets]
  );

  const electricalOptions = useMemo(
    () =>
      collectNames(
        (draft?.electricalCsets ?? []).map((cset) => cset.name),
        (context?.electricalCsets ?? []).map((cset) => cset.name)
      ).filter((name) => name.trim().toUpperCase() !== "DEFAULT"),
    [context?.electricalCsets, draft?.electricalCsets]
  );

  const issueLines = useMemo(() => {
    if (!draft || !validation) return [] as { key: string; text: string }[];
    const lines: { key: string; text: string }[] = [];
    if (validation.nameError) {
      lines.push({ key: "name", text: validation.nameError });
    }
    validation.templateErrors.forEach((message, index) => {
      lines.push({ key: `template-${index}`, text: message });
    });
    const appendMap = (
      map: Record<number, string[]>,
      labelKey: string,
      resolveName: (index: number) => string
    ) => {
      Object.entries(map).forEach(([indexKey, issues]) => {
        const index = Number(indexKey);
        const label = translate(labelKey, {
          index: index + 1,
          name: resolveName(index)
        });
        issues.forEach((message, issueIndex) => {
          lines.push({
            key: `${labelKey}-${indexKey}-${issueIndex}`,
            text: `${label}: ${message}`
          });
        });
      });
    };
    appendMap(validation.netClassIssues, "validation.netClassLabel", (index) =>
      draft.netClasses[index]?.name.trim() || translate("netClass.unnamed")
    );
    appendMap(validation.physicalIssues, "validation.physicalLabel", (index) =>
      draft.physicalCsets[index]?.name.trim() || translate("physical.unnamed")
    );
    appendMap(validation.spacingIssues, "validation.spacingLabel", (index) =>
      draft.spacingCsets[index]?.name.trim() || translate("spacing.unnamed")
    );
    appendMap(validation.electricalIssues, "validation.electricalLabel", (index) =>
      draft.electricalCsets[index]?.name.trim() || translate("electrical.unnamed")
    );
    appendMap(validation.classClassIssues, "validation.classClassLabel", (index) => {
      const rule = draft.classClassRules[index];
      return `${rule?.class1.trim() || "?"} ↔ ${rule?.class2.trim() || "?"}`;
    });
    appendMap(validation.diffAutoIssues, "validation.diffAutoLabel", (index) => {
      const rule = draft.diffPairAuto[index];
      return rule?.prefix.trim() || "*";
    });
    appendMap(validation.diffExplicitIssues, "validation.diffExplicitLabel", (index) =>
      draft.diffPairExplicit[index]?.name.trim() || translate("diffExplicit.unnamed")
    );
    return lines;
  }, [draft, translate, validation]);

  const refreshContext = useCallback(async (silent: boolean) => {
    const seq = contextSeqRef.current + 1;
    contextSeqRef.current = seq;
    if (!bridgeAvailableRef.current) {
      setContext(null);
      setContextError(null);
      setLoadingContext(false);
      return;
    }
    setLoadingContext(true);
    try {
      const next = await boomflowApi.cmGetCurrent();
      if (seq !== contextSeqRef.current || !bridgeAvailableRef.current) return;
      setContext(next);
      setContextError(null);
      if (!silent) toast.success(tRef.current("toast.contextRefreshed"));
    } catch (error) {
      if (seq !== contextSeqRef.current || !bridgeAvailableRef.current) return;
      const message = describeError(error);
      setContext(null);
      setContextError(message);
      if (!silent) {
        toast.error(tRef.current("toast.contextFailed"), { description: message });
      }
    } finally {
      if (seq === contextSeqRef.current) {
        setLoadingContext(false);
      }
    }
  }, []);

  const refreshSnapshot = useCallback(async (quiet: boolean) => {
    const seq = snapshotSeqRef.current + 1;
    snapshotSeqRef.current = seq;
    if (!bridgeAvailableRef.current) {
      setSnapshot(null);
      setSnapshotError(null);
      setSnapshotLoading(false);
      return;
    }
    setSnapshotLoading(true);
    setSnapshotError(null);
    try {
      const next = await boomflowApi.cmSnapshotInfo();
      if (seq !== snapshotSeqRef.current || !bridgeAvailableRef.current) return;
      setSnapshot(next);
      setSnapshotError(null);
    } catch (error) {
      if (seq !== snapshotSeqRef.current || !bridgeAvailableRef.current) return;
      const message = describeError(error);
      setSnapshotError(message);
      if (!quiet) {
        toast.error(tRef.current("toast.snapshotFailed"), { description: message });
      }
    } finally {
      if (seq === snapshotSeqRef.current) {
        setSnapshotLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    if (bridgeAvailable) {
      void refreshContext(true);
      void refreshSnapshot(true);
    } else {
      contextSeqRef.current += 1;
      snapshotSeqRef.current += 1;
      matchSeqRef.current = {};
      setContext(null);
      setContextError(null);
      setLoadingContext(false);
      setSnapshot(null);
      setSnapshotError(null);
      setSnapshotLoading(false);
      setPreview(null);
      setPreviewKeyAtRun(null);
      setPreviewError(null);
      setMatchResults({});
      setConfirmApplyOpen(false);
      setConfirmRollbackOpen(false);
    }
  }, [bridgeAvailable, refreshContext, refreshSnapshot]);

  useEffect(() => {
    if (editorTab === "preview" && bridgeAvailable) {
      void refreshSnapshot(true);
    }
  }, [bridgeAvailable, editorTab, refreshSnapshot]);

  const refreshLibrary = useCallback(async (quiet: boolean) => {
    setLoadingLibrary(true);
    try {
      const list = await boomflowApi.cmListTemplates();
      setTemplates(list);
      setLibraryError(null);
    } catch (error) {
      const message = describeError(error);
      setLibraryError(message);
      if (!quiet) {
        toast.error(tRef.current("toast.libraryLoadFailed"), { description: message });
      }
    } finally {
      setLoadingLibrary(false);
    }
  }, []);

  const resetTransientState = useCallback(() => {
    matchSeqRef.current = {};
    setPreview(null);
    setPreviewError(null);
    setPreviewKeyAtRun(null);
    setApplyResult(null);
    setApplyError(null);
    setRollbackResult(null);
    setRollbackError(null);
    setCaptureWarnings([]);
    setMatchResults({});
    setConfirmApplyOpen(false);
    setConfirmRollbackOpen(false);
  }, []);

  const applyLoadedTemplate = useCallback(
    (template: CmTemplate, snapshotOverride?: string) => {
      const normalized = cloneCmTemplate(template);
      setDraft(normalized);
      setPristineSnapshot(snapshotOverride ?? templateFingerprint(normalized));
      resetTransientState();
      setEditorTab("netclass");
      setNarrowTab("editor");
    },
    [resetTransientState]
  );

  useEffect(() => {
    if (bootstrappedRef.current) return;
    bootstrappedRef.current = true;
    void (async () => {
      setLoadingLibrary(true);
      try {
        const list = await boomflowApi.cmListTemplates();
        setTemplates(list);
        setLibraryError(null);
        if (list[0]) {
          try {
            const loaded = await boomflowApi.cmGetTemplate({ id: list[0].id });
            applyLoadedTemplate(loaded);
          } catch (error) {
            toast.error(t("toast.templateLoadFailed"), {
              description: describeError(error)
            });
            applyLoadedTemplate(createNewTemplate(t("defaults.templateName")));
          }
        } else {
          applyLoadedTemplate(createNewTemplate(t("defaults.templateName")));
        }
      } catch (error) {
        setLibraryError(describeError(error));
        applyLoadedTemplate(createNewTemplate(t("defaults.templateName")));
      } finally {
        setLoadingLibrary(false);
        setBootstrapping(false);
      }
    })();
  }, [applyLoadedTemplate, t]);

  const loadTemplateById = useCallback(
    async (id: string): Promise<CmTemplate | null> => {
      setLoadingTemplate(true);
      try {
        return await boomflowApi.cmGetTemplate({ id });
      } catch (error) {
        toast.error(t("toast.templateLoadFailed"), { description: describeError(error) });
        return null;
      } finally {
        setLoadingTemplate(false);
      }
    },
    [t]
  );

  const openTemplateById = useCallback(
    async (id: string) => {
      const loaded = await loadTemplateById(id);
      if (loaded) applyLoadedTemplate(loaded);
    },
    [applyLoadedTemplate, loadTemplateById]
  );

  const updateDraft = useCallback(
    (updater: (template: CmTemplate) => CmTemplate) => {
      setDraft((previous) => (previous ? updater(previous) : previous));
    },
    []
  );

  const requestDiscard = useCallback(
    (action: () => void) => {
      if (isDirty) setPendingAction(() => action);
      else action();
    },
    [isDirty]
  );

  const doCapture = useCallback(async () => {
    setCapturing(true);
    try {
      const action = await runToolAction(() => boomflowApi.cmCaptureTemplate());
      if (!action.ok) {
        toast.error(t("toast.captureFailed"), {
          description: action.error.detail || action.error.message
        });
        return;
      }
      applyLoadedTemplate(action.data.template, UNSAVED_SNAPSHOT);
      setCaptureWarnings(action.data.warnings ?? []);
      toast.success(
        t("toast.captured"),
        action.data.template.sourceDesign
          ? { description: action.data.template.sourceDesign }
          : undefined
      );
      void refreshContext(true);
    } finally {
      setCapturing(false);
    }
  }, [applyLoadedTemplate, refreshContext, runToolAction, t]);

  const libraryBusy =
    Boolean(busy) ||
    bootstrapping ||
    loadingTemplate ||
    importingLibrary ||
    saving ||
    exporting ||
    capturing ||
    previewing ||
    applying ||
    rollingBack ||
    deletingId !== null;

  const working = libraryBusy || loadingContext;

  const handleNewTemplate = useCallback(() => {
    requestDiscard(() => {
      applyLoadedTemplate(createNewTemplate(t("defaults.templateName")));
    });
  }, [applyLoadedTemplate, requestDiscard, t]);

  const handleCapture = useCallback(() => {
    if (!bridgeAvailable || working) return;
    requestDiscard(() => {
      void doCapture();
    });
  }, [bridgeAvailable, doCapture, requestDiscard, working]);

  const handleSelectTemplate = useCallback(
    (id: string) => {
      if (working || loadingTemplate) return;
      if (draft?.id === id) {
        setNarrowTab("editor");
        return;
      }
      requestDiscard(() => {
        void openTemplateById(id);
      });
    },
    [draft?.id, loadingTemplate, openTemplateById, requestDiscard, working]
  );

  const handleDuplicateFromLibrary = useCallback(
    (item: CmTemplateSummary) => {
      if (working) return;
      requestDiscard(() => {
        void (async () => {
          const loaded = await loadTemplateById(item.id);
          if (!loaded) return;
          const copy = cloneCmTemplate(loaded);
          copy.id = "";
          copy.name = buildCopyName(loaded.name, t("library.copySuffix"), t("defaults.templateName"));
          copy.createdAt = 0;
          copy.updatedAt = 0;
          copy.source = "custom";
          copy.sourceDesign = "";
          applyLoadedTemplate(copy, UNSAVED_SNAPSHOT);
          toast.success(t("toast.copyCreated", { name: copy.name }));
        })();
      });
    },
    [applyLoadedTemplate, loadTemplateById, requestDiscard, t, working]
  );

  const handleSave = useCallback(async () => {
    if (!draft || !validation?.valid || working) return;
    const template = cloneCmTemplate(draft);
    setSaving(true);
    try {
      const outcome = await runToolAction(() => boomflowApi.cmSaveTemplate({ template }));
      if (!outcome.ok) {
        toast.error(t("toast.saveFailed"), {
          description: outcome.error.detail || outcome.error.message
        });
        return;
      }
      const saved = cloneCmTemplate(outcome.data);
      setDraft(saved);
      setPristineSnapshot(templateFingerprint(saved));
      toast.success(t("toast.saved", { name: saved.name }));
      void refreshLibrary(true);
    } finally {
      setSaving(false);
    }
  }, [draft, refreshLibrary, runToolAction, t, validation, working]);

  const handleSaveAsCopy = useCallback(async () => {
    if (!draft || !validation?.valid || working) return;
    const copy = cloneCmTemplate(draft);
    copy.id = "";
    copy.name = buildCopyName(draft.name, t("library.copySuffix"), t("defaults.templateName"));
    copy.createdAt = 0;
    copy.updatedAt = 0;
    copy.source = "custom";
    copy.sourceDesign = "";
    setSaving(true);
    try {
      const outcome = await runToolAction(() => boomflowApi.cmSaveTemplate({ template: copy }));
      if (!outcome.ok) {
        toast.error(t("toast.saveFailedCopy"), {
          description: outcome.error.detail || outcome.error.message
        });
        return;
      }
      const saved = cloneCmTemplate(outcome.data);
      setDraft(saved);
      setPristineSnapshot(templateFingerprint(saved));
      toast.success(t("toast.savedAs", { name: saved.name }));
      void refreshLibrary(true);
    } finally {
      setSaving(false);
    }
  }, [draft, refreshLibrary, runToolAction, t, validation, working]);

  const handleConfirmDelete = useCallback(async () => {
    const target = deleteTarget;
    if (!target) return;
    setDeleteTarget(null);
    setDeletingId(target.id);
    try {
      const outcome = await runToolAction(() => boomflowApi.cmDeleteTemplate({ id: target.id }));
      if (!outcome.ok) {
        toast.error(t("toast.deleteFailed"), {
          description: outcome.error.detail || outcome.error.message
        });
        return;
      }
      toast.success(t("toast.deleted", { name: target.name }));
      let remaining: CmTemplateSummary[] = templates.filter((item) => item.id !== target.id);
      try {
        const refreshed = await boomflowApi.cmListTemplates();
        remaining = refreshed;
        setTemplates(refreshed);
        setLibraryError(null);
      } catch {
        setTemplates(remaining);
      }
      if (draft?.id === target.id) {
        if (remaining[0]) {
          const loaded = await loadTemplateById(remaining[0].id);
          if (loaded) applyLoadedTemplate(loaded);
          else applyLoadedTemplate(createNewTemplate(t("defaults.templateName")));
        } else {
          applyLoadedTemplate(createNewTemplate(t("defaults.templateName")));
        }
      }
    } finally {
      setDeletingId(null);
    }
  }, [
    applyLoadedTemplate,
    deleteTarget,
    draft?.id,
    loadTemplateById,
    runToolAction,
    t,
    templates
  ]);

  const handleImportFile = useCallback(
    async (event: ChangeEvent<HTMLInputElement>) => {
      const file = event.target.files?.[0];
      event.target.value = "";
      if (!file) return;
      if (file.size > CM_MAX_IMPORT_BYTES) {
        toast.error(
          t("toast.fileTooLarge", {
            max: Math.round(CM_MAX_IMPORT_BYTES / (1024 * 1024))
          })
        );
        return;
      }
      setImportingLibrary(true);
      try {
        const content = await file.text();
        const outcome = await runToolAction(() =>
          boomflowApi.cmImportTemplate({ content })
        );
        if (!outcome.ok) {
          toast.error(t("toast.importFailed"), {
            description: outcome.error.detail || outcome.error.message
          });
          return;
        }
        const imported = outcome.data;
        await refreshLibrary(true);
        toast.success(t("toast.imported", { name: imported.name }));
        const openImported = () => {
          applyLoadedTemplate(imported);
        };
        if (isDirty) setPendingAction(() => openImported);
        else openImported();
      } catch (error) {
        toast.error(t("toast.importFailed"), { description: describeError(error) });
      } finally {
        setImportingLibrary(false);
      }
    },
    [applyLoadedTemplate, isDirty, refreshLibrary, runToolAction, t]
  );

  const handleExport = useCallback(async () => {
    if (!draft || working) return;
    setExporting(true);
    try {
      const content = `${templateToImportJson(cloneCmTemplate(draft))}\n`;
      const result = await saveCmExportFile({
        content,
        defaultFileName: `${sanitizeCmFileName(draft.name)}.json`,
        filterName: t("library.jsonFilter"),
        extensions: ["json"],
        mimeType: "application/json"
      });
      if (result.saved) {
        toast.success(
          t("toast.exported"),
          result.path ? { description: result.path } : undefined
        );
      }
    } catch (error) {
      toast.error(t("toast.exportFailed"), { description: describeError(error) });
    } finally {
      setExporting(false);
    }
  }, [draft, t, working]);

  // Net class handlers
  const handleAddNetClass = useCallback(() => {
    if (!draft) return;
    if (draft.netClasses.length >= MAX_ITEMS_PER_CATEGORY) return;
    const name = uniqueObjectName(
      "NEW_CLASS",
      draft.netClasses.map((item) => item.name)
    );
    updateDraft((template) =>
      template.netClasses.length >= MAX_ITEMS_PER_CATEGORY
        ? template
        : {
            ...template,
            netClasses: [...template.netClasses, createNetClass({ name })]
          }
    );
    matchSeqRef.current = {};
    setMatchResults({});
    setEditorTab("netclass");
    setNarrowTab("editor");
  }, [draft, updateDraft]);

  const handleUpdateNetClass = useCallback(
    (index: number, patch: Partial<CmNetClass>) => {
      if (patch.memberPatterns !== undefined) {
        delete matchSeqRef.current[index];
        setMatchResults((previous) => {
          if (!(index in previous)) return previous;
          const next = { ...previous };
          delete next[index];
          return next;
        });
      }
      updateDraft((template) => ({
        ...template,
        netClasses: template.netClasses.map((item, position) =>
          position === index ? { ...item, ...patch } : item
        )
      }));
    },
    [updateDraft]
  );

  const handleDuplicateNetClass = useCallback(
    (index: number) => {
      if (!draft) return;
      if (draft.netClasses.length >= MAX_ITEMS_PER_CATEGORY) return;
      const source = draft.netClasses[index];
      if (!source) return;
      const name = copyObjectName(
        source.name,
        draft.netClasses.map((item) => item.name)
      );
      const copy: CmNetClass = { ...deepClone(source), name };
      updateDraft((template) => {
        if (template.netClasses.length >= MAX_ITEMS_PER_CATEGORY) return template;
        return {
          ...template,
          netClasses: insertAfter(template.netClasses, index, copy)
        };
      });
      matchSeqRef.current = {};
      setMatchResults({});
    },
    [draft, updateDraft]
  );

  const handleDeleteNetClass = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        netClasses: template.netClasses.filter((_, position) => position !== index)
      }));
      matchSeqRef.current = {};
      setMatchResults({});
    },
    [updateDraft]
  );

  const handleMatchNetClass = useCallback(
    async (index: number) => {
      const item = draft?.netClasses[index];
      if (!item) return;
      const patterns = item.memberPatterns.map((p) => p.trim()).filter(Boolean);
      if (patterns.length === 0) {
        toast.info(t("toast.patternsEmpty"));
        return;
      }
      if (!bridgeAvailable) return;
      const token = (matchSeqRef.current[index] ?? 0) + 1;
      matchSeqRef.current[index] = token;
      setMatchResults((previous) => ({
        ...previous,
        [index]: { loading: true, error: null, data: null }
      }));
      try {
        const action = await runToolAction(async (): Promise<CmMatchResponse> =>
          boomflowApi.cmMatchPatterns({ patterns })
        );
        if (matchSeqRef.current[index] !== token) return;
        if (!action.ok) {
          const message = action.error.detail || action.error.message;
          setMatchResults((previous) => ({
            ...previous,
            [index]: { loading: false, error: message, data: null }
          }));
          toast.error(t("toast.matchFailed"), { description: message });
          return;
        }
        setMatchResults((previous) => ({
          ...previous,
          [index]: { loading: false, error: null, data: action.data }
        }));
      } finally {
        if (matchSeqRef.current[index] === token) {
          setMatchResults((previous) => {
            const current = previous[index];
            if (!current || !current.loading) return previous;
            return {
              ...previous,
              [index]: { ...current, loading: false }
            };
          });
        }
      }
    },
    [bridgeAvailable, draft, runToolAction, t]
  );

  // Physical CSet handlers
  const handleAddPhysicalCset = useCallback(() => {
    if (!draft) return;
    if (draft.physicalCsets.length >= MAX_ITEMS_PER_CATEGORY) return;
    const name = uniqueObjectName(
      "NEW_PHYSICAL",
      draft.physicalCsets.map((item) => item.name)
    );
    const cset = createPhysicalCset({
      name,
      layers: [createLayerConstraints("TOP")],
      vias: []
    });
    updateDraft((template) =>
      template.physicalCsets.length >= MAX_ITEMS_PER_CATEGORY
        ? template
        : {
            ...template,
            physicalCsets: [...template.physicalCsets, cset]
          }
    );
    setEditorTab("physical");
    setNarrowTab("editor");
  }, [draft, updateDraft]);

  const handleUpdatePhysicalCset = useCallback(
    (index: number, patch: Partial<CmPhysicalCset>) => {
      updateDraft((template) => ({
        ...template,
        physicalCsets: template.physicalCsets.map((item, position) =>
          position === index ? { ...item, ...patch } : item
        )
      }));
    },
    [updateDraft]
  );

  const handleDuplicatePhysicalCset = useCallback(
    (index: number) => {
      if (!draft) return;
      if (draft.physicalCsets.length >= MAX_ITEMS_PER_CATEGORY) return;
      const source = draft.physicalCsets[index];
      if (!source) return;
      const name = copyObjectName(
        source.name,
        draft.physicalCsets.map((item) => item.name)
      );
      const copy: CmPhysicalCset = { ...deepClone(source), name };
      updateDraft((template) => {
        if (template.physicalCsets.length >= MAX_ITEMS_PER_CATEGORY) return template;
        return {
          ...template,
          physicalCsets: insertAfter(template.physicalCsets, index, copy)
        };
      });
    },
    [draft, updateDraft]
  );

  const handleDeletePhysicalCset = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        physicalCsets: template.physicalCsets.filter((_, position) => position !== index)
      }));
    },
    [updateDraft]
  );

  // Spacing CSet handlers
  const handleAddSpacingCset = useCallback(() => {
    if (!draft) return;
    if (draft.spacingCsets.length >= MAX_ITEMS_PER_CATEGORY) return;
    const name = uniqueObjectName(
      "NEW_SPACING",
      draft.spacingCsets.map((item) => item.name)
    );
    const cset = createSpacingCset({
      name,
      layers: [
        createLayerConstraints("TOP", {
          values: [{ name: "line_line", value: "5" }]
        })
      ]
    });
    updateDraft((template) =>
      template.spacingCsets.length >= MAX_ITEMS_PER_CATEGORY
        ? template
        : {
            ...template,
            spacingCsets: [...template.spacingCsets, cset]
          }
    );
    setEditorTab("spacing");
    setNarrowTab("editor");
  }, [draft, updateDraft]);

  const handleUpdateSpacingCset = useCallback(
    (index: number, patch: Partial<CmSpacingCset>) => {
      updateDraft((template) => ({
        ...template,
        spacingCsets: template.spacingCsets.map((item, position) =>
          position === index ? { ...item, ...patch } : item
        )
      }));
    },
    [updateDraft]
  );

  const handleDuplicateSpacingCset = useCallback(
    (index: number) => {
      if (!draft) return;
      if (draft.spacingCsets.length >= MAX_ITEMS_PER_CATEGORY) return;
      const source = draft.spacingCsets[index];
      if (!source) return;
      const name = copyObjectName(
        source.name,
        draft.spacingCsets.map((item) => item.name)
      );
      const copy: CmSpacingCset = { ...deepClone(source), name };
      updateDraft((template) => {
        if (template.spacingCsets.length >= MAX_ITEMS_PER_CATEGORY) return template;
        return {
          ...template,
          spacingCsets: insertAfter(template.spacingCsets, index, copy)
        };
      });
    },
    [draft, updateDraft]
  );

  const handleDeleteSpacingCset = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        spacingCsets: template.spacingCsets.filter((_, position) => position !== index)
      }));
    },
    [updateDraft]
  );

  // Electrical CSet handlers
  const handleAddElectricalCset = useCallback(() => {
    if (!draft) return;
    if (draft.electricalCsets.length >= MAX_ITEMS_PER_CATEGORY) return;
    const name = uniqueObjectName(
      "NEW_ELECTRICAL",
      draft.electricalCsets.map((item) => item.name)
    );
    const cset = createElectricalCset({ name });
    updateDraft((template) =>
      template.electricalCsets.length >= MAX_ITEMS_PER_CATEGORY
        ? template
        : {
            ...template,
            electricalCsets: [...template.electricalCsets, cset]
          }
    );
    setEditorTab("electrical");
    setNarrowTab("editor");
  }, [draft, updateDraft]);

  const handleUpdateElectricalCset = useCallback(
    (index: number, patch: Partial<CmElectricalCset>) => {
      updateDraft((template) => ({
        ...template,
        electricalCsets: template.electricalCsets.map((item, position) =>
          position === index ? { ...item, ...patch } : item
        )
      }));
    },
    [updateDraft]
  );

  const handleDuplicateElectricalCset = useCallback(
    (index: number) => {
      if (!draft) return;
      if (draft.electricalCsets.length >= MAX_ITEMS_PER_CATEGORY) return;
      const source = draft.electricalCsets[index];
      if (!source) return;
      const name = copyObjectName(
        source.name,
        draft.electricalCsets.map((item) => item.name)
      );
      const copy: CmElectricalCset = { ...deepClone(source), name };
      updateDraft((template) => {
        if (template.electricalCsets.length >= MAX_ITEMS_PER_CATEGORY) return template;
        return {
          ...template,
          electricalCsets: insertAfter(template.electricalCsets, index, copy)
        };
      });
    },
    [draft, updateDraft]
  );

  const handleDeleteElectricalCset = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        electricalCsets: template.electricalCsets.filter(
          (_, position) => position !== index
        )
      }));
    },
    [updateDraft]
  );

  // Class-class handlers
  const handleAddClassClass = useCallback(() => {
    if (!draft) return;
    if (draft.classClassRules.length >= MAX_ITEMS_PER_CATEGORY) return;
    updateDraft((template) =>
      template.classClassRules.length >= MAX_ITEMS_PER_CATEGORY
        ? template
        : {
            ...template,
            classClassRules: [...template.classClassRules, createClassClassRule()]
          }
    );
    setEditorTab("classclass");
    setNarrowTab("editor");
  }, [draft, updateDraft]);

  const handleUpdateClassClass = useCallback(
    (index: number, patch: Partial<CmClassClassRule>) => {
      updateDraft((template) => ({
        ...template,
        classClassRules: template.classClassRules.map((item, position) =>
          position === index ? { ...item, ...patch } : item
        )
      }));
    },
    [updateDraft]
  );

  const handleDeleteClassClass = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        classClassRules: template.classClassRules.filter((_, position) => position !== index)
      }));
    },
    [updateDraft]
  );

  // Diff pair auto handlers
  const handleAddDiffAuto = useCallback(() => {
    if (!draft) return;
    if (draft.diffPairAuto.length >= MAX_ITEMS_PER_CATEGORY) return;
    const used = new Set(
      draft.diffPairAuto.map(
        (item) =>
          `${item.prefix.trim().toUpperCase()}|${item.posSuffix.trim().toUpperCase()}|${item.negSuffix.trim().toUpperCase()}`
      )
    );
    let prefix = "";
    let counter = 1;
    while (used.has(`${prefix.toUpperCase()}|+|-`)) {
      prefix = `PAIR${counter}_`;
      counter += 1;
    }
    updateDraft((template) =>
      template.diffPairAuto.length >= MAX_ITEMS_PER_CATEGORY
        ? template
        : {
            ...template,
            diffPairAuto: [...template.diffPairAuto, createDiffPairAutoRule({ prefix })]
          }
    );
    setEditorTab("diffpair");
    setNarrowTab("editor");
  }, [draft, updateDraft]);

  const handleUpdateDiffAuto = useCallback(
    (index: number, patch: Partial<CmDiffPairAutoRule>) => {
      updateDraft((template) => ({
        ...template,
        diffPairAuto: template.diffPairAuto.map((item, position) =>
          position === index ? { ...item, ...patch } : item
        )
      }));
    },
    [updateDraft]
  );

  const handleDeleteDiffAuto = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        diffPairAuto: template.diffPairAuto.filter((_, position) => position !== index)
      }));
    },
    [updateDraft]
  );

  // Diff pair explicit handlers
  const handleAddDiffExplicit = useCallback(() => {
    if (!draft) return;
    if (draft.diffPairExplicit.length >= MAX_ITEMS_PER_CATEGORY) return;
    const name = uniqueObjectName(
      "PAIR",
      draft.diffPairExplicit.map((item) => item.name)
    );
    updateDraft((template) =>
      template.diffPairExplicit.length >= MAX_ITEMS_PER_CATEGORY
        ? template
        : {
            ...template,
            diffPairExplicit: [...template.diffPairExplicit, createDiffPairExplicit({ name })]
          }
    );
    setEditorTab("diffpair");
    setNarrowTab("editor");
  }, [draft, updateDraft]);

  const handleUpdateDiffExplicit = useCallback(
    (index: number, patch: Partial<CmDiffPairExplicit>) => {
      updateDraft((template) => ({
        ...template,
        diffPairExplicit: template.diffPairExplicit.map((item, position) =>
          position === index ? { ...item, ...patch } : item
        )
      }));
    },
    [updateDraft]
  );

  const handleDuplicateDiffExplicit = useCallback(
    (index: number) => {
      if (!draft) return;
      if (draft.diffPairExplicit.length >= MAX_ITEMS_PER_CATEGORY) return;
      const source = draft.diffPairExplicit[index];
      if (!source) return;
      const name = copyObjectName(
        source.name,
        draft.diffPairExplicit.map((item) => item.name)
      );
      const copy: CmDiffPairExplicit = { ...deepClone(source), name };
      updateDraft((template) => {
        if (template.diffPairExplicit.length >= MAX_ITEMS_PER_CATEGORY) return template;
        return {
          ...template,
          diffPairExplicit: insertAfter(template.diffPairExplicit, index, copy)
        };
      });
    },
    [draft, updateDraft]
  );

  const handleDeleteDiffExplicit = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        diffPairExplicit: template.diffPairExplicit.filter(
          (_, position) => position !== index
        )
      }));
    },
    [updateDraft]
  );

  const handleGeneratePreview = useCallback(async () => {
    if (!draft || !validation?.valid || !bridgeAvailable || working) return;
    const keyAtRun = previewKey;
    const template = cloneCmTemplate(draft);
    setPreviewing(true);
    setPreviewError(null);
    setApplyError(null);
    setEditorTab("preview");
    setNarrowTab("editor");
    try {
      const outcome = await runToolAction(() => boomflowApi.cmPreviewApply({ template }));
      if (!bridgeAvailableRef.current) return;
      if (!outcome.ok) {
        const message = outcome.error.detail || outcome.error.message;
        setPreview(null);
        setPreviewKeyAtRun(null);
        setPreviewError(message);
        toast.error(t("toast.previewFailed"), { description: message });
        return;
      }
      setPreview(outcome.data);
      setPreviewKeyAtRun(keyAtRun);
      setApplyResult(null);
      setApplyError(null);
      setRollbackResult(null);
      setRollbackError(null);
      void refreshContext(true);
      void refreshSnapshot(true);
    } finally {
      setPreviewing(false);
    }
  }, [
    bridgeAvailable,
    draft,
    previewKey,
    refreshContext,
    refreshSnapshot,
    runToolAction,
    t,
    validation,
    working
  ]);

  const canApplyNow = Boolean(
    bridgeAvailable &&
      context &&
      !contextError &&
      draft &&
      validation?.valid &&
      preview &&
      preview.ok &&
      preview.blockers.length === 0 &&
      preview.summary.planned > 0 &&
      previewMatchesActive &&
      !previewStale &&
      !working
  );

  const handleConfirmApply = useCallback(async () => {
    setConfirmApplyOpen(false);
    if (
      !bridgeAvailable ||
      !context ||
      contextError ||
      !draft ||
      !validation?.valid ||
      !preview ||
      !preview.ok ||
      preview.blockers.length > 0 ||
      preview.summary.planned <= 0 ||
      !previewMatchesActive ||
      previewStale ||
      working
    ) {
      return;
    }
    const template = cloneCmTemplate(draft);
    setApplying(true);
    setApplyError(null);
    setApplyResult(null);
    setRollbackResult(null);
    setRollbackError(null);
    try {
      const outcome = await runToolAction(() =>
        boomflowApi.cmApply({ template, refreshDrc })
      );
      if (!outcome.ok) {
        const message = outcome.error.detail || outcome.error.message;
        setApplyError(message);
        setPreview(null);
        setPreviewKeyAtRun(null);
        setPreviewError(null);
        toast.error(t("toast.applyFailed"), { description: message });
        void refreshContext(true);
        void refreshSnapshot(true);
        void refreshLibrary(true);
        return;
      }
      setApplyResult(outcome.data);
      setPreview(null);
      setPreviewKeyAtRun(null);
      setPreviewError(null);
      if (!outcome.data.ok) toast.warning(t("toast.appliedWithIssues"));
      else if (outcome.data.changed) toast.success(t("toast.applied"));
      else toast.info(t("toast.appliedNoChanges"));
      void refreshContext(true);
      void refreshSnapshot(true);
      void refreshLibrary(true);
    } finally {
      setApplying(false);
    }
  }, [
    bridgeAvailable,
    context,
    contextError,
    draft,
    preview,
    previewMatchesActive,
    previewStale,
    refreshContext,
    refreshLibrary,
    refreshSnapshot,
    refreshDrc,
    runToolAction,
    t,
    validation,
    working
  ]);

  const canRollbackNow = Boolean(
    bridgeAvailable &&
      snapshot?.hasSnapshot &&
      snapshot.snapshot &&
      snapshotMatchesActive &&
      !snapshotLoading &&
      !snapshotError &&
      !working
  );

  const handleConfirmRollback = useCallback(async () => {
    setConfirmRollbackOpen(false);
    if (
      !bridgeAvailable ||
      working ||
      !snapshotMatchesActive ||
      snapshotLoading ||
      snapshotError
    ) {
      return;
    }
    setRollingBack(true);
    setRollbackError(null);
    setRollbackResult(null);
    try {
      const outcome = await runToolAction(() =>
        boomflowApi.cmRollback({ refreshDrc })
      );
      if (!outcome.ok) {
        const message = outcome.error.detail || outcome.error.message;
        setRollbackError(message);
        setPreview(null);
        setPreviewKeyAtRun(null);
        setPreviewError(null);
        setApplyResult(null);
        setApplyError(null);
        toast.error(t("toast.rollbackFailed"), { description: message });
        void refreshContext(true);
        void refreshSnapshot(true);
        void refreshLibrary(true);
        return;
      }
      setRollbackResult(outcome.data);
      setApplyResult(null);
      setApplyError(null);
      setPreview(null);
      setPreviewKeyAtRun(null);
      setPreviewError(null);
      if (outcome.data.ok) toast.success(t("toast.rolledBack"));
      else toast.warning(t("toast.rolledBackWithIssues"));
      void refreshContext(true);
      void refreshSnapshot(true);
      void refreshLibrary(true);
    } finally {
      setRollingBack(false);
    }
  }, [
    bridgeAvailable,
    refreshContext,
    refreshLibrary,
    refreshSnapshot,
    refreshDrc,
    runToolAction,
    snapshotError,
    snapshotLoading,
    snapshotMatchesActive,
    t,
    working
  ]);

  const loadingEditor = loadingTemplate && !draft;

  const statusBadge = !bridgeAvailable
    ? t("status.badgeDisconnected")
    : loadingContext
      ? t("status.badgeLoading")
      : contextError
        ? t("status.badgeUnavailable")
        : context
          ? t("status.badgeReady")
          : t("status.badgeLoading");

  const boardState = context
    ? context.readOnly || context.fileReadOnly
      ? t("status.readOnly")
      : context.saved === false
        ? t("status.unsaved")
        : t("status.saved")
    : "";

  const statusSummary = !bridgeAvailable
    ? t("status.bridgeUnavailable")
    : contextError
      ? contextError
      : context
        ? t("status.summary", {
            design: context.designName || "-",
            units: context.units || "-",
            accuracy: context.accuracy,
            physical: context.physicalCsets.length,
            spacing: context.spacingCsets.length,
            electrical: context.electricalCsets.length,
            netClasses: context.netClasses.length,
            diffPairs: context.diffPairCount,
            state: boardState
          })
        : t("status.loading");

  const libraryCard = (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardHeader>
        <CardTitle>{t("library.title")}</CardTitle>
        <CardDescription>{t("library.description")}</CardDescription>
        <CardAction>
          <Badge variant="secondary">{templates.length}</Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2">
        <div className="flex flex-wrap items-center gap-1.5">
          <Button type="button" size="sm" disabled={libraryBusy} onClick={handleNewTemplate}>
            <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
            {t("library.new")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={libraryBusy}
            onClick={() => importInputRef.current?.click()}
          >
            <IconPlaceholder
              lucide={importingLibrary ? "Loader2" : "Upload"}
              hugeicons={importingLibrary ? "Loading03Icon" : "Upload01Icon"}
              remixicon={importingLibrary ? "RiLoader4Line" : "RiUploadLine"}
              className={importingLibrary ? "animate-spin" : undefined}
            />
            {importingLibrary ? t("library.importing") : t("library.importJson")}
          </Button>
          <Button
            type="button"
            size="icon-sm"
            variant="outline"
            disabled={loadingLibrary || libraryBusy}
            aria-label={t("library.refresh")}
            title={t("library.refresh")}
            onClick={() => void refreshLibrary(false)}
          >
            <IconPlaceholder
              lucide={loadingLibrary ? "Loader2" : "RefreshCw"}
              hugeicons={loadingLibrary ? "Loading03Icon" : "Refresh01Icon"}
              remixicon={loadingLibrary ? "RiLoader4Line" : "RiRefreshLine"}
              className={loadingLibrary ? "animate-spin" : undefined}
            />
          </Button>
          <input
            ref={importInputRef}
            type="file"
            accept=".json,application/json"
            className="hidden"
            onChange={(event) => {
              void handleImportFile(event);
            }}
          />
        </div>

        {libraryError ? (
          <Alert variant="destructive">
            <AlertTitle>{t("library.errorTitle")}</AlertTitle>
            <AlertDescription className="break-words">{libraryError}</AlertDescription>
          </Alert>
        ) : null}

        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="p-1">
            {templates.length === 0 ? (
              <Empty
                className={cn("border border-dashed border-border py-6", SHADCN_ITEM_RADIUS)}
              >
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <IconPlaceholder
                      lucide="Layers"
                      hugeicons="Layers01Icon"
                      remixicon="RiStackLine"
                    />
                  </EmptyMedia>
                  <EmptyTitle>{t("library.emptyTitle")}</EmptyTitle>
                  <EmptyDescription>{t("library.emptyDescription")}</EmptyDescription>
                </EmptyHeader>
                <EmptyContent>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={!bridgeAvailable || libraryBusy}
                    onClick={handleCapture}
                  >
                    <IconPlaceholder
                      lucide="Download"
                      hugeicons="Download01Icon"
                      remixicon="RiDownloadLine"
                    />
                    {t("library.captureHint")}
                  </Button>
                </EmptyContent>
              </Empty>
            ) : (
              <ItemGroup className="gap-2">
                {templates.map((item) => {
                  const selected = Boolean(draft?.id) && draft?.id === item.id;
                  return (
                    <Item
                      key={item.id}
                      variant={selected ? "muted" : "outline"}
                      role="button"
                      tabIndex={working ? -1 : 0}
                      aria-disabled={working || undefined}
                      onClick={() => handleSelectTemplate(item.id)}
                      onKeyDown={(event) => {
                        if (event.target !== event.currentTarget) return;
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          handleSelectTemplate(item.id);
                        }
                      }}
                      className={cn(
                        "flex-nowrap cursor-pointer items-start gap-2",
                        selected && "ring-2 ring-primary/60",
                        working && "cursor-default opacity-60"
                      )}
                    >
                      <ItemContent className="min-w-0">
                        <ItemTitle>{item.name}</ItemTitle>
                        {item.description ? (
                          <ItemDescription>{item.description}</ItemDescription>
                        ) : null}
                        <div className="mt-1 flex flex-wrap items-center gap-1">
                          <Badge variant="outline">
                            {t(`library.source.${item.source}`, {
                              defaultValue: item.source
                            })}
                          </Badge>
                          <Badge variant="outline">
                            {t("library.metaCsets", {
                              physical: item.physicalCsetCount,
                              spacing: item.spacingCsetCount,
                              electrical: item.electricalCsetCount
                            })}
                          </Badge>
                          <Badge variant="outline">
                            {t("library.metaNetClasses", { count: item.netClassCount })}
                          </Badge>
                          <Badge variant="outline">
                            {t("library.metaRules", {
                              classClass: item.classClassCount,
                              diffAuto: item.diffPairAutoCount,
                              diffExplicit: item.diffPairExplicitCount
                            })}
                          </Badge>
                        </div>
                        <p className="mt-1 text-[11px] text-muted-foreground">
                          {t("library.updatedAt", { date: formatCmTimestamp(item.updatedAt) })}
                        </p>
                      </ItemContent>
                      <ItemActions className="shrink-0 flex-col gap-1 sm:flex-row">
                        <Button
                          type="button"
                          size="icon-sm"
                          variant="ghost"
                          disabled={libraryBusy}
                          aria-label={t("library.copy")}
                          title={t("library.copy")}
                          onClick={(event) => {
                            event.stopPropagation();
                            handleDuplicateFromLibrary(item);
                          }}
                        >
                          <IconPlaceholder
                            lucide="Copy"
                            hugeicons="Copy01Icon"
                            remixicon="RiFileCopyLine"
                          />
                        </Button>
                        <Button
                          type="button"
                          size="icon-sm"
                          variant="ghost"
                          disabled={libraryBusy}
                          aria-label={t("library.delete")}
                          title={t("library.delete")}
                          onClick={(event) => {
                            event.stopPropagation();
                            setDeleteTarget(item);
                          }}
                        >
                          <IconPlaceholder
                            lucide="Trash2"
                            hugeicons="Delete02Icon"
                            remixicon="RiDeleteBinLine"
                          />
                        </Button>
                      </ItemActions>
                    </Item>
                  );
                })}
              </ItemGroup>
            )}
          </div>
        </ScrollArea>
      </CardContent>
    </Card>
  );

  const editorBody = loadingEditor ? (
    <div className="flex items-center justify-center gap-2 py-10 text-sm text-muted-foreground">
      <IconPlaceholder
        lucide="Loader2"
        hugeicons="Loading03Icon"
        remixicon="RiLoader4Line"
        className="animate-spin"
      />
      {t("editor.loading")}
    </div>
  ) : !draft || !validation ? (
    <Empty className={cn("border border-dashed border-border py-10", SHADCN_ITEM_RADIUS)}>
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <IconPlaceholder
            lucide="SlidersHorizontal"
            hugeicons="SlidersHorizontalIcon"
            remixicon="RiEqualizerLine"
          />
        </EmptyMedia>
        <EmptyTitle>{t("editor.emptyTitle")}</EmptyTitle>
        <EmptyDescription>{t("editor.emptyDescription")}</EmptyDescription>
      </EmptyHeader>
      <EmptyContent>
        <Button type="button" size="sm" disabled={libraryBusy} onClick={handleNewTemplate}>
          <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
          {t("library.new")}
        </Button>
      </EmptyContent>
    </Empty>
  ) : (
    <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
      <div className="flex flex-col gap-2.5 p-1">
      <Field>
        <FieldLabel htmlFor="cm-name">{t("editor.name")}</FieldLabel>
        <div className="flex flex-wrap items-center gap-2">
          <Input
            id="cm-name"
            value={draft.name}
            maxLength={CM_MAX_NAME_CHARS}
            disabled={working}
            aria-invalid={validation.nameError !== null || undefined}
            placeholder={t("editor.namePlaceholder")}
            className="min-w-[180px] flex-1"
            onChange={(event) =>
              updateDraft((template) => ({ ...template, name: event.target.value }))
            }
          />
          <Button
            type="button"
            size="default"
            disabled={working || !validation.valid || (!isDirty && Boolean(draft.id))}
            onClick={() => void handleSave()}
          >
            <IconPlaceholder
              lucide={saving ? "Loader2" : "Save"}
              hugeicons={saving ? "Loading03Icon" : "FloppyDiskIcon"}
              remixicon={saving ? "RiLoader4Line" : "RiSave3Line"}
              className={saving ? "animate-spin" : undefined}
            />
            {saving ? t("editor.saving") : t("editor.save")}
          </Button>
          <Button
            type="button"
            size="default"
            variant="outline"
            disabled={working || !validation.valid}
            onClick={() => void handleSaveAsCopy()}
          >
            <IconPlaceholder lucide="Copy" hugeicons="Copy01Icon" remixicon="RiFileCopyLine" />
            {t("editor.saveAsCopy")}
          </Button>
        </div>
        {validation.nameError ? <FieldError>{validation.nameError}</FieldError> : null}
      </Field>

      <Field>
        <FieldLabel htmlFor="cm-description">{t("editor.descriptionLabel")}</FieldLabel>
        <Input
          id="cm-description"
          value={draft.description}
          maxLength={1000}
          disabled={working}
          placeholder={t("editor.descriptionPlaceholder")}
          onChange={(event) =>
            updateDraft((template) => ({ ...template, description: event.target.value }))
          }
        />
      </Field>

      <div className="flex flex-wrap items-center justify-between gap-2">
        <FieldDescription>
          {t("editor.summary", {
            netClasses: draft.netClasses.length,
            csets:
              draft.physicalCsets.length +
              draft.spacingCsets.length +
              draft.electricalCsets.length,
            rules:
              draft.classClassRules.length +
              draft.diffPairAuto.length +
              draft.diffPairExplicit.length
          })}
        </FieldDescription>
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={working}
          onClick={() => void handleExport()}
        >
          <IconPlaceholder
            lucide={exporting ? "Loader2" : "Download"}
            hugeicons={exporting ? "Loading03Icon" : "Download01Icon"}
            remixicon={exporting ? "RiLoader4Line" : "RiDownloadLine"}
            className={exporting ? "animate-spin" : undefined}
          />
          {exporting ? t("editor.exporting") : t("editor.exportJson")}
        </Button>
      </div>

      {issueLines.length > 0 ? (
        <Alert variant="destructive">
          <AlertTitle>{t("editor.invalidTitle")}</AlertTitle>
          <AlertDescription>
            <ul className="list-disc space-y-0.5 pl-4 text-xs">
              {issueLines.map((line) => (
                <li key={line.key} className="break-words">
                  {line.text}
                </li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      ) : null}

      {captureWarnings.length > 0 ? (
        <Alert>
          <AlertTitle>{t("capture.warningsTitle")}</AlertTitle>
          <AlertDescription>
            <ul className="list-disc space-y-0.5 pl-4 text-xs">
              {captureWarnings.map((warning, index) => (
                <li key={`${index}-${warning}`} className="break-words">
                  {warning}
                </li>
              ))}
            </ul>
          </AlertDescription>
        </Alert>
      ) : null}

      <Tabs
        value={editorTab}
        onValueChange={(value) => {
          if (
            value === "netclass" ||
            value === "physical" ||
            value === "spacing" ||
            value === "electrical" ||
            value === "classclass" ||
            value === "diffpair" ||
            value === "preview"
          ) {
            setEditorTab(value);
          }
        }}
        className="flex flex-col"
      >
        <div className="flex shrink-0 flex-col gap-1.5">
          <TabsList className="grid w-full shrink-0 grid-cols-4">
            <TabsTrigger value="netclass">{t("tabs.netclass")}</TabsTrigger>
            <TabsTrigger value="physical">{t("tabs.physical")}</TabsTrigger>
            <TabsTrigger value="spacing">{t("tabs.spacing")}</TabsTrigger>
            <TabsTrigger value="electrical">{t("tabs.electrical")}</TabsTrigger>
          </TabsList>
          <TabsList className="grid w-full shrink-0 grid-cols-3">
            <TabsTrigger value="classclass">{t("tabs.classclass")}</TabsTrigger>
            <TabsTrigger value="diffpair">{t("tabs.diffpair")}</TabsTrigger>
            <TabsTrigger value="preview">{t("tabs.preview")}</TabsTrigger>
          </TabsList>
        </div>

        <TabsContent
          value="netclass"
          className="mt-2.5 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <div className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">{t("netClass.intro")}</p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={working || draft.netClasses.length >= MAX_ITEMS_PER_CATEGORY}
                  onClick={handleAddNetClass}
                >
                  <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                  {t("netClass.add")}
                </Button>
              </div>
              {draft.netClasses.length === 0 ? (
                <EmptyAddState
                  titleKey="netClass.emptyTitle"
                  descriptionKey="netClass.emptyDescription"
                  labelKey="netClass.add"
                  disabled={working}
                  onAdd={handleAddNetClass}
                />
              ) : (
                <ItemGroup className="gap-2">
                  {draft.netClasses.map((item, index) => (
                    <NetClassEditor
                      key={index}
                      netClass={item}
                      index={index}
                      issues={validation.netClassIssues[index] ?? []}
                      disabled={working}
                      duplicateDisabled={draft.netClasses.length >= MAX_ITEMS_PER_CATEGORY}
                      physicalOptions={physicalOptions}
                      spacingOptions={spacingOptions}
                      electricalOptions={electricalOptions}
                      matchState={matchResults[index]}
                      matchAvailable={bridgeAvailable}
                      onChange={(patch) => handleUpdateNetClass(index, patch)}
                      onDuplicate={() => handleDuplicateNetClass(index)}
                      onDelete={() => handleDeleteNetClass(index)}
                      onMatch={() => void handleMatchNetClass(index)}
                    />
                  ))}
                </ItemGroup>
              )}
          </div>
        </TabsContent>

        <TabsContent
          value="physical"
          className="mt-2.5 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <div className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">{t("physical.intro")}</p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={
                    working || draft.physicalCsets.length >= MAX_ITEMS_PER_CATEGORY
                  }
                  onClick={handleAddPhysicalCset}
                >
                  <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                  {t("physical.add")}
                </Button>
              </div>
              {draft.physicalCsets.length === 0 ? (
                <EmptyAddState
                  titleKey="physical.emptyTitle"
                  descriptionKey="physical.emptyDescription"
                  labelKey="physical.add"
                  disabled={working}
                  onAdd={handleAddPhysicalCset}
                />
              ) : (
                <ItemGroup className="gap-2">
                  {draft.physicalCsets.map((item, index) => (
                    <PhysicalCsetEditor
                      key={index}
                      cset={item}
                      index={index}
                      issues={validation.physicalIssues[index] ?? []}
                      disabled={working}
                      duplicateDisabled={draft.physicalCsets.length >= MAX_ITEMS_PER_CATEGORY}
                      onChange={(patch) => handleUpdatePhysicalCset(index, patch)}
                      onDuplicate={() => handleDuplicatePhysicalCset(index)}
                      onDelete={() => handleDeletePhysicalCset(index)}
                    />
                  ))}
                </ItemGroup>
              )}
          </div>
        </TabsContent>

        <TabsContent
          value="spacing"
          className="mt-2.5 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <div className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">{t("spacing.intro")}</p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={working || draft.spacingCsets.length >= MAX_ITEMS_PER_CATEGORY}
                  onClick={handleAddSpacingCset}
                >
                  <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                  {t("spacing.add")}
                </Button>
              </div>
              {draft.spacingCsets.length === 0 ? (
                <EmptyAddState
                  titleKey="spacing.emptyTitle"
                  descriptionKey="spacing.emptyDescription"
                  labelKey="spacing.add"
                  disabled={working}
                  onAdd={handleAddSpacingCset}
                />
              ) : (
                <ItemGroup className="gap-2">
                  {draft.spacingCsets.map((item, index) => (
                    <SpacingCsetEditor
                      key={index}
                      cset={item}
                      index={index}
                      issues={validation.spacingIssues[index] ?? []}
                      disabled={working}
                      duplicateDisabled={draft.spacingCsets.length >= MAX_ITEMS_PER_CATEGORY}
                      onChange={(patch) => handleUpdateSpacingCset(index, patch)}
                      onDuplicate={() => handleDuplicateSpacingCset(index)}
                      onDelete={() => handleDeleteSpacingCset(index)}
                    />
                  ))}
                </ItemGroup>
              )}
          </div>
        </TabsContent>

        <TabsContent
          value="electrical"
          className="mt-2.5 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <div className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">{t("electrical.intro")}</p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={
                    working || draft.electricalCsets.length >= MAX_ITEMS_PER_CATEGORY
                  }
                  onClick={handleAddElectricalCset}
                >
                  <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                  {t("electrical.add")}
                </Button>
              </div>
              {draft.electricalCsets.length === 0 ? (
                <EmptyAddState
                  titleKey="electrical.emptyTitle"
                  descriptionKey="electrical.emptyDescription"
                  labelKey="electrical.add"
                  disabled={working}
                  onAdd={handleAddElectricalCset}
                />
              ) : (
                <ItemGroup className="gap-2">
                  {draft.electricalCsets.map((item, index) => (
                    <ElectricalCsetEditor
                      key={index}
                      cset={item}
                      index={index}
                      issues={validation.electricalIssues[index] ?? []}
                      disabled={working}
                      duplicateDisabled={draft.electricalCsets.length >= MAX_ITEMS_PER_CATEGORY}
                      onChange={(patch) => handleUpdateElectricalCset(index, patch)}
                      onDuplicate={() => handleDuplicateElectricalCset(index)}
                      onDelete={() => handleDeleteElectricalCset(index)}
                    />
                  ))}
                </ItemGroup>
              )}
          </div>
        </TabsContent>

        <TabsContent
          value="classclass"
          className="mt-2.5 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <div className="flex flex-col gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">{t("classClass.intro")}</p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={
                    working || draft.classClassRules.length >= MAX_ITEMS_PER_CATEGORY
                  }
                  onClick={handleAddClassClass}
                >
                  <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                  {t("classClass.add")}
                </Button>
              </div>
              {draft.classClassRules.length === 0 ? (
                <EmptyAddState
                  titleKey="classClass.emptyTitle"
                  descriptionKey="classClass.emptyDescription"
                  labelKey="classClass.add"
                  disabled={working}
                  onAdd={handleAddClassClass}
                />
              ) : (
                <ItemGroup className="gap-2">
                  {draft.classClassRules.map((item, index) => (
                    <ClassClassEditor
                      key={index}
                      rule={item}
                      index={index}
                      issues={validation.classClassIssues[index] ?? []}
                      disabled={working}
                      spacingOptions={spacingOptions}
                      onChange={(patch) => handleUpdateClassClass(index, patch)}
                      onDelete={() => handleDeleteClassClass(index)}
                    />
                  ))}
                </ItemGroup>
              )}
          </div>
        </TabsContent>

        <TabsContent
          value="diffpair"
          className="mt-2.5 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <div className="flex flex-col gap-3">
              <div className="flex flex-col gap-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex min-w-0 flex-col gap-0.5">
                    <h3 className="text-sm font-medium">{t("diffAuto.title")}</h3>
                    <FieldDescription>{t("diffAuto.intro")}</FieldDescription>
                  </div>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={working || draft.diffPairAuto.length >= MAX_ITEMS_PER_CATEGORY}
                    onClick={handleAddDiffAuto}
                  >
                    <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                    {t("diffAuto.add")}
                  </Button>
                </div>
                {draft.diffPairAuto.length === 0 ? (
                  <EmptyAddState
                    titleKey="diffAuto.emptyTitle"
                    descriptionKey="diffAuto.emptyDescription"
                    labelKey="diffAuto.add"
                    disabled={working}
                    onAdd={handleAddDiffAuto}
                  />
                ) : (
                  <ItemGroup className="gap-2">
                    {draft.diffPairAuto.map((item, index) => (
                      <DiffPairAutoEditor
                        key={index}
                        rule={item}
                        index={index}
                        issues={validation.diffAutoIssues[index] ?? []}
                        disabled={working}
                        physicalOptions={physicalOptions}
                        spacingOptions={spacingOptions}
                        onChange={(patch) => handleUpdateDiffAuto(index, patch)}
                        onDelete={() => handleDeleteDiffAuto(index)}
                      />
                    ))}
                  </ItemGroup>
                )}
              </div>

              <Separator />

              <div className="flex flex-col gap-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div className="flex min-w-0 flex-col gap-0.5">
                    <h3 className="text-sm font-medium">{t("diffExplicit.title")}</h3>
                    <FieldDescription>{t("diffExplicit.intro")}</FieldDescription>
                  </div>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={
                      working || draft.diffPairExplicit.length >= MAX_ITEMS_PER_CATEGORY
                    }
                    onClick={handleAddDiffExplicit}
                  >
                    <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                    {t("diffExplicit.add")}
                  </Button>
                </div>
                {draft.diffPairExplicit.length === 0 ? (
                  <EmptyAddState
                    titleKey="diffExplicit.emptyTitle"
                    descriptionKey="diffExplicit.emptyDescription"
                    labelKey="diffExplicit.add"
                    disabled={working}
                    onAdd={handleAddDiffExplicit}
                  />
                ) : (
                  <ItemGroup className="gap-2">
                    {draft.diffPairExplicit.map((item, index) => (
                      <DiffPairExplicitEditor
                        key={index}
                        pair={item}
                        index={index}
                        issues={validation.diffExplicitIssues[index] ?? []}
                        disabled={working}
                        duplicateDisabled={draft.diffPairExplicit.length >= MAX_ITEMS_PER_CATEGORY}
                        physicalOptions={physicalOptions}
                        spacingOptions={spacingOptions}
                        onChange={(patch) => handleUpdateDiffExplicit(index, patch)}
                        onDuplicate={() => handleDuplicateDiffExplicit(index)}
                        onDelete={() => handleDeleteDiffExplicit(index)}
                      />
                    ))}
                  </ItemGroup>
                )}
              </div>
          </div>
        </TabsContent>

        <TabsContent
          value="preview"
          className="mt-2.5 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <div className="flex flex-col gap-3">
              <ConstraintManagerPreviewPanel
                preview={preview}
                previewError={previewError}
                stale={previewStale}
                previewing={previewing}
                applying={applying}
                canGenerate={Boolean(bridgeAvailable && draft && validation.valid && !working)}
                canApply={canApplyNow}
                refreshDrc={refreshDrc}
                bridgeAvailable={bridgeAvailable}
                applyResult={applyResult}
                applyError={applyError}
                snapshot={snapshot}
                snapshotLoading={snapshotLoading}
                snapshotError={snapshotError}
                snapshotMatchesActive={snapshotMatchesActive}
                activeDesignName={context?.designName || ""}
                canRollback={canRollbackNow}
                rollingBack={rollingBack}
                rollbackResult={rollbackResult}
                rollbackError={rollbackError}
                onRefreshDrcChange={setRefreshDrc}
                onGenerate={() => void handleGeneratePreview()}
                onApply={() => {
                  if (canApplyNow) setConfirmApplyOpen(true);
                }}
                onRollback={() => {
                  if (canRollbackNow) setConfirmRollbackOpen(true);
                }}
              />
          </div>
        </TabsContent>
      </Tabs>

      <div className="flex flex-wrap items-center justify-between gap-2">
        <FieldDescription>{t("editor.footerHint")}</FieldDescription>
        <Button
          type="button"
          size="default"
          disabled={!bridgeAvailable || !validation.valid || working}
          onClick={() => void handleGeneratePreview()}
        >
          <IconPlaceholder
            lucide={previewing ? "Loader2" : "RotateCw"}
            hugeicons={previewing ? "Loading03Icon" : "Refresh01Icon"}
            remixicon={previewing ? "RiLoader4Line" : "RiRefreshLine"}
            className={previewing ? "animate-spin" : undefined}
          />
          {previewing ? t("preview.generating") : t("preview.generate")}
        </Button>
      </div>
      </div>
    </ScrollArea>
  );

  const editorCard = (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardHeader>
        <CardTitle>{t("editor.title")}</CardTitle>
        <CardDescription>{t("editor.description")}</CardDescription>
        {draft ? (
          <CardAction>
            {!draft.id ? (
              <Badge variant="secondary">{t("editor.newBadge")}</Badge>
            ) : isDirty ? (
              <Badge variant="secondary">{t("editor.unsavedBadge")}</Badge>
            ) : (
              <Badge variant="outline">{t("editor.savedBadge")}</Badge>
            )}
          </CardAction>
        ) : null}
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2.5">
        {editorBody}
      </CardContent>
    </Card>
  );

  return (
    <div className="flex h-full min-h-0 flex-1 flex-col gap-2.5">
      <div
        className={cn(
          "flex shrink-0 flex-wrap items-center justify-between gap-2 border border-border/70 bg-card/85 px-3 py-2",
          SHADCN_PANEL_RADIUS
        )}
      >
        <div className="min-w-[220px] flex-1">
          <div className="flex min-w-0 items-center gap-2">
            <h2 className="truncate text-sm font-semibold tracking-tight text-foreground">
              {t("header.title")}
            </h2>
            <Badge variant={contextError ? "destructive" : "outline"}>{statusBadge}</Badge>
          </div>
          <p className="truncate text-[11px] text-muted-foreground" title={statusSummary}>
            {statusSummary}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={!bridgeAvailable || working}
            onClick={() => void refreshContext(false)}
          >
            <IconPlaceholder
              lucide={loadingContext ? "Loader2" : "RefreshCw"}
              hugeicons={loadingContext ? "Loading03Icon" : "Refresh01Icon"}
              remixicon={loadingContext ? "RiLoader4Line" : "RiRefreshLine"}
              className={loadingContext ? "animate-spin" : undefined}
            />
            {t("header.refreshBoard")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={!bridgeAvailable || working}
            onClick={handleCapture}
          >
            <IconPlaceholder
              lucide={capturing ? "Loader2" : "Download"}
              hugeicons={capturing ? "Loading03Icon" : "Download01Icon"}
              remixicon={capturing ? "RiLoader4Line" : "RiDownloadLine"}
              className={capturing ? "animate-spin" : undefined}
            />
            {capturing ? t("header.capturing") : t("header.capture")}
          </Button>
        </div>
      </div>

      {isWide ? (
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(230px,0.36fr)_minmax(0,1fr)] gap-3">
          {libraryCard}
          {editorCard}
        </div>
      ) : (
        <Tabs
          value={narrowTab}
          onValueChange={(value) => setNarrowTab(value === "library" ? "library" : "editor")}
          className="flex min-h-0 flex-1 flex-col"
        >
          <TabsList className="grid w-full shrink-0 grid-cols-2">
            <TabsTrigger value="library">{t("tabs.library")}</TabsTrigger>
            <TabsTrigger value="editor">{t("tabs.editor")}</TabsTrigger>
          </TabsList>
          <TabsContent
            value="library"
            className="mt-2.5 min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
          >
            {libraryCard}
          </TabsContent>
          <TabsContent
            value="editor"
            className="mt-2.5 min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
          >
            {editorCard}
          </TabsContent>
        </Tabs>
      )}

      <AlertDialog
        open={pendingAction !== null}
        onOpenChange={(open) => {
          if (!open) setPendingAction(null);
        }}
      >
        <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
          <AlertDialogHeader>
            <AlertDialogTitle>{t("confirm.discardTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("confirm.discardDescription")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("confirm.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={() => {
                const run = pendingAction;
                setPendingAction(null);
                run?.();
              }}
            >
              {t("confirm.discardAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <AlertDialog
        open={deleteTarget !== null}
        onOpenChange={(open) => {
          if (!open) setDeleteTarget(null);
        }}
      >
        <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
          <AlertDialogHeader>
            <AlertDialogTitle>{t("confirm.deleteTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("confirm.deleteDescription", { name: deleteTarget?.name ?? "-" })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("confirm.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={deletingId !== null}
              onClick={() => void handleConfirmDelete()}
            >
              {t("confirm.deleteAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <AlertDialog open={confirmApplyOpen} onOpenChange={setConfirmApplyOpen}>
        <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
          <AlertDialogHeader>
            <AlertDialogTitle>{t("confirm.applyTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("confirm.applyDescription", {
                design: context?.designName || preview?.designName || "-",
                planned: preview?.summary.planned ?? 0,
                backupDir: preview?.backupDir || "-"
              })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("confirm.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={applying || !canApplyNow}
              onClick={() => void handleConfirmApply()}
            >
              {t("confirm.applyAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <AlertDialog open={confirmRollbackOpen} onOpenChange={setConfirmRollbackOpen}>
        <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
          <AlertDialogHeader>
            <AlertDialogTitle>{t("confirm.rollbackTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("confirm.rollbackDescription", {
                template: snapshot?.snapshot?.templateName || "-",
                design: context?.designName || snapshot?.snapshot?.designName || "-",
                date: formatCmTimestamp(snapshot?.snapshot?.savedAt ?? 0)
              })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <Alert>
            <AlertTitle>{t("snapshot.rollbackLimitationsTitle")}</AlertTitle>
            <AlertDescription>{t("snapshot.rollbackLimitations")}</AlertDescription>
          </Alert>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("confirm.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={rollingBack || !canRollbackNow}
              onClick={() => void handleConfirmRollback()}
            >
              {t("confirm.rollbackAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
