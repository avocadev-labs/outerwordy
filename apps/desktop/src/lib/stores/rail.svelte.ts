import { RAIL_PAGE } from "$lib/terminal/constants";

const STORAGE_KEY = "ow.sessions.folded";
/** Sections that start folded: long lists to go over now and then, not to watch. */
const FOLDED_AT_FIRST = ["done", "prs"];

function load(): string[] {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    return Array.isArray(saved) ? saved.filter((g): g is string => typeof g === "string") : [];
  } catch {
    return [];
  }
}

/**
 * How much of each rail section is drawn. A folded section shows only its header, and that is
 * remembered; an open one draws a page of rows and grows a page at a time, so thirty working
 * sessions never draw thirty rows at once.
 */
class RailStore {
  /** The sections whose fold the person changed from how they start. */
  private folded = $state<string[]>(load());
  /** How many rows each section draws now, by section; a new window starts at one page. */
  private shown = $state<Record<string, number>>({});

  /** Whether a section shows only its header. */
  isFolded(group: string): boolean {
    return this.folded.includes(group) !== FOLDED_AT_FIRST.includes(group);
  }

  /** Folds an open section or opens a folded one. */
  toggle(group: string): void {
    this.folded = this.folded.includes(group)
      ? this.folded.filter((g) => g !== group)
      : [...this.folded, group];
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.folded));
    } catch {
      // Without storage the section opens again with the next window.
    }
  }

  /** The rows of a section to draw, a page at a time; `keep` stays drawn wherever it sits. */
  page<T>(group: string, rows: T[], keep?: (row: T) => boolean): T[] {
    if (this.isFolded(group)) return [];
    const limit = this.shown[group] ?? RAIL_PAGE;
    return rows.filter((row, i) => i < limit || (keep?.(row) ?? false));
  }

  /** Draws one more page of a section. */
  more(group: string): void {
    this.shown = { ...this.shown, [group]: (this.shown[group] ?? RAIL_PAGE) + RAIL_PAGE };
  }
}

export const rail = new RailStore();
