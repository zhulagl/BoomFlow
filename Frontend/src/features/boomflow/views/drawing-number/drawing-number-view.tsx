import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState
} from "react";
import { useTranslation } from "react-i18next";
import { useNavigate } from "react-router-dom";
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
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemTitle
} from "@/components/ui/item";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from "@/components/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import {
  SHADCN_ITEM_RADIUS,
  SHADCN_PANEL_RADIUS
} from "@/features/boomflow/constants";
import { useToolAction } from "@/features/boomflow/hooks/use-tool-action";
import { buildToolRoutePath } from "@/features/boomflow/router";
import { useAppStore } from "@/features/boomflow/store";
import type {
  DrawingNumberContext,
  DrawingNumberJustify,
  DrawingNumberPlaceResult,
  DrawingNumberPositionMode,
  DrawingNumberUndoResult
} from "@/features/boomflow/types";
import { resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

const WIDE_BREAKPOINT_PX = 768;
const MAX_DRAWING_TEXT_CHARS = 200;
const MIN_QA_PHOTO_WIDTH_MIL = 4;

function describeError(error: unknown): string {
  const resolved = resolveError(error, "DRAWING_NUMBER_FAILED");
  return resolved.detail.trim() || resolved.message.trim();
}

function parseFinite(raw: string): number | null {
  const value = raw.trim();
  if (value === "") return null;
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : null;
}

function validateDrawingText(raw: string): "empty" | "tooLong" | "invalidChars" | null {
  const value = raw.trim();
  if (value.length === 0) return "empty";
  if (Array.from(value).length > MAX_DRAWING_TEXT_CHARS) return "tooLong";
  for (const ch of value) {
    const code = ch.codePointAt(0) ?? 0;
    if (code < 0x20 || code > 0x7e) return "invalidChars";
  }
  return null;
}

function formatMil(value: number): string {
  if (!Number.isFinite(value)) return "-";
  return Number.isInteger(value) ? String(value) : value.toFixed(3).replace(/\.?0+$/, "");
}

function formatMm(value: number): string {
  if (!Number.isFinite(value)) return "-";
  return value.toFixed(3).replace(/\.?0+$/, "");
}

export function DrawingNumberView() {
  const { t } = useTranslation("drawing-number");
  const navigate = useNavigate();
  const busy = useAppStore((s) => s.busy);
  const bridgeAvailable = useAppStore((s) => s.bridgeAvailable);
  const runToolAction = useToolAction();

  const [context, setContext] = useState<DrawingNumberContext | null>(null);
  const [loadingContext, setLoadingContext] = useState(false);
  const [contextError, setContextError] = useState<string | null>(null);

  const [text, setText] = useState("");
  const textTouchedRef = useRef(false);
  const [selectedBlockId, setSelectedBlockId] = useState("");
  const [rotation, setRotation] = useState("0");
  const [justify, setJustify] = useState<DrawingNumberJustify>("left");
  const [positionMode, setPositionMode] = useState<DrawingNumberPositionMode>("pick");
  const [xMm, setXMm] = useState("0");
  const [yMm, setYMm] = useState("0");

  const [placing, setPlacing] = useState(false);
  const [placeError, setPlaceError] = useState<string | null>(null);
  const [lastResult, setLastResult] = useState<DrawingNumberPlaceResult | null>(null);
  const [undoing, setUndoing] = useState(false);
  const [undoConfirmOpen, setUndoConfirmOpen] = useState(false);
  const [lastUndo, setLastUndo] = useState<DrawingNumberUndoResult | null>(null);

  const [narrowTab, setNarrowTab] = useState<"place" | "status">("place");
  const [isWide, setIsWide] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth >= WIDE_BREAKPOINT_PX : true
  );

  useEffect(() => {
    const handleResize = () => {
      setIsWide(window.innerWidth >= WIDE_BREAKPOINT_PX);
    };
    window.addEventListener("resize", handleResize);
    return () => window.removeEventListener("resize", handleResize);
  }, []);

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
        const next = await boomflowApi.drawingNumberGetContext();
        setContext(next);
        setContextError(null);
        setText((previous) => {
          if (textTouchedRef.current && previous.trim() !== "") return previous;
          return next.drawingNumber;
        });
        setSelectedBlockId((previous) => {
          const currentId = Number(previous);
          if (Number.isInteger(currentId) && next.textBlocks.some((block) => block.id === currentId)) {
            return previous;
          }
          return next.textBlocks[0] ? String(next.textBlocks[0].id) : "";
        });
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

  const blocks = context?.textBlocks ?? [];
  const selectedBlock = useMemo(
    () => blocks.find((block) => String(block.id) === selectedBlockId) ?? null,
    [blocks, selectedBlockId]
  );

  const textIssue = validateDrawingText(text);
  const rotationValue = parseFinite(rotation);
  const xValue = parseFinite(xMm);
  const yValue = parseFinite(yMm);
  const rotationInvalid = rotationValue === null;
  const coordinatesInvalid = positionMode === "xy" && (xValue === null || yValue === null);

  const working = busy || loadingContext || placing || undoing;
  const photoWidthLow = Boolean(
    selectedBlock && selectedBlock.photoWidth < MIN_QA_PHOTO_WIDTH_MIL
  );
  const canUndo =
    bridgeAvailable &&
    Boolean(context?.undoAvailable) &&
    !working &&
    !contextError;

  const canPlace =
    bridgeAvailable &&
    Boolean(context) &&
    Boolean(context?.targetLayerAvailable) &&
    !context?.readOnly &&
    !working &&
    textIssue === null &&
    Boolean(selectedBlock) &&
    !rotationInvalid &&
    !coordinatesInvalid;

  const handleResetText = useCallback(() => {
    textTouchedRef.current = false;
    setText(context?.drawingNumber ?? "");
  }, [context?.drawingNumber]);

  const handlePlace = useCallback(async () => {
    if (!canPlace || !selectedBlock || rotationValue === null) return;
    if (positionMode === "xy" && (xValue === null || yValue === null)) return;
    setPlacing(true);
    setPlaceError(null);
    try {
      const action = await runToolAction(() =>
        boomflowApi.drawingNumberPlace({
          text: text.trim(),
          textBlockId: selectedBlock.id,
          rotation: rotationValue,
          justify,
          positionMode,
          ...(positionMode === "xy" ? { xMm: xValue ?? 0, yMm: yValue ?? 0 } : {})
        })
      );
      if (action.ok) {
        setLastResult(action.data);
        setLastUndo(null);
        setNarrowTab("status");
        toast.success(
          t("toast.placed", {
            block: action.data.textBlock,
            text: action.data.text
          })
        );
        void refreshContext(true);
      } else {
        const message = action.error.detail || action.error.message;
        setPlaceError(message);
        toast.error(t("toast.placeFailed"), { description: message });
      }
    } finally {
      setPlacing(false);
    }
  }, [
    canPlace,
    justify,
    positionMode,
    refreshContext,
    rotationValue,
    runToolAction,
    selectedBlock,
    t,
    text,
    xValue,
    yValue
  ]);

  const handleConfirmUndo = useCallback(async () => {
    setUndoConfirmOpen(false);
    setUndoing(true);
    try {
      const action = await runToolAction(() => boomflowApi.drawingNumberUndo());
      if (action.ok) {
        setLastUndo(action.data);
        setPlaceError(null);
        setNarrowTab("status");
        toast.success(t("toast.undone", { count: action.data.deletedCount }));
        void refreshContext(true);
      } else {
        const message = action.error.detail || action.error.message;
        toast.error(t("toast.undoFailed"), { description: message });
        void refreshContext(true);
      }
    } finally {
      setUndoing(false);
    }
  }, [refreshContext, runToolAction, t]);

  const statusBadge = !bridgeAvailable
    ? t("status.badgeDisconnected")
    : loadingContext && !context
      ? t("status.badgeLoading")
      : contextError
        ? t("status.badgeUnavailable")
        : t("status.badgeReady");

  const statusSummary = !bridgeAvailable
    ? t("status.bridgeUnavailable")
    : contextError
      ? contextError
      : context
        ? t("status.summary", {
            design: context.designName || "-",
            state: context.saved ? t("status.saved") : t("status.unsaved"),
            units: context.units || "-",
            accuracy: context.accuracy
          })
        : t("status.loading");

  const placeButtonIcon = placing ? (
    <IconPlaceholder
      lucide="Loader2"
      hugeicons="Loading03Icon"
      remixicon="RiLoader4Line"
      className="animate-spin"
    />
  ) : (
    <IconPlaceholder lucide="Upload" hugeicons="Upload01Icon" remixicon="RiUploadLine" />
  );

  const placeCard = (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardHeader>
        <CardTitle>{t("place.title")}</CardTitle>
        <CardDescription>{t("place.description")}</CardDescription>
        <CardAction>
          <Badge variant="outline">{t("place.layerBadge")}</Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col">
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="flex flex-col gap-3 p-0.5">
            {!bridgeAvailable ? (
              <Alert>
                <AlertTitle>{t("status.bridgeTitle")}</AlertTitle>
                <AlertDescription>{t("status.bridgeUnavailable")}</AlertDescription>
              </Alert>
            ) : null}

            {contextError ? (
              <Alert variant="destructive">
                <AlertTitle>{t("status.errorTitle")}</AlertTitle>
                <AlertDescription className="break-words">{contextError}</AlertDescription>
              </Alert>
            ) : null}

            {context && !context.saved ? (
              <Alert>
                <AlertTitle>{t("place.unsavedTitle")}</AlertTitle>
                <AlertDescription>{t("place.unsavedDescription")}</AlertDescription>
              </Alert>
            ) : null}

            {context && !context.targetLayerAvailable ? (
              <Alert variant="destructive">
                <AlertTitle>{t("place.noLayerTitle")}</AlertTitle>
                <AlertDescription>{t("place.noLayerDescription")}</AlertDescription>
              </Alert>
            ) : null}

            {context?.readOnly ? (
              <Alert variant="destructive">
                <AlertTitle>{t("place.readonlyTitle")}</AlertTitle>
                <AlertDescription>{t("place.readonlyDescription")}</AlertDescription>
              </Alert>
            ) : null}

            <Field>
              <FieldLabel htmlFor="drawing-number-text">{t("drawingNumber.label")}</FieldLabel>
              <div className="flex flex-wrap items-center gap-2">
                <Input
                  id="drawing-number-text"
                  value={text}
                  maxLength={MAX_DRAWING_TEXT_CHARS}
                  disabled={working}
                  aria-invalid={textIssue !== null || undefined}
                  placeholder={t("drawingNumber.placeholder")}
                  className="min-w-[180px] flex-1"
                  onChange={(event) => {
                    textTouchedRef.current = true;
                    setText(event.target.value);
                  }}
                />
                <Button
                  type="button"
                  size="default"
                  variant="outline"
                  disabled={working || !context?.drawingNumber}
                  onClick={handleResetText}
                >
                  <IconPlaceholder
                    lucide="RefreshCw"
                    hugeicons="Refresh01Icon"
                    remixicon="RiRefreshLine"
                  />
                  {t("drawingNumber.reset")}
                </Button>
              </div>
              {textIssue ? (
                <FieldError>
                  {textIssue === "empty"
                    ? t("drawingNumber.required")
                    : textIssue === "tooLong"
                      ? t("drawingNumber.tooLong", { max: MAX_DRAWING_TEXT_CHARS })
                      : t("drawingNumber.invalidChars")}
                </FieldError>
              ) : null}
              <FieldDescription>
                {context
                  ? context.drawingNumberMatched
                    ? t("drawingNumber.derivedHint", { file: context.fileName || "-" })
                    : t("drawingNumber.fallbackHint", { file: context.fileName || "-" })
                  : t("drawingNumber.fileHint")}
              </FieldDescription>
            </Field>

            <Field>
              <FieldLabel htmlFor="drawing-number-block">{t("block.label")}</FieldLabel>
              <Select
                value={selectedBlockId}
                disabled={working || blocks.length === 0}
                onValueChange={(value) => setSelectedBlockId(value)}
              >
                <SelectTrigger id="drawing-number-block" className="w-full">
                  <SelectValue placeholder={t("block.placeholder")} />
                </SelectTrigger>
                <SelectContent position="popper">
                  {blocks.map((block) => (
                    <SelectItem key={block.id} value={String(block.id)}>
                      {t("block.option", {
                        id: block.id,
                        name: block.name || t("block.unnamed"),
                        photoWidth: formatMil(block.photoWidth)
                      })}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              {selectedBlock ? (
                <div
                  className={cn(
                    "flex flex-wrap items-center justify-between gap-2 border border-border px-3 py-2",
                    SHADCN_ITEM_RADIUS
                  )}
                >
                  <div className="min-w-0 text-xs text-muted-foreground">
                    {t("block.summary", {
                      id: selectedBlock.id,
                      width: formatMil(selectedBlock.width),
                      height: formatMil(selectedBlock.height),
                      photoWidth: formatMil(selectedBlock.photoWidth)
                    })}
                  </div>
                  <Badge variant={photoWidthLow ? "destructive" : "outline"}>
                    {photoWidthLow
                      ? t("block.photoLowBadge", { min: MIN_QA_PHOTO_WIDTH_MIL })
                      : t("block.photoOkBadge", { min: MIN_QA_PHOTO_WIDTH_MIL })}
                  </Badge>
                </div>
              ) : null}
              {blocks.length === 0 && context ? (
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
                    <EmptyTitle>{t("block.emptyTitle")}</EmptyTitle>
                    <EmptyDescription>{t("block.emptyDescription")}</EmptyDescription>
                  </EmptyHeader>
                  <EmptyContent>
                    <Button
                      type="button"
                      size="sm"
                      disabled={working}
                      onClick={() => navigate(buildToolRoutePath("text-block"))}
                    >
                      <IconPlaceholder
                        lucide="ExternalLink"
                        hugeicons="LinkSquare02Icon"
                        remixicon="RiExternalLinkLine"
                      />
                      {t("block.openTextBlock")}
                    </Button>
                  </EmptyContent>
                </Empty>
              ) : null}
              {photoWidthLow && selectedBlock ? (
                <Alert>
                  <AlertTitle>{t("block.photoWarningTitle")}</AlertTitle>
                  <AlertDescription>
                    {t("block.photoWarningDescription", {
                      width: formatMil(selectedBlock.photoWidth),
                      min: MIN_QA_PHOTO_WIDTH_MIL
                    })}
                  </AlertDescription>
                </Alert>
              ) : null}
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={working}
                  onClick={() => navigate(buildToolRoutePath("text-block"))}
                >
                  <IconPlaceholder
                    lucide="TableProperties"
                    hugeicons="Table01Icon"
                    remixicon="RiTableView"
                  />
                  {t("block.manageTextBlock")}
                </Button>
              </div>
              <FieldDescription>{t("block.help")}</FieldDescription>
            </Field>

            <Field>
              <FieldLabel>{t("position.label")}</FieldLabel>
              <ToggleGroup
                type="single"
                size="sm"
                variant="outline"
                value={positionMode}
                disabled={working}
                aria-label={t("position.label")}
                onValueChange={(value) => {
                  if (value === "pick" || value === "xy") setPositionMode(value);
                }}
              >
                <ToggleGroupItem value="pick">{t("position.pick")}</ToggleGroupItem>
                <ToggleGroupItem value="xy">{t("position.xy")}</ToggleGroupItem>
              </ToggleGroup>
              <FieldDescription>
                {positionMode === "pick" ? t("position.pickHint") : t("position.xyHint")}
              </FieldDescription>
            </Field>

            {positionMode === "xy" ? (
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <Field>
                  <FieldLabel htmlFor="drawing-number-x">{t("position.xLabel")}</FieldLabel>
                  <Input
                    id="drawing-number-x"
                    type="number"
                    step="any"
                    inputMode="decimal"
                    value={xMm}
                    disabled={working}
                    aria-invalid={xValue === null || undefined}
                    onChange={(event) => setXMm(event.target.value)}
                  />
                  {xValue === null ? (
                    <FieldError>{t("position.coordinateInvalid")}</FieldError>
                  ) : null}
                </Field>
                <Field>
                  <FieldLabel htmlFor="drawing-number-y">{t("position.yLabel")}</FieldLabel>
                  <Input
                    id="drawing-number-y"
                    type="number"
                    step="any"
                    inputMode="decimal"
                    value={yMm}
                    disabled={working}
                    aria-invalid={yValue === null || undefined}
                    onChange={(event) => setYMm(event.target.value)}
                  />
                  {yValue === null ? (
                    <FieldError>{t("position.coordinateInvalid")}</FieldError>
                  ) : null}
                </Field>
              </div>
            ) : null}

            <Field>
              <FieldLabel htmlFor="drawing-number-rotation">{t("rotation.label")}</FieldLabel>
              <Input
                id="drawing-number-rotation"
                type="number"
                step="any"
                inputMode="decimal"
                value={rotation}
                disabled={working}
                aria-invalid={rotationInvalid || undefined}
                onChange={(event) => setRotation(event.target.value)}
              />
              {rotationInvalid ? (
                <FieldError>{t("rotation.invalid")}</FieldError>
              ) : null}
              <FieldDescription>{t("rotation.description")}</FieldDescription>
            </Field>

            <Field>
              <FieldLabel>{t("justify.label")}</FieldLabel>
              <ToggleGroup
                type="single"
                size="sm"
                variant="outline"
                value={justify}
                disabled={working}
                aria-label={t("justify.label")}
                onValueChange={(value) => {
                  if (value === "left" || value === "center" || value === "right") {
                    setJustify(value);
                  }
                }}
              >
                <ToggleGroupItem value="left">{t("justify.left")}</ToggleGroupItem>
                <ToggleGroupItem value="center">{t("justify.center")}</ToggleGroupItem>
                <ToggleGroupItem value="right">{t("justify.right")}</ToggleGroupItem>
              </ToggleGroup>
              <FieldDescription>{t("justify.description")}</FieldDescription>
            </Field>

            {placeError ? (
              <Alert variant="destructive">
                <AlertTitle>{t("place.errorTitle")}</AlertTitle>
                <AlertDescription className="break-words">{placeError}</AlertDescription>
              </Alert>
            ) : null}
          </div>
        </ScrollArea>
      </CardContent>
      <CardFooter className="flex flex-wrap items-center justify-between gap-2">
        <div className="min-w-0 text-xs text-muted-foreground">
          {bridgeAvailable ? t("footer.ready") : t("footer.bridgeHint")}
        </div>
        <Button type="button" size="default" disabled={!canPlace} onClick={() => void handlePlace()}>
          {placeButtonIcon}
          {placing ? t("footer.placing") : t("footer.place")}
        </Button>
      </CardFooter>
    </Card>
  );

  const statusCard = (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardHeader>
        <CardTitle>{t("statusCard.title")}</CardTitle>
        <CardDescription>{t("statusCard.description")}</CardDescription>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col">
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="flex flex-col gap-3 p-0.5">
            <div className="flex flex-col gap-1.5">
              <div className="text-xs font-medium text-muted-foreground">
                {t("context.sectionTitle")}
              </div>
              <ItemGroup className="gap-1.5">
                <Item variant="outline">
                  <ItemContent>
                    <ItemTitle>{t("context.design")}</ItemTitle>
                    <ItemDescription>{context?.designName || "-"}</ItemDescription>
                  </ItemContent>
                </Item>
                <Item variant="outline">
                  <ItemContent>
                    <ItemTitle>{t("context.file")}</ItemTitle>
                    <ItemDescription className="break-all">
                      {context?.fileName || "-"}
                    </ItemDescription>
                  </ItemContent>
                </Item>
                <Item variant="outline">
                  <ItemContent>
                    <ItemTitle>{t("context.number")}</ItemTitle>
                    <ItemDescription>
                      {context?.drawingNumber || "-"}
                    </ItemDescription>
                  </ItemContent>
                </Item>
                <Item variant="outline">
                  <ItemContent>
                    <ItemTitle>{t("context.layer")}</ItemTitle>
                    <ItemDescription>
                      {context?.targetLayer || "BOARD GEOMETRY/SILKSCREEN_TOP"}
                    </ItemDescription>
                  </ItemContent>
                </Item>
                <Item variant="outline">
                  <ItemContent>
                    <ItemTitle>{t("context.units")}</ItemTitle>
                    <ItemDescription>
                      {context
                        ? t("context.unitsValue", {
                            units: context.units || "-",
                            accuracy: context.accuracy,
                            blocks: context.textBlockCount
                          })
                        : "-"}
                    </ItemDescription>
                  </ItemContent>
                </Item>
              </ItemGroup>
            </div>

            <div className="flex flex-col gap-1.5">
              <div className="text-xs font-medium text-muted-foreground">
                {t("result.sectionTitle")}
              </div>
              {lastResult ? (
                <div className="flex flex-col gap-1.5">
                  <Item variant="muted">
                    <ItemContent>
                      <ItemTitle>{t("result.text")}</ItemTitle>
                      <ItemDescription className="break-all">
                        {lastResult.text}
                      </ItemDescription>
                    </ItemContent>
                  </Item>
                  <Item variant="outline">
                    <ItemContent>
                      <ItemTitle>{t("result.block")}</ItemTitle>
                      <ItemDescription>
                        {t("result.blockValue", {
                          id: lastResult.textBlock,
                          name: lastResult.textBlockName || t("block.unnamed")
                        })}
                      </ItemDescription>
                    </ItemContent>
                  </Item>
                  <Item variant="outline">
                    <ItemContent>
                      <ItemTitle>{t("result.position")}</ItemTitle>
                      <ItemDescription>
                        {t("result.positionValue", {
                          xMil: formatMil(lastResult.xMil),
                          yMil: formatMil(lastResult.yMil),
                          xMm: formatMm(lastResult.xMm),
                          yMm: formatMm(lastResult.yMm)
                        })}
                      </ItemDescription>
                    </ItemContent>
                  </Item>
                  <Item variant="outline">
                    <ItemContent>
                      <ItemTitle>{t("result.options")}</ItemTitle>
                      <ItemDescription>
                        {t("result.optionsValue", {
                          rotation: formatMil(lastResult.rotation),
                          justify: lastResult.justify,
                          photoWidth: formatMil(lastResult.photoWidthMil)
                        })}
                      </ItemDescription>
                    </ItemContent>
                  </Item>
                  <Item variant="outline">
                    <ItemContent>
                      <ItemTitle>{t("result.group")}</ItemTitle>
                      <ItemDescription className="break-all">
                        {lastResult.groupName}
                      </ItemDescription>
                    </ItemContent>
                  </Item>
                  <p className="text-xs text-muted-foreground">{t("result.repeatHint")}</p>
                </div>
              ) : (
                <Item variant="outline">
                  <ItemContent>
                    <ItemDescription>{t("result.empty")}</ItemDescription>
                  </ItemContent>
                </Item>
              )}
            </div>

            <div className="flex flex-col gap-1.5">
              <div className="text-xs font-medium text-muted-foreground">
                {t("undo.sectionTitle")}
              </div>
              <Item variant={context?.undoAvailable ? "outline" : "muted"}>
                <ItemContent>
                  <ItemTitle>
                    {context?.undoAvailable ? t("undo.available") : t("undo.unavailable")}
                  </ItemTitle>
                  <ItemDescription>{t("undo.description")}</ItemDescription>
                </ItemContent>
              </Item>
              {lastUndo ? (
                <Item variant="muted">
                  <ItemContent>
                    <ItemTitle>{t("undo.lastTitle")}</ItemTitle>
                    <ItemDescription>
                      {t("undo.lastValue", {
                        deleted: lastUndo.deletedCount,
                        design: lastUndo.designName || "-"
                      })}
                    </ItemDescription>
                  </ItemContent>
                </Item>
              ) : null}
            </div>

            <div className="flex flex-col gap-1.5">
              <div className="text-xs font-medium text-muted-foreground">
                {t("notes.title")}
              </div>
              <ul className="list-disc space-y-1 pl-4 text-xs text-muted-foreground">
                <li>{t("notes.repeat")}</li>
                <li>{t("notes.undo")}</li>
                <li>{t("notes.layer")}</li>
                <li>{t("notes.width", { min: MIN_QA_PHOTO_WIDTH_MIL })}</li>
                <li>{t("notes.manual")}</li>
              </ul>
            </div>
          </div>
        </ScrollArea>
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
          <p
            className="truncate text-[11px] text-muted-foreground"
            title={statusSummary}
          >
            {statusSummary}
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={!bridgeAvailable || loadingContext || placing || undoing}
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
            disabled={!canUndo}
            onClick={() => setUndoConfirmOpen(true)}
          >
            <IconPlaceholder
              lucide={undoing ? "Loader2" : "Undo2"}
              hugeicons={undoing ? "Loading03Icon" : "Undo02Icon"}
              remixicon={undoing ? "RiLoader4Line" : "RiArrowGoBackLine"}
              className={undoing ? "animate-spin" : undefined}
            />
            {t("header.undo")}
          </Button>
        </div>
      </div>

      {isWide ? (
        <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1.3fr)_minmax(0,1fr)] gap-3">
          {placeCard}
          {statusCard}
        </div>
      ) : (
        <Tabs
          value={narrowTab}
          onValueChange={(value) => setNarrowTab(value === "status" ? "status" : "place")}
          className="flex min-h-0 flex-1 flex-col"
        >
          <TabsList className="grid w-full shrink-0 grid-cols-2">
            <TabsTrigger value="place">{t("tabs.place")}</TabsTrigger>
            <TabsTrigger value="status">{t("tabs.status")}</TabsTrigger>
          </TabsList>
          <TabsContent
            value="place"
            className="mt-2.5 min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
          >
            {placeCard}
          </TabsContent>
          <TabsContent
            value="status"
            className="mt-2.5 min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col data-[state=inactive]:hidden"
          >
            {statusCard}
          </TabsContent>
        </Tabs>
      )}

      <AlertDialog open={undoConfirmOpen} onOpenChange={setUndoConfirmOpen}>
        <AlertDialogContent className="w-[calc(100vw-2rem)] max-w-md">
          <AlertDialogHeader>
            <AlertDialogTitle>{t("confirm.undoTitle")}</AlertDialogTitle>
            <AlertDialogDescription>{t("confirm.undoDescription")}</AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("confirm.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              variant="destructive"
              disabled={undoing}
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
