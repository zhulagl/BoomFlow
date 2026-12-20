import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";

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
  FieldContent,
  FieldDescription,
  FieldLabel,
  FieldLegend,
  FieldSet,
  FieldTitle
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import {
  Item,
  ItemContent,
  ItemDescription,
  ItemTitle
} from "@/components/ui/item";
import { Progress } from "@/components/ui/progress";
import { RadioGroup, RadioGroupItem } from "@/components/ui/radio-group";
import { ScrollArea } from "@/components/ui/scroll-area";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { SHADCN_ITEM_RADIUS } from "@/features/boomflow/constants";
import type {
  FcFootprintGroup,
  FcOverlayReviewStatus
} from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

import type {
  CalibrationState,
  OverlayState
} from "../footprint-hub/footprint-canvas";
import { FcStatusBadge } from "./footprint-check-common";
import { useFootprintCheckWorkspace } from "./footprint-check-context";
import { CheckInspectTab } from "./footprint-check-inspect";
import {
  FC_MAX_NOTES_CHARS,
  FC_UNBOUND_SENTINEL,
  buildSyntheticFootprint,
  canonicalFootprintKey,
  comparisonFacetSets,
  defaultOverlayBaseMmPerPx,
  footprintSpanMm,
  formatTimestamp,
  localizeCategory,
  referenceImageDisplayName,
  storedToCanvasOverlay
} from "./footprint-check-model";
import { FootprintViewer, type FootprintViewerHandle } from "./footprint-check-viewer";

const IDLE_CALIBRATION: CalibrationState = { stage: "idle", imgPts: [], fpPts: [] };
const NO_REVIEW_VALUE = "__none__";

const REVIEW_OPTIONS: Array<{ value: FcOverlayReviewStatus; labelKey: string }> = [
  { value: "", labelKey: "check.reviewUnrecorded" },
  { value: "pass", labelKey: "check.reviewPass" },
  { value: "review", labelKey: "check.reviewReview" },
  { value: "fail", labelKey: "check.reviewFail" }
];

const OBJECT_CATEGORIES = [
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
] as const;

function isPackageGroup(group: FcFootprintGroup): boolean {
  const symbol = group.symbolType.trim().toLowerCase();
  if (symbol === "package") return true;
  if (!symbol && group.pinCount > 0) return true;
  return false;
}

function mountCode(group: FcFootprintGroup): "SMD" | "PTH" | "MIX" | "UNKNOWN" {
  const value = group.mountType.trim().toUpperCase();
  if (value === "SMD" || value === "PTH" || value === "MIX") return value;
  return "UNKNOWN";
}

function problemRank(status: string): number {
  switch (status) {
    case "fail":
      return 0;
    case "review":
      return 1;
    case "unable":
      return 2;
    case "not_run":
      return 3;
    case "not_checked":
      return 4;
    case "pass":
      return 5;
    default:
      return 6;
  }
}

function StateCard({
  title,
  description,
  icon,
  children
}: {
  title: string;
  description: string;
  icon?: ReactNode;
  children?: ReactNode;
}) {
  return (
    <Card className="flex min-h-0 flex-1 flex-col">
      <CardContent className="flex min-h-0 flex-1 items-center justify-center">
        <Empty className="max-w-md">
          <EmptyHeader>
            {icon ? <EmptyMedia variant="icon">{icon}</EmptyMedia> : null}
            <EmptyTitle>{title}</EmptyTitle>
            <EmptyDescription>{description}</EmptyDescription>
          </EmptyHeader>
          {children ? <EmptyContent>{children}</EmptyContent> : null}
        </Empty>
      </CardContent>
    </Card>
  );
}

function SpinnerIcon({ className }: { className?: string }) {
  return (
    <IconPlaceholder
      lucide="Loader2"
      hugeicons="Loading03Icon"
      remixicon="RiLoader4Line"
      className={className}
    />
  );
}

