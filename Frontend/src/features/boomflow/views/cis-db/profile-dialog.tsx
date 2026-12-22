import { useEffect, useState } from "react";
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
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { boomflowApi } from "@/features/boomflow/api/boomflow-api";
import type { CisProfile, CisProfileInfo } from "@/features/boomflow/types";
import { formatResolvedError, resolveError } from "@/features/boomflow/utils";
import { cn } from "@/lib/utils";

interface ProfileDialogProps {
  open: boolean;
  profile: CisProfileInfo | null;
  onOpenChange: (open: boolean) => void;
  onSaved: (profile: CisProfileInfo) => void;
  onDeleted: (id: string) => void;
}

interface ProfileFormState {
  id: string;
  name: string;
  host: string;
  port: string;
  user: string;
  database: string;
  charset: string;
  readOnly: boolean;
}

interface ProfileFieldErrors {
  host?: string;
  port?: string;
  user?: string;
  password?: string;
  database?: string;
}

const EMPTY_FORM: ProfileFormState = {
  id: "",
  name: "",
  host: "127.0.0.1",
  port: "3306",
  user: "",
  database: "cadencelib",
  charset: "gbk",
  readOnly: true
};

export function CisProfileDialog({
  open,
  profile,
  onOpenChange,
  onSaved,
  onDeleted
}: ProfileDialogProps) {
  const { t } = useTranslation("cis-db");
  const [form, setForm] = useState<ProfileFormState>(EMPTY_FORM);
  const [password, setPassword] = useState("");
  const [fieldErrors, setFieldErrors] = useState<ProfileFieldErrors>({});
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [confirmDeleteOpen, setConfirmDeleteOpen] = useState(false);
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    if (!open) return;
    setForm(
      profile
        ? {
            id: profile.id,
            name: profile.name,
            host: profile.host,
            port: String(profile.port),
            user: profile.user,
            database: profile.database,
            charset: profile.charset || "gbk",
            readOnly: profile.readOnly
          }
        : EMPTY_FORM
    );
    setPassword("");
    setFieldErrors({});
    setSubmitError(null);
    setConfirmDeleteOpen(false);
    setDeleting(false);
  }, [open, profile]);

  const clearFieldError = (key: keyof ProfileFieldErrors) => {
    setFieldErrors((prev) => {
      if (!prev[key]) return prev;
      const next = { ...prev };
      delete next[key];
      return next;
    });
  };

  const validate = (): { errors: ProfileFieldErrors; port: number } => {
    const errors: ProfileFieldErrors = {};
    const portText = form.port.trim();
    const portNumber = Number(portText);
    const portValid = /^\d+$/.test(portText) && portNumber >= 1 && portNumber <= 65535;

    if (!form.host.trim()) errors.host = t("hostRequired");
    if (!portValid) errors.port = t("portInvalid");
    if (!form.user.trim()) errors.user = t("userRequired");
    if (!form.database.trim()) errors.database = t("databaseRequired");

    const requiresPassword = !profile || !profile.hasPassword;
    if (requiresPassword && password.length === 0) {
      errors.password = profile ? t("profileDialog.passwordKeepRequired") : t("profileDialog.passwordRequired");
    }
    return { errors, port: portNumber };
  };

  const handleSave = async () => {
    const { errors, port } = validate();
    setFieldErrors(errors);
    if (Object.keys(errors).length > 0) return;

    const nextProfile: CisProfile = {
      id: form.id,
      name: form.name.trim(),
      host: form.host.trim(),
      port,
      user: form.user.trim(),
      database: form.database.trim(),
      charset: form.charset,
      readOnly: form.readOnly,
      ssl: false
    };

    setSaving(true);
    setSubmitError(null);
    try {
      const saved = await boomflowApi.cisDbSaveProfile({
        profile: nextProfile,
        password: password.length > 0 ? password : undefined
      });
      toast.success(t("toast.saveSuccess"));
      onSaved(saved);
      onOpenChange(false);
    } catch (error) {
      const message = formatResolvedError(resolveError(error, "CIS_DB_PROFILE_SAVE_FAILED"));
      setSubmitError(message);
      toast.error(t("toast.saveFailed"));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async () => {
    if (!profile) return;
    setDeleting(true);
    try {
      await boomflowApi.cisDbDeleteProfile({ id: profile.id });
      setConfirmDeleteOpen(false);
      toast.success(t("toast.deleteSuccess"));
      onDeleted(profile.id);
      onOpenChange(false);
    } catch (error) {
      const message = formatResolvedError(resolveError(error, "CIS_DB_PROFILE_DELETE_FAILED"));
      setSubmitError(message);
      setConfirmDeleteOpen(false);
      toast.error(t("toast.deleteFailed"));
    } finally {
      setDeleting(false);
    }
  };

  const isEditing = Boolean(profile);
  const passwordPlaceholder =
    isEditing && profile?.hasPassword
      ? t("profileDialog.passwordPlaceholderEdit")
      : t("profileDialog.passwordPlaceholderNew");

  return (
    <Dialog
      open={open}
      onOpenChange={(nextOpen) => {
        if (!saving && !deleting) onOpenChange(nextOpen);
      }}
    >
      <DialogContent className="flex max-h-[85vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>
            {isEditing ? t("profileDialog.editTitle") : t("profileDialog.createTitle")}
          </DialogTitle>
          <DialogDescription>{t("profileDialog.description")}</DialogDescription>
        </DialogHeader>

        <ScrollArea className="min-h-0 flex-1 pr-1" viewportClassName="[&>div]:!block p-1">
          <FieldGroup className="gap-4">
            {submitError ? (
              <Alert variant="destructive">
                <AlertTitle>{t("profileDialog.errorTitle")}</AlertTitle>
                <AlertDescription className="break-words text-xs">{submitError}</AlertDescription>
              </Alert>
            ) : null}

            <Field>
              <FieldLabel htmlFor="cis-profile-name">{t("profileDialog.name")}</FieldLabel>
              <Input
                id="cis-profile-name"
                value={form.name}
                placeholder={t("profileDialog.namePlaceholder")}
                onChange={(event) => setForm((prev) => ({ ...prev, name: event.target.value }))}
              />
            </Field>

            <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_120px]">
              <Field>
                <FieldLabel htmlFor="cis-profile-host">{t("profileDialog.host")}</FieldLabel>
                <Input
                  id="cis-profile-host"
                  value={form.host}
                  aria-invalid={Boolean(fieldErrors.host)}
                  onChange={(event) => {
                    setForm((prev) => ({ ...prev, host: event.target.value }));
                    clearFieldError("host");
                  }}
                />
                <FieldError>{fieldErrors.host}</FieldError>
              </Field>
              <Field>
                <FieldLabel htmlFor="cis-profile-port">{t("profileDialog.port")}</FieldLabel>
                <Input
                  id="cis-profile-port"
                  value={form.port}
                  inputMode="numeric"
                  aria-invalid={Boolean(fieldErrors.port)}
                  onChange={(event) => {
                    setForm((prev) => ({ ...prev, port: event.target.value }));
                    clearFieldError("port");
                  }}
                />
                <FieldError>{fieldErrors.port}</FieldError>
              </Field>
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="cis-profile-user">{t("profileDialog.user")}</FieldLabel>
                <Input
                  id="cis-profile-user"
                  value={form.user}
                  autoComplete="off"
                  aria-invalid={Boolean(fieldErrors.user)}
                  onChange={(event) => {
                    setForm((prev) => ({ ...prev, user: event.target.value }));
                    clearFieldError("user");
                  }}
                />
                <FieldError>{fieldErrors.user}</FieldError>
              </Field>
              <Field>
                <FieldLabel htmlFor="cis-profile-database">{t("profileDialog.database")}</FieldLabel>
                <Input
                  id="cis-profile-database"
                  value={form.database}
                  aria-invalid={Boolean(fieldErrors.database)}
                  onChange={(event) => {
                    setForm((prev) => ({ ...prev, database: event.target.value }));
                    clearFieldError("database");
                  }}
                />
                <FieldError>{fieldErrors.database}</FieldError>
              </Field>
            </div>

            <Field>
              <FieldLabel htmlFor="cis-profile-password">{t("profileDialog.password")}</FieldLabel>
              <Input
                id="cis-profile-password"
                type="password"
                value={password}
                autoComplete="new-password"
                placeholder={passwordPlaceholder}
                aria-invalid={Boolean(fieldErrors.password)}
                onChange={(event) => {
                  setPassword(event.target.value);
                  clearFieldError("password");
                }}
              />
              <FieldDescription>{t("profileDialog.passwordDescription")}</FieldDescription>
              <FieldError>{fieldErrors.password}</FieldError>
            </Field>

            <Field>
              <FieldLabel htmlFor="cis-profile-charset">{t("profileDialog.charset")}</FieldLabel>
              <Select
                value={form.charset}
                onValueChange={(value) => setForm((prev) => ({ ...prev, charset: value }))}
              >
                <SelectTrigger id="cis-profile-charset" className="w-full">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="gbk">{t("profileDialog.charsetGbk")}</SelectItem>
                  <SelectItem value="utf8mb4">{t("profileDialog.charsetUtf8")}</SelectItem>
                </SelectContent>
              </Select>
              <FieldDescription>{t("profileDialog.charsetDescription")}</FieldDescription>
            </Field>

            <Field orientation="horizontal">
              <Switch
                id="cis-profile-readonly"
                checked={form.readOnly}
                onCheckedChange={(checked) => setForm((prev) => ({ ...prev, readOnly: checked }))}
              />
              <FieldContent>
                <FieldTitle>{t("profileDialog.readOnly")}</FieldTitle>
                <FieldDescription>{t("profileDialog.readOnlyDescription")}</FieldDescription>
              </FieldContent>
            </Field>

            <Field orientation="horizontal">
              <Switch id="cis-profile-ssl" checked={false} disabled />
              <FieldContent>
                <FieldTitle>{t("profileDialog.ssl")}</FieldTitle>
                <FieldDescription>{t("profileDialog.sslDescription")}</FieldDescription>
              </FieldContent>
            </Field>
          </FieldGroup>
        </ScrollArea>

        <DialogFooter className={cn(isEditing && "sm:justify-between")}>
          {isEditing ? (
            <Button
              type="button"
              variant="destructive"
              disabled={saving || deleting}
              onClick={() => setConfirmDeleteOpen(true)}
            >
              <IconPlaceholder
                lucide="Trash2"
                hugeicons="Delete02Icon"
                remixicon="RiDeleteBinLine"
              />
              {t("profileDialog.deleteProfile")}
            </Button>
          ) : null}
          <div className="flex flex-wrap justify-end gap-2">
            <Button
              type="button"
              variant="outline"
              disabled={saving || deleting}
              onClick={() => onOpenChange(false)}
            >
              {t("profileDialog.cancel")}
            </Button>
            <Button type="button" disabled={saving || deleting} onClick={() => void handleSave()}>
              {saving ? (
                <IconPlaceholder
                  lucide="Loader2"
                  hugeicons="Loading03Icon"
                  remixicon="RiLoader4Line"
                  className="animate-spin"
                />
              ) : null}
              {saving ? t("profileDialog.saving") : t("profileDialog.save")}
            </Button>
          </div>
        </DialogFooter>

        <AlertDialog open={confirmDeleteOpen} onOpenChange={setConfirmDeleteOpen}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>{t("deleteDialog.title")}</AlertDialogTitle>
              <AlertDialogDescription>
                {t("deleteDialog.description", { name: profile?.name ?? "" })}
              </AlertDialogDescription>
            </AlertDialogHeader>
            <AlertDialogFooter>
              <AlertDialogCancel disabled={deleting}>{t("deleteDialog.cancel")}</AlertDialogCancel>
              <AlertDialogAction
                variant="destructive"
                disabled={deleting}
                onClick={(event) => {
                  event.preventDefault();
                  void handleDelete();
                }}
              >
                {deleting ? t("deleteDialog.deleting") : t("deleteDialog.confirm")}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      </DialogContent>
    </Dialog>
  );
}
