import { useCallback, useEffect, useMemo, useRef, useState, type DragEvent } from "react";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Slider } from "@/components/ui/slider";
import { Switch } from "@/components/ui/switch";
import { SHADCN_ITEM_RADIUS } from "@/features/boomflow/constants";
import type { Point2 } from "@/features/boomflow/views/footprint-hub/geometry";
import type { FcOverlayState, FcReferenceImage } from "@/features/boomflow/types";
import { cn } from "@/lib/utils";
import { toast } from "sonner";

import type { CalibrationState } from "../footprint-hub/footprint-canvas";
import { FcNumberInput } from "./footprint-check-common";
import { useFootprintCheckWorkspace } from "./footprint-check-context";
import {
  FC_DEFAULT_OPACITY,
  FC_MAX_IMAGES,
  FC_MIL_PER_MM,
  buildSyntheticFootprint,
  canvasOverlayToStored,
  createEmptySyntheticGroup,
  defaultOverlayBaseMmPerPx,
  footprintSpanMm,
  overlayBaseMmPerPx,
  overlayCalibrationPixelPoints,
  referenceImageDisplayName,
  storedToCanvasOverlay
} from "./footprint-check-model";
import { FootprintViewer } from "./footprint-check-viewer";

import type { OverlayState } from "../footprint-hub/footprint-canvas";

function normalizeRotation(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return ((value + 180) % 360 + 360) % 360 - 180;
}

function clampEffectiveMmPerPx(value: number): number {
  if (!Number.isFinite(value) || value <= 0) return 0.01;
  return Math.max(1e-6, Math.min(1e6, value));
}

function cloneOverlayState(state: FcOverlayState): FcOverlayState {
  return {
    ...state,
    calibration: {
      imagePoints: state.calibration.imagePoints.map(([x, y]) => [x, y]),
      footprintPoints: state.calibration.footprintPoints.map(([x, y]) => [x, y])
    }
  };
}

