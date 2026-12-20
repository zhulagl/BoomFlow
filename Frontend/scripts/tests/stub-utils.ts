export function resolveError(
  error: unknown,
  fallbackCode = "unknown_error"
): { code: string; message: string; detail: string; text: string } {
  const message =
    error instanceof Error
      ? error.message
      : typeof error === "string"
        ? error
        : String(error ?? "");
  return { code: fallbackCode, message, detail: "", text: message || fallbackCode };
}
