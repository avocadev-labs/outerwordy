import { HISTORY_LIMIT, RECENT_LIMIT } from "$lib/constants";

/** Every screen: the ones in the top bar first, then the ones behind the More menu. */
export const SCREENS = [
  "sessions",
  "today",
  "field",
  "coach",
  "hatchery",
  "review",
  "discover",
  "list",
  "settings",
] as const;
export type Screen = (typeof SCREENS)[number];
/** The screens in the top bar, which ⌘1, ⌘2, ⌘3… open in that order. Sessions is home. */
export const NUMBERED_SCREENS: Screen[] = ["sessions", "today", "field", "coach", "hatchery"];
/** The screens behind the More menu, in menu order. */
export const MORE_SCREENS: Screen[] = ["review", "discover", "list", "settings"];
export const HOME: Screen = "sessions";

export const PROJECT_TABS = ["moves", "session", "details"] as const;
export type ProjectTab = (typeof PROJECT_TABS)[number];
export const SHEET_TABS = ["overview", "moves", "notebook"] as const;
export type SheetTab = (typeof SHEET_TABS)[number];
export type Overlay = "paste" | "jump" | "new";

/** Somewhere the window has been: a screen, or one project's page. */
export type Place = { screen: Screen } | { screen: "project"; id: string };

const same = (a: Place, b: Place): boolean =>
  a.screen === b.screen && (a.screen !== "project" || (b.screen === "project" && a.id === b.id));

/** Where the window is and how it got there. Knows ids only; the data lives in the field store. */
const RAIL_KEY = "ow.sessions.railHidden";

function saveFlag(key: string, on: boolean): void {
  try {
    localStorage.setItem(key, on ? "1" : "");
  } catch {
    // Without storage the choice lasts until the window closes.
  }
}

/** A remembered yes/no; `fallback` when it was never saved or storage cannot be read. */
function readFlag(key: string, fallback = false): boolean {
  try {
    const saved = localStorage.getItem(key);
    return saved === null ? fallback : saved === "1";
  } catch {
    return fallback;
  }
}

class NavStore {
  /** Places visited, oldest first; `cursor` points at the one on screen. */
  private history = $state<Place[]>([{ screen: HOME }]);
  private cursor = $state(0);
  /** Project ids, most recently opened first. */
  recent = $state<string[]>([]);
  /** The tab each project was last left on. */
  private tabs = $state<Record<string, ProjectTab>>({});
  /** The project popup, when one is open. */
  sheet = $state<{ id: string; tab: SheetTab } | null>(null);
  overlay = $state<Overlay | null>(null);
  /** Whose day Today shows: `null` is mine, a login is that person's, read-only. */
  viewer = $state<string | null>(null);
  /** Whether the Sessions rail is tucked away, so the terminal takes the whole width. */
  railHidden = $state(readFlag(RAIL_KEY));

  /** Shows or hides the Sessions rail; remembered on this Mac. */
  toggleRail(): void {
    this.railHidden = !this.railHidden;
    saveFlag(RAIL_KEY, this.railHidden);
  }

  /** The place on screen. */
  get place(): Place {
    return this.history[this.cursor] ?? { screen: HOME };
  }

  /** The id of the project whose page is on screen, if one is. */
  get projectId(): string | null {
    const here = this.place;
    return here.screen === "project" ? here.id : null;
  }

  /** The tab the open project shows. */
  get tab(): ProjectTab {
    const id = this.projectId;
    return (id && this.tabs[id]) || "moves";
  }

  /** The screen a project page was reached from, which its back link returns to. */
  get origin(): Screen {
    for (let i = this.cursor - 1; i >= 0; i--) {
      const place = this.history[i];
      if (place && place.screen !== "project") return place.screen;
    }
    return HOME;
  }

  /** Shows a rail screen. Going anywhere returns Today to my own day. */
  go(screen: Screen): void {
    this.viewer = null;
    this.sheet = null;
    this.visit({ screen });
  }

  /** Opens a project's page, on `tab` when given, else where it was last left. */
  openProject(id: string, tab?: ProjectTab): void {
    if (tab) this.tabs[id] = tab;
    this.viewer = null;
    this.sheet = null;
    this.remember(id);
    this.visit({ screen: "project", id });
  }

  /** Switches the open project's tab and remembers it for next time. */
  setTab(tab: ProjectTab): void {
    const id = this.projectId;
    if (id) this.tabs[id] = tab;
  }

  /** Leaves the project page for the screen it was opened from. */
  leaveProject(): void {
    this.go(this.origin);
  }

  /** ⌘[ : one place back in the history. */
  back(): void {
    this.step(-1);
  }

  /** ⌘] : one place forward again. */
  forward(): void {
    this.step(1);
  }

  /** ⌃Tab and ⌃⇧Tab: the next or previous recent project, without reshuffling the strip. */
  cycleRecent(direction: 1 | -1): void {
    if (!this.recent.length) return;
    const at = this.projectId ? this.recent.indexOf(this.projectId) : -1;
    const n = this.recent.length;
    const next = this.recent[at < 0 ? 0 : (at + direction + n) % n];
    if (next) this.visit({ screen: "project", id: next });
  }

  /** Opens the popup for a project. */
  openSheet(id: string, tab: SheetTab = "overview"): void {
    this.sheet = { id, tab };
  }

  closeSheet(): void {
    this.sheet = null;
  }

  /** Shows someone else's day on Today, or mine again with `null`. */
  viewDay(login: string | null): void {
    this.sheet = null;
    this.visit({ screen: "today" });
    this.viewer = login;
  }

  /** Drops a project that no longer exists from the history and the recent strip. */
  forget(id: string): void {
    const here = this.place;
    this.recent = this.recent.filter((x) => x !== id);
    const kept = this.history.filter((p) => p.screen !== "project" || p.id !== id);
    this.history = kept.length ? kept : [{ screen: HOME }];
    const at = this.history.findIndex((p) => same(p, here));
    this.cursor = at >= 0 ? at : this.history.length - 1;
    if (this.sheet?.id === id) this.sheet = null;
  }

  /** Closes the topmost thing that is open. Returns false when there was nothing to close. */
  dismiss(): boolean {
    if (this.overlay) this.overlay = null;
    else if (this.sheet) this.sheet = null;
    else if (this.viewer) this.viewer = null;
    else if (this.projectId) this.leaveProject();
    else if (!NUMBERED_SCREENS.some((s) => s === this.place.screen)) this.back();
    else return false;
    return true;
  }

  private visit(place: Place): void {
    if (same(place, this.place)) return;
    const past = this.history.slice(0, this.cursor + 1);
    this.history = [...past, place].slice(-HISTORY_LIMIT);
    this.cursor = this.history.length - 1;
  }

  private step(by: 1 | -1): void {
    const to = this.cursor + by;
    const place = this.history[to];
    if (!place) return;
    this.cursor = to;
    this.viewer = null;
    this.sheet = null;
    if (place.screen === "project") this.remember(place.id);
  }

  private remember(id: string): void {
    this.recent = [id, ...this.recent.filter((x) => x !== id)].slice(0, RECENT_LIMIT);
  }
}

export const nav = new NavStore();
