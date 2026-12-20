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
import { Checkbox } from "@/components/ui/checkbox";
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
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import {
  SHADCN_ITEM_RADIUS,
  SHADCN_PANEL_RADIUS
} from "@/features/boomflow/constants";
import { useToolAction } from "@/features/boomflow/hooks/use-tool-action";
import { useAppStore } from "@/features/boomflow/store";
import type {
  XCrossApplyResult,
  XCrossCurrentContext,
  XCrossDisplayUnit,
  XCrossImpedanceRow,
  XCrossLayer,
  XCrossPreview,
  XCrossTemplate,
  XCrossTemplateSummary
} from "@/features/boomflow/types";
import { resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

import { ImpedanceEditor, LayerEditor } from "./xcross-editors";
import { saveXCrossExportFile } from "./xcross-files";
import {
  cloneTemplate,
  createDefaultImpedanceRow,
  createDefaultLayer,
  createNewTemplate,
  formatDisplayNumber,
  nextImpedanceRowId,
  normalizeTemplatePositions,
  templateToImportJson,
  validateTemplate,
  XCROSS_MAX_IMPORT_BYTES,
  XCROSS_MAX_NAME_CHARS
} from "./xcross-model";
import { XCrossPreviewPanel } from "./xcross-preview";

const WIDE_BREAKPOINT_PX = 768;
const MAX_LAYERS = 64;
const MAX_IMPEDANCE_ROWS = 500;
const UNSAVED_SNAPSHOT = "__boomflow_unsaved__";

type LibraryTab = "library" | "editor";
type EditorTab = "stackup" | "impedance" | "preview";

function describeError(error: unknown): string {
  const resolved = resolveError(error, "XCROSS_FAILED");
  return resolved.detail.trim() || resolved.message.trim();
}

function templateFingerprint(template: XCrossTemplate): string {
  const normalized = normalizeTemplatePositions(template);
  return JSON.stringify({
    name: normalized.name.trim(),
    description: normalized.description.trim(),
    displayUnit: normalized.displayUnit,
    autoPickPrimary: normalized.autoPickPrimary,
    layers: normalized.layers,
    impedanceTable: normalized.impedanceTable
  });
}

function sanitizeFileName(name: string): string {
  const cleaned = name
    .trim()
    .replace(/[\\/:*?"<>|]+/g, "-")
    .replace(/\s+/g, "_")
    .replace(/^[-_.]+|[-_.]+$/g, "");
  return cleaned || "xcross-template";
}

function formatTimestamp(value: number): string {
  if (!Number.isFinite(value) || value <= 0) return "-";
  try {
    return new Date(value).toLocaleString();
  } catch {
    return "-";
  }
}

function buildCopyName(base: string, suffixText: string, fallback: string): string {
  const suffix = ` ${suffixText}`;
  const suffixLength = Array.from(suffix).length;
  const source = Array.from(base.trim() || fallback);
  const head = source.slice(0, Math.max(1, XCROSS_MAX_NAME_CHARS - suffixLength)).join("");
  return `${head}${suffix}`;
}

function shiftOpenKeys(
  previous: Record<number, boolean>,
  removedIndex: number
): Record<number, boolean> {
  const next: Record<number, boolean> = {};
  for (const [key, value] of Object.entries(previous)) {
    const index = Number(key);
    if (index < removedIndex) next[index] = value;
    else if (index > removedIndex) next[index - 1] = value;
  }
  return next;
}

export function XCrossView() {
  const { t } = useTranslation("xcross");
  const busy = useAppStore((s) => s.busy);
  const bridgeAvailable = useAppStore((s) => s.bridgeAvailable);
  const runToolAction = useToolAction();

  const [isWide, setIsWide] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= WIDE_BREAKPOINT_PX : true
  );
  const [narrowTab, setNarrowTab] = useState<LibraryTab>("editor");
  const [editorTab, setEditorTab] = useState<EditorTab>("stackup");

  const [templates, setTemplates] = useState<XCrossTemplateSummary[]>([]);
  const [libraryError, setLibraryError] = useState<string | null>(null);
  const [loadingLibrary, setLoadingLibrary] = useState(false);
  const [loadingTemplate, setLoadingTemplate] = useState(false);
  const [importingLibrary, setImportingLibrary] = useState(false);
  const [exporting, setExporting] = useState(false);

  const [draft, setDraft] = useState<XCrossTemplate | null>(null);
  const [pristineSnapshot, setPristineSnapshot] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [capturing, setCapturing] = useState(false);

  const [context, setContext] = useState<XCrossCurrentContext | null>(null);
  const [contextError, setContextError] = useState<string | null>(null);
  const [loadingContext, setLoadingContext] = useState(false);

  const [openLayers, setOpenLayers] = useState<Record<number, boolean>>({ 0: true });
  const [openRows, setOpenRows] = useState<Record<number, boolean>>({});

  const [preview, setPreview] = useState<XCrossPreview | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewKeyAtRun, setPreviewKeyAtRun] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [applying, setApplying] = useState(false);
  const [applyResult, setApplyResult] = useState<XCrossApplyResult | null>(null);
  const [applyError, setApplyError] = useState<string | null>(null);
  const [refreshDrc, setRefreshDrc] = useState(false);

  const [confirmApplyOpen, setConfirmApplyOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<XCrossTemplateSummary | null>(null);
  const [pendingAction, setPendingAction] = useState<(() => void) | null>(null);

  const importInputRef = useRef<HTMLInputElement | null>(null);
  const bootstrappedRef = useRef(false);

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

  const displayUnit: XCrossDisplayUnit = draft?.displayUnit ?? "mil";

  const isDirty = useMemo(() => {
    if (!draft) return false;
    if (pristineSnapshot === null) return true;
    return templateFingerprint(draft) !== pristineSnapshot;
  }, [draft, pristineSnapshot]);

  const previewKey = useMemo(
    () =>
      draft
        ? JSON.stringify({
            layers: draft.layers,
            impedanceTable: draft.impedanceTable,
            autoPickPrimary: draft.autoPickPrimary
          })
        : "",
    [draft]
  );

  const previewStale = Boolean(preview && previewKeyAtRun !== previewKey);

  const issueLines = useMemo(() => {
    if (!draft || !validation) return [] as { key: string; text: string }[];
    const lines: { key: string; text: string }[] = [];
    if (validation.nameError) {
      lines.push({ key: "name", text: validation.nameError });
    }
    validation.templateErrors.forEach((message, index) => {
      lines.push({ key: `template-${index}`, text: message });
    });
    Object.entries(validation.layerIssues).forEach(([indexKey, issues]) => {
      const index = Number(indexKey);
      const layer = draft.layers[index];
      const label = translate("validation.layerLabel", {
        index: index + 1,
        name: layer?.name?.trim() || translate("layer.unnamed")
      });
      issues.forEach((message, issueIndex) => {
        lines.push({ key: `layer-${indexKey}-${issueIndex}`, text: `${label}: ${message}` });
      });
    });
    Object.entries(validation.rowIssues).forEach(([rowKey, issues]) => {
      const label = translate("validation.rowLabel", { id: rowKey });
      issues.forEach((message, issueIndex) => {
        lines.push({ key: `row-${rowKey}-${issueIndex}`, text: `${label}: ${message}` });
      });
    });
    return lines;
  }, [draft, translate, validation]);

  const refreshContext = useCallback(
    async (silent: boolean) => {
      if (!bridgeAvailable) {
        setContext(null);
        setContextError(null);
        setLoadingContext(false);
        return;
      }
      setLoadingContext(true);
      try {
        const next = await boomflowApi.xcrossGetCurrent();
        setContext(next);
        setContextError(null);
        if (!silent) toast.success(t("toast.contextRefreshed"));
      } catch (error) {
        const message = describeError(error);
        setContext(null);
        setContextError(message);
        if (!silent) {
          toast.error(t("toast.contextFailed"), { description: message });
        }
      } finally {
        setLoadingContext(false);
      }
    },
    [bridgeAvailable, t]
  );

  useEffect(() => {
    if (bridgeAvailable) {
      void refreshContext(true);
    } else {
      setContext(null);
      setContextError(null);
      setLoadingContext(false);
    }
  }, [bridgeAvailable, refreshContext]);

  const refreshLibrary = useCallback(
    async (quiet: boolean) => {
      setLoadingLibrary(true);
      try {
        const list = await boomflowApi.xcrossListTemplates();
        setTemplates(list);
        setLibraryError(null);
      } catch (error) {
        const message = describeError(error);
        setLibraryError(message);
        if (!quiet) {
          toast.error(t("toast.libraryLoadFailed"), { description: message });
        }
      } finally {
        setLoadingLibrary(false);
      }
    },
    [t]
  );

  const resetTransientState = useCallback(() => {
    setPreview(null);
    setPreviewError(null);
    setPreviewKeyAtRun(null);
    setApplyResult(null);
    setApplyError(null);
    setOpenLayers({ 0: true });
    setOpenRows({});
  }, []);

  const applyLoadedTemplate = useCallback(
    (template: XCrossTemplate, snapshotOverride?: string) => {
      const normalized = normalizeTemplatePositions(cloneTemplate(template));
      setDraft(normalized);
      setPristineSnapshot(snapshotOverride ?? templateFingerprint(normalized));
      resetTransientState();
      setEditorTab("stackup");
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
        const list = await boomflowApi.xcrossListTemplates();
        setTemplates(list);
        setLibraryError(null);
        if (list[0]) {
          try {
            const loaded = await boomflowApi.xcrossGetTemplate({ id: list[0].id });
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
      }
    })();
  }, [applyLoadedTemplate, t]);

  const loadTemplateById = useCallback(
    async (id: string): Promise<XCrossTemplate | null> => {
      setLoadingTemplate(true);
      try {
        return await boomflowApi.xcrossGetTemplate({ id });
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
    (updater: (template: XCrossTemplate) => XCrossTemplate) => {
      setDraft((previous) =>
        previous ? normalizeTemplatePositions(updater(previous)) : previous
      );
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
      const action = await runToolAction(() => boomflowApi.xcrossCaptureTemplate());
      if (!action.ok) {
        toast.error(t("toast.captureFailed"), {
          description: action.error.detail || action.error.message
        });
        return;
      }
      applyLoadedTemplate(action.data.template, UNSAVED_SNAPSHOT);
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
    loadingTemplate ||
    importingLibrary ||
    saving ||
    exporting ||
    capturing ||
    previewing ||
    applying ||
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
      if (draft?.id === id) {
        setNarrowTab("editor");
        return;
      }
      if (loadingTemplate) return;
      requestDiscard(() => {
        void openTemplateById(id);
      });
    },
    [draft?.id, loadingTemplate, openTemplateById, requestDiscard]
  );

  const handleDuplicateFromLibrary = useCallback(
    (item: XCrossTemplateSummary) => {
      if (working) return;
      requestDiscard(() => {
        void (async () => {
          const loaded = await loadTemplateById(item.id);
          if (!loaded) return;
          const copyTemplate = normalizeTemplatePositions({
            ...cloneTemplate(loaded),
            id: "",
            name: buildCopyName(loaded.name, t("library.copySuffix"), t("defaults.templateName")),
            createdAt: 0,
            updatedAt: 0
          });
          applyLoadedTemplate(copyTemplate, UNSAVED_SNAPSHOT);
          toast.success(t("toast.copyCreated", { name: copyTemplate.name }));
        })();
      });
    },
    [applyLoadedTemplate, loadTemplateById, requestDiscard, t, working]
  );

  const handleSave = useCallback(async () => {
    if (!draft || !validation?.valid || working) return;
    const template = normalizeTemplatePositions(cloneTemplate(draft));
    setSaving(true);
    try {
      const outcome = await runToolAction(() =>
        boomflowApi.xcrossSaveTemplate({ template })
      );
      if (!outcome.ok) {
        toast.error(t("toast.saveFailed"), {
          description: outcome.error.detail || outcome.error.message
        });
        return;
      }
      const saved = normalizeTemplatePositions(cloneTemplate(outcome.data));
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
    const copy = normalizeTemplatePositions({
      ...cloneTemplate(draft),
      id: "",
      name: buildCopyName(draft.name, t("library.copySuffix"), t("defaults.templateName")),
      createdAt: 0,
      updatedAt: 0
    });
    setSaving(true);
    try {
      const outcome = await runToolAction(() =>
        boomflowApi.xcrossSaveTemplate({ template: copy })
      );
      if (!outcome.ok) {
        toast.error(t("toast.saveFailedCopy"), {
          description: outcome.error.detail || outcome.error.message
        });
        return;
      }
      const saved = normalizeTemplatePositions(cloneTemplate(outcome.data));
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
      const outcome = await runToolAction(() =>
        boomflowApi.xcrossDeleteTemplate({ id: target.id })
      );
      if (!outcome.ok) {
        toast.error(t("toast.deleteFailed"), {
          description: outcome.error.detail || outcome.error.message
        });
        return;
      }
      toast.success(t("toast.deleted", { name: target.name }));
      let remaining: XCrossTemplateSummary[] = templates.filter(
        (item) => item.id !== target.id
      );
      try {
        const refreshed = await boomflowApi.xcrossListTemplates();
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
      if (file.size > XCROSS_MAX_IMPORT_BYTES) {
        toast.error(
          t("toast.fileTooLarge", {
            max: Math.round(XCROSS_MAX_IMPORT_BYTES / (1024 * 1024))
          })
        );
        return;
      }
      setImportingLibrary(true);
      try {
        const content = await file.text();
        const outcome = await runToolAction(() =>
          boomflowApi.xcrossImportTemplate({ content })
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
      const content = `${templateToImportJson(normalizeTemplatePositions(draft))}\n`;
      const result = await saveXCrossExportFile({
        content,
        defaultFileName: `${sanitizeFileName(draft.name)}.json`,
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

  // Layer and impedance editing helpers
  const handleAddLayer = useCallback(() => {
    if (!draft) return;
    const used = new Set(draft.layers.map((layer) => layer.name.trim().toUpperCase()));
    let suffix = draft.layers.length + 1;
    let name = `L${suffix}`;
    while (used.has(name.toUpperCase())) {
      suffix += 1;
      name = `L${suffix}`;
    }
    let insertionIndex = draft.layers.length;
    const bottomCopperIndex = draft.layers.reduce((found, layer, index) => {
      const type = layer.layerType.trim().toUpperCase();
      const isCopper = type === "CONDUCTOR" || type === "PLANE";
      const isTop = layer.name.trim().toUpperCase() === "TOP";
      return isCopper && !isTop ? index : found;
    }, -1);
    if (bottomCopperIndex >= 0) {
      insertionIndex = bottomCopperIndex;
    } else {
      const lastIndex = draft.layers.length - 1;
      const last = lastIndex >= 0 ? draft.layers[lastIndex] : null;
      if (last) {
        const lastType = last.layerType.trim().toUpperCase();
        const lastFunction = last.layerFunction.trim().toUpperCase();
        if (lastType === "SURFACE" || lastFunction === "SURFACE") insertionIndex = lastIndex;
      }
    }
    const layer = createDefaultLayer(insertionIndex, {
      name,
      layerType: "CONDUCTOR",
      layerFunction: "CONDUCTOR",
      material: "1OZ_COPPER"
    });
    updateDraft((template) => {
      const layers = [...template.layers];
      layers.splice(insertionIndex, 0, layer);
      return { ...template, layers };
    });
    setOpenLayers((previous) => {
      const next: Record<number, boolean> = {};
      for (const [key, value] of Object.entries(previous)) {
        const position = Number(key);
        next[position >= insertionIndex ? position + 1 : position] = value;
      }
      next[insertionIndex] = true;
      return next;
    });
  }, [draft, updateDraft]);

  const handleUpdateLayer = useCallback(
    (index: number, patch: Partial<XCrossLayer>) => {
      updateDraft((template) => ({
        ...template,
        layers: template.layers.map((layer, position) => {
          if (position !== index) return layer;
          if (patch.layerType === undefined) return { ...layer, ...patch };
          const previousType = layer.layerType.trim().toUpperCase();
          const nextType = patch.layerType.trim().toUpperCase();
          const nextLayer: XCrossLayer = { ...layer, ...patch };
          if (previousType === nextType) return nextLayer;
          const oldMaterial = layer.material.trim().toUpperCase();
          const oldFunction = layer.layerFunction.trim().toUpperCase();
          const nextFunction = nextLayer.layerFunction.trim().toUpperCase();
          if (nextType === "MASK") {
            if (
              !nextFunction ||
              ["CONDUCTOR", "PLANE", "DIELECTRIC", "SURFACE"].includes(oldFunction)
            ) {
              nextLayer.layerFunction = "SOLDER_MASK";
            }
            if (
              !nextLayer.material.trim() ||
              oldMaterial.includes("COPPER") ||
              ["FR-4", "FR4", "AIR"].includes(oldMaterial)
            ) {
              nextLayer.material = "SOLDERMASK";
            }
            if (nextLayer.etchFactor !== 0) nextLayer.etchFactor = 0;
          } else if (nextType === "DIELECTRIC") {
            if (
              !nextFunction ||
              ["CONDUCTOR", "SIGNAL", "PLANE", "SURFACE", "SOLDER_MASK"].includes(oldFunction)
            ) {
              nextLayer.layerFunction = "DIELECTRIC";
            }
            if (
              !nextLayer.material.trim() ||
              oldMaterial.includes("COPPER") ||
              ["SOLDERMASK", "AIR"].includes(oldMaterial)
            ) {
              nextLayer.material = "FR-4";
            }
            if (nextLayer.etchFactor !== 0) nextLayer.etchFactor = 0;
          } else if (nextType === "SURFACE") {
            if (
              !nextFunction ||
              ["CONDUCTOR", "SIGNAL", "PLANE", "DIELECTRIC", "SOLDER_MASK"].includes(oldFunction)
            ) {
              nextLayer.layerFunction = "SURFACE";
            }
            if (
              !nextLayer.material.trim() ||
              oldMaterial.includes("COPPER") ||
              ["SOLDERMASK", "FR-4", "FR4"].includes(oldMaterial)
            ) {
              nextLayer.material = "AIR";
            }
          } else if (nextType === "CONDUCTOR" || nextType === "PLANE") {
            if (
              !nextFunction ||
              ["DIELECTRIC", "SURFACE", "SOLDER_MASK"].includes(oldFunction)
            ) {
              nextLayer.layerFunction = nextType;
            }
            if (
              !nextLayer.material.trim() ||
              ["SOLDERMASK", "FR-4", "FR4", "AIR"].includes(oldMaterial)
            ) {
              nextLayer.material = "1OZ_COPPER";
            }
          }
          return nextLayer;
        })
      }));
    },
    [updateDraft]
  );

  const handleMoveLayer = useCallback(
    (index: number, delta: number) => {
      const target = index + delta;
      if (!draft || target < 0 || target >= draft.layers.length) return;
      updateDraft((template) => {
        const layers = [...template.layers];
        const [moved] = layers.splice(index, 1);
        layers.splice(target, 0, moved);
        return { ...template, layers };
      });
      setOpenLayers((previous) => {
        if (previous[index] === undefined && previous[target] === undefined) {
          return previous;
        }
        const next = { ...previous };
        const fromValue = previous[index];
        const toValue = previous[target];
        if (toValue === undefined) delete next[index];
        else next[index] = toValue;
        if (fromValue === undefined) delete next[target];
        else next[target] = fromValue;
        return next;
      });
    },
    [draft, updateDraft]
  );

  const handleDuplicateLayer = useCallback(
    (index: number) => {
      if (!draft) return;
      updateDraft((template) => {
        const source = template.layers[index];
        if (!source) return template;
        const used = new Set(template.layers.map((layer) => layer.name.trim().toUpperCase()));
        const base = source.name.trim() || "L";
        let candidate = `${base}_copy`;
        let counter = 2;
        while (used.has(candidate.toUpperCase())) {
          candidate = `${base}_copy${counter}`;
          counter += 1;
        }
        const layers = [...template.layers];
        layers.splice(index + 1, 0, { ...source, name: candidate });
        return { ...template, layers };
      });
      setOpenLayers((previous) => {
        const next: Record<number, boolean> = {};
        for (const [key, value] of Object.entries(previous)) {
          const position = Number(key);
          next[position > index ? position + 1 : position] = value;
        }
        next[index + 1] = true;
        return next;
      });
    },
    [draft, updateDraft]
  );

  const handleDeleteLayer = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        layers: template.layers.filter((_, position) => position !== index)
      }));
      setOpenLayers((previous) => shiftOpenKeys(previous, index));
    },
    [updateDraft]
  );

  const handleAddRow = useCallback(() => {
    if (!draft) return;
    const id = nextImpedanceRowId(draft);
    const row = createDefaultImpedanceRow(draft.layers, id);
    const newIndex = draft.impedanceTable.length;
    updateDraft((template) => ({
      ...template,
      impedanceTable: [...template.impedanceTable, row]
    }));
    setOpenRows((previous) => ({ ...previous, [newIndex]: true }));
    setEditorTab("impedance");
  }, [draft, updateDraft]);

  const handleUpdateRow = useCallback(
    (index: number, patch: Partial<XCrossImpedanceRow>) => {
      updateDraft((template) => {
        const current = template.impedanceTable[index];
        if (!current) return template;
        const nextRow: XCrossImpedanceRow = { ...current, ...patch };
        const nextLayerKey = nextRow.signalLayer.trim().toUpperCase();
        const clearsOthers =
          nextRow.primary &&
          nextLayerKey !== "" &&
          (patch.primary === true || patch.signalLayer !== undefined);
        const rows = template.impedanceTable.map((row, position) => {
          if (position === index) return nextRow;
          if (
            clearsOthers &&
            row.primary &&
            row.signalLayer.trim().toUpperCase() === nextLayerKey
          ) {
            return { ...row, primary: false };
          }
          return row;
        });
        return { ...template, impedanceTable: rows };
      });
    },
    [updateDraft]
  );

  const handleDuplicateRow = useCallback(
    (index: number) => {
      if (!draft) return;
      const used = new Set(
        draft.impedanceTable.map((row) => row.id.trim().toUpperCase())
      );
      let candidate = nextImpedanceRowId(draft);
      let counter = 2;
      while (used.has(candidate.toUpperCase())) {
        candidate = `${nextImpedanceRowId(draft)}-${counter}`;
        counter += 1;
      }
      updateDraft((template) => {
        const source = template.impedanceTable[index];
        if (!source) return template;
        const rows = [...template.impedanceTable];
        rows.splice(index + 1, 0, {
          ...source,
          id: candidate,
          primary: false,
          enabled: true
        });
        return { ...template, impedanceTable: rows };
      });
      setOpenRows((previous) => {
        const next: Record<number, boolean> = {};
        for (const [key, value] of Object.entries(previous)) {
          const position = Number(key);
          next[position > index ? position + 1 : position] = value;
        }
        next[index + 1] = true;
        return next;
      });
    },
    [draft, updateDraft]
  );

  const handleDeleteRow = useCallback(
    (index: number) => {
      updateDraft((template) => ({
        ...template,
        impedanceTable: template.impedanceTable.filter((_, position) => position !== index)
      }));
      setOpenRows((previous) => shiftOpenKeys(previous, index));
    },
    [updateDraft]
  );

  const handleGeneratePreview = useCallback(async () => {
    if (!draft || !validation?.valid || !bridgeAvailable || working) return;
    const keyAtRun = previewKey;
    const template = normalizeTemplatePositions(cloneTemplate(draft));
    setPreviewing(true);
    setPreviewError(null);
    setApplyError(null);
    setEditorTab("preview");
    setNarrowTab("editor");
    try {
      const outcome = await runToolAction(() =>
        boomflowApi.xcrossPreviewApply({ template })
      );
      if (!outcome.ok) {
        const message = outcome.error.detail || outcome.error.message;
        setPreviewError(message);
        toast.error(t("toast.previewFailed"), { description: message });
        return;
      }
      setPreview(outcome.data);
      setPreviewKeyAtRun(keyAtRun);
      setApplyResult(null);
      setApplyError(null);
    } finally {
      setPreviewing(false);
    }
  }, [bridgeAvailable, draft, previewKey, runToolAction, t, validation, working]);

  const canApplyNow = Boolean(
    bridgeAvailable &&
      draft &&
      validation?.valid &&
      preview &&
      preview.canApply &&
      !previewStale &&
      !working
  );
  const previewAddedCount = preview
    ? preview.layers.filter((layer) => layer.status === "added").length
    : 0;

  const handleConfirmApply = useCallback(async () => {
    setConfirmApplyOpen(false);
    if (!draft || !validation?.valid || !preview || !preview.canApply || previewStale) {
      return;
    }
    const template = normalizeTemplatePositions(cloneTemplate(draft));
    setApplying(true);
    setApplyError(null);
    setApplyResult(null);
    try {
      const outcome = await runToolAction(() =>
        boomflowApi.xcrossApply({ template, refreshDrc })
      );
      if (!outcome.ok) {
        const message = outcome.error.detail || outcome.error.message;
        setApplyError(message);
        toast.error(t("toast.applyFailed"), { description: message });
        return;
      }
      setApplyResult(outcome.data);
      setPreview(null);
      setPreviewKeyAtRun(null);
      setPreviewError(null);
      const hasIssues =
        !outcome.data.ok ||
        outcome.data.layerSummary.failed > 0 ||
        outcome.data.impedanceSummary.failed > 0;
      if (!hasIssues) toast.success(t("toast.applied"));
      else toast.warning(t("toast.appliedWithIssues"));
      void refreshContext(true);
    } finally {
      setApplying(false);
    }
  }, [
    draft,
    preview,
    previewStale,
    refreshContext,
    refreshDrc,
    runToolAction,
    t,
    validation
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
  const statusSummary = !bridgeAvailable
    ? t("status.bridgeUnavailable")
    : contextError
      ? contextError
      : context
        ? t("status.summary", {
            design: context.designName || "-",
            layers: context.layerCount,
            copper: context.copperLayerCount,
            thickness: formatDisplayNumber(context.totalThicknessMil, displayUnit),
            unit: displayUnit,
            state: context.saved ? t("status.saved") : t("status.unsaved")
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
          <Button
            type="button"
            size="sm"
            disabled={libraryBusy}
            onClick={handleNewTemplate}
          >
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
          <div className="p-0.5">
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
                      tabIndex={0}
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
                        selected && "ring-2 ring-primary/60"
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
                            {t("library.metaLayers", {
                              copper: item.copperLayerCount,
                              layers: item.layerCount
                            })}
                          </Badge>
                          <Badge variant="outline">
                            {t("library.metaImpedance", { count: item.impedanceCount })}
                          </Badge>
                        </div>
                        <p className="mt-1 text-[11px] text-muted-foreground">
                          {t("library.updatedAt", { date: formatTimestamp(item.updatedAt) })}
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
            lucide="Layers"
            hugeicons="Layers01Icon"
            remixicon="RiStackLine"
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
    <>
      <Field>
        <FieldLabel htmlFor="xcross-name">{t("editor.name")}</FieldLabel>
        <div className="flex flex-wrap items-center gap-2">
          <Input
            id="xcross-name"
            value={draft.name}
            maxLength={XCROSS_MAX_NAME_CHARS}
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
        <FieldLabel htmlFor="xcross-description">{t("editor.descriptionLabel")}</FieldLabel>
        <Input
          id="xcross-description"
          value={draft.description}
          maxLength={1000}
          disabled={working}
          placeholder={t("editor.descriptionPlaceholder")}
          onChange={(event) =>
            updateDraft((template) => ({ ...template, description: event.target.value }))
          }
        />
      </Field>

      <div className="flex flex-wrap items-end justify-between gap-2">
        <div className="flex flex-col gap-1.5">
          <FieldLabel>{t("editor.displayUnit")}</FieldLabel>
          <ToggleGroup
            type="single"
            size="sm"
            variant="outline"
            value={draft.displayUnit}
            disabled={working}
            aria-label={t("editor.displayUnit")}
            onValueChange={(value) => {
              if (value === "mil" || value === "mm") {
                updateDraft((template) => ({ ...template, displayUnit: value }));
              }
            }}
          >
            <ToggleGroupItem value="mil">{t("editor.unitMil")}</ToggleGroupItem>
            <ToggleGroupItem value="mm">{t("editor.unitMm")}</ToggleGroupItem>
          </ToggleGroup>
        </div>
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

      <Tabs
        value={editorTab}
        onValueChange={(value) => {
          if (value === "stackup" || value === "impedance" || value === "preview") {
            setEditorTab(value);
          }
        }}
        className="flex min-h-0 flex-1 flex-col"
      >
        <TabsList className="grid w-full shrink-0 grid-cols-3">
          <TabsTrigger value="stackup">{t("tabs.stackup")}</TabsTrigger>
          <TabsTrigger value="impedance">{t("tabs.impedance")}</TabsTrigger>
          <TabsTrigger value="preview">{t("tabs.preview")}</TabsTrigger>
        </TabsList>

        <TabsContent
          value="stackup"
          className="mt-2.5 min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
            <div className="flex flex-col gap-3 p-0.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">
                  {t("stackup.summary", {
                    layers: draft.layers.length,
                    copper: draft.copperLayerCount,
                    thickness: formatDisplayNumber(
                      draft.totalThicknessMil,
                      draft.displayUnit
                    ),
                    unit: draft.displayUnit
                  })}
                </p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={working || draft.layers.length >= MAX_LAYERS}
                  onClick={handleAddLayer}
                >
                  <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                  {t("stackup.addLayer")}
                </Button>
              </div>
              <FieldDescription>{t("stackup.structuralHint")}</FieldDescription>

              {draft.layers.length === 0 ? (
                <Empty
                  className={cn("border border-dashed border-border py-6", SHADCN_ITEM_RADIUS)}
                >
                  <EmptyHeader>
                    <EmptyTitle>{t("stackup.emptyTitle")}</EmptyTitle>
                    <EmptyDescription>{t("stackup.emptyDescription")}</EmptyDescription>
                  </EmptyHeader>
                  <EmptyContent>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={working}
                      onClick={handleAddLayer}
                    >
                      <IconPlaceholder
                        lucide="Plus"
                        hugeicons="PlusSignIcon"
                        remixicon="RiAddLine"
                      />
                      {t("stackup.addLayer")}
                    </Button>
                  </EmptyContent>
                </Empty>
              ) : (
                <ItemGroup className="gap-2">
                  {draft.layers.map((layer, index) => (
                    <LayerEditor
                      key={index}
                      layer={layer}
                      index={index}
                      count={draft.layers.length}
                      unit={draft.displayUnit}
                      materials={context?.materials ?? []}
                      issues={validation.layerIssues[index] ?? []}
                      disabled={working}
                      open={Boolean(openLayers[index])}
                      onToggleOpen={(open) =>
                        setOpenLayers((previous) => ({ ...previous, [index]: open }))
                      }
                      onChange={(patch) => handleUpdateLayer(index, patch)}
                      onMoveUp={() => handleMoveLayer(index, -1)}
                      onMoveDown={() => handleMoveLayer(index, 1)}
                      onDuplicate={() => handleDuplicateLayer(index)}
                      onDelete={() => handleDeleteLayer(index)}
                    />
                  ))}
                </ItemGroup>
              )}
            </div>
          </ScrollArea>
        </TabsContent>

        <TabsContent
          value="impedance"
          className="mt-2.5 min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
            <div className="flex flex-col gap-3 p-0.5">
              <div className="flex items-start gap-2">
                <Checkbox
                  id="xcross-auto-primary"
                  checked={draft.autoPickPrimary}
                  disabled={working}
                  onCheckedChange={(value) =>
                    updateDraft((template) => ({
                      ...template,
                      autoPickPrimary: value === true
                    }))
                  }
                />
                <div className="flex flex-col gap-0.5">
                  <FieldLabel htmlFor="xcross-auto-primary">
                    {t("impedance.autoPickPrimary")}
                  </FieldLabel>
                  <FieldDescription>{t("impedance.autoPickPrimaryHint")}</FieldDescription>
                </div>
              </div>

              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">{t("impedance.intro")}</p>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={working || draft.impedanceTable.length >= MAX_IMPEDANCE_ROWS}
                  onClick={handleAddRow}
                >
                  <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                  {t("impedance.add")}
                </Button>
              </div>

              {draft.impedanceTable.length === 0 ? (
                <Empty
                  className={cn("border border-dashed border-border py-6", SHADCN_ITEM_RADIUS)}
                >
                  <EmptyHeader>
                    <EmptyTitle>{t("impedance.emptyTitle")}</EmptyTitle>
                    <EmptyDescription>{t("impedance.emptyDescription")}</EmptyDescription>
                  </EmptyHeader>
                  <EmptyContent>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={working}
                      onClick={handleAddRow}
                    >
                      <IconPlaceholder
                        lucide="Plus"
                        hugeicons="PlusSignIcon"
                        remixicon="RiAddLine"
                      />
                      {t("impedance.add")}
                    </Button>
                  </EmptyContent>
                </Empty>
              ) : (
                <ItemGroup className="gap-2">
                  {draft.impedanceTable.map((row, index) => {
                    const rowKey = row.id.trim() || `#${index}`;
                    return (
                      <ImpedanceEditor
                        key={index}
                        row={row}
                        index={index}
                        layers={draft.layers}
                        issues={validation.rowIssues[rowKey] ?? []}
                        disabled={working}
                        open={Boolean(openRows[index])}
                        unit={draft.displayUnit}
                        onToggleOpen={(open) =>
                          setOpenRows((previous) => ({ ...previous, [index]: open }))
                        }
                        onChange={(patch) => handleUpdateRow(index, patch)}
                        onDuplicate={() => handleDuplicateRow(index)}
                        onDelete={() => handleDeleteRow(index)}
                      />
                    );
                  })}
                </ItemGroup>
              )}
            </div>
          </ScrollArea>
        </TabsContent>

        <TabsContent
          value="preview"
          className="mt-2.5 min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
        >
          <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
            <div className="flex flex-col gap-3 p-0.5">
              <XCrossPreviewPanel
                preview={preview}
                previewError={previewError}
                stale={previewStale}
                previewing={previewing}
                applying={applying}
                canGenerate={Boolean(
                  bridgeAvailable && draft && validation.valid && !working
                )}
                canApply={canApplyNow}
                refreshDrc={refreshDrc}
                bridgeAvailable={bridgeAvailable}
                unit={draft.displayUnit}
                applyResult={applyResult}
                applyError={applyError}
                onRefreshDrcChange={setRefreshDrc}
                onGenerate={() => void handleGeneratePreview()}
                onApply={() => {
                  if (canApplyNow) setConfirmApplyOpen(true);
                }}
              />
            </div>
          </ScrollArea>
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
    </>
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
                design: preview?.designName || context?.designName || "-",
                backupDir: preview?.backupDir || "-"
              })}
            </AlertDialogDescription>
            {previewAddedCount > 0 ? (
              <AlertDialogDescription>
                {t("confirm.structuralApplyDescription", { count: previewAddedCount })}
              </AlertDialogDescription>
            ) : null}
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("confirm.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={applying}
              onClick={() => void handleConfirmApply()}
            >
              {t("confirm.applyAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