export function FootprintCheckCheckPanel() {
  const ws = useFootprintCheckWorkspace();
  const {
    t,
    lang,
    isWide,
    bridgeAvailable,
    snapshot,
    reading,
    cancelling,
    progress,
    readError,
    readBoard,
    cancelRead,
    templates,
    templateCache,
    templateLoadErrors,
    bindings,
    ambiguousMatches,
    ensureTemplateLoaded,
    bindGroup,
    overlayReviews,
    setOverlayReview,
    createTemplateForGroup,
    editTemplateFromCheck,
    currentBoundCount
  } = ws;

  const groups = snapshot?.groups ?? [];

  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [search, setSearch] = useState("");
  const [statusFilter, setStatusFilter] = useState("all");
  const [mountFilter, setMountFilter] = useState("all");
  const [categoryFilter, setCategoryFilter] = useState("all");
  const [sourceFilter, setSourceFilter] = useState("all");
  const [objectCategoryFilter, setObjectCategoryFilter] = useState("all");
  const [sortBy, setSortBy] = useState("problem");
  const [narrowCheckTab, setNarrowCheckTab] = useState<"list" | "detail">("list");
  const [activeDetailTab, setActiveDetailTab] = useState<"inspect" | "overlay">("inspect");
  const [selectedPinIdx, setSelectedPinIdx] = useState<number | null>(null);
  const [overlayImageId, setOverlayImageId] = useState<string | null>(null);
  const [showOverlay, setShowOverlay] = useState(true);
  const [prevSnapshotId, setPrevSnapshotId] = useState<string | null>(
    snapshot?.snapshotId ?? null
  );
  const [prevSelectedGroupKey, setPrevSelectedGroupKey] = useState("");
  const [prevBindingId, setPrevBindingId] = useState("");
  const viewerRef = useRef<FootprintViewerHandle | null>(null);

  const snapshotId = snapshot?.snapshotId ?? null;
  if (snapshotId !== prevSnapshotId) {
    setPrevSnapshotId(snapshotId);
    setSelectedKey(null);
    setSelectedPinIdx(null);
    setActiveDetailTab("inspect");
    setOverlayImageId(null);
    setShowOverlay(true);
    setNarrowCheckTab("list");
  }

  const selectedGroup =
    groups.find((group) => canonicalFootprintKey(group.footprintName) === selectedKey) ??
    groups[0] ??
    null;
  const selectedGroupKey = selectedGroup
    ? canonicalFootprintKey(selectedGroup.footprintName)
    : "";

  const footprint = selectedGroup ? buildSyntheticFootprint(selectedGroup) : null;

  if (selectedGroupKey !== prevSelectedGroupKey) {
    setPrevSelectedGroupKey(selectedGroupKey);
    setSelectedPinIdx(null);
    setActiveDetailTab("inspect");
  }

  const bindingId = selectedGroupKey ? bindings[selectedGroupKey] ?? "" : "";
  if (bindingId !== prevBindingId) {
    setPrevBindingId(bindingId);
    setOverlayImageId(null);
    setShowOverlay(true);
  }
  const boundSpec = bindingId
    ? templates.find((item) => item.id === bindingId) ?? null
    : null;
  const boundTemplate = bindingId ? templateCache[bindingId] ?? null : null;
  const specLoadError = bindingId ? templateLoadErrors[bindingId] : undefined;
  const specLoading = Boolean(bindingId && !boundTemplate && !specLoadError);

  const overlayImages = useMemo(
    () => boundTemplate?.referenceImages ?? [],
    [boundTemplate]
  );
  const activeOverlayRef =
    overlayImages.find((item) => item.id === overlayImageId) ??
    overlayImages[0] ??
    null;
  const activeOverlayImageEl =
    activeOverlayRef && bindingId
      ? ws.getImageElement(bindingId, activeOverlayRef.id)
      : null;
  const activeOverlayLoading =
    activeOverlayRef && bindingId
      ? ws.isImageLoading(bindingId, activeOverlayRef.id)
      : false;
  const activeOverlayError =
    activeOverlayRef && bindingId
      ? ws.isImageError(bindingId, activeOverlayRef.id)
      : false;

  const readonlyOverlay = (() => {
    if (!activeOverlayRef || !activeOverlayImageEl || !footprint) return null;
    const width =
      activeOverlayImageEl.naturalWidth ||
      activeOverlayImageEl.width ||
      activeOverlayRef.width ||
      1;
    const height =
      activeOverlayImageEl.naturalHeight ||
      activeOverlayImageEl.height ||
      activeOverlayRef.height ||
      1;
    const fallbackBase = defaultOverlayBaseMmPerPx(
      width,
      height,
      footprintSpanMm(footprint)
    );
    return storedToCanvasOverlay(
      activeOverlayRef.overlayState,
      activeOverlayImageEl,
      referenceImageDisplayName(activeOverlayRef),
      fallbackBase
    );
  })() as OverlayState | null;

  useEffect(() => {
    if (bindingId) ensureTemplateLoaded(bindingId);
  }, [bindingId, ensureTemplateLoaded]);

  const templateById = new Map(templates.map((item) => [item.id, item]));

  const statusForGroupKey = (key: string): string => {
    const result = ws.groupResultFor(key);
    const boundId = bindings[key] ?? "";
    if (result && boundId && result.bound && result.specId === boundId) {
      return result.status;
    }
    return "not_run";
  };

  const specNameForGroupKey = (key: string): string => {
    const result = ws.groupResultFor(key);
    const boundId = bindings[key] ?? "";
    if (result && boundId && result.bound && result.specId === boundId) {
      return result.specName || templateById.get(boundId)?.name || "";
    }
    if (boundId) return templateById.get(boundId)?.name ?? "";
    return "";
  };

  const query = search.trim().toLowerCase();
  const rows = groups
    .map((group) => {
      const key = canonicalFootprintKey(group.footprintName);
      const status = statusForGroupKey(key);
      const boundId = bindings[key] ?? "";
      const result = ws.groupResultFor(key);
      const validResult =
        result && boundId && result.bound && result.specId === boundId ? result : null;
      const { sources, categories } = comparisonFacetSets(
        validResult?.comparisons ?? []
      );
      return {
        group,
        key,
        status,
        boundId,
        specName: specNameForGroupKey(key),
        mount: mountCode(group),
        isPackage: isPackageGroup(group),
        sources,
        categories
      };
    })
    .filter((row) => {
      if (
        query &&
        !row.group.footprintName.toLowerCase().includes(query) &&
        !row.group.symbolName.toLowerCase().includes(query) &&
        !row.group.refdes.some((refdes) => refdes.toLowerCase().includes(query))
      ) {
        return false;
      }
      if (statusFilter !== "all" && row.status !== statusFilter) return false;
      if (mountFilter !== "all" && row.mount !== mountFilter) return false;
      if (categoryFilter === "package" && !row.isPackage) return false;
      if (categoryFilter === "non_package" && row.isPackage) return false;
      if (sourceFilter !== "all" && !row.sources.has(sourceFilter)) return false;
      if (objectCategoryFilter !== "all" && !row.categories.has(objectCategoryFilter)) {
        return false;
      }
      return true;
    })
    .sort((a, b) => {
      if (sortBy === "name") {
        return a.group.footprintName.localeCompare(b.group.footprintName);
      }
      if (sortBy === "refdes") {
        const aFirst = a.group.refdes[0] ?? "";
        const bFirst = b.group.refdes[0] ?? "";
        return aFirst.localeCompare(bFirst, undefined, { numeric: true });
      }
      if (sortBy === "pins") {
        if (b.group.pinCount !== a.group.pinCount) {
          return b.group.pinCount - a.group.pinCount;
        }
        return a.group.footprintName.localeCompare(b.group.footprintName);
      }
      const rankDiff = problemRank(a.status) - problemRank(b.status);
      if (rankDiff !== 0) return rankDiff;
      return a.group.footprintName.localeCompare(b.group.footprintName);
    });

  if (!bridgeAvailable) {
    return (
      <StateCard
        title={t("board.bridgeUnavailableTitle")}
        description={t("board.bridgeUnavailableDescription")}
        icon={
          <IconPlaceholder
            lucide="Wrench"
            hugeicons="Wrench01Icon"
            remixicon="RiToolsLine"
          />
        }
      >
        <Button
          type="button"
          size="sm"
          variant="outline"
          disabled={reading}
          onClick={() => readBoard()}
        >
          {t("board.read")}
        </Button>
      </StateCard>
    );
  }

  if (reading) {
    const progressPercent =
      progress && progress.total > 0
        ? Math.max(0, Math.min(100, Math.round((progress.current / progress.total) * 100)))
        : 0;
    const phaseLabel =
      progress?.phase === "reading"
        ? t("board.readingPhaseReading")
        : progress?.phase === "done"
          ? t("board.readingPhaseDone")
          : t("board.readingPhasePreparing");
    return (
      <Card className="flex min-h-0 flex-1 flex-col">
        <CardContent className="flex min-h-0 flex-1 flex-col items-center justify-center gap-3">
          <div className="flex flex-col items-center gap-2 text-center">
            <SpinnerIcon className="size-5 animate-spin text-muted-foreground" />
            <p className="text-sm font-medium">{t("board.reading")}</p>
            <p className="text-xs text-muted-foreground">
              {t("board.readingDescription")}
            </p>
          </div>
          <div className="flex w-full max-w-sm flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2 text-[11px] text-muted-foreground">
              <span>{phaseLabel}</span>
              {progress && progress.total > 0 ? (
                <span className="font-mono">
                  {progress.current}/{progress.total}
                </span>
              ) : null}
            </div>
            <Progress value={progressPercent} />
          </div>
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={cancelling}
            onClick={() => cancelRead()}
          >
            {cancelling ? t("board.cancelling") : t("board.cancel")}
          </Button>
        </CardContent>
      </Card>
    );
  }

  if (readError) {
    const isLocalizedBoardTitle =
      readError.message === t("board.noBoardTitle") ||
      readError.message === t("board.symbolEditorTitle");
    const title = isLocalizedBoardTitle
      ? readError.message
      : t("board.readFailedTitle");
    const description =
      isLocalizedBoardTitle || readError.text
        ? readError.text || readError.message
        : readError.message;
    return (
      <StateCard
        title={title}
        description={description}
        icon={
          <IconPlaceholder
            lucide="Info"
            hugeicons="InformationCircleIcon"
            remixicon="RiInformationLine"
          />
        }
      >
        <Button
          type="button"
          size="sm"
          variant="outline"
          onClick={() => readBoard()}
        >
          <IconPlaceholder
            lucide="RefreshCw"
            hugeicons="RefreshIcon"
            remixicon="RiRefreshLine"
          />
          {t("check.retryRead")}
        </Button>
      </StateCard>
    );
  }

  if (!snapshot) {
    return (
      <StateCard
        title={t("check.noBoardTitle")}
        description={t("check.noBoardDescription")}
        icon={
          <IconPlaceholder
            lucide="FileSearch"
            hugeicons="FileSearchIcon"
            remixicon="RiFileSearchLine"
          />
        }
      >
        <Button
          type="button"
          size="sm"
          variant="outline"
          onClick={() => readBoard()}
        >
          {t("board.read")}
        </Button>
      </StateCard>
    );
  }

  if (groups.length === 0) {
    return (
      <StateCard
        title={t("check.noGroupsTitle")}
        description={t("check.noGroupsDescription")}
        icon={
          <IconPlaceholder
            lucide="Info"
            hugeicons="InformationCircleIcon"
            remixicon="RiInformationLine"
          />
        }
      >
        <Button
          type="button"
          size="sm"
          variant="outline"
          onClick={() => readBoard()}
        >
          {t("board.read")}
        </Button>
      </StateCard>
    );
  }

  const selectedStatus = selectedGroupKey
    ? statusForGroupKey(selectedGroupKey)
    : "not_run";
  const ambiguous = selectedGroupKey
    ? ambiguousMatches[selectedGroupKey] ?? []
    : [];
  const runDisabled =
    !snapshot || reading || ws.working.runningCheck || currentBoundCount === 0;
  const viewerOverlay =
    activeDetailTab === "overlay" && showOverlay ? readonlyOverlay : null;
  const bindingSelectValue = bindingId || FC_UNBOUND_SENTINEL;

  const review = selectedGroupKey ? overlayReviews[selectedGroupKey] : undefined;
  const reviewStatus: FcOverlayReviewStatus = review?.status ?? "";
  const reviewNote = review?.note ?? "";

  const handleReviewStatusChange = (value: string) => {
    const nextStatus: FcOverlayReviewStatus =
      value === "pass" || value === "review" || value === "fail" ? value : "";
    setOverlayReview(selectedGroupKey, { status: nextStatus, note: reviewNote });
  };

  const handleSelectGroup = (key: string) => {
    setSelectedKey(key);
    setSelectedPinIdx(null);
    setActiveDetailTab("inspect");
    if (!isWide) setNarrowCheckTab("detail");
  };

  const clearFilters = () => {
    setSearch("");
    setStatusFilter("all");
    setMountFilter("all");
    setCategoryFilter("all");
    setSourceFilter("all");
    setObjectCategoryFilter("all");
    setSortBy("problem");
  };

  const listCard = (
    <Card className={cn("flex min-h-0 flex-col", isWide ? "h-full" : "flex-1")}>
      <CardHeader>
        <CardTitle>{t("check.listTitle")}</CardTitle>
        <CardDescription>
          {t("check.listDescription", {
            groups: snapshot.uniqueGroupCount,
            components: snapshot.componentCount
          })}
        </CardDescription>
        <CardAction>
          <Badge variant="secondary">
            {t("check.listCount", {
              shown: rows.length,
              total: groups.length
            })}
          </Badge>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2">
        <Input
          value={search}
          placeholder={t("check.searchPlaceholder")}
          aria-label={t("check.searchPlaceholder")}
          onChange={(event) => setSearch(event.target.value)}
        />
        <div className="flex flex-wrap items-center gap-1.5">
          <Select value={statusFilter} onValueChange={setStatusFilter}>
            <SelectTrigger
              className="w-[128px]"
              aria-label={t("check.filterStatus")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent position="popper">
              <SelectItem value="all">{t("check.filterStatusAll")}</SelectItem>
              {["fail", "review", "unable", "not_checked", "pass", "not_run"].map(
                (status) => (
                  <SelectItem key={status} value={status}>
                    {t(`status.${status}`)}
                  </SelectItem>
                )
              )}
            </SelectContent>
          </Select>
          <Select value={mountFilter} onValueChange={setMountFilter}>
            <SelectTrigger
              className="w-[128px]"
              aria-label={t("check.filterMount")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent position="popper">
              <SelectItem value="all">{t("check.filterMountAll")}</SelectItem>
              <SelectItem value="SMD">SMD</SelectItem>
              <SelectItem value="PTH">PTH</SelectItem>
              <SelectItem value="MIX">MIX</SelectItem>
              <SelectItem value="UNKNOWN">{t("check.mountUnknown")}</SelectItem>
            </SelectContent>
          </Select>
          <Select value={categoryFilter} onValueChange={setCategoryFilter}>
            <SelectTrigger
              className="w-[128px]"
              aria-label={t("check.filterCategory")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent position="popper">
              <SelectItem value="all">{t("check.filterCategoryAll")}</SelectItem>
              <SelectItem value="package">{t("check.categoryPackage")}</SelectItem>
              <SelectItem value="non_package">
                {t("check.categoryNonPackage")}
              </SelectItem>
            </SelectContent>
          </Select>
          <Select value={sourceFilter} onValueChange={setSourceFilter}>
            <SelectTrigger
              className="w-[150px]"
              aria-label={t("check.filterSource")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent position="popper">
              <SelectItem value="all">{t("check.filterSourceAll")}</SelectItem>
              <SelectItem value="datasheet">{t("sources.datasheet")}</SelectItem>
              <SelectItem value="design_spec">{t("sources.design_spec")}</SelectItem>
              <SelectItem value="unspecified">{t("sources.unspecified")}</SelectItem>
            </SelectContent>
          </Select>
          <Select
            value={objectCategoryFilter}
            onValueChange={setObjectCategoryFilter}
          >
            <SelectTrigger
              className="w-[150px]"
              aria-label={t("check.filterObjectCategory")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent position="popper">
              <SelectItem value="all">{t("check.filterObjectCategoryAll")}</SelectItem>
              {OBJECT_CATEGORIES.map((category) => (
                <SelectItem key={category} value={category}>
                  {localizeCategory(category, t)}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Select value={sortBy} onValueChange={setSortBy}>
            <SelectTrigger
              className="w-[136px]"
              aria-label={t("check.sortLabel")}
            >
              <SelectValue />
            </SelectTrigger>
            <SelectContent position="popper">
              <SelectItem value="problem">{t("check.sortProblem")}</SelectItem>
              <SelectItem value="name">{t("check.sortName")}</SelectItem>
              <SelectItem value="refdes">{t("check.sortRefdes")}</SelectItem>
              <SelectItem value="pins">{t("check.sortPins")}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        {snapshot.warnings.length > 0 ? (
          <Alert>
            <AlertTitle>{t("check.warningsTitle")}</AlertTitle>
            <AlertDescription>
              <ul className="list-disc space-y-0.5 pl-4 text-xs">
                {snapshot.warnings.map((warning, index) => (
                  <li key={`${index}-${warning}`} className="break-words">
                    {warning}
                  </li>
                ))}
              </ul>
            </AlertDescription>
          </Alert>
        ) : null}
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="p-1">
            {rows.length === 0 ? (
              <Empty className="p-4">
                <EmptyHeader>
                  <EmptyTitle>{t("check.noMatchTitle")}</EmptyTitle>
                  <EmptyDescription>{t("check.noMatchDescription")}</EmptyDescription>
                </EmptyHeader>
                <EmptyContent>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    onClick={clearFilters}
                  >
                    {t("check.clearFilters")}
                  </Button>
                </EmptyContent>
              </Empty>
            ) : (
              <div className="flex flex-col gap-2">
                {rows.map((row) => {
                  const selected = row.key === selectedGroupKey;
                  const mountLabel =
                    row.mount === "UNKNOWN" ? t("check.mountUnknown") : row.mount;
                  return (
                    <Item
                      key={row.key}
                      variant={selected ? "muted" : "outline"}
                      role="button"
                      tabIndex={0}
                      className="cursor-pointer"
                      onClick={() => handleSelectGroup(row.key)}
                      onKeyDown={(event) => {
                        if (event.key === "Enter" || event.key === " ") {
                          event.preventDefault();
                          handleSelectGroup(row.key);
                        }
                      }}
                    >
                      <ItemContent className="min-w-0 gap-1">
                        <ItemTitle className="flex flex-wrap items-center gap-1.5">
                          <span className="break-all font-mono">
                            {row.group.footprintName}
                          </span>
                          <FcStatusBadge status={row.status} t={t} />
                          {!row.isPackage ? (
                            <Badge variant="outline">
                              {t("check.categoryNonPackage")}
                            </Badge>
                          ) : null}
                        </ItemTitle>
                        <ItemDescription className="flex flex-wrap items-center gap-x-2 gap-y-0.5 text-[11px]">
                          <Badge variant="secondary">{mountLabel}</Badge>
                          <span>
                            {t("check.pinCountShort", {
                              count: row.group.pinCount
                            })}
                          </span>
                          <span>
                            {t("check.refdesCountShort", {
                              count: row.group.refdes.length
                            })}
                          </span>
                        </ItemDescription>
                        <div className="flex flex-col gap-0.5 text-[11px] text-muted-foreground">
                          <span className="break-words">
                            {row.specName
                              ? t("check.listSpec", { name: row.specName })
                              : t("check.listUnbound")}
                          </span>
                          <span className="truncate font-mono">
                            {row.group.refdes.slice(0, 6).join(", ")}
                            {row.group.refdes.length > 6 ? " …" : ""}
                          </span>
                        </div>
                      </ItemContent>
                    </Item>
                  );
                })}
              </div>
            )}
          </div>
        </ScrollArea>
      </CardContent>
    </Card>
  );

  const detailCard = selectedGroup && footprint ? (
    <Card className={cn("flex min-h-0 flex-col", isWide ? "h-full" : "flex-1")}>
      <CardHeader>
        <CardTitle className="break-all font-mono text-base">
          {selectedGroup.footprintName}
        </CardTitle>
        <CardDescription>
          <span className="inline-flex flex-wrap items-center gap-1.5">
            <Badge variant="secondary">
              {mountCode(selectedGroup) === "UNKNOWN"
                ? t("check.mountUnknown")
                : mountCode(selectedGroup)}
            </Badge>
            <span>
              {t("check.pinCountShort", { count: selectedGroup.pinCount })}
            </span>
            <span>·</span>
            <span>
              {t("check.refdesCountShort", {
                count: selectedGroup.refdes.length
              })}
            </span>
            {!isPackageGroup(selectedGroup) ? (
              <Badge variant="outline">{t("check.categoryNonPackage")}</Badge>
            ) : null}
            {selectedGroup.symbolName.trim() ? (
              <span className="break-all font-mono text-[11px]">
                {selectedGroup.symbolName}
              </span>
            ) : null}
          </span>
        </CardDescription>
        <CardAction className="flex flex-wrap items-center justify-end gap-1.5">
          <FcStatusBadge status={selectedStatus} t={t} />
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={runDisabled}
            title={
              currentBoundCount === 0 ? t("check.runNeedsBinding") : undefined
            }
            onClick={() => ws.runCheck()}
          >
            {ws.working.runningCheck ? (
              <SpinnerIcon className="animate-spin" />
            ) : (
              <IconPlaceholder
                lucide="FileSearch"
                hugeicons="FileSearchIcon"
                remixicon="RiFileSearchLine"
              />
            )}
            {ws.working.runningCheck ? t("check.running") : t("check.run")}
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="flex min-h-0 flex-1 flex-col gap-2.5">
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block">
          <div className="flex flex-col gap-3 p-0.5 pb-2">
            <div className="flex flex-col gap-2">
              <div className="flex flex-wrap items-end gap-1.5">
                <div className="flex min-w-[190px] flex-1 flex-col gap-1">
                  <label
                    htmlFor="fc-bind-select"
                    className="text-[11px] font-medium text-muted-foreground"
                  >
                    {t("check.bindingLabel")}
                  </label>
                  <Select
                    value={bindingSelectValue}
                    onValueChange={(value) =>
                      bindGroup(
                        selectedGroupKey,
                        value === FC_UNBOUND_SENTINEL ? null : value
                      )
                    }
                  >
                    <SelectTrigger id="fc-bind-select" className="w-full">
                      <SelectValue placeholder={t("check.bindingPlaceholder")} />
                    </SelectTrigger>
                    <SelectContent position="popper">
                      <SelectItem value={FC_UNBOUND_SENTINEL}>
                        {t("check.bindingUnbound")}
                      </SelectItem>
                      {templates.map((spec) => (
                        <SelectItem key={spec.id} value={spec.id}>
                          {spec.name} · {spec.footprintName} ({spec.unit})
                        </SelectItem>
                      ))}
                      {bindingId &&
                      !templates.some((spec) => spec.id === bindingId) ? (
                        <SelectItem value={bindingId}>
                          {boundTemplate?.name ?? bindingId}
                        </SelectItem>
                      ) : null}
                    </SelectContent>
                  </Select>
                </div>
                <div className="flex flex-wrap items-center gap-1.5">
                  <Button
                    type="button"
                    size="default"
                    variant="outline"
                    onClick={() => createTemplateForGroup(selectedGroup)}
                  >
                    <IconPlaceholder
                      lucide="Plus"
                      hugeicons="PlusSignIcon"
                      remixicon="RiAddLine"
                    />
                    {t("check.createSpec")}
                  </Button>
                  <Button
                    type="button"
                    size="default"
                    variant="outline"
                    disabled={!bindingId}
                    onClick={() => editTemplateFromCheck(bindingId)}
                  >
                    <IconPlaceholder
                      lucide="Pencil"
                      hugeicons="Edit02Icon"
                      remixicon="RiEditLine"
                    />
                    {t("check.editSpec")}
                  </Button>
                </div>
              </div>

              {specLoadError ? (
                <Alert variant="destructive">
                  <AlertDescription>{specLoadError.text}</AlertDescription>
                </Alert>
              ) : null}
              {bindingId && specLoading ? (
                <div className="flex items-center gap-2 text-[11px] text-muted-foreground">
                  <SpinnerIcon className="size-3.5 animate-spin" />
                  {t("check.specLoading")}
                </div>
              ) : null}
              {bindingId && (boundSpec || boundTemplate) ? (
                <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-[11px] text-muted-foreground">
                  <Badge variant="outline">{t("check.boundBadge")}</Badge>
                  <span className="font-medium text-foreground">
                    {boundSpec?.name ?? boundTemplate?.name ?? "—"}
                  </span>
                  <span>
                    {t("check.specUnit", {
                      unit: boundSpec?.unit ?? boundTemplate?.unit ?? "mm"
                    })}
                  </span>
                  {boundSpec ? (
                    <span>
                      {t("check.specParams", {
                        count: boundSpec.enabledParameterCount,
                        total: boundSpec.parameterCount
                      })}
                    </span>
                  ) : null}
                  {boundSpec ? (
                    <span>
                      {t("check.specImages", {
                        count: boundSpec.referenceImageCount
                      })}
                    </span>
                  ) : null}
                  {boundSpec ? (
                    <span>{formatTimestamp(boundSpec.updatedAt, lang)}</span>
                  ) : null}
                </div>
              ) : null}
              {ambiguous.length > 0 ? (
                <Alert>
                  <AlertTitle>{t("check.ambiguousTitle")}</AlertTitle>
                  <AlertDescription>
                    {t("check.ambiguousDescription", { count: ambiguous.length })}
                  </AlertDescription>
                  <div className="mt-2 flex flex-wrap items-center gap-1.5">
                    {ambiguous.map((spec) => (
                      <Button
                        key={spec.id}
                        type="button"
                        size="sm"
                        variant="outline"
                        onClick={() => bindGroup(selectedGroupKey, spec.id)}
                      >
                        {spec.name} · {spec.footprintName}
                      </Button>
                    ))}
                  </div>
                </Alert>
              ) : null}
            </div>

            <FootprintViewer
              ref={viewerRef}
              footprint={footprint}
              unit={ws.canvasUnit}
              onUnitChange={ws.setCanvasUnit}
              overlay={viewerOverlay}
              moveOverlayActive={false}
              onOverlayChange={() => null}
              onDropOverlayFile={() => {}}
              calibration={IDLE_CALIBRATION}
              onCalibrationChange={() => {}}
              onCompletePinCalibration={() => {}}
              selectedPinIdx={selectedPinIdx}
              onSelectPin={(pin) =>
                setSelectedPinIdx(
                  pin && pin.idx >= 0 && pin.idx < selectedGroup.pins.length
                    ? pin.idx
                    : null
                )
              }
              title={
                activeDetailTab === "overlay" && activeOverlayRef
                  ? referenceImageDisplayName(activeOverlayRef)
                  : selectedGroup.footprintName
              }
            />

            <Tabs
              value={activeDetailTab}
              onValueChange={(value) => {
                const next = value === "overlay" ? "overlay" : "inspect";
                setActiveDetailTab(next);
                if (next === "overlay") setSelectedPinIdx(null);
              }}
              className="flex flex-col"
            >
              <TabsList className="grid w-full shrink-0 grid-cols-2">
                <TabsTrigger value="inspect">{t("check.tabInspect")}</TabsTrigger>
                <TabsTrigger value="overlay">{t("check.tabOverlay")}</TabsTrigger>
              </TabsList>
              <TabsContent value="inspect" className="mt-2.5 outline-none">
                <CheckInspectTab
                  group={selectedGroup}
                  groupKey={selectedGroupKey}
                  viewerRef={viewerRef}
                  selectedPinIdx={selectedPinIdx}
                  onSelectedPinIdxChange={setSelectedPinIdx}
                />
              </TabsContent>
              <TabsContent value="overlay" className="mt-2.5 outline-none">
                <div className="flex flex-col gap-3">
                  {!bindingId ? (
                    <Empty className="border border-dashed border-border p-4">
                      <EmptyHeader>
                        <EmptyMedia variant="icon">
                          <IconPlaceholder
                            lucide="Layers"
                            hugeicons="Layers01Icon"
                            remixicon="RiStackLine"
                          />
                        </EmptyMedia>
                        <EmptyTitle>{t("check.overlayUnboundTitle")}</EmptyTitle>
                        <EmptyDescription>
                          {t("check.overlayUnboundDescription")}
                        </EmptyDescription>
                      </EmptyHeader>
                      <EmptyContent>
                        <div className="flex flex-wrap items-center justify-center gap-1.5">
                          <Button
                            type="button"
                            size="sm"
                            onClick={() => createTemplateForGroup(selectedGroup)}
                          >
                            <IconPlaceholder
                              lucide="Plus"
                              hugeicons="PlusSignIcon"
                              remixicon="RiAddLine"
                            />
                            {t("check.createSpec")}
                          </Button>
                        </div>
                      </EmptyContent>
                    </Empty>
                  ) : specLoadError ? (
                    <Alert variant="destructive">
                      <AlertDescription>{specLoadError.text}</AlertDescription>
                    </Alert>
                  ) : specLoading ? (
                    <div className="flex items-center gap-2 text-xs text-muted-foreground">
                      <SpinnerIcon className="size-3.5 animate-spin" />
                      {t("check.specLoading")}
                    </div>
                  ) : overlayImages.length === 0 ? (
                    <Empty className="border border-dashed border-border p-4">
                      <EmptyHeader>
                        <EmptyMedia variant="icon">
                          <IconPlaceholder
                            lucide="Layers"
                            hugeicons="Layers01Icon"
                            remixicon="RiStackLine"
                          />
                        </EmptyMedia>
                        <EmptyTitle>{t("check.overlayNoImagesTitle")}</EmptyTitle>
                        <EmptyDescription>
                          {t("check.overlayNoImagesDescription")}
                        </EmptyDescription>
                      </EmptyHeader>
                      <EmptyContent>
                        <div className="flex flex-wrap items-center justify-center gap-1.5">
                          <Button
                            type="button"
                            size="sm"
                            variant="outline"
                            onClick={() =>
                              editTemplateFromCheck(bindingId, null)
                            }
                          >
                            <IconPlaceholder
                              lucide="Pencil"
                              hugeicons="Edit02Icon"
                              remixicon="RiEditLine"
                            />
                            {t("check.editSpecOverlay")}
                          </Button>
                        </div>
                      </EmptyContent>
                    </Empty>
                  ) : (
                    <>
                      <div className="flex flex-col gap-2">
                        <div className="flex flex-wrap items-baseline justify-between gap-2">
                          <h3 className="text-sm font-medium">
                            {t("check.overlayImagesTitle", {
                              count: overlayImages.length
                            })}
                          </h3>
                        </div>
                        <div className="flex flex-wrap gap-2">
                          {overlayImages.map((ref) => {
                            const src = ws.getImageSrc(bindingId, ref.id);
                            const loading = ws.isImageLoading(bindingId, ref.id);
                            const error = ws.isImageError(bindingId, ref.id);
                            const active = activeOverlayRef?.id === ref.id;
                            return (
                              <button
                                key={ref.id}
                                type="button"
                                title={referenceImageDisplayName(ref)}
                                aria-pressed={active}
                                onClick={() => setOverlayImageId(ref.id)}
                                className={cn(
                                  "flex w-[132px] cursor-pointer flex-col gap-1 border p-1 text-left",
                                  SHADCN_ITEM_RADIUS,
                                  active
                                    ? "border-primary bg-muted/60"
                                    : "border-border bg-card"
                                )}
                              >
                                <span className="flex h-16 w-full items-center justify-center overflow-hidden rounded bg-muted/40">
                                  {src ? (
                                    <img
                                      src={src}
                                      alt={ref.fileName}
                                      className="h-full w-full object-contain"
                                      draggable={false}
                                    />
                                  ) : loading ? (
                                    <SpinnerIcon className="size-3.5 animate-spin text-muted-foreground" />
                                  ) : (
                                    <span className="text-[10px] text-muted-foreground">
                                      {error ? t("check.overlayThumbError") : "—"}
                                    </span>
                                  )}
                                </span>
                                <span className="flex items-center gap-1">
                                  <span className="truncate text-[11px] font-medium">
                                    {referenceImageDisplayName(ref)}
                                  </span>
                                  {active ? (
                                    <Badge variant="outline" className="text-[10px]">
                                      {t("overlay.activeBadge")}
                                    </Badge>
                                  ) : null}
                                </span>
                              </button>
                            );
                          })}
                        </div>
                      </div>

                      <div className="flex flex-wrap items-center justify-between gap-2">
                        <div className="flex items-center gap-2">
                          <Switch
                            checked={showOverlay}
                            aria-label={t("check.overlayShow")}
                            onCheckedChange={setShowOverlay}
                          />
                          <span className="text-xs text-muted-foreground">
                            {t("check.overlayShow")}
                          </span>
                        </div>
                        <Button
                          type="button"
                          size="sm"
                          variant="outline"
                          onClick={() =>
                            editTemplateFromCheck(bindingId, activeOverlayRef?.id ?? null)
                          }
                        >
                          <IconPlaceholder
                            lucide="Pencil"
                            hugeicons="Edit02Icon"
                            remixicon="RiEditLine"
                          />
                          {t("check.editSpecOverlay")}
                        </Button>
                      </div>

                      {activeOverlayRef ? (
                        <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-muted-foreground">
                          <span className="font-mono">
                            {t("check.overlaySummary", {
                              opacity: Math.round(
                                activeOverlayRef.overlayState.opacity * 100
                              ),
                              rotation:
                                activeOverlayRef.overlayState.rotationDeg.toFixed(1),
                              scale: activeOverlayRef.overlayState.scale.toFixed(2),
                              x: activeOverlayRef.overlayState.offsetX.toFixed(2),
                              y: activeOverlayRef.overlayState.offsetY.toFixed(2)
                            })}
                          </span>
                          {activeOverlayRef.overlayState.calibration.imagePoints
                            .length > 0 ||
                          activeOverlayRef.overlayState.calibration.footprintPoints
                            .length > 0 ? (
                            <Badge variant="outline">
                              {t("check.overlayCalibratedBadge")}
                            </Badge>
                          ) : null}
                        </div>
                      ) : null}
                      {activeOverlayError ? (
                        <p className="text-[11px] text-muted-foreground">
                          {t("check.overlayImageError")}
                        </p>
                      ) : activeOverlayLoading ? (
                        <div className="flex items-center gap-2 text-[11px] text-muted-foreground">
                          <SpinnerIcon className="size-3.5 animate-spin" />
                          {t("overlay.loadingImage")}
                        </div>
                      ) : null}

                      {ws.reportStale ? (
                        <Alert>
                          <AlertDescription>{t("check.overlayStaleHint")}</AlertDescription>
                        </Alert>
                      ) : null}

                      <Alert>
                        <AlertDescription>{t("check.overlayReadonlyHint")}</AlertDescription>
                      </Alert>

                      <FieldSet className="gap-2">
                        <FieldLegend variant="label">
                          {t("check.overlayReviewTitle")}
                        </FieldLegend>
                        <FieldDescription>
                          {t("check.overlayReviewDescription")}
                        </FieldDescription>
                        <RadioGroup
                          value={reviewStatus || NO_REVIEW_VALUE}
                          onValueChange={handleReviewStatusChange}
                          className="grid gap-2 sm:grid-cols-2"
                        >
                          {REVIEW_OPTIONS.map((option) => {
                            const radioId = `fc-overlay-review-${
                              option.value || "none"
                            }`;
                            const selected = reviewStatus === option.value;
                            return (
                              <FieldLabel
                                key={option.value || "none"}
                                htmlFor={radioId}
                                className="cursor-pointer"
                              >
                                <Field
                                  orientation="horizontal"
                                  className={cn(
                                    "border border-border bg-card p-2",
                                    SHADCN_ITEM_RADIUS,
                                    selected && "border-primary bg-muted/40"
                                  )}
                                >
                                  <FieldContent>
                                    <FieldTitle>{t(option.labelKey)}</FieldTitle>
                                  </FieldContent>
                                  <RadioGroupItem
                                    value={option.value || NO_REVIEW_VALUE}
                                    id={radioId}
                                  />
                                </Field>
                              </FieldLabel>
                            );
                          })}
                        </RadioGroup>
                        <Field>
                          <FieldLabel htmlFor="fc-overlay-review-note">
                            {t("check.overlayNoteLabel")}
                          </FieldLabel>
                          <Textarea
                            id="fc-overlay-review-note"
                            value={reviewNote}
                            maxLength={FC_MAX_NOTES_CHARS}
                            className="min-h-[80px]"
                            placeholder={t("check.overlayNotePlaceholder")}
                            onChange={(event) =>
                              setOverlayReview(selectedGroupKey, {
                                status: reviewStatus,
                                note: event.target.value
                              })
                            }
                          />
                          <FieldDescription>
                            {t("check.overlayNoteHint")}
                          </FieldDescription>
                        </Field>
                        {reviewStatus || reviewNote.trim() ? (
                          <p className="text-[11px] text-muted-foreground">
                            {t("check.overlayReviewSaved")}
                          </p>
                        ) : null}
                      </FieldSet>
                    </>
                  )}
                </div>
              </TabsContent>
            </Tabs>
          </div>
        </ScrollArea>
      </CardContent>
    </Card>
  ) : (
    <StateCard
      title={t("check.noGroupsTitle")}
      description={t("check.noGroupsDescription")}
    />
  );

  return isWide ? (
    <div className="grid min-h-0 flex-1 grid-cols-[minmax(270px,320px)_minmax(0,1fr)] grid-rows-[minmax(0,1fr)] gap-3">
      {listCard}
      {detailCard}
    </div>
  ) : (
    <Tabs
      value={narrowCheckTab}
      onValueChange={(value) =>
        setNarrowCheckTab(value === "detail" ? "detail" : "list")
      }
      className="flex min-h-0 flex-1 flex-col"
    >
      <TabsList className="grid w-full shrink-0 grid-cols-2">
        <TabsTrigger value="list">{t("tabs.checkList")}</TabsTrigger>
        <TabsTrigger value="detail">{t("tabs.checkDetail")}</TabsTrigger>
      </TabsList>
      <TabsContent
        value="list"
        forceMount
        className="mt-2.5 min-h-0 flex-1 flex-col data-[state=inactive]:hidden data-[state=active]:flex"
      >
        {listCard}
      </TabsContent>
      <TabsContent
        value="detail"
        forceMount
        className="mt-2.5 min-h-0 flex-1 flex-col data-[state=inactive]:hidden data-[state=active]:flex"
      >
        {detailCard}
      </TabsContent>
    </Tabs>
  );
}
