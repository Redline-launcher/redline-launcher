// Human-friendly formatting helpers used across the UI.

const BYTE_UNITS = ["B", "KB", "MB", "GB", "TB"] as const;

/** 0 → "0 B", 1536 → "1.5 KB", 524288000 → "500 MB". One decimal below 10. */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  const exp = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    BYTE_UNITS.length - 1
  );
  const value = bytes / Math.pow(1024, exp);
  if (exp === 0) return `${Math.round(value)} B`;
  const text =
    value < 10 ? value.toFixed(1).replace(/\.0$/, "") : String(Math.round(value));
  return `${text} ${BYTE_UNITS[exp]}`;
}

/** < 60 s → "<1m", minutes → "45m", hours → "12h 05m". */
export function formatDuration(totalSeconds: number): string {
  const seconds = Math.max(0, Math.floor(totalSeconds || 0));
  if (seconds < 60) return "<1m";
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  if (hours > 0) {
    return `${hours}h ${String(minutes).padStart(2, "0")}m`;
  }
  return `${minutes}m`;
}

function startOfDay(date: Date): number {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();
}

/** Null → "Never"; same day → "Today"; yesterday → "Yesterday"; within a
 *  week → "N days ago"; older → locale date. */
export function formatRelative(unixSeconds: number | null): string {
  if (unixSeconds == null) return "Never";
  const then = new Date(unixSeconds * 1000);
  const now = new Date();
  const days = Math.round(
    (startOfDay(now) - startOfDay(then)) / 86_400_000
  );
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  if (days < 7) return `${days} days ago`;
  return then.toLocaleDateString();
}

/** Full localized date and time for a unix timestamp (seconds). */
export function formatDateTime(unixSeconds: number): string {
  return new Date(unixSeconds * 1000).toLocaleString();
}
