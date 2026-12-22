import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { toast } from "sonner";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle
} from "@/components/ui/dialog";
import {
  Field,
  FieldContent,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldTitle
} from "@/components/ui/field";
import { IconPlaceholder } from "@/components/ui/icons/icon-placeholder";
import { Input } from "@/components/ui/input";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import type { CisStorageSettingsInfo } from "@/features/boomflow/types";
import { formatResolvedError, resolveError } from "@/features/boomflow/utils";

interface CisStorageSettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onSaved?: (info: CisStorageSettingsInfo) => void;
}

interface StorageSettingsForm {
  nasRoot: string;
  draDirsText: string;
  psmDirsText: string;
  includeSubdirs: boolean;
}

const EMPTY_FORM: StorageSettingsForm = {
  nasRoot: "",
  draDirsText: "",
  psmDirsText: "",
  includeSubdirs: false
};

function splitDirLines(text: string): string[] {
  return text
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

export function CisStorageSettingsDialog({
  open,
  onOpenChange,
  onSaved
}: CisStorageSettingsDialogProps) {
  const { t } = useTranslation("cis-db");
  const [form, setForm] = useState<StorageSettingsForm>(EMPTY_FORM);
  const [defaultNasRoot, setDefaultNasRoot] = useState("");
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [nasError, setNasError] = useState<string | null>(null);
  const [submitError, setSubmitError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    setForm(EMPTY_FORM);
    setNasError(null);
    setSubmitError(null);
    setLoading(true);
    boomflowApi
      .cisDbGetStorageSettings()
      .then((info) => {
        if (cancelled) return;
        setDefaultNasRoot(info.defaultNasRoot);
        setForm({
          nasRoot: info.settings.nasRoot,
          draDirsText: info.settings.draDirs.join("\n"),
          psmDirsText: info.settings.psmDirs.join("\n"),
          includeSubdirs: info.settings.includeSubdirs
        });
      })
      .catch((error) => {
        if (cancelled) return;
        setSubmitError(
          formatResolvedError(resolveError(error, "CIS_DB_STORAGE_SETTINGS_LOAD_FAILED"))
        );
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [open]);

  const handleSave = async () => {
    const nasRoot = form.nasRoot.trim();
    if (!nasRoot) {
      setNasError(t("storageSettings.nasRootRequired"));
      return;
    }
    setNasError(null);
    setSaving(true);
    setSubmitError(null);
    try {
      const saved = await boomflowApi.cisDbSaveStorageSettings({
        nasRoot,
        draDirs: splitDirLines(form.draDirsText),
        psmDirs: splitDirLines(form.psmDirsText),
        includeSubdirs: form.includeSubdirs
      });
      toast.success(t("storageSettings.saveSuccess"));
      onSaved?.(saved);
      onOpenChange(false);
    } catch (error) {
      const message = formatResolvedError(
        resolveError(error, "CIS_DB_STORAGE_SETTINGS_SAVE_FAILED")
      );
      setSubmitError(message);
      toast.error(t("storageSettings.saveFailed"));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!saving) onOpenChange(nextOpen);
      }}
    >
      <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{t("storageSettings.title")}</DialogTitle>
          <DialogDescription>{t("storageSettings.description")}</DialogDescription>
        </DialogHeader>

        <ScrollArea className="min-h-0 flex-1 pr-1" viewportClassName="[&>div]:!block p-1">
          <FieldGroup className="gap-4">
            {submitError ? (
              <Alert variant="destructive">
                <AlertTitle>{t("storageSettings.errorTitle")}</AlertTitle>
                <AlertDescription className="break-words text-xs">
                  {submitError}
                </AlertDescription>
              </Alert>
            ) : null}

            <Field>
              <FieldLabel htmlFor="cis-storage-nas-root">
                {t("storageSettings.nasRoot")}
              </FieldLabel>
              <Input
                id="cis-storage-nas-root"
                value={form.nasRoot}
                disabled={loading || saving}
                aria-invalid={Boolean(nasError)}
                onChange={(event) => {
                  setForm((prev) => ({ ...prev, nasRoot: event.target.value }));
                  setNasError(null);
                }}
              />
              <FieldDescription>
                {defaultNasRoot
                  ? t("storageSettings.nasRootDescriptionWithDefault", {
                      defaultPath: defaultNasRoot
                    })
                  : t("storageSettings.nasRootDescription")}
              </FieldDescription>
              <FieldError>{nasError}</FieldError>
            </Field>

            <Field>
              <FieldLabel htmlFor="cis-storage-dra-dirs">
                {t("storageSettings.draDirs")}
              </FieldLabel>
              <Textarea
                id="cis-storage-dra-dirs"
                className="min-h-20"
                value={form.draDirsText}
                disabled={loading || saving}
                placeholder={t("storageSettings.dirPlaceholder")}
                onChange={(event) =>
                  setForm((prev) => ({ ...prev, draDirsText: event.target.value }))
                }
              />
              <FieldDescription>{t("storageSettings.draDirsDescription")}</FieldDescription>
            </Field>

            <Field>
              <FieldLabel htmlFor="cis-storage-psm-dirs">
                {t("storageSettings.psmDirs")}
              </FieldLabel>
              <Textarea
                id="cis-storage-psm-dirs"
                className="min-h-20"
                value={form.psmDirsText}
                disabled={loading || saving}
                placeholder={t("storageSettings.dirPlaceholder")}
                onChange={(event) =>
                  setForm((prev) => ({ ...prev, psmDirsText: event.target.value }))
                }
              />
              <FieldDescription>{t("storageSettings.psmDirsDescription")}</FieldDescription>
            </Field>

            <Field orientation="horizontal">
              <Switch
                id="cis-storage-include-subdirs"
                checked={form.includeSubdirs}
                disabled={loading || saving}
                onCheckedChange={(checked) =>
                  setForm((prev) => ({ ...prev, includeSubdirs: checked }))
                }
              />
              <FieldContent>
                <FieldTitle>{t("storageSettings.includeSubdirs")}</FieldTitle>
                <FieldDescription>
                  {t("storageSettings.includeSubdirsDescription")}
                </FieldDescription>
              </FieldContent>
            </Field>

            <p className="text-xs text-muted-foreground">
              {t("storageSettings.localOnlyHint")}
            </p>
          </FieldGroup>
        </ScrollArea>

        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            disabled={saving}
            onClick={() => onOpenChange(false)}
          >
            {t("storageSettings.cancel")}
          </Button>
          <Button type="button" disabled={loading || saving} onClick={() => void handleSave()}>
            {saving ? (
              <IconPlaceholder
                lucide="Loader2"
                hugeicons="Loading03Icon"
                remixicon="RiLoader4Line"
                className="animate-spin"
              />
            ) : null}
            {saving ? t("storageSettings.saving") : t("storageSettings.save")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
