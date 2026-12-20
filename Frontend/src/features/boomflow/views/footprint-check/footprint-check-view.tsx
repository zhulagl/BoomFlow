import { useCallback, useEffect, useMemo, useRef, useState } from "react";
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
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { footprintCheckApi } from "@/features/boomflow/api/footprint-check-api";
import { SHADCN_PANEL_RADIUS } from "@/features/boomflow/constants";
import { useAppStore } from "@/features/boomflow/store";
import type {
  FcBoardSnapshot,
  FcEvaluationReport,
  FcGroupResult,
  FcManualDistance,
  FcOverlayReview,
  FcOverrideInput,
  FcParameter,
  FcPinRoleOverrides,
  FcProgress,
  FcReferenceImage,
  FcReportFormat,
  FcStandardSource,
  FcTemplate,
  FcTemplateSummary
} from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

import { FootprintCheckCheckPanel } from "./footprint-check-check";
import {
  FootprintCheckWorkspaceProvider,
  type FcImageResource,
  type FcWorkingFlags,
  type FootprintCheckTopTab,
  type FootprintCheckWorkspace,
  type PendingDraftImage,
  type TemplateNarrowTab
} from "./footprint-check-context";
import { exportFcReportFile, saveFcExportFile } from "./footprint-check-files";
import {
  FC_MAX_IMAGES,
  FC_MAX_IMPORT_BYTES,
  FC_MAX_MANUAL_DISTANCES,
  FC_MAX_PARAMETERS,
  FC_MAX_TOTAL_IMAGE_BYTES,
  FC_UNBOUND_SENTINEL,
  buildEvaluateInput,
  buildReportSignature,
  buildSyntheticFootprint,
  canonicalFootprintKey,
  cloneTemplate,
  convertMmToUnit,
  convertTemplateUnit,
  convertUnitValue,
  createNewTemplate,
  createParameterRow,
  decodeImageSource,
  defaultToleranceForUnit,
  displayParameterLabel,
  footprintSpanMm,
  formatBytes,
  formatFileStamp,
  formatTimestamp,
  generateLocalId,
  inferParamModes,
  measurementFor,
  normalizeMountTypeValue,
  normalizeTemplateLabelsForEditing,
  pendingImageToReference,
  readAndValidateImageFile,
  resolveBindings,
  sanitizeFileStem,
  setPinRoleOverrideList,
  snapshotDesignKey,
  templateFingerprint,
  toFcError,
  validateTemplateDraft,
  type FcLanguage,
  type FcLocalizedError,
  type FcParamMode,
  type FcTranslate,
  type PreparedImageFile
} from "./footprint-check-model";
import { FootprintCheckReportPanel } from "./footprint-check-report";
import { FootprintCheckTemplatesPanel } from "./footprint-check-templates";

const WIDE_BREAKPOINT_PX = 768;

const INITIAL_WORKING: FcWorkingFlags = {
  savingTemplate: false,
  exportingTemplate: false,
  importingTemplate: false,
  duplicatingTemplate: false,
  deletingTemplate: false,
  loadingTemplate: false,
  runningCheck: false,
  reportExporting: null
};

