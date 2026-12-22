import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle
} from "@/components/ui/empty";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import { SHADCN_PANEL_RADIUS } from "@/features/boomflow/constants";
import type {
  CisClassificationResponse,
  CisClassificationRow,
  CisConnectionInfo,
  CisProfileInfo,
  CisTableQueryResponse
} from "@/features/boomflow/types";
import { formatResolvedError, resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

import { CisBrowsePanel } from "./browse-panel";
import { exportCisTableFile } from "./cis-db-export";
import type { CisExportFormat } from "./cis-db-export";
import { CisClassificationPanel } from "./classification-panel";
import { CisGateEntryDialog } from "./gate-entry-dialog";
import { CisProfileDialog } from "./profile-dialog";
import { CisStorageSettingsDialog } from "./storage-settings-dialog";

const SELECTED_PROFILE_STORAGE_KEY = "boomflow.cisDb.selectedProfileId";
const DEFAULT_PAGE_SIZE = 50;

type MobileTab = "classification" | "browse";

export function CisDbView() {
  const { t } = useTranslation("cis-db");

  const [profiles, setProfiles] = useState<CisProfileInfo[]>([]);
  const [profilesLoading, setProfilesLoading] = useState(true);
  const [profileError, setProfileError] = useState<string | null>(null);
  const [selectedProfileId, setSelectedProfileId] = useState("");

  const [classification, setClassification] = useState<CisClassificationResponse | null>(null);
  const [classificationLoading, setClassificationLoading] = useState(false);
  const [classificationError, setClassificationError] = useState<string | null>(null);
  const classificationRequestRef = useRef(0);

  const [selectedTable, setSelectedTable] = useState<string | null>(null);
  const [selectedClassificationId, setSelectedClassificationId] = useState<number | null>(null);
  const [entryOpen, setEntryOpen] = useState(false);
  const [query, setQuery] = useState<CisTableQueryResponse | null>(null);
  const [queryLoading, setQueryLoading] = useState(false);
  const [queryError, setQueryError] = useState<string | null>(null);
  const [searchInput, setSearchInput] = useState("");
  const [appliedSearch, setAppliedSearch] = useState("");
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(DEFAULT_PAGE_SIZE);
  const [sortBy, setSortBy] = useState<string | null>(null);
  const [sortDir, setSortDir] = useState<"asc" | "desc">("asc");
  const [queryReloadToken, setQueryReloadToken] = useState(0);
  const [exporting, setExporting] = useState(false);
  const queryRequestRef = useRef(0);

  const [connectionInfo, setConnectionInfo] = useState<CisConnectionInfo | null>(null);
  const [connectionError, setConnectionError] = useState<string | null>(null);
  const [testing, setTesting] = useState(false);
  const testRequestRef = useRef(0);

  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingProfile, setEditingProfile] = useState<CisProfileInfo | null>(null);
  const [storageSettingsOpen, setStorageSettingsOpen] = useState(false);
  const [mobileTab, setMobileTab] = useState<MobileTab>("classification");

  const selectedProfile = useMemo(
    () => profiles.find((profile) => profile.id === selectedProfileId) ?? null,
    [profiles, selectedProfileId]
  );
  const selectedClassification = useMemo(
    () =>
      classification?.rows.find((row) => row.id === selectedClassificationId) ?? null,
    [classification, selectedClassificationId]
  );
  const isReadOnlyProfile = selectedProfile?.readOnly ?? true;

  const loadClassification = useCallback(async (profileId: string) => {
    const requestId = ++classificationRequestRef.current;
    setClassificationLoading(true);
    setClassificationError(null);
    try {
      const response = await boomflowApi.cisDbGetClassificationTree({ profileId });
      if (requestId !== classificationRequestRef.current) return;
      setClassification(response);
    } catch (error) {
      if (requestId !== classificationRequestRef.current) return;
      setClassification(null);
      setClassificationError(
        formatResolvedError(resolveError(error, "CIS_DB_CLASSIFICATION_FAILED"))
      );
    } finally {
      if (requestId === classificationRequestRef.current) {
        setClassificationLoading(false);
      }
    }
  }, []);

  const resetBrowseState = useCallback(() => {
    setSelectedTable(null);
    setSelectedClassificationId(null);
    setEntryOpen(false);
    setQuery(null);
    setQueryError(null);
    setQueryLoading(false);
    setSearchInput("");
    setAppliedSearch("");
    setPage(1);
    setSortBy(null);
    setSortDir("asc");
  }, []);

  const selectProfile = useCallback(
    (profileId: string) => {
      setSelectedProfileId(profileId);
      try {
        if (profileId) {
          localStorage.setItem(SELECTED_PROFILE_STORAGE_KEY, profileId);
        } else {
          localStorage.removeItem(SELECTED_PROFILE_STORAGE_KEY);
        }
      } catch {
        // ignore storage errors
      }
      testRequestRef.current += 1;
      setTesting(false);
      setConnectionInfo(null);
      setConnectionError(null);
      setMobileTab("classification");
      resetBrowseState();
      classificationRequestRef.current += 1;
      setClassification(null);
      setClassificationError(null);
      setClassificationLoading(false);
      if (profileId) {
        void loadClassification(profileId);
      }
    },
    [loadClassification, resetBrowseState]
  );

  useEffect(() => {
    let cancelled = false;
    setProfilesLoading(true);
    setProfileError(null);
    boomflowApi
      .cisDbListProfiles()
      .then((list) => {
        if (cancelled) return;
        setProfiles(list);
        let remembered = "";
        try {
          remembered = localStorage.getItem(SELECTED_PROFILE_STORAGE_KEY) ?? "";
        } catch {
          remembered = "";
        }
        const initialId = list.find((profile) => profile.id === remembered)?.id ?? list[0]?.id ?? "";
        if (initialId) {
          selectProfile(initialId);
        } else {
          setSelectedProfileId("");
          try {
            localStorage.removeItem(SELECTED_PROFILE_STORAGE_KEY);
          } catch {
            // ignore storage errors
          }
        }
      })
      .catch((error) => {
        if (cancelled) return;
        setProfileError(formatResolvedError(resolveError(error, "CIS_DB_PROFILES_FAILED")));
      })
      .finally(() => {
        if (!cancelled) setProfilesLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [selectProfile]);

  useEffect(() => {
    return () => {
      classificationRequestRef.current += 1;
      queryRequestRef.current += 1;
      testRequestRef.current += 1;
    };
  }, []);

  useEffect(() => {
    if (!selectedProfileId || !selectedTable) {
      setQuery(null);
      setQueryLoading(false);
      setQueryError(null);
      return;
    }
    const requestId = ++queryRequestRef.current;
    setQueryLoading(true);
    setQueryError(null);
    boomflowApi
      .cisDbQueryTable({
        profileId: selectedProfileId,
        table: selectedTable,
        page,
        pageSize,
        search: appliedSearch || undefined,
        sortBy: sortBy ?? undefined,
        sortDir
      })
      .then((response) => {
        if (requestId !== queryRequestRef.current) return;
        setQuery(response);
      })
      .catch((error) => {
        if (requestId !== queryRequestRef.current) return;
        setQuery(null);
        setQueryError(formatResolvedError(resolveError(error, "CIS_DB_QUERY_FAILED")));
      })
      .finally(() => {
        if (requestId === queryRequestRef.current) {
          setQueryLoading(false);
        }
      });
    return () => {
      queryRequestRef.current += 1;
    };
  }, [
    selectedProfileId,
    selectedTable,
    page,
    pageSize,
    appliedSearch,
    sortBy,
    sortDir,
    queryReloadToken
  ]);

  const handleSelectTable = useCallback(
    (table: string) => {
      setMobileTab("browse");
      if (table === selectedTable) return;
      setSelectedTable(table);
      setSearchInput("");
      setAppliedSearch("");
      setPage(1);
      setSortBy(null);
      setSortDir("asc");
      setQuery(null);
      setQueryError(null);
      setQueryLoading(true);
    },
    [selectedTable]
  );

  const handleSelectClassification = useCallback(
    (row: CisClassificationRow) => {
      if (!row.actualTable) return;
      setSelectedClassificationId(row.id);
      handleSelectTable(row.actualTable);
    },
    [handleSelectTable]
  );

  const handleChangeTable = useCallback(
    (table: string) => {
      const matches =
        classification?.rows.filter((row) => row.actualTable === table) ?? [];
      setSelectedClassificationId(matches.length === 1 ? matches[0].id : null);
      handleSelectTable(table);
    },
    [classification, handleSelectTable]
  );

  const handleSearchSubmit = useCallback(() => {
    setPage(1);
    setAppliedSearch(searchInput.trim());
    setQueryReloadToken((value) => value + 1);
  }, [searchInput]);

  const handleRefresh = useCallback(() => {
    setQueryReloadToken((value) => value + 1);
  }, []);

  const canOpenEntry = Boolean(
    selectedProfile &&
      !selectedProfile.readOnly &&
      selectedClassification &&
      selectedTable &&
      selectedClassification.actualTable === selectedTable
  );
  const entryDisabledReason = !selectedProfile
    ? t("entry.openDisabledNoTable")
    : selectedProfile.readOnly
      ? t("entry.openDisabledReadOnly")
      : !selectedTable
        ? t("entry.openDisabledNoTable")
        : !selectedClassification ||
            selectedClassification.actualTable !== selectedTable
          ? t("entry.openDisabledNoClassification")
          : null;

  const handleOpenEntry = useCallback(() => {
    if (!canOpenEntry) return;
    setEntryOpen(true);
  }, [canOpenEntry]);

  const handleEntryCommitted = useCallback(() => {
    handleRefresh();
  }, [handleRefresh]);

  const handleToggleSort = useCallback(
    (column: string) => {
      setPage(1);
      if (sortBy === column) {
        setSortDir((direction) => (direction === "asc" ? "desc" : "asc"));
      } else {
        setSortBy(column);
        setSortDir("asc");
      }
    },
    [sortBy]
  );

  const handleChangePage = useCallback((nextPage: number) => {
    setPage(Math.max(1, nextPage));
  }, []);

  const handleChangePageSize = useCallback((nextSize: number) => {
    setPageSize(nextSize);
    setPage(1);
  }, []);

  const handleExportTable = useCallback(
    async (format: CisExportFormat) => {
      if (!selectedProfileId || !selectedTable || exporting) return;
      setExporting(true);
      try {
        const response = await boomflowApi.cisDbExportTable({
          profileId: selectedProfileId,
          table: selectedTable,
          search: appliedSearch || undefined,
          sortBy: sortBy ?? undefined,
          sortDir
        });
        const result = await exportCisTableFile({ response, format });
        if (!result.saved) return;
        toast.success(
          t("toast.exportSuccess", {
            count: result.rowCount,
            file: result.path ?? result.fileName
          })
        );
      } catch (error) {
        toast.error(formatResolvedError(resolveError(error, "CIS_DB_EXPORT_FAILED")));
      } finally {
        setExporting(false);
      }
    },
    [appliedSearch, exporting, selectedProfileId, selectedTable, sortBy, sortDir, t]
  );

  const handleTestConnection = useCallback(async () => {
    if (!selectedProfile) {
      toast.error(t("noProfileSelected"));
      return;
    }
    const requestId = ++testRequestRef.current;
    setTesting(true);
    setConnectionInfo(null);
    setConnectionError(null);
    try {
      const info = await boomflowApi.cisDbTestConnection({ profileId: selectedProfile.id });
      if (requestId !== testRequestRef.current) return;
      setConnectionInfo(info);
      toast.success(t("toast.testSuccess"));
    } catch (error) {
      if (requestId !== testRequestRef.current) return;
      setConnectionError(formatResolvedError(resolveError(error, "CIS_DB_TEST_FAILED")));
      toast.error(t("toast.testFailed"));
    } finally {
      if (requestId === testRequestRef.current) {
        setTesting(false);
      }
    }
  }, [selectedProfile, t]);

  const openCreateProfile = useCallback(() => {
    setEditingProfile(null);
    setDialogOpen(true);
  }, []);

  const openEditProfile = useCallback(() => {
    if (!selectedProfile) return;
    setEditingProfile(selectedProfile);
    setDialogOpen(true);
  }, [selectedProfile]);

  const handleProfileSaved = useCallback(
    (saved: CisProfileInfo) => {
      setProfiles((prev) => {
        if (prev.some((profile) => profile.id === saved.id)) {
          return prev.map((profile) => (profile.id === saved.id ? saved : profile));
        }
        return [...prev, saved];
      });
      selectProfile(saved.id);
    },
    [selectProfile]
  );

  const handleProfileDeleted = useCallback(
    (deletedId: string) => {
      const remaining = profiles.filter((profile) => profile.id !== deletedId);
      setProfiles(remaining);
      if (selectedProfileId === deletedId) {
        selectProfile(remaining[0]?.id ?? "");
      }
    },
    [profiles, selectedProfileId, selectProfile]
  );

  const classificationPanel = (
    <CisClassificationPanel
      rows={classification?.rows ?? []}
      tableCount={classification?.tables.length ?? 0}
      loading={classificationLoading}
      error={classificationError}
      selectedClassificationId={selectedClassificationId}
      onSelectClassification={handleSelectClassification}
    />
  );

  const browsePanel = (
    <CisBrowsePanel
      profileId={selectedProfileId || null}
      selectedTable={selectedTable}
      tables={classification?.tables ?? []}
      query={query}
      loading={queryLoading}
      error={queryError}
      searchInput={searchInput}
      onSearchInputChange={setSearchInput}
      onSearchSubmit={handleSearchSubmit}
      sortBy={sortBy}
      sortDir={sortDir}
      onChangeTable={handleChangeTable}
      onChangePage={handleChangePage}
      onChangePageSize={handleChangePageSize}
      onToggleSort={handleToggleSort}
      onRefresh={handleRefresh}
      canEnter={canOpenEntry}
      entryDisabledReason={entryDisabledReason}
      onOpenEntry={handleOpenEntry}
      exporting={exporting}
      onExport={(format) => void handleExportTable(format)}
    />
  );

  return (
    <Card className="flex min-h-0 w-full min-w-0 flex-1 flex-col">
      <CardHeader className="shrink-0 gap-1.5">
        <CardTitle className="flex flex-wrap items-center gap-2 text-base">
          <IconPlaceholder lucide="Database" hugeicons="DatabaseIcon" remixicon="RiDatabase2Line" />
          {t("title")}
          <Badge variant={isReadOnlyProfile ? "secondary" : "default"}>
            <IconPlaceholder
              lucide={isReadOnlyProfile ? "Lock" : "Plus"}
              hugeicons={isReadOnlyProfile ? "LockIcon" : "PlusSignIcon"}
              remixicon={isReadOnlyProfile ? "RiLockLine" : "RiAddLine"}
            />
            {isReadOnlyProfile ? t("readOnlyBadge") : t("writableBadge")}
          </Badge>
        </CardTitle>
        <CardDescription>{t("description")}</CardDescription>
      </CardHeader>

      <CardContent className="flex min-h-0 flex-1 flex-col gap-3">
        <div className="flex shrink-0 flex-wrap items-center gap-2">
          <Select
            value={selectedProfileId}
            disabled={profiles.length === 0}
            onValueChange={(value) => {
              if (value) selectProfile(value);
            }}
          >
            <SelectTrigger className="min-w-44 flex-1 sm:max-w-64" aria-label={t("profileLabel")}>
              <SelectValue placeholder={t("profilePlaceholder")} />
            </SelectTrigger>
            <SelectContent>
              {profiles.map((profile) => (
                <SelectItem key={profile.id} value={profile.id}>
                  {profile.name} · {profile.host}:{profile.port}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button type="button" size="default" onClick={openCreateProfile}>
            <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
            {t("newProfile")}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="icon"
            disabled={!selectedProfile}
            aria-label={t("editProfile")}
            title={t("editProfile")}
            onClick={openEditProfile}
          >
            <IconPlaceholder lucide="Pencil" hugeicons="PencilEdit01Icon" remixicon="RiEditLine" />
          </Button>
          <Button
            type="button"
            variant="outline"
            size="default"
            disabled={!selectedProfile || testing}
            onClick={() => void handleTestConnection()}
          >
            <IconPlaceholder
              lucide={testing ? "Loader2" : "Database"}
              hugeicons={testing ? "Loading03Icon" : "DatabaseIcon"}
              remixicon={testing ? "RiLoader4Line" : "RiDatabase2Line"}
              className={testing ? "animate-spin" : undefined}
            />
            {testing ? t("testing") : t("testConnection")}
          </Button>
          <Button
            type="button"
            variant="outline"
            size="default"
            onClick={() => setStorageSettingsOpen(true)}
          >
            <IconPlaceholder
              lucide="SettingsIcon"
              hugeicons="SettingsIcon"
              remixicon="RiSettingsLine"
            />
            {t("storageSettings.open")}
          </Button>
        </div>

        {profileError ? (
          <Alert variant="destructive" className="shrink-0">
            <AlertTitle>{t("profileLoadFailed")}</AlertTitle>
            <AlertDescription className="break-words text-xs">{profileError}</AlertDescription>
          </Alert>
        ) : null}

        {connectionError ? (
          <Alert variant="destructive" className="shrink-0">
            <AlertTitle>{t("connectionFailed")}</AlertTitle>
            <AlertDescription className="break-words text-xs">{connectionError}</AlertDescription>
          </Alert>
        ) : null}

        {connectionInfo ? (
          <Alert className="shrink-0">
            <AlertTitle className="flex flex-wrap items-center gap-2">
              <IconPlaceholder
                lucide="CheckCircle2"
                hugeicons="CheckmarkCircle01Icon"
                remixicon="RiCheckboxCircleLine"
                className="size-4"
              />
              {t("connectionOkTitle", { version: connectionInfo.serverVersion })}
            </AlertTitle>
            <AlertDescription className="flex flex-col gap-1.5">
              <span className="break-words">
                {t("connectionSummary", {
                  user: connectionInfo.currentUser,
                  database: connectionInfo.database,
                  charset: connectionInfo.databaseCharset || "?"
                })}
              </span>
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="text-xs">{t("connectionGrants")}:</span>
                <Badge variant={connectionInfo.canInsert ? "secondary" : "outline"}>
                  {t("grantInsert")} ·{" "}
                  {connectionInfo.canInsert ? t("grantEnabled") : t("grantDisabled")}
                </Badge>
                <Badge variant={connectionInfo.canUpdate ? "secondary" : "outline"}>
                  {t("grantUpdate")} ·{" "}
                  {connectionInfo.canUpdate ? t("grantEnabled") : t("grantDisabled")}
                </Badge>
                <Badge variant={connectionInfo.canDelete ? "secondary" : "outline"}>
                  {t("grantDelete")} ·{" "}
                  {connectionInfo.canDelete ? t("grantEnabled") : t("grantDisabled")}
                </Badge>
              </div>
              <span className="text-xs">
                {isReadOnlyProfile
                  ? t("profileReadOnlyHint")
                  : t("profileWritableHint")}
              </span>
            </AlertDescription>
          </Alert>
        ) : null}

        {profilesLoading ? (
          <Empty className="flex-1">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <IconPlaceholder
                  lucide="Loader2"
                  hugeicons="Loading03Icon"
                  remixicon="RiLoader4Line"
                  className="animate-spin"
                />
              </EmptyMedia>
              <EmptyTitle>{t("profileLoading")}</EmptyTitle>
            </EmptyHeader>
          </Empty>
        ) : !selectedProfile ? (
          <Empty className={cn("flex-1 border border-dashed border-border", SHADCN_PANEL_RADIUS)}>
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <IconPlaceholder
                  lucide="Database"
                  hugeicons="DatabaseIcon"
                  remixicon="RiDatabase2Line"
                />
              </EmptyMedia>
              <EmptyTitle>{t("noProfilesTitle")}</EmptyTitle>
              <EmptyDescription>{t("noProfilesDescription")}</EmptyDescription>
            </EmptyHeader>
            <EmptyContent>
              <Button type="button" size="default" onClick={openCreateProfile}>
                <IconPlaceholder lucide="Plus" hugeicons="PlusSignIcon" remixicon="RiAddLine" />
                {t("createProfile")}
              </Button>
            </EmptyContent>
          </Empty>
        ) : (
          <>
            <div className="hidden min-h-0 flex-1 gap-3 md:flex">
              <div
                className={cn(
                  "flex min-h-0 w-72 shrink-0 flex-col border border-border bg-muted/20 lg:w-80",
                  SHADCN_PANEL_RADIUS
                )}
              >
                {classificationPanel}
              </div>
              <div className="flex min-h-0 min-w-0 flex-1 flex-col">{browsePanel}</div>
            </div>

            <div className="flex min-h-0 flex-1 flex-col md:hidden">
              <Tabs
                value={mobileTab}
                onValueChange={(value) => setMobileTab(value === "browse" ? "browse" : "classification")}
                className="flex min-h-0 flex-1 flex-col gap-2"
              >
                <TabsList className="grid w-full shrink-0 grid-cols-2">
                  <TabsTrigger value="classification">{t("tabsClassification")}</TabsTrigger>
                  <TabsTrigger value="browse">{t("tabsBrowse")}</TabsTrigger>
                </TabsList>
                <TabsContent value="classification" className="flex min-h-0 flex-1 flex-col">
                  <div
                    className={cn(
                      "flex min-h-0 flex-1 flex-col border border-border bg-muted/20",
                      SHADCN_PANEL_RADIUS
                    )}
                  >
                    {classificationPanel}
                  </div>
                </TabsContent>
                <TabsContent
                  value="browse"
                  className="flex min-h-0 flex-1 flex-col"
                >
                  {browsePanel}
                </TabsContent>
              </Tabs>
            </div>
          </>
        )}
      </CardContent>

      <CisProfileDialog
        open={dialogOpen}
        profile={editingProfile}
        onOpenChange={setDialogOpen}
        onSaved={handleProfileSaved}
        onDeleted={handleProfileDeleted}
      />

      <CisStorageSettingsDialog
        open={storageSettingsOpen}
        onOpenChange={setStorageSettingsOpen}
      />

      {entryOpen && selectedProfile && selectedClassification && selectedTable ? (
        <CisGateEntryDialog
          profile={selectedProfile}
          classification={selectedClassification}
          table={selectedTable}
          onOpenChange={setEntryOpen}
          onCommitted={handleEntryCommitted}
        />
      ) : null}
    </Card>
  );
}
