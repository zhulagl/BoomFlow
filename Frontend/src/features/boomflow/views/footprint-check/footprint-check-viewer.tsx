import { forwardRef, useImperativeHandle, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import { useTheme } from "@/components/theme-provider";
import { Button } from "@/components/ui/button";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { SHADCN_ITEM_RADIUS } from "@/features/boomflow/constants";
import type {
  CompiledFootprint,
  CompiledPin,
  Point2
} from "@/features/boomflow/views/footprint-hub/geometry";
import { cn } from "@/lib/utils";

import {
  FootprintCanvas,
  type CalibrationState,
  type FootprintCanvasHandle,
  type OverlayState,
  type WorkbenchCanvasMode
} from "../footprint-hub/footprint-canvas";
import { defaultFcLayerVisibility } from "./footprint-check-model";

export interface FootprintViewerHandle {
  fitView: () => void;
  zoomBy: (factor: number) => void;
  focusPoint: (xMm: number, yMm: number, targetSpanMm?: number) => void;
  cancelActiveMeasure: () => boolean;
  highlightRect: (rect: { x0: number; y0: number; x1: number; y1: number } | null) => void;
}

export interface FootprintViewerProps {
  footprint: CompiledFootprint;
  mode?: WorkbenchCanvasMode;
  unit: "mm" | "mil";
  onUnitChange: (unit: "mm" | "mil") => void;
  overlay: OverlayState | null;
  moveOverlayActive: boolean;
  onOverlayChange: (updater: (prev: OverlayState | null) => OverlayState | null) => void;
  onDropOverlayFile: (file: File) => void;
  calibration: CalibrationState;
  onCalibrationChange: (next: CalibrationState) => void;
  onCompletePinCalibration: (
    imgPts: [Point2, Point2],
    fpPts: [Point2, Point2]
  ) => void;
  selectedPinIdx: number | null;
  onSelectPin: (pin: CompiledPin | null) => void;
  title?: string;
  footerExtra?: ReactNode;
}

const NO_DIFF_OPTIONS = {
  showSame: true,
  showOnlyA: true,
  showOnlyB: true,
  showGraphics: true
};

export const FootprintViewer = forwardRef<FootprintViewerHandle, FootprintViewerProps>(
  function FootprintViewer(props, ref) {
    const {
      footprint,
      mode,
      unit,
      onUnitChange,
      overlay,
      moveOverlayActive,
      onOverlayChange,
      onDropOverlayFile,
      calibration,
      onCalibrationChange,
      onCompletePinCalibration,
      selectedPinIdx,
      onSelectPin,
      title
    } = props;
    const { t } = useTranslation("footprint-check");
    const { resolvedTheme } = useTheme();
    const isDark = resolvedTheme
      ? resolvedTheme === "dark"
      : typeof document !== "undefined" &&
        document.documentElement.classList.contains("dark");
    const canvasRef = useRef<FootprintCanvasHandle | null>(null);
    const [measureMode, setMeasureMode] = useState(false);
    const [showPinNum, setShowPinNum] = useState(true);
    const [showGrid, setShowGrid] = useState(true);
    const [flipX, setFlipX] = useState(false);
    const [layerVis, setLayerVis] = useState(defaultFcLayerVisibility);
    const [highlightRectState, setHighlightRectState] = useState<{
      x0: number;
      y0: number;
      x1: number;
      y1: number;
    } | null>(null);

    const toggleLayer = (layer: keyof ReturnType<typeof defaultFcLayerVisibility>) => {
      setLayerVis((previous) => ({ ...previous, [layer]: !previous[layer] }));
    };

    useImperativeHandle(
      ref,
      () => ({
        fitView: () => canvasRef.current?.fitView(),
        zoomBy: (factor: number) => canvasRef.current?.zoomBy(factor),
        focusPoint: (xMm: number, yMm: number, targetSpanMm?: number) =>
          canvasRef.current?.focusPoint(xMm, yMm, targetSpanMm),
        cancelActiveMeasure: () => canvasRef.current?.cancelActiveMeasure() ?? false,
        highlightRect: (rect) => setHighlightRectState(rect)
      }),
      []
    );

    return (
      <div className="flex min-w-0 flex-col gap-1.5">
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="icon-sm"
            variant="outline"
            title={t("viewer.fit")}
            aria-label={t("viewer.fit")}
            onClick={() => canvasRef.current?.fitView()}
          >
            <IconPlaceholder
              lucide="Maximize2"
              hugeicons="Maximize01Icon"
              remixicon="RiFullscreenLine"
            />
          </Button>
          <Button
            type="button"
            size="icon-sm"
            variant="outline"
            title={t("viewer.zoomIn")}
            aria-label={t("viewer.zoomIn")}
            onClick={() => canvasRef.current?.zoomBy(1.2)}
          >
            <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
          </Button>
          <Button
            type="button"
            size="icon-sm"
            variant="outline"
            title={t("viewer.zoomOut")}
            aria-label={t("viewer.zoomOut")}
            onClick={() => canvasRef.current?.zoomBy(1 / 1.2)}
          >
            <IconPlaceholder lucide="Minus" hugeicons="MinusSignIcon" remixicon="RiSubtractLine" />
          </Button>
          <Button
            type="button"
            size="sm"
            variant={measureMode ? "default" : "outline"}
            title={t("viewer.measureHint")}
            onClick={() => setMeasureMode((value) => !value)}
          >
            <IconPlaceholder lucide="Ruler" hugeicons="RulerIcon" remixicon="RiRulerLine" />
            {t("viewer.measure")}
          </Button>
          <div className="flex items-center gap-1">
            <Button
              type="button"
              size="sm"
              variant={unit === "mm" ? "default" : "outline"}
              onClick={() => onUnitChange("mm")}
            >
              mm
            </Button>
            <Button
              type="button"
              size="sm"
              variant={unit === "mil" ? "default" : "outline"}
              onClick={() => onUnitChange("mil")}
            >
              mil
            </Button>
          </div>
          <Button
            type="button"
            size="sm"
            variant={showGrid ? "default" : "outline"}
            onClick={() => setShowGrid((value) => !value)}
          >
            <IconPlaceholder lucide="Grid3x3" hugeicons="GridIcon" remixicon="RiGridLine" />
            {t("viewer.grid")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant={showPinNum ? "default" : "outline"}
            onClick={() => setShowPinNum((value) => !value)}
          >
            <IconPlaceholder lucide="Eye" hugeicons="ViewIcon" remixicon="RiEyeLine" />
            {t("viewer.pinNumbers")}
          </Button>
          <Button
            type="button"
            size="sm"
            variant={flipX ? "default" : "outline"}
            title={t("viewer.flipHint")}
            onClick={() => setFlipX((value) => !value)}
          >
            <IconPlaceholder
              lucide="RotateCcw"
              hugeicons="RefreshIcon"
              remixicon="RiRestartLine"
            />
            {t("viewer.flip")}
          </Button>
          {(
            [
              ["placeBound", "viewer.placeBound"],
              ["assembly", "viewer.assembly"],
              ["silk", "viewer.silkscreen"],
              ["text", "viewer.refdes"]
            ] as const
          ).map(([layer, labelKey]) => (
            <Button
              key={layer}
              type="button"
              size="sm"
              variant={layerVis[layer] ? "default" : "outline"}
              aria-pressed={layerVis[layer]}
              onClick={() => toggleLayer(layer)}
            >
              <IconPlaceholder
                lucide="Layers"
                hugeicons="Layers01Icon"
                remixicon="RiStackLine"
              />
              {t(labelKey)}
            </Button>
          ))}
          {props.footerExtra}
        </div>

        <div
          className={cn(
            "relative h-[clamp(260px,34vh,360px)] w-full overflow-hidden border border-border bg-card",
            SHADCN_ITEM_RADIUS
          )}
        >
          {title ? (
            <div className="pointer-events-none absolute top-2.5 right-2.5 z-10 max-w-[60%] truncate rounded bg-card/85 px-2 py-0.5 font-mono text-[10px] text-muted-foreground">
              {title}
            </div>
          ) : null}
          <FootprintCanvas
            ref={canvasRef}
            mode={mode ?? (overlay ? "overlay" : "inspect")}
            footprint={footprint}
            compareFootprint={null}
            diffResult={null}
            diffOptions={NO_DIFF_OPTIONS}
            loading={false}
            errorText={null}
            unit={unit}
            isDark={isDark}
            flipX={flipX}
            layerVis={layerVis}
            highlightRect={highlightRectState}
            showPinNum={showPinNum}
            showGrid={showGrid}
            showOrigin
            measureMode={measureMode}
            onMeasureModeChange={setMeasureMode}
            selectedPinIdx={selectedPinIdx}
            onSelectPin={onSelectPin}
            onHoverPin={() => {}}
            overlay={overlay}
            moveOverlayActive={moveOverlayActive}
            onOverlayChange={onOverlayChange}
            onDropOverlayFile={onDropOverlayFile}
            calibration={calibration}
            onCalibrationChange={onCalibrationChange}
            onCompletePinCalibration={onCompletePinCalibration}
          />
        </div>
      </div>
    );
  }
);
