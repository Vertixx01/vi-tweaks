import type { Sourced } from "./types";

export function bytes(n: number | null | undefined): string {
  if (n == null) return "not known";
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v >= 100 ? Math.round(v) : v.toFixed(1)} ${units[i]}`;
}
export const gb = (mb: number) => `${(mb / 1024).toFixed(1)} GB`;
export const fixed = (n: number | null | undefined, digits = 0) => (n == null || !Number.isFinite(n) ? "–" : n.toFixed(digits));
export const percent = (share: number | null | undefined) => (share == null ? "–" : `${Math.round(share * 100)}%`);

/** A reading, or a dash when there is none. The reason belongs in a tooltip next to it. */
export const known = <T>(s: Sourced<T> | undefined): T | null => (s?.state === "known" ? s.value : null);

const rtf = new Intl.RelativeTimeFormat("en", { numeric: "auto" });
export function ago(when: string | number | null | undefined, now = Date.now()): string {
  if (when == null) return "unknown";
  const t = typeof when === "number" ? when : Date.parse(when);
  if (Number.isNaN(t)) return "unknown";
  const s = Math.round((t - now) / 1000);
  const abs = Math.abs(s);
  if (abs < 45) return "just now";
  if (abs < 3600) return rtf.format(Math.round(s / 60), "minute");
  if (abs < 86400) return rtf.format(Math.round(s / 3600), "hour");
  if (abs < 86400 * 45) return rtf.format(Math.round(s / 86400), "day");
  return new Date(t).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}
export function duration(seconds: number): string {
  const s = Math.floor(seconds);
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const pad = (n: number) => String(n).padStart(2, "0");
  return h ? `${h}:${pad(m)}:${pad(s % 60)}` : `${m}:${pad(s % 60)}`;
}
export const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1);
