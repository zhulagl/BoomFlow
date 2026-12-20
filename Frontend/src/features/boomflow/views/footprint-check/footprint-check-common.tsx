import { useState } from "react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import type { FcTranslate } from "./footprint-check-model";

function formatNumberValue(value: number | null): string {
  if (value === null) return "";
  if (!Number.isFinite(value)) return "";
  return String(value);
}

export function FcNumberInput({
  id,
  value,
  onChange,
  disabled,
  placeholder,
  className,
  ariaLabel
}: {
  id?: string;
  value: number | null;
  onChange: (value: number | null) => void;
  disabled?: boolean;
  placeholder?: string;
  className?: string;
  ariaLabel?: string;
}) {
  const [lastValue, setLastValue] = useState<number | null>(value);
  const [text, setText] = useState(() => formatNumberValue(value));
  if (!Object.is(value, lastValue)) {
    setLastValue(value);
    setText(formatNumberValue(value));
  }

  return (
    <Input
      id={id}
      type="text"
      inputMode="decimal"
      value={text}
      disabled={disabled}
      placeholder={placeholder}
      aria-label={ariaLabel}
      className={className}
      onChange={(event) => {
        const raw = event.target.value;
        if (raw.trim() === "") {
          setLastValue(null);
          setText(raw);
          onChange(null);
          return;
        }
        const parsed = Number(raw);
        const next = Number.isFinite(parsed) ? parsed : Number.NaN;
        setLastValue(next);
        setText(raw);
        onChange(next);
      }}
    />
  );
}

export function FcStatusBadge({
  status,
  t,
  className
}: {
  status: string;
  t: FcTranslate;
  className?: string;
}) {
  const variant =
    status === "fail"
      ? "destructive"
      : status === "pass" || status === "review" || status === "unable"
        ? "outline"
        : "secondary";
  const colorClass =
    status === "pass"
      ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
      : status === "review"
        ? "border-amber-500/45 bg-amber-500/10 text-amber-700 dark:text-amber-300"
        : status === "unable"
          ? "border-orange-500/45 bg-orange-500/10 text-orange-700 dark:text-orange-300"
          : status === "not_checked"
            ? "text-muted-foreground"
            : "";
  const key = status === "not_run" ? "not_run" : status;
  const label = t(`status.${key}`);
  return (
    <Badge
      variant={variant}
      className={[colorClass, className].filter(Boolean).join(" ")}
    >
      {label === `status.${key}` ? status : label}
    </Badge>
  );
}

export function FcIssuesAlert({ issues }: { issues: string[] }) {
  if (issues.length === 0) return null;
  return (
    <Alert variant="destructive">
      <AlertDescription>
        <ul className="list-disc space-y-0.5 pl-4 text-xs">
          {issues.map((issue, index) => (
            <li key={`${index}-${issue}`} className="break-words">
              {issue}
            </li>
          ))}
        </ul>
      </AlertDescription>
    </Alert>
  );
}
