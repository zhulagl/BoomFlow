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
  CardFooter,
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
  TextBlockApplyResult,
  TextBlockBoardState,
  TextBlockRow,
  TextBlockTemplate,
  TextBlockTemplateSummary,
  TextBlockUndoResult
} from "@/features/boomflow/types";
import { resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

import {
  ApplyPreviewDialog,
  PasteRowsDialog,
  ResultDialog
} from "./text-block-dialogs";
import { saveTextBlockExportFile } from "./text-block-files";
import {
  DEFAULT_NEW_ROW_VALUES,
  DEFAULT_TEXT_BLOCK_ROWS,
  TEXT_BLOCK_MAX_ID,
  TEXT_BLOCK_MAX_IMPORT_BYTES,
  TEXT_BLOCK_MAX_TEMPLATE_NAME_LENGTH,
  TEXT_BLOCK_SCHEMA_VERSION,
  buildApplyPreview,
  buildCanonicalRows,
  charLength,
  cloneCanonicalRows,
  createDefaultEditableRows,
  createEditableRows,
  findNextAvailableId,
  formatParseError,
  formatTimestamp,
  formatValidationIssue,
  loadUiPrefs,
  nextRowKey,
  parseTextBlockDelimited,
  parseTextBlockJson,
  sanitizeFileName,
  saveUiPrefs,
  serializeRowsToCsv,
  serializeTemplateToJson,
  validateTextBlockRows,
  type EditableTextBlockRow,
  type TextBlockApplyPreview,
  type TextBlockParseError,
  type TextBlockReport,
  type TextBlockUiPrefs,
  type TextBlockUnit
} from "./text-block-model";
import { TextBlockTable } from "./text-block-table";

const WIDE_BREAKPOINT_PX = 768;
const NAME_INPUT_ID = "text-block-template-name";

interface LoadedBaseline {
  id: string | null;
  name: string;
  rows: TextBlockRow[];
}

function describeError(error: unknown): string {
  const resolved = resolveError(error, "TEXT_BLOCK_FAILED");
  return resolved.detail.trim() || resolved.message.trim();
}

function formatErrorSummary(errors: TextBlockParseError[], t: (key: string) => string): string {
  const shown = errors.slice(0, 3).map((error) => formatParseError(error, t));
  const suffix = errors.length > 3 ? ` (+${errors.length - 3})` : "";
  return `${shown.join(" ")}${suffix}`;
}

function mergeBoardAfterApply(
  previous: TextBlockBoardState | null,
  result: TextBlockApplyResult
): TextBlockBoardState {
  const ids = result.afterBlocks.map((row) => row.id);
  return {
    ok: true,
    designName: result.designName,
    designPath: result.designPath,
    units: result.units,
    accuracy: result.accuracy,
    count: result.afterCount,
    maxBlock: ids.length ? Math.max(...ids) : 0,
    activeBlock:
      previous?.designName === result.designName
        ? previous.activeBlock
        : (ids[0] ?? 0),
    blocks: result.afterBlocks,
    undoAvailable: Boolean(result.undoAvailable),
    undoCreatedBlockIds: result.undoCreatedBlockIds ?? result.created
  };
}

function mergeBoardAfterUndo(
  previous: TextBlockBoardState | null,
  result: TextBlockUndoResult
): TextBlockBoardState {
  const ids = result.afterBlocks.map((row) => row.id);
  return {
    ok: true,
    designName: result.designName,
    designPath: result.designPath,
    units: result.units,
    accuracy: result.accuracy,
    count: result.count,
    maxBlock: ids.length ? Math.max(...ids) : 0,
    activeBlock: previous?.activeBlock ?? (ids[0] ?? 0),
    blocks: result.afterBlocks,
    undoAvailable: result.undoAvailable,
    undoCreatedBlockIds: result.createdBlockIds
  };
}

export function TextBlockView() {
  const { t, i18n } = useTranslation("text-block");
  const tRef = useRef(t);
  tRef.current = t;

  const busy = useAppStore((s) => s.busy);
  const bridgeAvailable = useAppStore((s) => s.bridgeAvailable);
  const runToolAction = useToolAction();

  const initialPrefsRef = useRef<TextBlockUiPrefs | null>(null);
  if (!initialPrefsRef.current) {
    initialPrefsRef.current = loadUiPrefs();
  }
  const initialNameRef = useRef<string | null>(null);
  if (initialNameRef.current === null) {
    initialNameRef.current = t("defaults.templateName");
  }

  const [unit, setUnit] = useState<TextBlockUnit>(
    () => initialPrefsRef.current?.unit ?? "mil"
  );
  const [selectedTemplateId, setSelectedTemplateId] = useState<string | null>(null);
  const [templateName, setTemplateName] = useState(
    () => initialNameRef.current ?? ""
  );
  const [rows, setRows] = useState<EditableTextBlockRow[]>(() =>
    createDefaultEditableRows()
  );
  const [baseline, setBaseline] = useState<LoadedBaseline>(() => ({
    id: null,
    name: initialNameRef.current ?? "",
    rows: cloneCanonicalRows(DEFAULT_TEXT_BLOCK_ROWS)
  }));
  const [cellIssues, setCellIssues] = useState<Record<string, string>>({});

  const [templates, setTemplates] = useState<TextBlockTemplateSummary[]>([]);
  const [templatesLoading, setTemplatesLoading] = useState(true);
  const [templatesError, setTemplatesError] = useState<string | null>(null);
  const [loadingTemplate, setLoadingTemplate] = useState(false);
  const [saving, setSaving] = useState(false);
  const [importingLibrary, setImportingLibrary] = useState(false);
  const [deletingId, setDeletingId] = useState<string | null>(null);
  const [exporting, setExporting] = useState(false);

  const [board, setBoard] = useState<TextBlockBoardState | null>(null);
  const [boardLoading, setBoardLoading] = useState(false);
  const [boardError, setBoardError] = useState<string | null>(null);
  const [readingBoard, setReadingBoard] = useState(false);

  const [preparingApply, setPreparingApply] = useState(false);
  const [applyPreview, setApplyPreview] = useState<{
    targetRows: TextBlockRow[];
    preview: TextBlockApplyPreview;
  } | null>(null);
  const [applying, setApplying] = useState(false);
  const [applyError, setApplyError] = useState<string | null>(null);

  const [pasteOpen, setPasteOpen] = useState(false);
  const [report, setReport] = useState<TextBlockReport | null>(null);
  const [undoBusy, setUndoBusy] = useState(false);
  const [undoConfirmOpen, setUndoConfirmOpen] = useState(false);
  const [discardConfirm, setDiscardConfirm] = useState<(() => void) | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<TextBlockTemplateSummary | null>(
    null
  );

  const [narrowTab, setNarrowTab] = useState<"library" | "editor">("editor");
  const [isWide, setIsWide] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= WIDE_BREAKPOINT_PX : true
  );
  const templateFileInputRef = useRef<HTMLInputElement | null>(null);
  const tableFileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    const handleResize = () => {
      setIsWide(window.innerWidth >= WIDE_BREAKPOINT_PX);
    };
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

  useEffect(() => {
    saveUiPrefs({ unit, selectedTemplateId });
  }, [unit, selectedTemplateId]);

  const applyLoadedTemplate = useCallback((template: TextBlockTemplate) => {
    const sorted = buildCanonicalRows(template.rows);
    setSelectedTemplateId(template.id);
    setTemplateName(template.name);
    setRows(createEditableRows(sorted));
    setBaseline({
      id: template.id,
      name: template.name,
      rows: cloneCanonicalRows(sorted)
    });
    setCellIssues({});
  }, []);

  const applyScratch = useCallback((name: string) => {
    const defaultRows = cloneCanonicalRows(DEFAULT_TEXT_BLOCK_ROWS);
    setSelectedTemplateId(null);
    setTemplateName(name);
    setRows(createEditableRows(defaultRows));
    setBaseline({
      id: null,
      name,
      rows: cloneCanonicalRows(defaultRows)
    });
    setCellIssues({});
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      setTemplatesLoading(true);
      try {
        const list = await boomflowApi.textBlockListTemplates();
        if (cancelled) return;
        setTemplates(list);
        setTemplatesError(null);
        const prefs = loadUiPrefs();
        const target =
          list.find((item) => item.id === prefs.selectedTemplateId) ?? list[0];
        if (target) {
          try {
            const template = await boomflowApi.textBlockGetTemplate({ id: target.id });
            if (cancelled) return;
            applyLoadedTemplate(template);
          } catch (error) {
            if (cancelled) return;
            toast.error(tRef.current("toast.templateLoadFailed"), {
              description: describeError(error)
            });
          }
        }
      } catch (error) {
        if (cancelled) return;
        setTemplatesError(describeError(error));
      } finally {
        if (!cancelled) setTemplatesLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [applyLoadedTemplate]);

  const refreshBoard = useCallback(
    async (silent = false) => {
      if (!bridgeAvailable) {
        setBoard(null);
        setBoardError(null);
        setBoardLoading(false);
        return;
      }
      setBoardLoading(true);
      try {
        const state = await boomflowApi.textBlockGetCurrent();
        setBoard(state);
        setBoardError(null);
        if (!silent) toast.success(t("toast.boardRefreshed"));
      } catch (error) {
        setBoard(null);
        setBoardError(describeError(error));
        if (!silent) {
          toast.error(t("toast.boardRefreshFailed"), {
            description: describeError(error)
          });
        }
      } finally {
        setBoardLoading(false);
      }
    },
    [bridgeAvailable, t]
  );

  useEffect(() => {
    if (bridgeAvailable) {
      void refreshBoard(true);
    } else {
      setBoard(null);
      setBoardError(null);
      setBoardLoading(false);
    }
  }, [bridgeAvailable, refreshBoard]);

  const currentCanonical = useMemo(() => buildCanonicalRows(rows), [rows]);
  const dirty = useMemo(
    () =>
      templateName.trim() !== baseline.name.trim() ||
      JSON.stringify(currentCanonical) !== JSON.stringify(baseline.rows),
    [templateName, currentCanonical, baseline]
  );
  const trimmedName = templateName.trim();
  const nameError =
    trimmedName.length === 0
      ? t("editor.nameRequiredError")
      : charLength(trimmedName) > TEXT_BLOCK_MAX_TEMPLATE_NAME_LENGTH
        ? t("editor.nameTooLongError", { max: TEXT_BLOCK_MAX_TEMPLATE_NAME_LENGTH })
        : null;

  const rowIssues = useMemo(() => validateTextBlockRows(rows), [rows]);
  const currentRowKeySet = useMemo(
    () => new Set(rows.map((row) => row.key)),
    [rows]
  );
  const activeCellIssueEntries = useMemo(
    () =>
      Object.entries(cellIssues).filter(([key]) =>
        currentRowKeySet.has(key.split(":")[0])
      ),
    [cellIssues, currentRowKeySet]
  );
  const formattedRowIssues = useMemo(
    () => rowIssues.map((issue) => formatValidationIssue(issue, t)),
    [rowIssues, t]
  );
  const validationMessages = useMemo(() => {
    if (rows.length === 0) return [t("validation.rowsEmpty")];
    return [
      ...activeCellIssueEntries.map(([, message]) => message),
      ...formattedRowIssues
    ];
  }, [rows.length, activeCellIssueEntries, formattedRowIssues, t]);
  const hasRowValidationIssues = validationMessages.length > 0 || rows.length === 0;
  const invalidCells = useMemo(() => {
    const map: Record<string, boolean> = {};
    for (const issue of rowIssues) {
      map[`${issue.rowKey}:${issue.field}`] = true;
    }
    for (const [key] of activeCellIssueEntries) {
      map[key] = true;
    }
    return map;
  }, [rowIssues, activeCellIssueEntries]);

  const isWorking =
    busy ||
    loadingTemplate ||
    saving ||
    importingLibrary ||
    deletingId !== null ||
    exporting ||
    readingBoard ||
    preparingApply ||
    applying ||
    undoBusy;

  const canSave =
    !isWorking &&
    !nameError &&
    !hasRowValidationIssues &&
    (dirty || selectedTemplateId === null);
  const canSaveAs =
    !isWorking && !nameError && !hasRowValidationIssues && selectedTemplateId !== null;
  const canApply = !isWorking && !hasRowValidationIssues && bridgeAvailable;
  const canUndo =
    bridgeAvailable &&
    Boolean(board?.undoAvailable) &&
    !isWorking &&
    !boardLoading;

  const handleCellIssue = useCallback(
    (cellKey: string, message: string | null) => {
      setCellIssues((previous) => {
        if (message) {
          if (previous[cellKey] === message) return previous;
          return { ...previous, [cellKey]: message };
        }
        if (!(cellKey in previous)) return previous;
        const next = { ...previous };
        delete next[cellKey];
        return next;
      });
    },
    []
  );

  const handleRowChange = useCallback(
    (rowKey: string, patch: Partial<TextBlockRow>) => {
      setRows((previous) =>
        previous.map((row) => (row.key === rowKey ? { ...row, ...patch } : row))
      );
    },
    []
  );

  const handleAddRow = useCallback(() => {
    const nextId = findNextAvailableId(rows);
    if (nextId === null) {
      toast.error(t("toast.tableFull"));
      return;
    }
    setRows((previous) => [
      ...previous,
      {
        key: nextRowKey(),
        id: nextId,
        name: "",
        ...DEFAULT_NEW_ROW_VALUES
      }
    ]);
  }, [rows, t]);

  const handleCopyRow = useCallback(
    (row: EditableTextBlockRow) => {
      const nextId = findNextAvailableId(rows);
      if (nextId === null) {
        toast.error(t("toast.tableFull"));
        return;
      }
      setRows((previous) => [
        ...previous,
        { ...row, id: nextId, key: nextRowKey() }
      ]);
    },
    [rows, t]
  );

  const handleDeleteRow = useCallback((row: EditableTextBlockRow) => {
    setRows((previous) => previous.filter((item) => item.key !== row.key));
    setCellIssues((previous) => {
      let changed = false;
      const next = { ...previous };
      const prefix = `${row.key}:`;
      for (const key of Object.keys(next)) {
        if (key.startsWith(prefix)) {
          delete next[key];
          changed = true;
        }
      }
      return changed ? next : previous;
    });
  }, []);

  const handleLoadDefaultRows = useCallback(() => {
    setRows(createDefaultEditableRows());
    setCellIssues({});
  }, []);

  const handleUnitChange = useCallback((nextUnit: TextBlockUnit) => {
    setCellIssues({});
    setUnit(nextUnit);
  }, []);

  const reloadTemplatesQuiet = useCallback(async () => {
    try {
      const list = await boomflowApi.textBlockListTemplates();
      setTemplates(list);
      setTemplatesError(null);
      return list;
    } catch (error) {
      setTemplatesError(describeError(error));
      return null;
    }
  }, []);

  const loadTemplateById = useCallback(
    async (id: string, silent = false): Promise<boolean> => {
      setLoadingTemplate(true);
      try {
        const template = await boomflowApi.textBlockGetTemplate({ id });
        applyLoadedTemplate(template);
        setNarrowTab("editor");
        if (!silent) {
          toast.success(t("toast.templateLoaded", { name: template.name }));
        }
        return true;
      } catch (error) {
        if (!silent) {
          toast.error(t("toast.templateLoadFailed"), {
            description: describeError(error)
          });
        }
        return false;
      } finally {
        setLoadingTemplate(false);
      }
    },
    [applyLoadedTemplate, t]
  );

  const handleRetryTemplates = useCallback(async () => {
    setTemplatesLoading(true);
    try {
      const list = await boomflowApi.textBlockListTemplates();
      setTemplates(list);
      setTemplatesError(null);
    } catch (error) {
      const text = describeError(error);
      setTemplatesError(text);
      toast.error(t("toast.templatesLoadFailed"), { description: text });
    } finally {
      setTemplatesLoading(false);
    }
  }, [t]);

  const handleSelectTemplate = useCallback(
    (template: TextBlockTemplateSummary) => {
      if (template.id === selectedTemplateId) return;
      const action = () => {
        void loadTemplateById(template.id, true);
      };
      if (dirty) {
        setDiscardConfirm(() => action);
      } else {
        action();
      }
    },
    [dirty, loadTemplateById, selectedTemplateId]
  );

  const handleNewTemplate = useCallback(() => {
    const action = () => {
      applyScratch(t("defaults.newTemplateName"));
      setNarrowTab("editor");
    };
    if (dirty) {
      setDiscardConfirm(() => action);
    } else {
      action();
    }
  }, [applyScratch, dirty, t]);

  const handleConfirmDiscard = useCallback(() => {
    const action = discardConfirm;
    setDiscardConfirm(null);
    if (action) action();
  }, [discardConfirm]);

  const handleSaveTemplate = useCallback(
    async (asNew: boolean) => {
      if (hasRowValidationIssues) {
        toast.error(t("toast.fixValidationFirst"), {
          description: validationMessages[0]
        });
        return;
      }
      if (nameError) {
        toast.error(t("toast.fixValidationFirst"), { description: nameError });
        return;
      }
      const template: TextBlockTemplate = {
        schemaVersion: TEXT_BLOCK_SCHEMA_VERSION,
        id: asNew ? "" : selectedTemplateId ?? "",
        name: trimmedName,
        baseUnit: "mil",
        rows: currentCanonical,
        createdAt: 0,
        updatedAt: 0
      };
      setSaving(true);
      try {
        const action = await runToolAction(() =>
          boomflowApi.textBlockSaveTemplate({ template })
        );
        if (action.ok) {
          applyLoadedTemplate(action.data);
          await reloadTemplatesQuiet();
          toast.success(
            asNew
              ? t("toast.templateSavedAs", { name: action.data.name })
              : t("toast.templateSaved", { name: action.data.name })
          );
        } else {
          toast.error(t("toast.saveFailed"), {
            description: action.error.detail || action.error.message
          });
        }
      } finally {
        setSaving(false);
      }
    },
    [
      applyLoadedTemplate,
      currentCanonical,
      hasRowValidationIssues,
      nameError,
      reloadTemplatesQuiet,
      runToolAction,
      selectedTemplateId,
      t,
      trimmedName,
      validationMessages
    ]
  );

  const handleTemplateFileSelected = useCallback(
    async (event: ChangeEvent<HTMLInputElement>) => {
      const file = event.target.files?.[0];
      event.target.value = "";
      if (!file) return;
      if (file.size > TEXT_BLOCK_MAX_IMPORT_BYTES) {
        toast.error(t("toast.fileTooLarge"));
        return;
      }
      setImportingLibrary(true);
      try {
        const content = await file.text();
        const action = await runToolAction(() =>
          boomflowApi.textBlockImportTemplate({ content })
        );
        if (!action.ok) {
          toast.error(t("toast.templateImportFailed"), {
            description: action.error.detail || action.error.message
          });
          return;
        }
        const imported = action.data;
        await reloadTemplatesQuiet();
        toast.success(t("toast.templateImported", { name: imported.name }));
        const openAction = () => {
          applyLoadedTemplate(imported);
          setNarrowTab("editor");
        };
        if (dirty) {
          setDiscardConfirm(() => openAction);
        } else {
          openAction();
        }
      } catch (error) {
        toast.error(t("toast.templateImportFailed"), {
          description: describeError(error)
        });
      } finally {
        setImportingLibrary(false);
      }
    },
    [
      applyLoadedTemplate,
      dirty,
      reloadTemplatesQuiet,
      runToolAction,
      t
    ]
  );

  const handleConfirmDelete = useCallback(async () => {
    const target = deleteTarget;
    if (!target) return;
    setDeleteTarget(null);
    setDeletingId(target.id);
    try {
      const action = await runToolAction(() =>
        boomflowApi.textBlockDeleteTemplate({ id: target.id })
      );
      if (!action.ok) {
        toast.error(t("toast.templateDeleteFailed"), {
          description: action.error.detail || action.error.message
        });
        return;
      }
      let remaining: TextBlockTemplateSummary[] = templates.filter(
        (item) => item.id !== target.id
      );
      try {
        const list = await boomflowApi.textBlockListTemplates();
        remaining = list;
        setTemplates(list);
        setTemplatesError(null);
      } catch {
        setTemplates(remaining);
      }
      if (target.id === selectedTemplateId) {
        const next = remaining[0];
        const loaded = next ? await loadTemplateById(next.id, true) : false;
        if (!loaded) applyScratch(t("defaults.templateName"));
      }
      toast.success(t("toast.templateDeleted", { name: target.name }));
    } finally {
      setDeletingId(null);
    }
  }, [
    applyScratch,
    deleteTarget,
    loadTemplateById,
    runToolAction,
    selectedTemplateId,
    t,
    templates
  ]);

  const performReadFromBoard = useCallback(async () => {
    if (!bridgeAvailable) {
      toast.error(t("toast.bridgeRequired"));
      return;
    }
    setReadingBoard(true);
    try {
      const state = await boomflowApi.textBlockGetCurrent();
      setBoard(state);
      setBoardError(null);
      const ordered = [...state.blocks].sort((a, b) => a.id - b.id);
      setRows(createEditableRows(ordered));
      setCellIssues({});
      setNarrowTab("editor");
      toast.success(
        t("toast.boardLoaded", {
          count: ordered.length,
          design: state.designName || "-"
        })
      );
    } catch (error) {
      toast.error(t("toast.boardLoadFailed"), {
        description: describeError(error)
      });
    } finally {
      setReadingBoard(false);
    }
  }, [bridgeAvailable, t]);

  const handleReadFromBoard = useCallback(() => {
    const action = () => {
      void performReadFromBoard();
    };
    if (dirty) {
      setDiscardConfirm(() => action);
    } else {
      action();
    }
  }, [dirty, performReadFromBoard]);

  const handlePasteImport = useCallback(
    (importedRows: TextBlockRow[], mode: "replace" | "merge") => {
      setPasteOpen(false);
      const ordered = buildCanonicalRows(importedRows);
      if (mode === "replace") {
        setRows(createEditableRows(ordered));
        setCellIssues({});
        setNarrowTab("editor");
        toast.success(t("toast.pasted", { count: ordered.length }));
        return;
      }
      const byId = new Map<number, EditableTextBlockRow>(
        rows.map((row) => [row.id, row])
      );
      const overwrittenKeys = new Set<string>();
      for (const imported of ordered) {
        const existing = byId.get(imported.id);
        if (existing) {
          overwrittenKeys.add(existing.key);
          byId.set(imported.id, { ...imported, key: existing.key });
        } else {
          byId.set(imported.id, { ...imported, key: nextRowKey() });
        }
      }
      setRows(Array.from(byId.values()).sort((a, b) => a.id - b.id));
      setCellIssues((previous) => {
        let changed = false;
        const next = { ...previous };
        for (const key of Object.keys(next)) {
          if (overwrittenKeys.has(key.split(":")[0])) {
            delete next[key];
            changed = true;
          }
        }
        return changed ? next : previous;
      });
      setNarrowTab("editor");
      toast.success(t("toast.pasted", { count: ordered.length }));
    },
    [rows, t]
  );

  const handleTableFileSelected = useCallback(
    async (event: ChangeEvent<HTMLInputElement>) => {
      const file = event.target.files?.[0];
      event.target.value = "";
      if (!file) return;
      if (file.size > TEXT_BLOCK_MAX_IMPORT_BYTES) {
        toast.error(t("toast.fileTooLarge"));
        return;
      }
      try {
        const content = await file.text();
        const trimmed = content.trim();
        const looksJson =
          /\.json$/i.test(file.name) ||
          trimmed.startsWith("{") ||
          trimmed.startsWith("[");
        if (looksJson) {
          const parsed = parseTextBlockJson(content);
          if (parsed.errors.length > 0) {
            toast.error(t("toast.importFileFailed"), {
              description: formatErrorSummary(parsed.errors, t)
            });
            return;
          }
          setRows(createEditableRows(buildCanonicalRows(parsed.rows)));
          setCellIssues({});
          if (parsed.templateName !== undefined && parsed.templateName !== "") {
            setTemplateName(parsed.templateName);
          }
          setNarrowTab("editor");
          toast.success(t("toast.importedRows", { count: parsed.rows.length }));
        } else {
          const parsed = parseTextBlockDelimited(content, {
            delimiter: "auto",
            unit
          });
          if (parsed.errors.length > 0 || parsed.rows.length === 0) {
            toast.error(t("toast.importFileFailed"), {
              description:
                parsed.errors.length > 0
                  ? formatErrorSummary(parsed.errors, t)
                  : t("importErrors.empty")
            });
            return;
          }
          setRows(createEditableRows(buildCanonicalRows(parsed.rows)));
          setCellIssues({});
          setNarrowTab("editor");
          toast.success(t("toast.importedRows", { count: parsed.rows.length }));
        }
      } catch (error) {
        toast.error(t("toast.importFileFailed"), {
          description: describeError(error)
        });
      }
    },
    [t, unit]
  );

  const handleExportJson = useCallback(async () => {
    if (hasRowValidationIssues) {
      toast.error(t("toast.fixValidationFirst"), {
        description: validationMessages[0]
      });
      return;
    }
    if (nameError) {
      toast.error(t("toast.fixValidationFirst"), { description: nameError });
      return;
    }
    setExporting(true);
    try {
      const content = serializeTemplateToJson(trimmedName, rows);
      const base = sanitizeFileName(trimmedName);
      const result = await saveTextBlockExportFile({
        content,
        defaultFileName: `${base}.json`,
        filterName: t("files.jsonFilter"),
        extensions: ["json"],
        mimeType: "application/json"
      });
      if (result.saved) {
        toast.success(
          t("toast.exportSuccess", { path: result.path ?? `${base}.json` })
        );
      }
    } catch (error) {
      toast.error(t("toast.exportFailed"), { description: describeError(error) });
    } finally {
      setExporting(false);
    }
  }, [
    hasRowValidationIssues,
    nameError,
    rows,
    t,
    trimmedName,
    validationMessages
  ]);

  const handleExportCsv = useCallback(async () => {
    if (hasRowValidationIssues) {
      toast.error(t("toast.fixValidationFirst"), {
        description: validationMessages[0]
      });
      return;
    }
    setExporting(true);
    try {
      const content = serializeRowsToCsv(rows, unit);
      const base = sanitizeFileName(trimmedName || "text-block");
      const result = await saveTextBlockExportFile({
        content,
        defaultFileName: `${base}.csv`,
        filterName: t("files.csvFilter"),
        extensions: ["csv"],
        mimeType: "text/csv;charset=utf-8"
      });
      if (result.saved) {
        toast.success(
          t("toast.exportSuccess", { path: result.path ?? `${base}.csv` })
        );
      }
    } catch (error) {
      toast.error(t("toast.exportFailed"), { description: describeError(error) });
    } finally {
      setExporting(false);
    }
  }, [
    hasRowValidationIssues,
    rows,
    t,
    trimmedName,
    unit,
    validationMessages
  ]);

  const handleRequestApply = useCallback(async () => {
    if (!bridgeAvailable) {
      toast.error(t("toast.bridgeRequired"));
      return;
    }
    if (hasRowValidationIssues) {
      toast.error(t("toast.fixValidationFirst"), {
        description: validationMessages[0]
      });
      return;
    }
    setPreparingApply(true);
    try {
      const state = await boomflowApi.textBlockGetCurrent();
      setBoard(state);
      setBoardError(null);
      const targetRows = buildCanonicalRows(rows);
      const preview = buildApplyPreview(targetRows, state);
      setApplyError(null);
      setApplyPreview({ targetRows, preview });
    } catch (error) {
      toast.error(t("toast.boardReadBeforeApplyFailed"), {
        description: describeError(error)
      });
    } finally {
      setPreparingApply(false);
    }
  }, [
    bridgeAvailable,
    hasRowValidationIssues,
    rows,
    t,
    validationMessages
  ]);

  const handleCloseApplyPreview = useCallback(() => {
    if (applying) return;
    setApplyPreview(null);
    setApplyError(null);
  }, [applying]);

  const handleConfirmApply = useCallback(async () => {
    if (!applyPreview || applying) return;
    setApplying(true);
    setApplyError(null);
    try {
      const action = await runToolAction(() =>
        boomflowApi.textBlockApply({ rows: applyPreview.targetRows })
      );
      if (action.ok) {
        const result = action.data;
        setApplyPreview(null);
        setApplyError(null);
        setBoard((previous) => mergeBoardAfterApply(previous, result));
        setReport({ kind: "apply", result });
        if (result.failed.length > 0) {
          toast.error(
            t("toast.appliedWithFailures", { failed: result.failed.length })
          );
        } else {
          toast.success(
            t("toast.applied", {
              updated: result.updated.length,
              created: result.created.length,
              unchanged: result.unchanged.length
            })
          );
        }
        void refreshBoard(true);
      } else {
        const text = action.error.detail || action.error.message;
        setApplyError(text);
        toast.error(t("toast.applyFailed"), { description: text });
      }
    } finally {
      setApplying(false);
    }
  }, [applyPreview, applying, refreshBoard, runToolAction, t]);

  const handleRequestUndo = useCallback(() => {
    if (!bridgeAvailable) {
      toast.error(t("toast.bridgeRequired"));
      return;
    }
    if (!canUndo) {
      toast.info(t("toast.undoUnavailable"));
      return;
    }
    setReport(null);
    setUndoConfirmOpen(true);
  }, [bridgeAvailable, canUndo, t]);

  const handleConfirmUndo = useCallback(async () => {
    setUndoConfirmOpen(false);
    setUndoBusy(true);
    try {
      const action = await runToolAction(() => boomflowApi.textBlockUndo());
      if (action.ok) {
        const result = action.data;
        setBoard((previous) => mergeBoardAfterUndo(previous, result));
        setReport({ kind: "undo", result });
        if (result.failed.length > 0) {
          toast.error(t("toast.undoPartial", { failed: result.failed.length }));
        } else if (result.createdBlockIds.length > 0) {
          toast.success(
            t("toast.undoneWithRemaining", {
              restored: result.updated.length,
              remaining: result.createdBlockIds.length
            })
          );
        } else {
          toast.success(
            t("toast.undone", {
              restored: result.updated.length,
              unchanged: result.unchanged.length
            })
          );
        }
        void refreshBoard(true);
      } else {
        const text = action.error.detail || action.error.message;
        toast.error(t("toast.undoFailed"), { description: text });
        void refreshBoard(true);
      }
    } finally {
      setUndoBusy(false);
    }
  }, [refreshBoard, runToolAction, t]);

  const boardSummary = useMemo(() => {
    if (!bridgeAvailable) return t("status.bridgeUnavailable");
    if (boardLoading && !board) return t("status.loading");
    if (boardError) {
      return boardError.toLowerCase().includes("no design")
        ? t("status.noDesign")
        : boardError;
    }
    if (board) {
      return t("status.boardSummary", {
        design: board.designName || "-",
        count: board.count,
        maxBlock: board.maxBlock,
        units: board.units,
        accuracy: board.accuracy
      });
    }
    return t("status.loading");
  }, [board, boardError, boardLoading, bridgeAvailable, t]);

  const boardBadgeLabel = !bridgeAvailable
    ? t("status.badgeDisconnected")
    : boardError
      ? t("status.badgeUnavailable")
      : board
        ? board.designName || t("status.badgeBoardReady")
        : t("status.badgeLoading");

  const libraryCard = (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardHeader>
        <CardTitle>{t("library.title")}</CardTitle>
        <CardDescription>{t("library.description")}</CardDescription>
        <CardAction>
          <Badge variant="outline">
            {t("library.countBadge", { count: templates.length })}
          </Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2">
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            disabled={isWorking}
            onClick={handleNewTemplate}
          >
            <IconPlaceholder
              lucide="Plus"
              hugeicons="PlusSignIcon"
              remixicon="RiAddLine"
            />
            {t("library.new")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={isWorking}
            onClick={() => templateFileInputRef.current?.click()}
          >
            <IconPlaceholder
              lucide={importingLibrary ? "Loader2" : "Upload"}
              hugeicons={importingLibrary ? "Loading03Icon" : "Upload01Icon"}
              remixicon={importingLibrary ? "RiLoader4Line" : "RiUploadLine"}
              className={importingLibrary ? "animate-spin" : undefined}
            />
            {t("library.import")}
          </Button>
          <input
            ref={templateFileInputRef}
            type="file"
            accept=".json,application/json"
            className="hidden"
            onChange={(event) => void handleTemplateFileSelected(event)}
          />
        </div>

        {templatesError ? (
          <Alert variant="destructive">
            <AlertTitle>{t("library.errorTitle")}</AlertTitle>
            <AlertDescription className="break-words">{templatesError}</AlertDescription>
            <div className="mt-2">
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={templatesLoading}
                onClick={() => void handleRetryTemplates()}
              >
                <IconPlaceholder
                  lucide={templatesLoading ? "Loader2" : "RefreshCw"}
                  hugeicons={templatesLoading ? "Loading03Icon" : "Refresh01Icon"}
                  remixicon={templatesLoading ? "RiLoader4Line" : "RiRefreshLine"}
                  className={templatesLoading ? "animate-spin" : undefined}
                />
                {t("library.retry")}
              </Button>
            </div>
          </Alert>
        ) : null}

        <ScrollArea
          className="min-h-0 flex-1"
          viewportClassName="[&>div]:!block"
        >
          <div className="p-0.5">
            {templatesLoading && templates.length === 0 ? (
              <div className="flex items-center gap-2 p-2 text-xs text-muted-foreground">
                <IconPlaceholder
                  lucide="Loader2"
                  hugeicons="Loading03Icon"
                  remixicon="RiLoader4Line"
                  className="animate-spin"
                />
                {t("library.loading")}
              </div>
            ) : templates.length === 0 ? (
              <Empty className="py-6">
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <IconPlaceholder
                      lucide="TableProperties"
                      hugeicons="Table01Icon"
                      remixicon="RiTableView"
                    />
                  </EmptyMedia>
                  <EmptyTitle>{t("library.emptyTitle")}</EmptyTitle>
                  <EmptyDescription>{t("library.emptyDescription")}</EmptyDescription>
                </EmptyHeader>
              </Empty>
            ) : (
              <ItemGroup className="gap-1.5">
                {templates.map((item) => {
                  const selected = item.id === selectedTemplateId;
                  return (
                    <Item
                      key={item.id}
                      variant={selected ? "muted" : "outline"}
                      className={cn(selected && "ring-1 ring-primary")}
                    >
                      <ItemContent
                        role="button"
                        tabIndex={isWorking ? -1 : 0}
                        aria-pressed={selected}
                        aria-disabled={isWorking || undefined}
                        className={cn(
                          "cursor-pointer rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring",
                          isWorking && "cursor-default opacity-60"
                        )}
                        onClick={() => {
                          if (!isWorking) handleSelectTemplate(item);
                        }}
                        onKeyDown={(event) => {
                          if (
                            !isWorking &&
                            (event.key === "Enter" || event.key === " ")
                          ) {
                            event.preventDefault();
                            handleSelectTemplate(item);
                          }
                        }}
                      >
                        <ItemTitle>{item.name}</ItemTitle>
                        <ItemDescription>
                          {t("library.templateMeta", {
                            count: item.rowCount,
                            date: formatTimestamp(item.updatedAt, i18n.language)
                          })}
                        </ItemDescription>
                      </ItemContent>
                      <ItemActions>
                        {selected && dirty ? (
                          <Badge variant="secondary">{t("library.unsavedTag")}</Badge>
                        ) : null}
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          disabled={isWorking}
                          aria-label={t("library.deleteAria", { name: item.name })}
                          title={t("library.deleteAria", { name: item.name })}
                          onClick={() => setDeleteTarget(item)}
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

  const editorCard = (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardHeader>
        <CardTitle>{t("editor.title")}</CardTitle>
        <CardDescription>{t("editor.description")}</CardDescription>
        <CardAction>
          {dirty ? (
            <Badge variant="secondary">{t("editor.dirtyBadge")}</Badge>
          ) : (
            <Badge variant="outline">
              {selectedTemplateId ? t("editor.savedBadge") : t("editor.scratchBadge")}
            </Badge>
          )}
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col">
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="flex flex-col gap-3 p-0.5">
            <Field>
              <FieldLabel htmlFor={NAME_INPUT_ID}>
                {t("editor.templateName")}
              </FieldLabel>
              <div className="flex flex-wrap items-center gap-2">
                <Input
                  id={NAME_INPUT_ID}
                  value={templateName}
                  maxLength={TEXT_BLOCK_MAX_TEMPLATE_NAME_LENGTH}
                  disabled={isWorking}
                  aria-invalid={Boolean(nameError) || undefined}
                  placeholder={t("editor.namePlaceholder")}
                  className="min-w-[180px] flex-1"
                  onChange={(event) => setTemplateName(event.target.value)}
                />
                <Button
                  type="button"
                  size="default"
                  disabled={!canSave}
                  onClick={() => void handleSaveTemplate(false)}
                >
                  <IconPlaceholder
                    lucide={saving ? "Loader2" : "Save"}
                    hugeicons={saving ? "Loading03Icon" : "FloppyDiskIcon"}
                    remixicon={saving ? "RiLoader4Line" : "RiSave3Line"}
                    className={saving ? "animate-spin" : undefined}
                  />
                  {saving ? t("editor.saving") : t("editor.save")}
                </Button>
                {selectedTemplateId ? (
                  <Button
                    type="button"
                    size="default"
                    variant="outline"
                    disabled={!canSaveAs}
                    onClick={() => void handleSaveTemplate(true)}
                  >
                    <IconPlaceholder
                      lucide="Copy"
                      hugeicons="Copy01Icon"
                      remixicon="RiFileCopyLine"
                    />
                    {t("editor.saveAs")}
                  </Button>
                ) : null}
              </div>
              {nameError ? <FieldError>{nameError}</FieldError> : null}
              <FieldDescription>{t("editor.storageHint")}</FieldDescription>
            </Field>

            <div className="flex flex-wrap items-center gap-2">
              <div className="flex items-center gap-1.5">
                <span className="text-xs text-muted-foreground">
                  {t("editor.unitLabel")}
                </span>
                <ToggleGroup
                  type="single"
                  size="sm"
                  variant="outline"
                  value={unit}
                  disabled={isWorking}
                  aria-label={t("editor.unitLabel")}
                  onValueChange={(value) => {
                    if (value === "mil" || value === "mm") handleUnitChange(value);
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
                disabled={!bridgeAvailable || isWorking}
                onClick={handleReadFromBoard}
              >
                <IconPlaceholder
                  lucide={readingBoard ? "Loader2" : "RefreshCw"}
                  hugeicons={readingBoard ? "Loading03Icon" : "Refresh01Icon"}
                  remixicon={readingBoard ? "RiLoader4Line" : "RiRefreshLine"}
                  className={readingBoard ? "animate-spin" : undefined}
                />
                {t("editor.readFromBoard")}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={isWorking}
                onClick={() => setPasteOpen(true)}
              >
                <IconPlaceholder
                  lucide="ClipboardPaste"
                  hugeicons="ClipboardIcon"
                  remixicon="RiClipboardLine"
                />
                {t("editor.pasteTsv")}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={isWorking}
                onClick={() => tableFileInputRef.current?.click()}
              >
                <IconPlaceholder
                  lucide="Upload"
                  hugeicons="Upload01Icon"
                  remixicon="RiUploadLine"
                />
                {t("editor.importFile")}
              </Button>
              <input
                ref={tableFileInputRef}
                type="file"
                accept=".json,.csv,.tsv,.txt,application/json,text/csv,text/plain"
                className="hidden"
                onChange={(event) => void handleTableFileSelected(event)}
              />
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={isWorking}
                onClick={() => void handleExportJson()}
              >
                <IconPlaceholder
                  lucide="Download"
                  hugeicons="Download01Icon"
                  remixicon="RiDownloadLine"
                />
                {t("editor.exportJson")}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={isWorking}
                onClick={() => void handleExportCsv()}
              >
                <IconPlaceholder
                  lucide="FileSpreadsheet"
                  hugeicons="Invoice01Icon"
                  remixicon="RiFileExcel2Line"
                />
                {t("editor.exportCsv")}
              </Button>
            </div>

            {validationMessages.length > 0 ? (
              <Alert variant="destructive">
                <AlertTitle>{t("validation.title")}</AlertTitle>
                <AlertDescription>
                  <ul className="list-disc space-y-0.5 pl-4 text-xs">
                    {validationMessages.slice(0, 6).map((message, index) => (
                      <li key={`${index}-${message}`}>{message}</li>
                    ))}
                  </ul>
                  {validationMessages.length > 6 ? (
                    <p className="mt-1 text-xs">
                      {t("validation.more", {
                        count: validationMessages.length - 6
                      })}
                    </p>
                  ) : null}
                </AlertDescription>
              </Alert>
            ) : null}

            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-xs text-muted-foreground">
                {t("editor.rowsSummary", { count: rows.length, unit })}
              </span>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={isWorking || rows.length >= TEXT_BLOCK_MAX_ID}
                onClick={handleAddRow}
              >
                <IconPlaceholder
                  lucide="Plus"
                  hugeicons="PlusSignIcon"
                  remixicon="RiAddLine"
                />
                {t("table.addRow")}
              </Button>
            </div>

            {rows.length === 0 ? (
              <Empty className={cn("border border-dashed border-border py-8", SHADCN_ITEM_RADIUS)}>
                <EmptyHeader>
                  <EmptyMedia variant="icon">
                    <IconPlaceholder
                      lucide="TableProperties"
                      hugeicons="Table01Icon"
                      remixicon="RiTableView"
                    />
                  </EmptyMedia>
                  <EmptyTitle>{t("table.emptyTitle")}</EmptyTitle>
                  <EmptyDescription>{t("table.emptyDescription")}</EmptyDescription>
                </EmptyHeader>
                <EmptyContent>
                  <div className="flex flex-wrap items-center justify-center gap-2">
                    <Button
                      type="button"
                      size="sm"
                      disabled={isWorking}
                      onClick={handleAddRow}
                    >
                      <IconPlaceholder
                        lucide="Plus"
                        hugeicons="PlusSignIcon"
                        remixicon="RiAddLine"
                      />
                      {t("table.addRow")}
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={isWorking}
                      onClick={handleLoadDefaultRows}
                    >
                      {t("table.loadDefault16")}
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      disabled={!bridgeAvailable || isWorking}
                      onClick={handleReadFromBoard}
                    >
                      {t("editor.readFromBoard")}
                    </Button>
                  </div>
                </EmptyContent>
              </Empty>
            ) : (
              <TextBlockTable
                rows={rows}
                unit={unit}
                invalidCells={invalidCells}
                disabled={isWorking}
                onRowChange={handleRowChange}
                onCellIssue={handleCellIssue}
                onCopyRow={handleCopyRow}
                onDeleteRow={handleDeleteRow}
              />
            )}
          </div>
        </ScrollArea>
      </CardContent>
      <CardFooter className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0 text-xs text-muted-foreground">
          {bridgeAvailable
            ? t("editor.readyHint")
            : t("editor.unsupportedBridgeHint")}
        </div>
        <Button
          type="button"
          size="default"
          disabled={!canApply}
          onClick={() => void handleRequestApply()}
        >
          <IconPlaceholder
            lucide={applying || preparingApply ? "Loader2" : "Upload"}
            hugeicons={
              applying || preparingApply ? "Loading03Icon" : "Upload01Icon"
            }
            remixicon={
              applying || preparingApply ? "RiLoader4Line" : "RiUploadLine"
            }
            className={applying || preparingApply ? "animate-spin" : undefined}
          />
          {applying
            ? t("preview.applying")
            : preparingApply
              ? t("editor.preparingApply")
              : t("editor.apply")}
        </Button>
      </CardFooter>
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
            <Badge variant={boardError ? "destructive" : "outline"}>
              {boardBadgeLabel}
            </Badge>
          </div>
          <p
            className="truncate text-[11px] text-muted-foreground"
            title={boardSummary}
          >
            {boardSummary}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={!bridgeAvailable || boardLoading || isWorking}
            onClick={() => void refreshBoard(false)}
          >
            <IconPlaceholder
              lucide={boardLoading ? "Loader2" : "RefreshCw"}
              hugeicons={boardLoading ? "Loading03Icon" : "Refresh01Icon"}
              remixicon={boardLoading ? "RiLoader4Line" : "RiRefreshLine"}
              className={boardLoading ? "animate-spin" : undefined}
            />
            {t("header.refreshBoard")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={!canUndo}
            onClick={handleRequestUndo}
          >
            <IconPlaceholder
              lucide={undoBusy ? "Loader2" : "Undo2"}
              hugeicons={undoBusy ? "Loading03Icon" : "Undo02Icon"}
              remixicon={undoBusy ? "RiLoader4Line" : "RiArrowGoBackLine"}
              className={undoBusy ? "animate-spin" : undefined}
            />
            {t("header.undo")}
          </Button>
        </div>
      </div>

      {isWide ? (
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(230px,290px)_minmax(0,1fr)] gap-3">
          {libraryCard}
          {editorCard}
        </div>
      ) : (
        <Tabs
          value={narrowTab}
          onValueChange={(value) =>
            setNarrowTab(value === "library" ? "library" : "editor")
          }
          className="flex min-h-0 flex-1 flex-col"
        >
          <TabsList className="grid w-full shrink-0 grid-cols-2">
            <TabsTrigger value="library">
              {t("tabs.library")}
              {templates.length > 0 ? ` (${templates.length})` : ""}
            </TabsTrigger>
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

      <PasteRowsDialog
        open={pasteOpen}
        unit={unit}
        onOpenChange={setPasteOpen}
        onImport={handlePasteImport}
      />

      <ApplyPreviewDialog
        open={Boolean(applyPreview)}
        preview={applyPreview?.preview ?? null}
        unit={unit}
        applying={applying}
        error={applyError}
        onClose={handleCloseApplyPreview}
        onConfirm={() => void handleConfirmApply()}
      />

      <ResultDialog
        report={report}
        unit={unit}
        onClose={() => setReport(null)}
        onRequestUndo={handleRequestUndo}
      />

      <AlertDialog
        open={discardConfirm !== null}
        onOpenChange={(open) => {
          if (!open) setDiscardConfirm(null);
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
            <AlertDialogCancel>{t("actions.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              onClick={handleConfirmDiscard}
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
            <AlertDialogTitle>{t("confirm.deleteTemplateTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("confirm.deleteTemplateDescription", {
                name: deleteTarget?.name ?? ""
              })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("actions.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={deletingId !== null}
              onClick={() => void handleConfirmDelete()}
            >
              {t("confirm.deleteTemplateAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      <AlertDialog open={undoConfirmOpen} onOpenChange={setUndoConfirmOpen}>
        <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
          <AlertDialogHeader>
            <AlertDialogTitle>{t("confirm.undoTitle")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("confirm.undoDescription")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("actions.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              disabled={undoBusy}
              onClick={() => void handleConfirmUndo()}
            >
              {t("confirm.undoAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
