import type { Lang } from "./types";

/** "12m", "3d", "Nov 14": short enough for a chip, in the current language. */
export function ago(iso: string | undefined, lang: Lang, now = Date.now()): string {
  if (!iso) return "";
  const t = new Date(iso).getTime();
  const m = Math.max(0, Math.round((now - t) / 60000));
  if (m < 60) return lang === "he" ? `${m} דק׳` : `${m}m`;
  const h = Math.round(m / 60);
  if (h < 24) return lang === "he" ? `${h} שע׳` : `${h}h`;
  const d = Math.round(h / 24);
  if (d < 30) return lang === "he" ? `${d} ימים` : `${d}d`;
  return new Date(iso).toLocaleDateString(lang === "he" ? "he-IL" : "en-US", {
    month: "short",
    day: "numeric",
  });
}

export function shortDate(iso: string | undefined, lang: Lang): string {
  if (!iso) return "";
  return new Date(iso).toLocaleDateString(lang === "he" ? "he-IL" : "en-US", {
    month: "short",
    day: "numeric",
  });
}

/** "29 December", with the year when it is not this one. */
export function dayMonth(iso: string | undefined, now = new Date()): string {
  if (!iso) return "";
  const date = new Date(iso);
  const year = date.getFullYear() === now.getFullYear() ? undefined : "numeric";
  return date.toLocaleDateString("en-GB", { day: "numeric", month: "long", year });
}

export function monthYear(iso: string | undefined, lang: Lang): string {
  if (!iso) return "";
  return new Date(iso).toLocaleDateString(lang === "he" ? "he-IL" : "en-US", {
    month: "short",
    year: "numeric",
  });
}

/** First letter of a GitHub login, for the tiny pixel avatar. */
export const initial = (login: string) => (login[0] ?? "?").toUpperCase();

export const shortId = (id: string) => `${id.slice(0, 4)}…${id.slice(-2)}`;

const locale = (lang: Lang) => (lang === "he" ? "he-IL" : "en-GB");
/** A `YYYY-MM-DD` day at local midnight, so formatting never slips to the day before. */
const localDay = (date: string) => new Date(`${date}T00:00:00`);

/** "Sat 21 Nov": the day a run belongs to. */
export const dayLabel = (date: string, lang: Lang): string =>
  localDay(date).toLocaleDateString(locale(lang), {
    weekday: lang === "he" ? "long" : "short",
    day: "numeric",
    month: lang === "he" ? "long" : "short",
  });

/** "Sat": the label under a day's creature. */
export const weekdayLabel = (date: string, lang: Lang): string =>
  localDay(date).toLocaleDateString(locale(lang), { weekday: "short" });

/** The seven days ending on `today`, oldest first, as `YYYY-MM-DD`. */
export function weekEnding(today: string): string[] {
  const end = localDay(today);
  const pad = (n: number) => String(n).padStart(2, "0");
  return Array.from({ length: 7 }, (_, i) => {
    const d = new Date(end.getFullYear(), end.getMonth(), end.getDate() - (6 - i));
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  });
}

/** Wraps a name or an id in bidi isolates so it sits correctly inside a Hebrew sentence. */
export const isolate = (text: string): string => `⁨${text}⁩`;

/** When a limit resets: the time today, or the weekday and time when it is further off. */
export function resetLabel(unixSeconds: number, now = Date.now()): string {
  const when = new Date(unixSeconds * 1000);
  const soon = when.getTime() - now < 20 * 3600 * 1000;
  return when.toLocaleString("en", {
    weekday: soon ? undefined : "short",
    hour: "numeric",
    minute: "2-digit",
  });
}
