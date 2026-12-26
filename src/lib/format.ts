import type { Progress } from "./types";

const compact = new Intl.NumberFormat("en", { notation: "compact" });
export const count = (n: number) => compact.format(n);
export const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
export const loaderName = (l: string) => (l === "resurgence" ? "Resurgence Client" : l === "fabric" ? "Fabric" : "Vanilla");

export function lastPlayed(secs: number | null): string {
  if (!secs) return "Never played";
  const ago = Date.now() / 1000 - secs;
  if (ago < 3600) return "Played just now";
  if (ago < 86400) return `Played ${plural(Math.floor(ago / 3600), "hour")} ago`;
  if (ago < 86400 * 30) return `Played ${plural(Math.floor(ago / 86400), "day")} ago`;
  return `Played ${new Date(secs * 1000).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" })}`;
}

export function playTime(secs: number): string | null {
  if (secs < 60) return null;
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return h ? `${h} h ${m} min` : `${m} min`;
}

export function progressText(p: Progress | null): string {
  if (!p) return "Getting things ready…";
  if (p.stage.includes("Java")) return `${p.stage} · ${p.done}%`;
  return p.total > 1 ? `${p.stage} · ${p.done} of ${p.total}` : p.stage;
}

export const progressPct = (p: Progress | null) => (p && p.total > 0 ? (p.done / p.total) * 100 : 0);