export function FootprintCheckView() {
  const { t, i18n } = useTranslation("footprint-check");
  const translate = useCallback<FcTranslate>(
    (key, options) =>
      (t as unknown as (k: string, o?: Record<string, unknown>) => string)(
        key,
        options
      ),
    [t]
  );
  const lang: FcLanguage = i18n.language?.toLowerCase().startsWith("zh") ? "zh" : "en";
  const bridgeAvailable = useAppStore((state) => state.bridgeAvailable);

  const initialDraftRef = useRef<FcTemplate | null>(null);
  if (!initialDraftRef.current) {
    initialDraftRef.current = normalizeTemplateLabelsForEditing(
      createNewTemplate({ name: translate("defaults.templateName") })
    );
  }

  const [isWide, setIsWide] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= WIDE_BREAKPOINT_PX : true
  );
  const [topTab, setTopTab] = useState<FootprintCheckTopTab>("check");
  const [narrowTemplateTab, setNarrowTemplateTab] = useState<TemplateNarrowTab>("editor");
  const [canvasUnit, setCanvasUnit] = useState<"mm" | "mil">("mm");

  const [snapshot, setSnapshot] = useState<FcBoardSnapshot | null>(null);
  const [reading, setReading] = useState(false);
  const [cancelling, setCancelling] = useState(false);
  const [progress, setProgress] = useState<FcProgress | null>(null);
  const [readError, setReadError] = useState<FcLocalizedError | null>(null);

  const [templates, setTemplates] = useState<FcTemplateSummary[]>([]);
  const [libraryLoading, setLibraryLoading] = useState(false);
  const [libraryError, setLibraryError] = useState<FcLocalizedError | null>(null);
  const [templateCache, setTemplateCache] = useState<Record<string, FcTemplate>>({});
  const [templateLoadErrors, setTemplateLoadErrors] = useState<
    Record<string, FcLocalizedError>
  >({});

  const [draft, setDraft] = useState<FcTemplate>(
    initialDraftRef.current as FcTemplate
  );
  const [pristineBaseline, setPristineBaseline] = useState<string>(() =>
    templateFingerprint(initialDraftRef.current as FcTemplate, [])
  );
  const [paramModes, setParamModes] = useState<Record<string, FcParamMode>>({});
  const [pendingImages, setPendingImages] = useState<Record<string, PendingDraftImage>>({});
  const [editorActiveImageId, setEditorActiveImageIdState] = useState<string | null>(null);
  const [imageResources, setImageResources] = useState<Record<string, FcImageResource>>({});

  const [working, setWorking] = useState<FcWorkingFlags>(INITIAL_WORKING);

  const [manualBindings, setManualBindings] = useState<Record<string, string>>({});
  const [manualValues, setManualValues] = useState<Record<string, Record<string, number>>>({});
  const [manualDistances, setManualDistances] = useState<Record<string, FcManualDistance[]>>({});
  const [overlayReviews, setOverlayReviews] = useState<Record<string, FcOverlayReview>>({});
  const [overrides, setOverrides] = useState<Record<string, Record<string, FcOverrideInput>>>({});
  const [report, setReport] = useState<FcEvaluationReport | null>(null);
  const [reportSignature, setReportSignature] = useState<string | null>(null);

  const [pendingDraftAction, setPendingDraftAction] = useState<(() => void) | null>(null);
  const [deleteTarget, setDeleteTarget] = useState<{ id: string; name: string } | null>(null);
  const [deleteDialogOpen, setDeleteDialogOpen] = useState(false);

  const translateRef = useRef<FcTranslate>(translate);
  translateRef.current = translate;
  const langRef = useRef<FcLanguage>(lang);
  langRef.current = lang;
  const draftRef = useRef<FcTemplate>(draft);
  draftRef.current = draft;
  const snapshotRef = useRef<FcBoardSnapshot | null>(snapshot);
  snapshotRef.current = snapshot;
  const workingRef = useRef<FcWorkingFlags>(working);
  workingRef.current = working;
  const updateWorking = useCallback((patch: Partial<FcWorkingFlags>) => {
    workingRef.current = { ...workingRef.current, ...patch };
    setWorking((previous) => ({ ...previous, ...patch }));
  }, []);
  const isTemplateBusy = useCallback(
    () =>
      workingRef.current.savingTemplate ||
      workingRef.current.loadingTemplate ||
      workingRef.current.duplicatingTemplate ||
      workingRef.current.importingTemplate ||
      workingRef.current.deletingTemplate,
    []
  );
  const paramModesRef = useRef<Record<string, FcParamMode>>(paramModes);
  paramModesRef.current = paramModes;
  const pendingImagesRef = useRef<Record<string, PendingDraftImage>>(pendingImages);
  pendingImagesRef.current = pendingImages;
  const pendingSrcRef = useRef<Record<string, string>>({});
  const editorActiveImageIdRef = useRef<string | null>(editorActiveImageId);
  editorActiveImageIdRef.current = editorActiveImageId;
  const templateCacheRef = useRef<Record<string, FcTemplate>>(templateCache);
  templateCacheRef.current = templateCache;
  const imageResourcesRef = useRef<Record<string, FcImageResource>>(imageResources);
  imageResourcesRef.current = imageResources;
  const reportStaleRef = useRef(false);

  const templateLoadingIdsRef = useRef<Set<string>>(new Set());
  const imageLoadKeysRef = useRef<Set<string>>(new Set());
  const bootstrappedRef = useRef(false);
  const autoReadRef = useRef(false);
  const readSeqRef = useRef(0);
  const readingRef = useRef(false);
  const cancellingRef = useRef(false);

  const setEditorActiveImageId = useCallback((id: string | null) => {
    editorActiveImageIdRef.current = id;
    setEditorActiveImageIdState(id);
  }, []);

  const clearPendingState = useCallback(() => {
    pendingImagesRef.current = {};
    pendingSrcRef.current = {};
    setPendingImages({});
  }, []);

  const updateDraft = useCallback((updater: (previous: FcTemplate) => FcTemplate) => {
    if (isTemplateBusy()) return;
    const next = updater(draftRef.current);
    draftRef.current = next;
    setDraft(next);
  }, [isTemplateBusy]);

  const startImageLoad = useCallback((templateId: string, ref: FcReferenceImage) => {
    if (!templateId || !ref.id) return;
    const key = `${templateId}:${ref.id}`;
    if (imageResourcesRef.current[key] || imageLoadKeysRef.current.has(key)) return;
    imageLoadKeysRef.current.add(key);
    imageResourcesRef.current = {
      ...imageResourcesRef.current,
      [key]: { status: "loading" }
    };
    setImageResources(imageResourcesRef.current);
    void (async () => {
      try {
        const payload = await footprintCheckApi.fcGetTemplateImage({
          templateId,
          imageId: ref.id
        });
        const src = `data:${payload.mimeType};base64,${payload.dataBase64}`;
        const image = await decodeImageSource(src);
        const ready: FcImageResource = { status: "ready", image, src };
        imageResourcesRef.current = { ...imageResourcesRef.current, [key]: ready };
        setImageResources(imageResourcesRef.current);
      } catch {
        imageResourcesRef.current = {
          ...imageResourcesRef.current,
          [key]: {
            status: "error",
            error: translateRef.current("overlay.loadImageError")
          }
        };
        setImageResources(imageResourcesRef.current);
      } finally {
        imageLoadKeysRef.current.delete(key);
      }
    })();
  }, []);

  const startTemplateImageLoads = useCallback(
    (templateId: string, refs: FcReferenceImage[]) => {
      if (!templateId) return;
      for (const ref of refs) {
        if (ref.storedFile) startImageLoad(templateId, ref);
      }
    },
    [startImageLoad]
  );

  const applyLoadedTemplate = useCallback(
    (
      template: FcTemplate,
      options?: { activeImageId?: string | null }
    ) => {
      const normalized = normalizeTemplateLabelsForEditing(template);
      if (!normalized.id) normalized.id = template.id;
      clearPendingState();
      draftRef.current = normalized;
      setDraft(normalized);
      const baseline = templateFingerprint(normalized, []);
      setPristineBaseline(baseline);
      const modes = inferParamModes(normalized);
      paramModesRef.current = modes;
      setParamModes(modes);
      const preferred = options?.activeImageId ?? null;
      const activeId =
        preferred && normalized.referenceImages.some((ref) => ref.id === preferred)
          ? preferred
          : normalized.referenceImages[0]?.id ?? null;
      setEditorActiveImageId(activeId);
      if (normalized.id) {
        startTemplateImageLoads(normalized.id, normalized.referenceImages);
      }
    },
    [clearPendingState, setEditorActiveImageId, startTemplateImageLoads]
  );

  const applyNewTemplate = useCallback(
    (options?: { footprintName?: string; open?: boolean }) => {
      const footprintName = options?.footprintName?.trim() ?? "";
      const name = footprintName
        ? translateRef.current("defaults.groupTemplateName", { footprint: footprintName })
        : translateRef.current("defaults.templateName");
      const created = normalizeTemplateLabelsForEditing(
        createNewTemplate({ name, footprintName, unit: "mm" })
      );
      applyLoadedTemplate(created, { activeImageId: null });
      if (options?.open !== false) {
        setTopTab("templates");
        setNarrowTemplateTab("editor");
      }
    },
    [applyLoadedTemplate]
  );

  const loadTemplateList = useCallback(
    async (options?: { showLoading?: boolean; showErrorToast?: boolean }) => {
      const showLoading = options?.showLoading ?? true;
      const showErrorToast = options?.showErrorToast ?? true;
      if (showLoading) setLibraryLoading(true);
      try {
        const list = await footprintCheckApi.fcListTemplates();
        setTemplates(list);
        setLibraryError(null);
        return list;
      } catch (error) {
        const localized = toFcError(error, translateRef.current, "FC_DIR_READ_FAILED");
        setLibraryError(localized);
        if (showErrorToast) {
          toast.error(translateRef.current("toasts.libraryLoadFailed"), {
            description: localized.text
          });
        }
        return null;
      } finally {
        if (showLoading) setLibraryLoading(false);
      }
    },
    []
  );

  const refreshTemplates = useCallback(() => {
    void loadTemplateList({ showLoading: true, showErrorToast: true });
  }, [loadTemplateList]);

  const storeTemplateCache = useCallback((template: FcTemplate) => {
    templateCacheRef.current = {
      ...templateCacheRef.current,
      [template.id]: template
    };
    setTemplateCache(templateCacheRef.current);
    setTemplateLoadErrors((previous) => {
      if (!(template.id in previous)) return previous;
      const next = { ...previous };
      delete next[template.id];
      return next;
    });
  }, []);

  const ensureTemplateLoaded = useCallback(
    (id: string) => {
      if (!id) return;
      const cached = templateCacheRef.current[id];
      if (cached) {
        startTemplateImageLoads(id, cached.referenceImages);
        return;
      }
      if (templateLoadingIdsRef.current.has(id)) return;
      templateLoadingIdsRef.current.add(id);
      void (async () => {
        try {
          const loaded = await footprintCheckApi.fcGetTemplate({ id });
          templateCacheRef.current = { ...templateCacheRef.current, [id]: loaded };
          setTemplateCache(templateCacheRef.current);
          setTemplateLoadErrors((previous) => {
            if (!(id in previous)) return previous;
            const next = { ...previous };
            delete next[id];
            return next;
          });
          startTemplateImageLoads(id, loaded.referenceImages);
        } catch (error) {
          const localized = toFcError(error, translateRef.current, "FC_TEMPLATE_INVALID");
          setTemplateLoadErrors((previous) => ({ ...previous, [id]: localized }));
        } finally {
          templateLoadingIdsRef.current.delete(id);
        }
      })();
    },
    [startTemplateImageLoads]
  );

  const fetchAndApplyTemplate = useCallback(
    async (
      id: string,
      options?: { activeImageId?: string | null; switchToEditor?: boolean }
    ): Promise<boolean> => {
      updateWorking({ loadingTemplate: true });
      try {
        let loaded = templateCacheRef.current[id];
        if (!loaded) {
          loaded = await footprintCheckApi.fcGetTemplate({ id });
          templateCacheRef.current = { ...templateCacheRef.current, [id]: loaded };
          setTemplateCache(templateCacheRef.current);
          setTemplateLoadErrors((previous) => {
            if (!(id in previous)) return previous;
            const next = { ...previous };
            delete next[id];
            return next;
          });
        }
        applyLoadedTemplate(loaded, { activeImageId: options?.activeImageId ?? null });
        if (options?.switchToEditor !== false) {
          setTopTab("templates");
          setNarrowTemplateTab("editor");
        }
        return true;
      } catch (error) {
        const localized = toFcError(error, translateRef.current, "FC_TEMPLATE_INVALID");
        toast.error(translateRef.current("toasts.templateLoadFailed"), {
          description: localized.text
        });
        return false;
      } finally {
        updateWorking({ loadingTemplate: false });
      }
    },
    [applyLoadedTemplate, updateWorking]
  );

  const addImages = useCallback(
    async (files: File[], replaceId?: string) => {
      if (isTemplateBusy()) return;
      if (!files || files.length === 0) return;
      const currentDraft = draftRef.current;
      let targetReplaceId = replaceId;
      if (
        targetReplaceId &&
        !currentDraft.referenceImages.some((ref) => ref.id === targetReplaceId)
      ) {
        targetReplaceId = undefined;
      }
      const existingRefs = currentDraft.referenceImages.filter(
        (ref) => ref.id !== targetReplaceId
      );
      const remainingSlots = FC_MAX_IMAGES - existingRefs.length;
      if (remainingSlots <= 0 || files.length > remainingSlots) {
        toast.error(
          translateRef.current("toasts.imageCountLimit", { max: FC_MAX_IMAGES })
        );
        return;
      }
      let totalBytes = existingRefs.reduce(
        (sum, ref) => sum + Math.max(0, ref.sizeBytes),
        0
      );
      const preparedList: PreparedImageFile[] = [];
      for (const file of files) {
        const result = await readAndValidateImageFile(file);
        if (!result.ok) {
          const reason = translateRef.current(result.errorKey);
          const detailName = result.detail?.trim();
          toast.error(
            detailName
              ? translateRef.current("toasts.imageRejectedFile", {
                  name: detailName,
                  reason
                })
              : reason
          );
          continue;
        }
        if (totalBytes + result.image.sizeBytes > FC_MAX_TOTAL_IMAGE_BYTES) {
          toast.error(translateRef.current("toasts.imageTotalTooLarge", {
            max: formatBytes(FC_MAX_TOTAL_IMAGE_BYTES)
          }));
          continue;
        }
        totalBytes += result.image.sizeBytes;
        preparedList.push(result.image);
      }
      if (preparedList.length === 0) return;
      const draftForKey = draftRef.current;
      const footprintKey = canonicalFootprintKey(draftForKey.footprintName);
      const matchedGroup = footprintKey
        ? (snapshotRef.current?.groups ?? []).find(
            (group) => canonicalFootprintKey(group.footprintName) === footprintKey
          ) ?? null
        : null;
      const spanMm = matchedGroup
        ? footprintSpanMm(buildSyntheticFootprint(matchedGroup))
        : 10;
      const existingIds = new Set<string>([
        ...draftForKey.referenceImages.map((ref) => ref.id),
        ...Object.keys(pendingImagesRef.current)
      ]);
      const newEntries: Array<{ ref: FcReferenceImage; pending: PendingDraftImage }> = [];
      for (const prepared of preparedList) {
        let id = generateLocalId("img_", 12);
        while (existingIds.has(id)) id = generateLocalId("img_", 12);
        existingIds.add(id);
        const ref = pendingImageToReference(prepared, id, spanMm);
        newEntries.push({
          ref,
          pending: {
            id,
            fileName: prepared.fileName,
            mimeType: prepared.mimeType,
            sizeBytes: prepared.sizeBytes,
            width: prepared.width,
            height: prepared.height,
            dataBase64: prepared.dataBase64,
            image: prepared.image
          }
        });
      }
      const nextPending = { ...pendingImagesRef.current };
      if (targetReplaceId) delete nextPending[targetReplaceId];
      for (const entry of newEntries) nextPending[entry.pending.id] = entry.pending;
      pendingImagesRef.current = nextPending;
      setPendingImages(nextPending);
      if (targetReplaceId) delete pendingSrcRef.current[targetReplaceId];
      for (const entry of newEntries) {
        pendingSrcRef.current[entry.pending.id] = `data:${entry.pending.mimeType};base64,${entry.pending.dataBase64}`;
      }
      const refsToAdd = newEntries.map((entry) => entry.ref);
      updateDraft((previous) => {
        const baseRefs = targetReplaceId
          ? previous.referenceImages.filter((ref) => ref.id !== targetReplaceId)
          : previous.referenceImages;
        return { ...previous, referenceImages: [...baseRefs, ...refsToAdd] };
      });
      setEditorActiveImageId(newEntries[0].pending.id);
      toast.success(
        translateRef.current("toasts.imagesAdded", { count: newEntries.length })
      );
    },
    [isTemplateBusy, setEditorActiveImageId, updateDraft]
  );

  const removeImage = useCallback(
    (id: string) => {
      if (isTemplateBusy()) return;
      const remainingRefs = draftRef.current.referenceImages.filter(
        (ref) => ref.id !== id
      );
      updateDraft((previous) => ({
        ...previous,
        referenceImages: previous.referenceImages.filter((ref) => ref.id !== id)
      }));
      if (pendingImagesRef.current[id]) {
        const nextPending = { ...pendingImagesRef.current };
        delete nextPending[id];
        pendingImagesRef.current = nextPending;
        setPendingImages(nextPending);
        delete pendingSrcRef.current[id];
      }
      if (editorActiveImageIdRef.current === id) {
        setEditorActiveImageId(remainingRefs[0]?.id ?? null);
      }
    },
    [isTemplateBusy, setEditorActiveImageId, updateDraft]
  );

  const clearDesignResults = useCallback(() => {
    setReport(null);
    setReportSignature(null);
    setManualBindings({});
    setManualValues({});
    setManualDistances({});
    setOverlayReviews({});
    setOverrides({});
  }, []);

  const resetBoardData = useCallback(() => {
    snapshotRef.current = null;
    setSnapshot(null);
    clearDesignResults();
    setReadError(null);
  }, [clearDesignResults]);

  const loadBoard = useCallback(async () => {
    if (readingRef.current) return;
    const seq = readSeqRef.current + 1;
    readSeqRef.current = seq;
    readingRef.current = true;
    cancellingRef.current = false;
    setReading(true);
    setCancelling(false);
    setProgress(null);
    setReadError(null);
    try {
      const result = await footprintCheckApi.fcReadBoard();
      if (seq !== readSeqRef.current) return;
      const previous = snapshotRef.current;
      const previousKey = previous ? snapshotDesignKey(previous) : null;
      const nextKey = snapshotDesignKey(result);
      snapshotRef.current = result;
      setSnapshot(result);
      setReadError(null);
      if (previousKey !== null && previousKey !== nextKey) {
        clearDesignResults();
      }
      readingRef.current = false;
      cancellingRef.current = false;
      setReading(false);
      setCancelling(false);
      setProgress(null);
    } catch (error) {
      if (seq !== readSeqRef.current) return;
      const localized = toFcError(
        error,
        translateRef.current,
        "FC_BOARD_READ_FAILED"
      );
      readingRef.current = false;
      cancellingRef.current = false;
      setReading(false);
      setCancelling(false);
      setProgress(null);
      if (localized.code === "FC_CANCELLED") {
        toast.info(translateRef.current("toasts.readCancelled"));
        return;
      }
      resetBoardData();
      setReadError(localized);
      toast.error(translateRef.current("toasts.boardReadFailed"), {
        description: localized.text
      });
    }
  }, [clearDesignResults, resetBoardData]);

  const readBoard = useCallback(() => {
    void loadBoard();
  }, [loadBoard]);

  const cancelRead = useCallback(() => {
    if (!readingRef.current || cancellingRef.current) return;
    cancellingRef.current = true;
    setCancelling(true);
    void footprintCheckApi
      .fcCancelBoardRead()
      .catch(() => {})
      .finally(() => {
        cancellingRef.current = false;
        if (readingRef.current) setCancelling(false);
      });
  }, []);

  const draftDirty = useMemo(() => {
    const referencedPendingIds = Object.keys(pendingImages).filter((id) =>
      draft.referenceImages.some((ref) => ref.id === id)
    );
    return templateFingerprint(draft, referencedPendingIds) !== pristineBaseline;
  }, [draft, pendingImages, pristineBaseline]);

  const matchedGroupForDraft = useMemo(() => {
    const key = canonicalFootprintKey(draft.footprintName);
    if (!key || !snapshot) return null;
    return (
      snapshot.groups.find(
        (group) => canonicalFootprintKey(group.footprintName) === key
      ) ?? null
    );
  }, [draft.footprintName, snapshot]);

  const validation = useMemo(
    () => validateTemplateDraft(draft, pendingImages, paramModes, translate),
    [draft, pendingImages, paramModes, translate]
  );

  const resolvedBindings = useMemo(
    () => resolveBindings(snapshot?.groups ?? [], templates, manualBindings),
    [snapshot, templates, manualBindings]
  );
  const bindings = resolvedBindings.bindings;
  const ambiguousMatches = resolvedBindings.ambiguous;
  const currentBoundCount = Object.keys(bindings).length;
  const currentUnboundCount = Math.max(
    0,
    (snapshot?.groups.length ?? 0) - currentBoundCount
  );

  const currentSignature = useMemo(() => {
    if (!snapshot) return null;
    const input = buildEvaluateInput(
      snapshot,
      bindings,
      manualValues,
      manualDistances,
      overlayReviews,
      overrides
    );
    return buildReportSignature(input, templates, bindings);
  }, [
    snapshot,
    bindings,
    manualValues,
    manualDistances,
    overlayReviews,
    overrides,
    templates
  ]);

  const reportStale = Boolean(
    report &&
      (!snapshot ||
        report.snapshotId !== snapshot.snapshotId ||
        currentSignature !== reportSignature)
  );
  reportStaleRef.current = reportStale;

  const reportGroupMap = useMemo(() => {
    const map = new Map<string, FcGroupResult>();
    if (report) {
      for (const group of report.groups) {
        map.set(canonicalFootprintKey(group.footprintName), group);
      }
    }
    return map;
  }, [report]);

  const draftDirtyRef = useRef(draftDirty);
  draftDirtyRef.current = draftDirty;

  useEffect(() => {
    const handleResize = () => {
      setIsWide(window.innerWidth >= WIDE_BREAKPOINT_PX);
    };
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

  useEffect(() => {
    const dispose = footprintCheckApi.onFootprintCheckProgress((entry) => {
      if (!entry || typeof entry !== "object") return;
      const phase = typeof entry.phase === "string" ? entry.phase : "";
      const current = Number(entry.current);
      const total = Number(entry.total);
      setProgress({
        phase,
        current: Number.isFinite(current) ? current : 0,
        total: Number.isFinite(total) ? total : 0
      });
    });
    return () => {
      if (typeof dispose === "function") dispose();
    };
  }, []);

  useEffect(() => {
    if (bootstrappedRef.current) return;
    bootstrappedRef.current = true;
    void (async () => {
      updateWorking({ loadingTemplate: true });
      try {
        const list = await loadTemplateList({
          showLoading: true,
          showErrorToast: true
        });
        if (list && list[0]) {
          const ok = await fetchAndApplyTemplate(list[0].id, {
            switchToEditor: false
          });
          if (!ok) applyNewTemplate({ open: false });
        } else {
          applyNewTemplate({ open: false });
        }
      } finally {
        updateWorking({ loadingTemplate: false });
      }
    })();
  }, [applyNewTemplate, fetchAndApplyTemplate, loadTemplateList, updateWorking]);

  useEffect(() => {
    if (!bridgeAvailable) {
      const wasReading = readingRef.current;
      autoReadRef.current = false;
      readSeqRef.current += 1;
      readingRef.current = false;
      cancellingRef.current = false;
      setReading(false);
      setCancelling(false);
      setProgress(null);
      resetBoardData();
      if (wasReading) {
        void footprintCheckApi.fcCancelBoardRead().catch(() => {});
      }
      return;
    }
    if (!autoReadRef.current) {
      autoReadRef.current = true;
      void loadBoard();
    }
  }, [bridgeAvailable, loadBoard, resetBoardData]);

  useEffect(() => {
    for (const id of Object.values(bindings)) {
      ensureTemplateLoaded(id);
    }
  }, [bindings, ensureTemplateLoaded]);

  useEffect(() => {
    if (topTab !== "templates") return;
    const handlePaste = (event: ClipboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target) {
        const tag = target.tagName;
        if (
          tag === "INPUT" ||
          tag === "TEXTAREA" ||
          tag === "SELECT" ||
          target.isContentEditable
        ) {
          return;
        }
      }
      const items = event.clipboardData?.items;
      if (!items) return;
      const files: File[] = [];
      for (let i = 0; i < items.length; i += 1) {
        const item = items[i];
        if (item.kind === "file" && item.type.startsWith("image/")) {
          const file = item.getAsFile();
          if (file) files.push(file);
        }
      }
      if (files.length === 0) return;
      event.preventDefault();
      void addImages(files);
    };
    window.addEventListener("paste", handlePaste);
    return () => window.removeEventListener("paste", handlePaste);
  }, [addImages, topTab]);

  const setParamMode = (key: string, mode: FcParamMode) => {
    if (isTemplateBusy()) return;
    const current = paramModesRef.current[key] ?? "nominal";
    if (current === mode) return;
    const nextModes = { ...paramModesRef.current, [key]: mode };
    paramModesRef.current = nextModes;
    setParamModes(nextModes);
    updateDraft((previous) => ({
      ...previous,
      parameters: previous.parameters.map((parameter) => {
        if (parameter.key !== key) return parameter;
        if (parameter.kind !== "numeric") return parameter;
        return mode === "range"
          ? { ...parameter, expected: null, tolerance: null }
          : { ...parameter, min: null, max: null };
      })
    }));
  };

  const addParameter = (
    key: string,
    options?: { source?: FcStandardSource }
  ) => {
    if (isTemplateBusy()) return;
    const current = draftRef.current;
    if (current.parameters.length >= FC_MAX_PARAMETERS) return;
    const existingKeys = current.parameters.map((parameter) => parameter.key);
    if (
      key !== "__custom__" &&
      existingKeys.some((existing) => existing.toLowerCase() === key.toLowerCase())
    ) {
      return;
    }
    const row = createParameterRow(
      key === "__custom__" ? "__custom__" : key,
      current.unit,
      existingKeys,
      options?.source
    );
    if (row.kind === "numeric") {
      const nextModes = { ...paramModesRef.current, [row.key]: "nominal" as FcParamMode };
      paramModesRef.current = nextModes;
      setParamModes(nextModes);
    }
    updateDraft((previous) => ({
      ...previous,
      parameters: [...previous.parameters, row]
    }));
  };

  const removeParameter = (key: string) => {
    if (isTemplateBusy()) return;
    const nextModes = { ...paramModesRef.current };
    delete nextModes[key];
    paramModesRef.current = nextModes;
    setParamModes(nextModes);
    updateDraft((previous) => ({
      ...previous,
      parameters: previous.parameters.filter((parameter) => parameter.key !== key)
    }));
    setManualValues((previous) => {
      let changed = false;
      const next: Record<string, Record<string, number>> = {};
      for (const [groupKey, values] of Object.entries(previous)) {
        const copy = { ...values };
        if (key in copy) {
          delete copy[key];
          changed = true;
        }
        if (Object.keys(copy).length > 0) next[groupKey] = copy;
      }
      return changed ? next : previous;
    });
    setOverrides((previous) => {
      let changed = false;
      const next: Record<string, Record<string, FcOverrideInput>> = {};
      for (const [groupKey, entries] of Object.entries(previous)) {
        const copy = { ...entries };
        if (key in copy) {
          delete copy[key];
          changed = true;
        }
        if (Object.keys(copy).length > 0) next[groupKey] = copy;
      }
      return changed ? next : previous;
    });
  };

  const updateParameter = (key: string, patch: Partial<FcParameter>) => {
    if (isTemplateBusy()) return;
    updateDraft((previous) => ({
      ...previous,
      parameters: previous.parameters.map((parameter) =>
        parameter.key === key ? { ...parameter, ...patch } : parameter
      )
    }));
  };

  const updatePinRoleOverrides = (
    role: keyof FcPinRoleOverrides,
    pins: string[]
  ) => {
    if (isTemplateBusy()) return;
    updateDraft((previous) => setPinRoleOverrideList(previous, role, pins));
  };

  const changeTemplateUnit = (unit: "mm" | "mil") => {
    if (isTemplateBusy()) return;
    updateDraft((previous) => convertTemplateUnit(previous, unit));
  };

  const backfillParameter = (parameter: FcParameter) => {
    if (isTemplateBusy()) return;
    const matched = matchedGroupForDraft;
    if (!matched) {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    const measurement = measurementFor(matched, parameter.key);
    const label = displayParameterLabel(parameter, translate);
    if (!measurement || !measurement.available) {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    if (parameter.kind === "enum") {
      const valueText = measurement.valueText.trim();
      if (!valueText) {
        toast.error(translate("toasts.backfillUnavailable"));
        return;
      }
      updateDraft((previous) => ({
        ...previous,
        parameters: previous.parameters.map((item) =>
          item.key === parameter.key ? { ...item, expectedText: valueText } : item
        )
      }));
      toast.success(translate("toasts.backfillDone", { label }));
      return;
    }
    if (parameter.kind === "boolean") {
      const raw = measurement.valueText.trim().toLowerCase();
      if (raw !== "true" && raw !== "false") {
        toast.error(translate("toasts.backfillUnavailable"));
        return;
      }
      updateDraft((previous) => ({
        ...previous,
        parameters: previous.parameters.map((item) =>
          item.key === parameter.key ? { ...item, expectedBool: raw === "true" } : item
        )
      }));
      toast.success(translate("toasts.backfillDone", { label }));
      return;
    }
    if (parameter.kind !== "numeric") {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    const minValue = measurement.min;
    if (minValue === null || !Number.isFinite(minValue)) {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    const unit = parameter.unit || draftRef.current.unit;
    const convert = (value: number): number => {
      if (unit === "mm" || unit === "mil") return convertMmToUnit(value, unit);
      return Number(value.toFixed(4));
    };
    const mode = paramModesRef.current[parameter.key] ?? "nominal";
    updateDraft((previous) => ({
      ...previous,
      parameters: previous.parameters.map((item) => {
        if (item.key !== parameter.key) return item;
        if (mode === "range") {
          const maxValue =
            measurement.max !== null && Number.isFinite(measurement.max)
              ? measurement.max
              : minValue;
          return {
            ...item,
            min: convert(minValue),
            max: convert(maxValue)
          };
        }
        const median = measurement.median;
        const sourceMm =
          median !== null && Number.isFinite(median) ? median : minValue;
        const targetUnit = item.unit || previous.unit;
        return {
          ...item,
          expected: convert(sourceMm),
          tolerance:
            item.tolerance === null
              ? targetUnit === "mm" || targetUnit === "mil"
                ? defaultToleranceForUnit(targetUnit)
                : null
              : item.tolerance
        };
      })
    }));
    toast.success(translate("toasts.backfillDone", { label }));
  };

  const backfillPinCount = () => {
    if (isTemplateBusy()) return;
    const matched = matchedGroupForDraft;
    if (!matched) {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    const measurement = measurementFor(matched, "pinCount");
    const value =
      measurement && measurement.available && measurement.min !== null
        ? Math.round(measurement.min)
        : matched.pinCount;
    if (!Number.isFinite(value) || value < 0) {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    updateDraft((previous) => ({ ...previous, pinCountExpected: value }));
    toast.success(translate("toasts.backfillDone", { label: translate("params.pinCount") }));
  };

  const backfillMountType = () => {
    if (isTemplateBusy()) return;
    const matched = matchedGroupForDraft;
    if (!matched) {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    const measurement = measurementFor(matched, "mountType");
    const raw = measurement?.available && measurement.valueText.trim()
      ? measurement.valueText
      : matched.mountType;
    const value = normalizeMountTypeValue(raw);
    if (!value) {
      toast.error(translate("toasts.backfillUnavailable"));
      return;
    }
    updateDraft((previous) => ({ ...previous, mountType: value }));
    toast.success(translate("toasts.backfillDone", { label: translate("params.mountType") }));
  };

  const runOrConfirmDraftReplacement = (action: () => void) => {
    if (isTemplateBusy()) return;
    if (draftDirtyRef.current) {
      setPendingDraftAction(() => action);
      return;
    }
    action();
  };

  const newTemplate = (options?: { footprintName?: string; open?: boolean }) => {
    runOrConfirmDraftReplacement(() => applyNewTemplate(options));
  };

  const requestOpenTemplate = (
    id: string,
    options?: { activeImageId?: string | null }
  ) => {
    if (isTemplateBusy()) return;
    if (draftRef.current.id === id && !draftDirtyRef.current) {
      const activeImageId = options?.activeImageId ?? null;
      if (
        activeImageId &&
        draftRef.current.referenceImages.some((ref) => ref.id === activeImageId)
      ) {
        setEditorActiveImageId(activeImageId);
      }
      setTopTab("templates");
      setNarrowTemplateTab("editor");
      return;
    }
    runOrConfirmDraftReplacement(() => {
      void fetchAndApplyTemplate(id, {
        activeImageId: options?.activeImageId ?? null,
        switchToEditor: true
      });
    });
  };

  const editTemplateFromCheck = (
    templateId: string,
    activeImageId?: string | null
  ) => {
    requestOpenTemplate(templateId, { activeImageId: activeImageId ?? null });
  };

  const createTemplateForGroup = (group: { footprintName: string }) => {
    runOrConfirmDraftReplacement(() =>
      applyNewTemplate({ footprintName: group.footprintName, open: true })
    );
  };

  const saveTemplateNow = async () => {
    if (isTemplateBusy()) return;
    const currentDraft = draftRef.current;
    const previousUnit = currentDraft.id
      ? templateCacheRef.current[currentDraft.id]?.unit ??
        templates.find((item) => item.id === currentDraft.id)?.unit ??
        null
      : null;
    const boundGroupKeysForUnit =
      currentDraft.id && previousUnit
        ? Object.entries(bindings)
            .filter(([, boundId]) => boundId === currentDraft.id)
            .map(([key]) => key)
        : [];
    const pendingMapSnapshot = { ...pendingImagesRef.current };
    const referencedPendingIds = Object.keys(pendingMapSnapshot).filter((id) =>
      currentDraft.referenceImages.some((ref) => ref.id === id)
    );
    const currentValidation = validateTemplateDraft(
      currentDraft,
      pendingMapSnapshot,
      paramModesRef.current,
      translateRef.current
    );
    if (!currentValidation.valid) {
      toast.error(translateRef.current("toasts.templateInvalid"));
      return;
    }
    updateWorking({ savingTemplate: true });
    try {
      const pendingPayload = referencedPendingIds.map((id) => {
        const pending = pendingMapSnapshot[id];
        return {
          id: pending.id,
          fileName: pending.fileName,
          dataBase64: pending.dataBase64
        };
      });
      const result = await footprintCheckApi.fcSaveTemplate({
        template: cloneTemplate(currentDraft),
        pendingImages: pendingPayload
      });
      const saved = result.template;
      if (
        previousUnit &&
        saved.unit !== previousUnit &&
        boundGroupKeysForUnit.length > 0
      ) {
        setManualValues((previous) => {
          let changed = false;
          const next = { ...previous };
          for (const groupKey of boundGroupKeysForUnit) {
            const values = previous[groupKey];
            if (!values) continue;
            const converted: Record<string, number> = {};
            for (const [paramKey, value] of Object.entries(values)) {
              converted[paramKey] = convertUnitValue(
                value,
                previousUnit,
                saved.unit
              );
            }
            next[groupKey] = converted;
            changed = true;
          }
          return changed ? next : previous;
        });
      }
      const nextResources = { ...imageResourcesRef.current };
      const keptKeys = new Set<string>();
      for (const ref of saved.referenceImages) {
        const key = `${saved.id}:${ref.id}`;
        keptKeys.add(key);
        const pending = pendingMapSnapshot[ref.id];
        if (pending) {
          const src =
            pendingSrcRef.current[ref.id] ??
            `data:${pending.mimeType};base64,${pending.dataBase64}`;
          nextResources[key] = { status: "ready", image: pending.image, src };
        }
      }
      for (const key of Object.keys(nextResources)) {
        if (key.startsWith(`${saved.id}:`) && !keptKeys.has(key)) {
          delete nextResources[key];
        }
      }
      imageResourcesRef.current = nextResources;
      setImageResources(nextResources);
      const activeId = editorActiveImageIdRef.current;
      clearPendingState();
      storeTemplateCache(saved);
      applyLoadedTemplate(saved, {
        activeImageId:
          activeId && saved.referenceImages.some((ref) => ref.id === activeId)
            ? activeId
            : saved.referenceImages[0]?.id ?? null
      });
      await loadTemplateList({ showLoading: false, showErrorToast: false });
      if (result.warnings.length > 0) {
        toast.warning(translateRef.current("toasts.templateSavedWithWarnings"), {
          description: result.warnings.join("\n")
        });
      } else {
        toast.success(
          translateRef.current("toasts.templateSaved", { name: saved.name })
        );
      }
    } catch (error) {
      const localized = toFcError(error, translateRef.current, "FC_WRITE_FAILED");
      toast.error(translateRef.current("toasts.templateSaveFailed"), {
        description: localized.text
      });
    } finally {
      updateWorking({ savingTemplate: false });
    }
  };

  const duplicateTemplateNow = async () => {
    if (isTemplateBusy()) return;
    const currentDraft = draftRef.current;
    if (!currentDraft.id) return;
    if (draftDirtyRef.current) {
      toast.error(translateRef.current("toasts.templateSaveFirst"));
      return;
    }
    updateWorking({ duplicatingTemplate: true });
    try {
      const result = await footprintCheckApi.fcDuplicateTemplate({
        id: currentDraft.id
      });
      const duplicate = result.template;
      storeTemplateCache(duplicate);
      applyLoadedTemplate(duplicate, { activeImageId: null });
      setTopTab("templates");
      setNarrowTemplateTab("editor");
      await loadTemplateList({ showLoading: false, showErrorToast: false });
      if (result.warnings.length > 0) {
        toast.warning(translateRef.current("toasts.templateSavedWithWarnings"), {
          description: result.warnings.join("\n")
        });
      } else {
        toast.success(
          translateRef.current("toasts.templateDuplicated", {
            name: duplicate.name
          })
        );
      }
    } catch (error) {
      const localized = toFcError(error, translateRef.current, "FC_WRITE_FAILED");
      toast.error(translateRef.current("toasts.templateDuplicateFailed"), {
        description: localized.text
      });
    } finally {
      updateWorking({ duplicatingTemplate: false });
    }
  };

  const exportTemplateNow = async (includeImages: boolean) => {
    if (isTemplateBusy() || workingRef.current.exportingTemplate) return;
    const currentDraft = draftRef.current;
    if (!currentDraft.id) return;
    if (draftDirtyRef.current) {
      toast.error(translateRef.current("toasts.templateSaveFirst"));
      return;
    }
    updateWorking({ exportingTemplate: true });
    try {
      const result = await footprintCheckApi.fcExportTemplate({
        id: currentDraft.id,
        includeImages
      });
      const stem = sanitizeFileStem(
        currentDraft.name || currentDraft.footprintName || "footprint-check-template",
        "footprint-check-template"
      );
      const suggested = result.suggestedFileName?.trim() || `${stem}.json`;
      const defaultFileName = suggested.toLowerCase().endsWith(".json")
        ? suggested
        : `${suggested}.json`;
      const savedFile = await saveFcExportFile({
        content: result.content,
        defaultFileName,
        filterName: translateRef.current("templates.export.filterName"),
        extensions: ["json"],
        mimeType: "application/json"
      });
      if (!savedFile.saved) return;
      const savedPath = savedFile.path ?? defaultFileName;
      if (result.includeImages && result.imageCount > 0) {
        toast.success(translateRef.current("toasts.templateExported"), {
          description: translateRef.current("toasts.templateExportedWithImages", {
            path: savedPath,
            count: result.imageCount
          })
        });
      } else {
        toast.success(translateRef.current("toasts.templateExported"), {
          description: savedPath
        });
      }
    } catch (error) {
      const localized = toFcError(
        error,
        translateRef.current,
        "FC_EXPORT_WRITE_FAILED"
      );
      toast.error(translateRef.current("toasts.templateExportFailed"), {
        description: localized.text
      });
    } finally {
      updateWorking({ exportingTemplate: false });
    }
  };

  const importTemplateNow = async (file: File) => {
    if (isTemplateBusy()) return;
    updateWorking({ importingTemplate: true });
    try {
      const content = await file.text();
      const result = await footprintCheckApi.fcImportTemplate({ content });
      const imported = result.template;
      storeTemplateCache(imported);
      applyLoadedTemplate(imported, { activeImageId: null });
      setTopTab("templates");
      setNarrowTemplateTab("editor");
      await loadTemplateList({ showLoading: false, showErrorToast: false });
      if (result.warnings.length > 0 || result.imagesSkipped > 0) {
        const description =
          result.warnings.length > 0
            ? result.warnings.join("\n")
            : translateRef.current("toasts.imagesNeedReattach", {
                count: result.imagesSkipped
              });
        toast.warning(
          translateRef.current("toasts.templateImportedWithWarnings", {
            name: imported.name
          }),
          { description }
        );
      } else {
        toast.success(
          translateRef.current("toasts.templateImported", {
            name: imported.name
          })
        );
      }
    } catch (error) {
      const localized = toFcError(error, translateRef.current, "FC_PARSE_FAILED");
      toast.error(translateRef.current("toasts.templateImportFailed"), {
        description: localized.text
      });
    } finally {
      updateWorking({ importingTemplate: false });
    }
  };

  const importTemplateFile = (file: File) => {
    if (isTemplateBusy()) return;
    if (file.size > FC_MAX_IMPORT_BYTES) {
      toast.error(
        translate("toasts.importTooLarge", {
          max: formatBytes(FC_MAX_IMPORT_BYTES)
        })
      );
      return;
    }
    runOrConfirmDraftReplacement(() => {
      void importTemplateNow(file);
    });
  };

  const requestDeleteTemplate = (id: string, name: string) => {
    if (!id || isTemplateBusy()) return;
    setDeleteTarget({ id, name: name.trim() || id });
    setDeleteDialogOpen(true);
  };

  const confirmDeleteTemplate = async () => {
    const target = deleteTarget;
    if (!target) return;
    setDeleteDialogOpen(false);
    if (isTemplateBusy()) return;
    updateWorking({ deletingTemplate: true });
    try {
      const result = await footprintCheckApi.fcDeleteTemplate({ id: target.id });
      const nextCache = { ...templateCacheRef.current };
      delete nextCache[target.id];
      templateCacheRef.current = nextCache;
      setTemplateCache(nextCache);
      setTemplateLoadErrors((previous) => {
        if (!(target.id in previous)) return previous;
        const next = { ...previous };
        delete next[target.id];
        return next;
      });
      const nextResources = { ...imageResourcesRef.current };
      for (const key of Object.keys(nextResources)) {
        if (key.startsWith(`${target.id}:`)) delete nextResources[key];
      }
      imageResourcesRef.current = nextResources;
      setImageResources(nextResources);
      const list = await loadTemplateList({
        showLoading: false,
        showErrorToast: false
      });
      const remaining = list ?? templates.filter((item) => item.id !== target.id);
      if (list) setTemplates(list);
      if (draftRef.current.id === target.id) {
        clearPendingState();
        if (remaining[0]) {
          const ok = await fetchAndApplyTemplate(remaining[0].id, {
            switchToEditor: false
          });
          if (!ok) applyNewTemplate({ open: false });
        } else {
          applyNewTemplate({ open: false });
        }
      }
      if (result.warnings.length > 0) {
        toast.warning(
          translateRef.current("toasts.templateDeletedWithWarnings", {
            name: target.name
          }),
          { description: result.warnings.join("\n") }
        );
      } else {
        toast.success(
          translateRef.current("toasts.templateDeleted", { name: target.name })
        );
      }
    } catch (error) {
      const localized = toFcError(error, translateRef.current, "FC_DELETE_FAILED");
      toast.error(translateRef.current("toasts.templateDeleteFailed"), {
        description: localized.text
      });
    } finally {
      updateWorking({ deletingTemplate: false });
    }
  };

  const runCheck = () => {
    void (async () => {
      if (workingRef.current.runningCheck) return;
      const currentSnapshot = snapshotRef.current;
      if (!currentSnapshot) return;
      const input = buildEvaluateInput(
        currentSnapshot,
        bindings,
        manualValues,
        manualDistances,
        overlayReviews,
        overrides
      );
      if (Object.keys(input.bindings).length === 0) {
        toast.error(translate("toasts.runNeedsBinding"));
        return;
      }
      const signature = buildReportSignature(input, templates, bindings);
      updateWorking({ runningCheck: true });
      try {
        const evaluated = await footprintCheckApi.fcEvaluate(input);
        if (
          !snapshotRef.current ||
          snapshotRef.current.snapshotId !== evaluated.snapshotId
        ) {
          toast.info(translate("toasts.runDiscarded"));
          return;
        }
        setReport(evaluated);
        setReportSignature(signature);
        toast.success(
          translate("toasts.runComplete", { groups: evaluated.boundGroupCount })
        );
      } catch (error) {
        const localized = toFcError(error, translateRef.current, "FC_EVAL_INPUT_INVALID");
        if (localized.code === "FC_SNAPSHOT_NOT_FOUND") {
          setReport(null);
          setReportSignature(null);
        }
        toast.error(translate("toasts.runFailed"), { description: localized.text });
      } finally {
        updateWorking({ runningCheck: false });
      }
    })();
  };

  const exportReport = (format: FcReportFormat) => {
    void (async () => {
      if (readingRef.current) {
        toast.error(translateRef.current("toasts.exportWhileReading"));
        return;
      }
      if (!report) {
        toast.error(translateRef.current("report.exportNeedsReport"));
        return;
      }
      if (reportStaleRef.current) {
        toast.error(translateRef.current("report.exportStale"));
        return;
      }
      if (workingRef.current.reportExporting) return;
      updateWorking({ reportExporting: format });
      try {
        const stamp = formatFileStamp(report.evaluatedAt);
        const stem = sanitizeFileStem(
          report.designName || report.designPath || "footprint-check",
          "footprint-check"
        );
        const defaultFileName =
          format === "json"
            ? `${stem}-footprint-check-${stamp}.json`
            : `${stem}-footprint-check-${stamp}.md`;
        const filterName =
          format === "json"
            ? translateRef.current("report.exportFilterJson")
            : translateRef.current("report.exportFilterMarkdown");
        const result = await exportFcReportFile({
          format,
          locale: langRef.current === "zh" ? "zh-CN" : "en-US",
          report,
          defaultFileName,
          filterName
        });
        if (!result.saved) return;
        const savedPath = result.path ?? defaultFileName;
        const description =
          result.bytesWritten > 0
            ? translateRef.current("toasts.reportExportedWithBytes", {
                path: savedPath,
                bytes: formatBytes(result.bytesWritten)
              })
            : savedPath;
        toast.success(translateRef.current("toasts.reportExported"), {
          description
        });
      } catch (error) {
        const localized = toFcError(
          error,
          translateRef.current,
          "FC_EXPORT_WRITE_FAILED"
        );
        toast.error(translateRef.current("toasts.reportExportFailed"), {
          description: localized.text
        });
      } finally {
        updateWorking({ reportExporting: null });
      }
    })();
  };

  const bindGroup = (groupKey: string, specId: string | null) => {
    const previousEffective = bindings[groupKey] ?? "";
    const nextEffective = specId ?? "";
    setManualBindings((previous) => {
      const next = { ...previous };
      if (specId === null) next[groupKey] = FC_UNBOUND_SENTINEL;
      else next[groupKey] = specId;
      return next;
    });
    if (previousEffective === nextEffective) return;
    setManualValues((previous) => {
      if (!(groupKey in previous)) return previous;
      const next = { ...previous };
      delete next[groupKey];
      return next;
    });
    setOverrides((previous) => {
      if (!(groupKey in previous)) return previous;
      const next = { ...previous };
      delete next[groupKey];
      return next;
    });
  };

  const candidatesForGroup = (groupKey: string) =>
    resolvedBindings.candidates[groupKey] ?? [];

  const groupResultFor = (groupKey: string) =>
    reportGroupMap.get(groupKey) ?? null;

  const comparisonOverrideFor = (
    groupKey: string,
    comparisonKey: string
  ): FcOverrideInput | undefined => overrides[groupKey]?.[comparisonKey];

  const reportComparisonFor = (
    groupKey: string,
    comparison: { key: string }
  ) =>
    groupResultFor(groupKey)?.comparisons.find(
      (item) => item.key === comparison.key
    );

  const setManualValue = (
    groupKey: string,
    paramKey: string,
    value: number | null
  ) => {
    setManualValues((previous) => {
      const inner = { ...(previous[groupKey] ?? {}) };
      if (value === null) delete inner[paramKey];
      else inner[paramKey] = value;
      const next = { ...previous };
      if (Object.keys(inner).length > 0) next[groupKey] = inner;
      else delete next[groupKey];
      return next;
    });
  };

  const addManualDistance = (groupKey: string, record: FcManualDistance) => {
    setManualDistances((previous) => {
      const list = previous[groupKey] ?? [];
      if (list.length >= FC_MAX_MANUAL_DISTANCES) return previous;
      return { ...previous, [groupKey]: [...list, record] };
    });
  };

  const removeManualDistance = (groupKey: string, id: string) => {
    setManualDistances((previous) => {
      const list = previous[groupKey] ?? [];
      const remaining = list.filter((record) => record.id !== id);
      const next = { ...previous };
      if (remaining.length > 0) next[groupKey] = remaining;
      else delete next[groupKey];
      return next;
    });
  };

  const setOverlayReview = (groupKey: string, review: FcOverlayReview) => {
    setOverlayReviews((previous) => {
      const next = { ...previous };
      if (!review.status && review.note.length === 0) {
        delete next[groupKey];
      } else {
        next[groupKey] = { status: review.status, note: review.note };
      }
      return next;
    });
  };

  const setOverride = (
    groupKey: string,
    comparisonKey: string,
    entry: FcOverrideInput | null
  ) => {
    setOverrides((previous) => {
      const next = { ...previous };
      const inner = { ...(previous[groupKey] ?? {}) };
      const reason = entry?.reason.trim() ?? "";
      if (!entry || !entry.status || !reason) {
        delete inner[comparisonKey];
      } else {
        inner[comparisonKey] = { status: entry.status, reason };
      }
      if (Object.keys(inner).length > 0) next[groupKey] = inner;
      else delete next[groupKey];
      return next;
    });
  };

  const getImageElement = (templateId: string, imageId: string) => {
    const pending = pendingImages[imageId];
    if (pending) return pending.image;
    const resource = imageResources[`${templateId}:${imageId}`];
    return resource?.status === "ready" ? resource.image ?? null : null;
  };

  const getImageSrc = (templateId: string, imageId: string) => {
    if (pendingImages[imageId]) return pendingSrcRef.current[imageId] ?? null;
    return imageResources[`${templateId}:${imageId}`]?.src ?? null;
  };

  const isPendingImage = (imageId: string) => Boolean(pendingImages[imageId]);
  const isImageLoading = (templateId: string, imageId: string) =>
    imageResources[`${templateId}:${imageId}`]?.status === "loading";
  const isImageError = (templateId: string, imageId: string) =>
    imageResources[`${templateId}:${imageId}`]?.status === "error";

  const headerStatus = !bridgeAvailable
    ? "unavailable"
    : reading
      ? "reading"
      : readError
        ? "error"
        : snapshot
          ? "ready"
          : "idle";
  const headerBadgeLabel =
    headerStatus === "unavailable"
      ? translate("header.statusUnavailable")
      : headerStatus === "reading"
        ? translate("header.statusReading")
        : headerStatus === "error"
          ? translate("header.statusError")
          : headerStatus === "ready"
            ? translate("header.statusReady")
            : translate("header.statusIdle");
  const headerBadgeVariant =
    headerStatus === "error"
      ? "destructive"
      : headerStatus === "ready"
        ? "outline"
        : "secondary";

  const headerSummary = (() => {
    if (!bridgeAvailable) return translate("header.summaryUnavailable");
    if (reading) {
      if (progress && progress.total > 0) {
        return translate("header.summaryReadingProgress", {
          current: progress.current,
          total: progress.total
        });
      }
      return translate("header.summaryReading");
    }
    if (readError) return readError.text;
    if (snapshot) {
      const base = translate("header.summarySnapshot", {
        design: snapshot.designName || "—",
        units: snapshot.units || "—",
        accuracy: snapshot.accuracy || "—",
        time: formatTimestamp(snapshot.capturedAt, lang),
        groups: snapshot.uniqueGroupCount,
        components: snapshot.componentCount
      });
      return snapshot.designModified
        ? `${base} · ${translate("report.modifiedYes")}`
        : base;
    }
    return translate("header.summaryIdle");
  })();

  const workspace: FootprintCheckWorkspace = {
    t: translate,
    lang,
    isWide,
    topTab,
    setTopTab,
    narrowTemplateTab,
    setNarrowTemplateTab,
    canvasUnit,
    setCanvasUnit,
    bridgeAvailable,
    snapshot,
    reading,
    cancelling,
    progress,
    readError,
    readBoard,
    cancelRead,
    templates,
    libraryLoading,
    libraryError,
    refreshTemplates,
    templateCache,
    templateLoadErrors,
    ensureTemplateLoaded,
    draft,
    draftDirty,
    paramModes,
    validation,
    pendingImages,
    editorActiveImageId,
    setEditorActiveImageId,
    matchedGroupForDraft,
    working,
    updateDraft,
    setParamMode,
    addParameter,
    removeParameter,
    updateParameter,
    updatePinRoleOverrides,
    changeTemplateUnit,
    backfillParameter,
    backfillPinCount,
    backfillMountType,
    newTemplate,
    requestOpenTemplate,
    saveTemplate: () => {
      void saveTemplateNow();
    },
    duplicateTemplate: () => {
      void duplicateTemplateNow();
    },
    exportTemplate: (includeImages) => {
      void exportTemplateNow(includeImages);
    },
    importTemplateFile,
    requestDeleteTemplate,
    addImages,
    removeImage,
    getImageElement,
    getImageSrc,
    isPendingImage,
    isImageLoading,
    isImageError,
    bindings,
    ambiguousMatches,
    candidatesForGroup,
    bindGroup,
    manualValues,
    setManualValue,
    manualDistances,
    addManualDistance,
    removeManualDistance,
    overlayReviews,
    setOverlayReview,
    overrides,
    setOverride,
    report,
    reportStale,
    runCheck,
    currentBoundCount,
    currentUnboundCount,
    groupResultFor,
    comparisonOverrideFor,
    reportComparisonFor,
    createTemplateForGroup,
    editTemplateFromCheck,
    exportReport
  };

  const handleTopTabChange = (value: string) => {
    if (value === "check" || value === "templates" || value === "report") {
      setTopTab(value);
    }
  };

  return (
    <FootprintCheckWorkspaceProvider value={workspace}>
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
                {translate("header.title")}
              </h2>
              <Badge variant={headerBadgeVariant}>{headerBadgeLabel}</Badge>
            </div>
            <p
              className="truncate text-[11px] text-muted-foreground"
              title={headerSummary}
            >
              {headerSummary}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-1.5">
            {reading ? (
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={cancelling}
                onClick={cancelRead}
              >
                <IconPlaceholder
                  lucide="X"
                  hugeicons="Cancel01Icon"
                  remixicon="RiCloseLine"
                />
                {cancelling ? translate("board.cancelling") : translate("board.cancel")}
              </Button>
            ) : null}
            <Button
              type="button"
              size="sm"
              variant="outline"
              disabled={!bridgeAvailable || reading}
              onClick={readBoard}
            >
              <IconPlaceholder
                lucide="RefreshCw"
                hugeicons="RefreshIcon"
                remixicon="RiRefreshLine"
              />
              {translate("header.refreshBoard")}
            </Button>
          </div>
        </div>

        <Tabs
          value={topTab}
          onValueChange={handleTopTabChange}
          className="flex min-h-0 flex-1 flex-col"
        >
          <TabsList className="grid w-full shrink-0 grid-cols-3">
            <TabsTrigger value="check">{translate("tabs.check")}</TabsTrigger>
            <TabsTrigger value="templates">{translate("tabs.templates")}</TabsTrigger>
            <TabsTrigger value="report">{translate("tabs.report")}</TabsTrigger>
          </TabsList>
          <TabsContent
            value="check"
            forceMount
            className="mt-2.5 min-h-0 flex-1 flex-col data-[state=inactive]:hidden data-[state=active]:flex"
          >
            <FootprintCheckCheckPanel />
          </TabsContent>
          <TabsContent
            value="templates"
            forceMount
            className="mt-2.5 min-h-0 flex-1 flex-col data-[state=inactive]:hidden data-[state=active]:flex"
          >
            <FootprintCheckTemplatesPanel />
          </TabsContent>
          <TabsContent
            value="report"
            forceMount
            className="mt-2.5 min-h-0 flex-1 flex-col data-[state=inactive]:hidden data-[state=active]:flex"
          >
            <FootprintCheckReportPanel />
          </TabsContent>
        </Tabs>

        <AlertDialog
          open={pendingDraftAction !== null}
          onOpenChange={(open) => {
            if (!open) setPendingDraftAction(null);
          }}
        >
          <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
            <AlertDialogHeader>
              <AlertDialogTitle>{translate("confirm.discardTitle")}</AlertDialogTitle>
              <AlertDialogDescription>
                {translate("confirm.discardDescription")}
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>{translate("confirm.cancel")}</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                onClick={() => {
                  const run = pendingDraftAction;
                  setPendingDraftAction(null);
                  run?.();
                }}
              >
                {translate("confirm.discardAction")}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>

        <AlertDialog
          open={deleteDialogOpen}
          onOpenChange={(open) => {
            if (!open) setDeleteDialogOpen(false);
          }}
        >
          <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
            <AlertDialogHeader>
              <AlertDialogTitle>{translate("confirm.deleteTitle")}</AlertDialogTitle>
              <AlertDialogDescription>
                {translate("confirm.deleteDescription", {
                  name: deleteTarget?.name ?? "-"
                })}
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel>{translate("confirm.cancel")}</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                disabled={working.deletingTemplate}
                onClick={() => {
                  void confirmDeleteTemplate();
                }}
              >
                {translate("confirm.deleteAction")}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      </div>
    </FootprintCheckWorkspaceProvider>
  );
}