export function OverlayEditorSection() {
  const ws = useFootprintCheckWorkspace();
  const {
    t,
    draft,
    editorActiveImageId,
    setEditorActiveImageId,
    matchedGroupForDraft,
    updateDraft,
    addImages,
    removeImage,
    getImageElement,
    getImageSrc,
    isPendingImage,
    isImageLoading,
    isImageError,
    canvasUnit,
    setCanvasUnit
  } = ws;

  const footprint = useMemo(
    () =>
      buildSyntheticFootprint(
        matchedGroupForDraft ?? createEmptySyntheticGroup(draft.footprintName)
      ),
    [matchedGroupForDraft, draft.footprintName]
  );

  const activeRef =
    draft.referenceImages.find((ref) => ref.id === editorActiveImageId) ?? null;
  const activeImage = activeRef ? getImageElement(draft.id, activeRef.id) : null;
  const activeLoading = activeRef ? isImageLoading(draft.id, activeRef.id) : false;
  const activeError = activeRef ? isImageError(draft.id, activeRef.id) : false;

  const [overlay, setOverlay] = useState<OverlayState | null>(null);
  const overlayRef = useRef<OverlayState | null>(null);
  const storedRef = useRef<FcOverlayState | null>(null);
  const baseRef = useRef(0.01);
  const [calibration, setCalibration] = useState<CalibrationState>({
    stage: "idle",
    imgPts: [],
    fpPts: []
  });
  const [calibDistance, setCalibDistance] = useState<number | null>(null);
  const [moveOverlayActive, setMoveOverlayActive] = useState(true);
  const [dropActive, setDropActive] = useState(false);

  const draftRef = useRef(draft);
  draftRef.current = draft;
  const footprintRef = useRef(footprint);
  footprintRef.current = footprint;
  const activeIdRef = useRef<string | null>(editorActiveImageId);
  activeIdRef.current = editorActiveImageId;
  const updateDraftRef = useRef(updateDraft);
  updateDraftRef.current = updateDraft;

  const addInputRef = useRef<HTMLInputElement | null>(null);
  const replaceInputRef = useRef<HTMLInputElement | null>(null);
  const replaceTargetRef = useRef<string | null>(null);

  useEffect(() => {
    const tpl = draftRef.current;
    const ref = tpl.referenceImages.find((item) => item.id === editorActiveImageId) ?? null;
    if (!ref || !activeImage) {
      overlayRef.current = null;
      storedRef.current = null;
      setOverlay(null);
      setCalibration({ stage: "idle", imgPts: [], fpPts: [] });
      setCalibDistance(null);
      return;
    }
    const imageWidth =
      activeImage.naturalWidth || activeImage.width || ref.width || 1;
    const imageHeight =
      activeImage.naturalHeight || activeImage.height || ref.height || 1;
    const fallbackBase = defaultOverlayBaseMmPerPx(
      imageWidth,
      imageHeight,
      footprintSpanMm(footprintRef.current)
    );
    baseRef.current = overlayBaseMmPerPx(ref.overlayState, fallbackBase);
    const storedCopy = cloneOverlayState(ref.overlayState);
    storedRef.current = storedCopy;
    const nextOverlay = storedToCanvasOverlay(
      storedCopy,
      activeImage,
      referenceImageDisplayName(ref),
      fallbackBase
    );
    overlayRef.current = nextOverlay;
    setOverlay(nextOverlay);
    setCalibration({ stage: "idle", imgPts: [], fpPts: [] });
    setCalibDistance(null);
  }, [editorActiveImageId, activeImage, draft.id]);

  const commitOverlay = useCallback(
    (
      next: OverlayState,
      options?: { patch?: Partial<FcOverlayState>; base?: number }
    ) => {
      overlayRef.current = next;
      setOverlay(next);
      const imageId = activeIdRef.current;
      const previousStored = storedRef.current;
      if (!imageId || !previousStored) return;
      if (options?.base !== undefined) baseRef.current = options.base;
      let nextStored = canvasOverlayToStored(
        next,
        previousStored,
        baseRef.current
      );
      if (options?.patch) nextStored = { ...nextStored, ...options.patch };
      storedRef.current = nextStored;
      updateDraftRef.current((prev) => ({
        ...prev,
        referenceImages: prev.referenceImages.map((item) =>
          item.id === imageId ? { ...item, overlayState: nextStored } : item
        )
      }));
    },
    []
  );

  const handleOverlayChange = useCallback(
    (updater: (prev: OverlayState | null) => OverlayState | null) => {
      const previous = overlayRef.current;
      const next = updater(previous);
      if (!next) return;
      commitOverlay(next);
    },
    [commitOverlay]
  );

  const patchOverlay = useCallback(
    (patch: Partial<OverlayState>, storedPatch?: Partial<FcOverlayState>) => {
      const previous = overlayRef.current;
      if (!previous) return;
      commitOverlay(
        { ...previous, ...patch },
        storedPatch ? { patch: storedPatch } : undefined
      );
    },
    [commitOverlay]
  );

  const handleResetOverlay = useCallback(() => {
    const previous = overlayRef.current;
    if (!previous) return;
    const width = previous.image.naturalWidth || previous.image.width || 1;
    const height = previous.image.naturalHeight || previous.image.height || 1;
    const newBase = defaultOverlayBaseMmPerPx(
      width,
      height,
      footprintSpanMm(footprintRef.current)
    );
    const next: OverlayState = {
      ...previous,
      centerX: 0,
      centerY: 0,
      mmPerPx: newBase,
      rotDeg: 0,
      flipH: false,
      flipV: false,
      opacity: FC_DEFAULT_OPACITY,
      onTop: false
    };
    commitOverlay(next, {
      base: newBase,
      patch: { calibration: { imagePoints: [], footprintPoints: [] } }
    });
    setCalibration({ stage: "idle", imgPts: [], fpPts: [] });
    toast.success(t("overlay.resetToast"));
  }, [commitOverlay, t]);

  const handleClearCalibration = useCallback(() => {
    const previous = overlayRef.current;
    if (!previous) return;
    commitOverlay(previous, {
      patch: { calibration: { imagePoints: [], footprintPoints: [] } }
    });
    setCalibration({ stage: "idle", imgPts: [], fpPts: [] });
    toast.success(t("overlay.clearCalibrationToast"));
  }, [commitOverlay, t]);

  const handleCompletePinCalibration = useCallback(
    (imgPts: [Point2, Point2], fpPts: [Point2, Point2]) => {
      const previous = overlayRef.current;
      if (!previous) return;
      const mapPoint = ([lx, ly]: Point2): Point2 => [
        previous.flipH ? -lx : lx,
        previous.flipV ? -ly : ly
      ];
      const p0 = mapPoint(imgPts[0]);
      const p1 = mapPoint(imgPts[1]);
      const dxi = p1[0] - p0[0];
      const dyi = p1[1] - p0[1];
      const ilen = Math.hypot(dxi, dyi);
      const dxf = fpPts[1][0] - fpPts[0][0];
      const dyf = fpPts[1][1] - fpPts[0][1];
      const wlen = Math.hypot(dxf, dyf);
      if (ilen < 2 || wlen < 0.01) {
        toast.error(t("overlay.pointsTooClose"));
        return;
      }
      const mmPerPx = wlen / ilen;
      const rotRad = Math.atan2(dyf, dxf) - Math.atan2(dyi, dxi);
      const cos = Math.cos(rotRad);
      const sin = Math.sin(rotRad);
      const centerX = fpPts[0][0] - mmPerPx * (p0[0] * cos - p0[1] * sin);
      const centerY = fpPts[0][1] - mmPerPx * (p0[0] * sin + p0[1] * cos);
      const rotDeg = normalizeRotation((rotRad * 180) / Math.PI);
      const calibPoints = overlayCalibrationPixelPoints(imgPts, previous.image);
      const fpPoints: [number, number][] = [
        [fpPts[0][0], fpPts[0][1]],
        [fpPts[1][0], fpPts[1][1]]
      ];
      const next: OverlayState = {
        ...previous,
        mmPerPx,
        rotDeg,
        centerX,
        centerY
      };
      commitOverlay(next, {
        base: mmPerPx,
        patch: {
          calibration: {
            imagePoints: calibPoints,
            footprintPoints: fpPoints
          }
        }
      });
      setCalibration({ stage: "idle", imgPts: [], fpPts: [] });
      setCalibDistance(null);
      toast.success(
        t("overlay.calibratedToast", {
          pxPerMm: (1 / mmPerPx).toFixed(1),
          rot: rotDeg.toFixed(2)
        })
      );
    },
    [commitOverlay, t]
  );

  const applyDistanceCalibration = useCallback(() => {
    const previous = overlayRef.current;
    if (!previous) return;
    if (calibration.imgPts.length !== 2) return;
    if (calibDistance === null || !Number.isFinite(calibDistance) || calibDistance <= 0) {
      toast.error(t("overlay.invalidDistance"));
      return;
    }
    const distMm =
      canvasUnit === "mil" ? calibDistance / FC_MIL_PER_MM : calibDistance;
    const [p0, p1] = calibration.imgPts;
    const ilen = Math.hypot(p1[0] - p0[0], p1[1] - p0[1]);
    if (ilen < 2 || distMm < 0.0001) {
      toast.error(t("overlay.pointsTooClose"));
      return;
    }
    const mmPerPx = distMm / ilen;
    const calibPoints = overlayCalibrationPixelPoints(calibration.imgPts, previous.image);
    const next: OverlayState = { ...previous, mmPerPx };
    commitOverlay(next, {
      base: mmPerPx,
      patch: {
        calibration: { imagePoints: calibPoints, footprintPoints: [] }
      }
    });
    setCalibration({ stage: "idle", imgPts: [], fpPts: [] });
    setCalibDistance(null);
    toast.success(
      t("overlay.distanceCalibratedToast", {
        pxPerMm: (1 / mmPerPx).toFixed(1)
      })
    );
  }, [calibDistance, calibration.imgPts, canvasUnit, commitOverlay, t]);

  const togglePinCalibration = useCallback(() => {
    if (!overlayRef.current) return;
    if (calibration.stage === "idle") {
      setCalibration({ stage: "img1", imgPts: [], fpPts: [] });
      setCalibDistance(null);
    } else {
      setCalibration({ stage: "idle", imgPts: [], fpPts: [] });
    }
  }, [calibration.stage]);

  const handleThumbDragOver = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
  };

  const handleThumbDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault();
    setDropActive(false);
    const files = event.dataTransfer?.files;
    if (files && files.length > 0) addImages(Array.from(files));
  };

  const patchRotation = (value: number) =>
    patchOverlay({ rotDeg: normalizeRotation(value) });

  const scaleInputValue =
    overlay && Number.isFinite(overlay.mmPerPx) && overlay.mmPerPx > 0
      ? Number((1 / overlay.mmPerPx).toPrecision(6))
      : null;

  const canAddMore = draft.referenceImages.length < FC_MAX_IMAGES;
  const pendingNotice = draft.referenceImages.some((ref) =>
    isPendingImage(ref.id)
  );
  const canPinCalibrate = Boolean(
    matchedGroupForDraft && matchedGroupForDraft.pins.length > 0
  );
  const storedCalibration = activeRef?.overlayState.calibration;
  const hasStoredCalibration = Boolean(
    storedCalibration &&
      (storedCalibration.imagePoints.length > 0 ||
        storedCalibration.footprintPoints.length > 0)
  );

  const calibrationStageKey =
    calibration.stage === "img1"
      ? "overlay.calibImg1"
      : calibration.stage === "img2"
        ? "overlay.calibImg2"
        : calibration.stage === "fp1"
          ? "overlay.calibFp1"
          : calibration.stage === "fp2"
            ? "overlay.calibFp2"
            : "";

  const renderThumbnail = (ref: FcReferenceImage) => {
    const src = getImageSrc(draft.id, ref.id);
    const pending = isPendingImage(ref.id);
    const loading = isImageLoading(draft.id, ref.id);
    const error = isImageError(draft.id, ref.id);
    const selected = ref.id === editorActiveImageId;
    const displayName = referenceImageDisplayName(ref);
    return (
      <div
        key={ref.id}
        className={cn(
          "flex w-[150px] flex-col gap-1 border p-1.5",
          SHADCN_ITEM_RADIUS,
          selected ? "border-primary bg-muted/60" : "border-border bg-card"
        )}
      >
        <button
          type="button"
          className="block w-full cursor-pointer text-left"
          aria-label={t("overlay.selectImage", { name: displayName })}
          aria-pressed={selected}
          onClick={() => setEditorActiveImageId(ref.id)}
        >
          <span className="flex h-20 w-full items-center justify-center overflow-hidden rounded bg-muted/40">
            {src ? (
              <img
                src={src}
                alt={ref.fileName}
                className="h-full w-full object-contain"
                draggable={false}
              />
            ) : loading ? (
              <IconPlaceholder
                lucide="Loader2"
                hugeicons="Loading03Icon"
                remixicon="RiLoader4Line"
                className="size-4 animate-spin text-muted-foreground"
              />
            ) : (
              <span className="px-1 text-center text-[10px] text-muted-foreground">
                {error ? t("overlay.thumbError") : "—"}
              </span>
            )}
          </span>
        </button>
        <div className="min-w-0">
          <p className="truncate text-[11px] font-medium" title={ref.fileName}>
            {displayName}
          </p>
          <p className="text-[10px] text-muted-foreground">
            {ref.width}×{ref.height} · {Math.max(1, Math.round(ref.sizeBytes / 1024))} KB
          </p>
          <div className="mt-0.5 flex flex-wrap items-center gap-1">
            {pending ? (
              <Badge variant="secondary" className="text-[10px]">
                {t("overlay.pendingBadge")}
              </Badge>
            ) : null}
            {selected ? (
              <Badge variant="outline" className="text-[10px]">
                {t("overlay.activeBadge")}
              </Badge>
            ) : null}
          </div>
        </div>
        <div className="flex items-center gap-1">
          <Button
            type="button"
            size="sm"
            variant="outline"
            className="flex-1"
            title={t("overlay.replaceHint")}
            onClick={() => {
              replaceTargetRef.current = ref.id;
              replaceInputRef.current?.click();
            }}
          >
            <IconPlaceholder
              lucide="RotateCw"
              hugeicons="RotateRight01Icon"
              remixicon="RiClockwiseLine"
            />
            {t("overlay.replace")}
          </Button>
          <Button
            type="button"
            size="icon-sm"
            variant="outline"
            title={t("overlay.remove")}
            aria-label={t("overlay.remove")}
            onClick={() => removeImage(ref.id)}
          >
            <IconPlaceholder
              lucide="Trash2"
              hugeicons="Delete02Icon"
              remixicon="RiDeleteBinLine"
            />
          </Button>
        </div>
      </div>
    );
  };

  return (
    <div className="flex flex-col gap-3">
      <input
        ref={addInputRef}
        type="file"
        accept="image/png,image/jpeg,image/webp,image/bmp"
        multiple
        className="hidden"
        onChange={(event) => {
          const files = event.target.files ? Array.from(event.target.files) : [];
          event.target.value = "";
          if (files.length > 0) addImages(files);
        }}
      />
      <input
        ref={replaceInputRef}
        type="file"
        accept="image/png,image/jpeg,image/webp,image/bmp"
        className="hidden"
        onChange={(event) => {
          const files = event.target.files ? Array.from(event.target.files) : [];
          event.target.value = "";
          const target = replaceTargetRef.current;
          replaceTargetRef.current = null;
          if (files.length > 0 && target) addImages([files[0]], target);
        }}
      />

      <div className="flex flex-col gap-2.5">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div className="min-w-0">
            <h3 className="text-sm font-medium">{t("overlay.title")}</h3>
            <p className="text-[11px] text-muted-foreground">
              {t("overlay.description")}
            </p>
          </div>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={!canAddMore}
            title={canAddMore ? t("overlay.addHint") : t("overlay.limitHint", { max: FC_MAX_IMAGES })}
            onClick={() => addInputRef.current?.click()}
          >
            <IconPlaceholder
              lucide="Upload"
              hugeicons="Upload01Icon"
              remixicon="RiUploadLine"
            />
            {t("overlay.add")}
          </Button>
        </div>

        <p className="text-[11px] text-muted-foreground">{t("overlay.limitHint", { max: FC_MAX_IMAGES })}</p>

        {draft.referenceImages.length === 0 ? (
          <div
            onDragOver={handleThumbDragOver}
            onDragEnter={(event) => {
              event.preventDefault();
              setDropActive(true);
            }}
            onDragLeave={(event) => {
              if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
              setDropActive(false);
            }}
            onDrop={handleThumbDrop}
            className={cn(
              "flex flex-col items-center justify-center gap-2 border border-dashed p-5 text-center",
              SHADCN_ITEM_RADIUS,
              dropActive ? "border-primary bg-muted/50" : "border-border/80 bg-muted/20"
            )}
          >
            <IconPlaceholder
              lucide="Upload"
              hugeicons="Upload01Icon"
              remixicon="RiUploadLine"
              className="size-5 text-muted-foreground"
            />
            <div className="space-y-1">
              <p className="text-sm font-medium">{t("overlay.emptyTitle")}</p>
              <p className="text-xs text-muted-foreground">{t("overlay.emptyDescription")}</p>
            </div>
            <Button
              type="button"
              size="sm"
              variant="outline"
              onClick={() => addInputRef.current?.click()}
            >
              {t("overlay.chooseFiles")}
            </Button>
          </div>
        ) : (
          <div
            onDragOver={handleThumbDragOver}
            onDragEnter={(event) => {
              event.preventDefault();
              setDropActive(true);
            }}
            onDragLeave={(event) => {
              if (event.currentTarget.contains(event.relatedTarget as Node | null)) return;
              setDropActive(false);
            }}
            onDrop={handleThumbDrop}
            className={cn(
              "flex flex-col gap-2 border border-dashed p-2",
              SHADCN_ITEM_RADIUS,
              dropActive ? "border-primary bg-muted/50" : "border-border/70 bg-muted/10"
            )}
          >
            <div className="flex flex-wrap gap-2">
              {draft.referenceImages.map(renderThumbnail)}
            </div>
            <p className="text-[11px] text-muted-foreground">{t("overlay.dropHint")}</p>
          </div>
        )}

        {pendingNotice ? (
          <Alert>
            <AlertTitle>{t("overlay.pendingNoticeTitle")}</AlertTitle>
            <AlertDescription>{t("overlay.pendingNoticeDescription")}</AlertDescription>
          </Alert>
        ) : null}
      </div>

      <div className="flex flex-col gap-2.5">
        <div className="flex flex-wrap items-baseline justify-between gap-2">
          <div className="min-w-0">
            <h3 className="text-sm font-medium">{t("overlay.canvasTitle")}</h3>
            <p className="text-[11px] text-muted-foreground">
              {matchedGroupForDraft
                ? t("overlay.matchedHint", {
                    footprint: matchedGroupForDraft.footprintName,
                    refs: matchedGroupForDraft.refdes.slice(0, 4).join(", "),
                    count: matchedGroupForDraft.refdes.length
                  })
                : t("overlay.noMatchHint")}
            </p>
          </div>
        </div>

        {matchedGroupForDraft ? null : (
          <Alert>
            <AlertTitle>{t("overlay.noMatchTitle")}</AlertTitle>
            <AlertDescription>{t("overlay.noMatchDescription")}</AlertDescription>
          </Alert>
        )}

        {calibration.stage !== "idle" ? (
          <Alert>
            <AlertTitle>{t("overlay.calibrationPromptTitle")}</AlertTitle>
            <AlertDescription>{t(calibrationStageKey)}</AlertDescription>
          </Alert>
        ) : null}

        <FootprintViewer
          footprint={footprint}
          unit={canvasUnit}
          onUnitChange={setCanvasUnit}
          overlay={overlay}
          moveOverlayActive={moveOverlayActive}
          onOverlayChange={handleOverlayChange}
          onDropOverlayFile={(file) => addImages([file])}
          calibration={calibration}
          onCalibrationChange={setCalibration}
          onCompletePinCalibration={handleCompletePinCalibration}
          selectedPinIdx={null}
          onSelectPin={() => {}}
          title={activeRef ? referenceImageDisplayName(activeRef) : matchedGroupForDraft?.footprintName}
        />

        {activeRef && !overlay ? (
          <div
            className={cn(
              "flex items-center gap-2 border border-border bg-muted/20 p-3 text-xs text-muted-foreground",
              SHADCN_ITEM_RADIUS
            )}
          >
            {activeLoading ? (
              <>
                <IconPlaceholder
                  lucide="Loader2"
                  hugeicons="Loading03Icon"
                  remixicon="RiLoader4Line"
                  className="size-3.5 animate-spin"
                />
                {t("overlay.loadingImage")}
              </>
            ) : activeError ? (
              t("overlay.loadImageError")
            ) : (
              t("overlay.selectHint")
            )}
          </div>
        ) : null}

        {!activeRef ? (
          <div
            className={cn(
              "border border-border bg-muted/20 p-3 text-xs text-muted-foreground",
              SHADCN_ITEM_RADIUS
            )}
          >
            {t("overlay.selectHint")}
          </div>
        ) : null}

        {activeRef && overlay ? (
          <div
            className={cn(
              "flex flex-col gap-3 border border-border/70 bg-muted/20 p-3",
              SHADCN_ITEM_RADIUS
            )}
          >
            <div className="grid gap-2 sm:grid-cols-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs text-muted-foreground">{t("overlay.moveDrag")}</span>
                <Switch
                  checked={moveOverlayActive}
                  onCheckedChange={setMoveOverlayActive}
                  aria-label={t("overlay.moveDrag")}
                />
              </div>
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs text-muted-foreground">{t("overlay.onTop")}</span>
                <Switch
                  checked={overlay.onTop}
                  onCheckedChange={(checked) => patchOverlay({ onTop: checked })}
                  aria-label={t("overlay.onTop")}
                />
              </div>
            </div>

            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-medium">{t("overlay.opacity")}</span>
                <span className="font-mono text-[11px] text-muted-foreground">
                  {Math.round(overlay.opacity * 100)}%
                </span>
              </div>
              <Slider
                min={5}
                max={100}
                step={1}
                value={[Math.round(overlay.opacity * 100)]}
                onValueChange={([value]) => {
                  if (typeof value === "number") {
                    patchOverlay({ opacity: Math.max(0.05, Math.min(1, value / 100)) });
                  }
                }}
                aria-label={t("overlay.opacity")}
              />
            </div>

            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-medium">{t("overlay.rotation")}</span>
                <span className="font-mono text-[11px] text-muted-foreground">
                  {overlay.rotDeg.toFixed(1)}°
                </span>
              </div>
              <div className="grid grid-cols-4 gap-1.5">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => patchRotation(overlay.rotDeg - 90)}
                >
                  −90°
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => patchRotation(overlay.rotDeg + 90)}
                >
                  +90°
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => patchRotation(Math.round(overlay.rotDeg))}
                >
                  {t("overlay.roundAngle")}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => patchRotation(0)}
                >
                  {t("overlay.zeroAngle")}
                </Button>
              </div>
              <Slider
                min={-180}
                max={180}
                step={0.5}
                value={[Math.max(-180, Math.min(180, overlay.rotDeg))]}
                onValueChange={([value]) => {
                  if (typeof value === "number") patchRotation(value);
                }}
                aria-label={t("overlay.rotation")}
              />
            </div>

            <div className="grid grid-cols-2 gap-1.5">
              <Button
                type="button"
                size="sm"
                variant={overlay.flipH ? "default" : "outline"}
                onClick={() => patchOverlay({ flipH: !overlay.flipH })}
              >
                {t("overlay.flipH")}
              </Button>
              <Button
                type="button"
                size="sm"
                variant={overlay.flipV ? "default" : "outline"}
                onClick={() => patchOverlay({ flipV: !overlay.flipV })}
              >
                {t("overlay.flipV")}
              </Button>
            </div>

            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between gap-2">
                <span className="text-xs font-medium">{t("overlay.scaleLabel")}</span>
                <span className="font-mono text-[11px] text-muted-foreground">px/mm</span>
              </div>
              <div className="grid grid-cols-2 gap-1.5">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() =>
                    patchOverlay({
                      mmPerPx: clampEffectiveMmPerPx(overlay.mmPerPx * 0.95)
                    })
                  }
                >
                  <IconPlaceholder
                    lucide="Minus"
                    hugeicons="MinusSignIcon"
                    remixicon="RiSubtractLine"
                  />
                  {t("overlay.shrinkImage")}
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() =>
                    patchOverlay({
                      mmPerPx: clampEffectiveMmPerPx(overlay.mmPerPx * 1.05)
                    })
                  }
                >
                  <IconPlaceholder
                    lucide="Plus"
                    hugeicons="PlusSignIcon"
                    remixicon="RiAddLine"
                  />
                  {t("overlay.enlargeImage")}
                </Button>
              </div>
              <FcNumberInput
                value={scaleInputValue}
                ariaLabel={t("overlay.scaleLabel")}
                onChange={(value) => {
                  if (value !== null && Number.isFinite(value) && value > 0) {
                    patchOverlay({
                      mmPerPx: clampEffectiveMmPerPx(1 / value)
                    });
                  }
                }}
              />
              <p className="text-[11px] text-muted-foreground">{t("overlay.scaleHint")}</p>
            </div>

            <div className="grid grid-cols-2 gap-1.5">
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={handleResetOverlay}
              >
                <IconPlaceholder
                  lucide="Undo2"
                  hugeicons="Undo02Icon"
                  remixicon="RiArrowGoBackLine"
                />
                {t("overlay.reset")}
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                disabled={!hasStoredCalibration}
                onClick={handleClearCalibration}
              >
                {t("overlay.clearCalibration")}
              </Button>
            </div>

            <div className="flex flex-col gap-2 border-t border-border pt-3">
              <div>
                <p className="text-xs font-medium">{t("overlay.calibrationTitle")}</p>
                <p className="text-[11px] text-muted-foreground">
                  {t("overlay.calibrationDescription")}
                </p>
              </div>
              <Button
                type="button"
                size="sm"
                variant={calibration.stage === "idle" ? "secondary" : "outline"}
                disabled={calibration.stage === "idle" && !canPinCalibrate}
                title={
                  canPinCalibrate
                    ? t("overlay.startPinCalibration")
                    : t("overlay.calibrationNeedsBoard")
                }
                onClick={togglePinCalibration}
              >
                <IconPlaceholder
                  lucide="Crosshair"
                  hugeicons="Target01Icon"
                  remixicon="RiFocus3Line"
                />
                {calibration.stage === "idle"
                  ? t("overlay.startPinCalibration")
                  : t("overlay.cancelCalibration")}
              </Button>
              {!canPinCalibrate ? (
                <p className="text-[11px] text-muted-foreground">
                  {t("overlay.calibrationNeedsBoard")}
                </p>
              ) : null}

              {calibration.stage !== "idle" && calibration.imgPts.length === 2 ? (
                <div
                  className={cn(
                    "flex flex-col gap-2 border border-border bg-card p-2.5",
                    SHADCN_ITEM_RADIUS
                  )}
                >
                  <p className="text-xs font-medium">
                    {t("overlay.knownDistanceLabel", { unit: canvasUnit })}
                  </p>
                  <div className="flex items-center gap-1.5">
                    <FcNumberInput
                      value={calibDistance}
                      ariaLabel={t("overlay.knownDistanceLabel", { unit: canvasUnit })}
                      placeholder="1.00"
                      onChange={setCalibDistance}
                    />
                    <Button
                      type="button"
                      size="default"
                      variant="outline"
                      className="shrink-0"
                      onClick={applyDistanceCalibration}
                    >
                      {t("overlay.knownDistanceApply")}
                    </Button>
                  </div>
                  <p className="text-[11px] text-muted-foreground">
                    {t("overlay.knownDistanceHint")}
                  </p>
                </div>
              ) : null}

              {hasStoredCalibration ? (
                <p className="text-[11px] text-muted-foreground">
                  {t("overlay.calibrationSaved", {
                    imagePoints: storedCalibration?.imagePoints.length ?? 0,
                    footprintPoints: storedCalibration?.footprintPoints.length ?? 0
                  })}
                </p>
              ) : null}
            </div>
          </div>
        ) : null}
      </div>
    </div>
  );
}
