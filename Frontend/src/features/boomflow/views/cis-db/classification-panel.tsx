import { useMemo, useState } from "react";
import { useTranslation } from "react-i18next";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@/components/ui/empty";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import { Item, ItemActions, ItemContent, ItemDescription, ItemGroup, ItemTitle } from "@/components/ui/item";
import { ScrollArea } from "@/components/ui/scroll-area";
import type { CisClassificationRow } from "@/features/boomflow/types";
import { cn } from "@/lib/utils";

interface ClassificationPanelProps {
  rows: CisClassificationRow[];
  tableCount: number;
  loading: boolean;
  error: string | null;
  selectedClassificationId: number | null;
  onSelectClassification: (row: CisClassificationRow) => void;
}

export function CisClassificationPanel({
  rows,
  tableCount,
  loading,
  error,
  selectedClassificationId,
  onSelectClassification
}: ClassificationPanelProps) {
  const { t } = useTranslation("cis-db");
  const [search, setSearch] = useState("");

  const filteredRows = useMemo(() => {
    const keyword = search.trim().toLowerCase();
    if (!keyword) return rows;
    return rows.filter((row) =>
      [
        row.materialName,
        row.majorCategory,
        row.minorCategory,
        row.codePrefix,
        row.databaseTable,
        row.nasDir ?? "",
        row.remark ?? ""
      ].some((field) => field.toLowerCase().includes(keyword))
    );
  }, [rows, search]);

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      <div className="flex shrink-0 flex-col gap-2 border-b border-border p-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="text-sm font-medium">{t("classificationTitle")}</div>
          <Badge variant="secondary">
            {t("classificationCount", { rows: rows.length, tables: tableCount })}
          </Badge>
        </div>
        <Input
          value={search}
          aria-label={t("classificationSearchPlaceholder")}
          placeholder={t("classificationSearchPlaceholder")}
          onChange={(event) => setSearch(event.target.value)}
        />
      </div>

      {error ? (
        <Alert variant="destructive" className="m-3 w-auto shrink-0">
          <AlertTitle>{t("classificationErrorTitle")}</AlertTitle>
          <AlertDescription className="break-words text-xs">{error}</AlertDescription>
        </Alert>
      ) : null}

      {loading ? (
        <div className="flex shrink-0 items-center gap-2 p-3 text-sm text-muted-foreground">
          <IconPlaceholder
            lucide="Loader2"
            hugeicons="Loading03Icon"
            remixicon="RiLoader4Line"
            className="size-4 animate-spin"
          />
          {t("classificationLoading")}
        </div>
      ) : null}

      {!loading && !error && rows.length === 0 ? (
        <Empty className="flex-1 p-6">
          <EmptyHeader>
            <EmptyTitle>{t("classificationTitle")}</EmptyTitle>
            <EmptyDescription>{t("classificationEmpty")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : null}

      {!loading && !error && rows.length > 0 && filteredRows.length === 0 ? (
        <Empty className="flex-1 p-6">
          <EmptyHeader>
            <EmptyDescription>{t("classificationEmpty")}</EmptyDescription>
          </EmptyHeader>
        </Empty>
      ) : null}

      {!loading && !error && filteredRows.length > 0 ? (
        <ScrollArea className="min-h-0 flex-1" viewportClassName="[&>div]:!block p-1">
          <ItemGroup className="gap-1">
            {filteredRows.map((row) => {
              const missingTable = !row.actualTable;
              const selected = !missingTable && selectedClassificationId === row.id;
              return (
                <Item
                  key={row.id}
                  asChild
                  variant={selected ? "muted" : "outline"}
                  size="sm"
                  className={cn(
                    "cursor-pointer text-left",
                    selected && "ring-1 ring-primary",
                    missingTable && "cursor-not-allowed opacity-60"
                  )}
                >
                  <button
                    type="button"
                    disabled={missingTable}
                    title={missingTable ? t("classificationMissingTable") : undefined}
                    onClick={() => {
                      if (row.actualTable) onSelectClassification(row);
                    }}
                  >
                    <ItemContent className="min-w-0">
                      <ItemTitle className="flex flex-wrap items-center gap-1.5">
                        <span className="truncate">{row.materialName}</span>
                        <Badge variant="outline">{row.codePrefix}</Badge>
                      </ItemTitle>
                      <ItemDescription className="truncate">
                        {row.majorCategory} / {row.minorCategory} · {row.databaseTable}
                      </ItemDescription>
                      <ItemDescription className="truncate">
                        NAS: {row.nasDir || t("classificationNoNas")}
                      </ItemDescription>
                      {row.remark ? (
                        <ItemDescription
                          className="truncate"
                          title={row.remark}
                        >
                          {t("classificationRemark", { remark: row.remark })}
                        </ItemDescription>
                      ) : null}
                    </ItemContent>
                    <ItemActions>
                      {missingTable ? (
                        <Badge variant="destructive">{t("classificationMissingTable")}</Badge>
                      ) : (
                        <IconPlaceholder
                          lucide="ChevronRight"
                          hugeicons="ArrowRight01Icon"
                          remixicon="RiArrowRightSLine"
                        />
                      )}
                    </ItemActions>
                  </button>
                </Item>
              );
            })}
          </ItemGroup>
        </ScrollArea>
      ) : null}
    </div>
  );
}
