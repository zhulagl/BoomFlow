import { useTranslation } from "react-i18next";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger
} from "@/components/ui/dropdown-menu";
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow
} from "@/components/ui/table";
import { SHADCN_PANEL_RADIUS } from "@/features/boomflow/constants";
import type { CisTableInfo, CisTableQueryResponse } from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

import type { CisExportFormat } from "./cis-db-export";

const PAGE_SIZE_OPTIONS = [20, 50, 100] as const;

interface BrowsePanelProps {
  profileId: string | null;
  selectedTable: string | null;
  tables: CisTableInfo[];
  query: CisTableQueryResponse | null;
  loading: boolean;
  error: string | null;
  searchInput: string;
  onSearchInputChange: (value: string) => void;
  onSearchSubmit: () => void;
  sortBy: string | null;
  sortDir: "asc" | "desc";
  onChangeTable: (table: string) => void;
  onChangePage: (page: number) => void;
  onChangePageSize: (size: number) => void;
  onToggleSort: (column: string) => void;
  onRefresh: () => void;
  canEnter: boolean;
  entryDisabledReason: string | null;
  onOpenEntry: () => void;
  exporting: boolean;
  onExport: (format: CisExportFormat) => void;
}

export function CisBrowsePanel({
  profileId,
  selectedTable,
  tables,
  query,
  loading,
  error,
  searchInput,
  onSearchInputChange,
  onSearchSubmit,
  sortBy,
  sortDir,
  onChangeTable,
  onChangePage,
  onChangePageSize,
  onToggleSort,
  onRefresh,
  canEnter,
  entryDisabledReason,
  onOpenEntry,
  exporting,
  onExport
}: BrowsePanelProps) {
  const { t } = useTranslation("cis-db");
  const hasTable = Boolean(selectedTable);
  const controlsDisabled = !profileId || tables.length === 0;
  const canExport = Boolean(query && query.total > 0) && !loading && !exporting;

  const totalPages = query
    ? Math.max(1, Math.ceil(query.total / Math.max(1, query.pageSize)))
    : 1;

  return (
    <div className="flex min-h-0 min-w-0 flex-1 flex-col gap-2">
      <form
        className="flex shrink-0 flex-wrap items-center gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          onSearchSubmit();
        }}
      >
        <Select
          value={selectedTable ?? ""}
          disabled={controlsDisabled || loading}
          onValueChange={(value) => {
            if (value) onChangeTable(value);
          }}
        >
          <SelectTrigger className="w-full sm:w-48" aria-label={t("browseTableLabel")}>
            <SelectValue placeholder={t("browseTableLabel")} />
          </SelectTrigger>
          <SelectContent>
            {tables.map((table) => (
              <SelectItem key={table.name} value={table.name}>
                {table.name}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
        <Input
          value={searchInput}
          disabled={!hasTable}
          aria-label={t("browseSearchPlaceholder")}
          placeholder={t("browseSearchPlaceholder")}
          className="min-w-40 flex-1"
          onChange={(event) => onSearchInputChange(event.target.value)}
        />
        <Button type="submit" size="default" disabled={!hasTable || loading}>
          <IconPlaceholder lucide="Search" hugeicons="SearchIcon" remixicon="RiSearchLine" />
          {t("browseSearchLabel")}
        </Button>
        <Button
          type="button"
          variant="outline"
          size="icon"
          disabled={!hasTable || loading}
          aria-label={t("browseRefresh")}
          title={t("browseRefresh")}
          onClick={onRefresh}
        >
          <IconPlaceholder
            lucide="RefreshCw"
            hugeicons="Refresh01Icon"
            remixicon="RiRefreshLine"
            className={loading ? "animate-spin" : undefined}
          />
        </Button>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              type="button"
              variant="outline"
              size="default"
              disabled={!canExport}
              title={t("browseExportHint")}
            >
              <IconPlaceholder
                lucide={exporting ? "Loader2" : "Download"}
                hugeicons={exporting ? "Loading03Icon" : "Download01Icon"}
                remixicon={exporting ? "RiLoader4Line" : "RiDownload2Line"}
                className={exporting ? "animate-spin" : undefined}
              />
              {t("browseExport")}
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end" className="w-64">
            <DropdownMenuItem disabled={!canExport} onSelect={() => onExport("csv")}>
              <IconPlaceholder
                lucide="FileText"
                hugeicons="File02Icon"
                remixicon="RiFileTextLine"
              />
              {t("browseExportCsv", { total: query?.total ?? 0 })}
            </DropdownMenuItem>
            <DropdownMenuItem disabled={!canExport} onSelect={() => onExport("xlsx")}>
              <IconPlaceholder
                lucide="FileSpreadsheet"
                hugeicons="Invoice01Icon"
                remixicon="RiFileExcel2Line"
              />
              {t("browseExportXlsx", { total: query?.total ?? 0 })}
            </DropdownMenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <Button
          type="button"
          size="default"
          disabled={!canEnter}
          title={entryDisabledReason ?? undefined}
          aria-label={t("entry.open")}
          onClick={onOpenEntry}
        >
          <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
          {t("entry.open")}
        </Button>
      </form>

      {error ? (
        <Alert variant="destructive" className="shrink-0">
          <AlertTitle>{t("browseErrorTitle")}</AlertTitle>
          <AlertDescription className="break-words text-xs">{error}</AlertDescription>
        </Alert>
      ) : !hasTable ? (
        <Empty className={cn("flex-1 border border-dashed border-border", SHADCN_PANEL_RADIUS)}>
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconPlaceholder
                lucide="Database"
                hugeicons="DatabaseIcon"
                remixicon="RiDatabase2Line"
              />
            </EmptyMedia>
            <EmptyTitle>{t("browseEmptyTitle")}</EmptyTitle>
            <EmptyDescription>{t("browseEmptyDescription")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : loading && !query ? (
        <Empty className={cn("flex-1 border border-dashed border-border", SHADCN_PANEL_RADIUS)}>
          <EmptyHeader>
            <EmptyMedia variant="icon">
              <IconPlaceholder
                lucide="Loader2"
                hugeicons="Loading03Icon"
                remixicon="RiLoader4Line"
                className="animate-spin"
              />
            </EmptyMedia>
            <EmptyTitle>{t("browseLoading")}</EmptyTitle>
          </EmptyHeader>
        </Empty>
      ) : query ? (
        <>
          <ScrollArea
            orientation="both"
            className={cn(
              "min-h-0 flex-1 border border-border",
              SHADCN_PANEL_RADIUS,
              loading && "opacity-60"
            )}
            viewportClassName="[&>div]:!block"
          >
            <Table className="w-max min-w-full">
              <TableHeader>
                <TableRow>
                  {query.columns.map((column) => {
                    const sorted = sortBy === column.name;
                    return (
                      <TableHead
                        key={column.name}
                        className="whitespace-nowrap"
                        title={
                          column.comment
                            ? `${column.columnType}\n${column.comment}`
                            : column.columnType
                        }
                        aria-sort={
                          sorted ? (sortDir === "asc" ? "ascending" : "descending") : "none"
                        }
                      >
                        <button
                          type="button"
                          className="inline-flex items-center gap-1 whitespace-nowrap text-left font-medium hover:text-foreground"
                          title={sorted ? t(sortDir === "asc" ? "browseSortDesc" : "browseSortAsc") : t("browseSortAsc")}
                          onClick={() => onToggleSort(column.name)}
                        >
                          <span>{column.name}</span>
                          {sorted ? (
                            <IconPlaceholder
                              lucide={sortDir === "asc" ? "ArrowUp" : "ArrowDown"}
                              hugeicons={sortDir === "asc" ? "ArrowUp01Icon" : "ArrowDown01Icon"}
                              remixicon={sortDir === "asc" ? "RiArrowUpSLine" : "RiArrowDownSLine"}
                              className="size-3.5"
                            />
                          ) : null}
                        </button>
                      </TableHead>
                    );
                  })}
                </TableRow>
              </TableHeader>
              <TableBody>
                {query.rows.length === 0 ? (
                  <TableRow>
                    <TableCell
                      colSpan={Math.max(1, query.columns.length)}
                      className="h-24 text-center text-muted-foreground"
                    >
                      {t("browseNoRows")}
                    </TableCell>
                  </TableRow>
                ) : (
                  query.rows.map((row, rowIndex) => (
                    <TableRow key={row["ID"] ?? `${query.page}-${rowIndex}`}>
                      {query.columns.map((column) => {
                        const value = row[column.name];
                        return (
                          <TableCell
                            key={column.name}
                            className="max-w-72 truncate whitespace-nowrap font-mono text-xs"
                            title={value ?? undefined}
                          >
                            {value === null || value === undefined ? (
                              <span className="text-muted-foreground">{t("browseNull")}</span>
                            ) : (
                              value
                            )}
                          </TableCell>
                        );
                      })}
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </ScrollArea>

          <div className="flex shrink-0 flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
              <span>
                {t("browseSummary", {
                  total: query.total,
                  page: query.page,
                  pages: totalPages,
                  columns: query.columns.length
                })}
              </span>
              <Badge variant="outline">
                {t("browseCharset", { charset: query.charset.toUpperCase() })}
              </Badge>
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Select
                value={String(query.pageSize)}
                disabled={loading}
                onValueChange={(value) => onChangePageSize(Number(value))}
              >
                <SelectTrigger
                  size="sm"
                  className="w-auto"
                  aria-label={t("pageSize", { size: query.pageSize })}
                >
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {PAGE_SIZE_OPTIONS.map((size) => (
                    <SelectItem key={size} value={String(size)}>
                      {t("pageSize", { size })}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
              <span className="text-xs text-muted-foreground">
                {query.page} / {totalPages}
              </span>
              <Button
                type="button"
                variant="outline"
                size="icon-sm"
                disabled={loading || query.page <= 1}
                aria-label={t("pagePrev")}
                title={t("pagePrev")}
                onClick={() => onChangePage(query.page - 1)}
              >
                <IconPlaceholder
                  lucide="ChevronLeft"
                  hugeicons="ArrowLeft01Icon"
                  remixicon="RiArrowLeftSLine"
                />
              </Button>
              <Button
                type="button"
                variant="outline"
                size="icon-sm"
                disabled={loading || query.page >= totalPages}
                aria-label={t("pageNext")}
                title={t("pageNext")}
                onClick={() => onChangePage(query.page + 1)}
              >
                <IconPlaceholder
                  lucide="ChevronRight"
                  hugeicons="ArrowRight01Icon"
                  remixicon="RiArrowRightSLine"
                />
              </Button>
            </div>
          </div>
        </>
      ) : (
        <Empty className={cn("flex-1 border border-dashed border-border", SHADCN_PANEL_RADIUS)}>
          <EmptyHeader>
            <EmptyTitle>{t("browseEmptyTitle")}</EmptyTitle>
            <EmptyDescription>{t("browseEmptyDescription")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}
    </div>
  );
}
