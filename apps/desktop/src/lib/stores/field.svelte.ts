import * as api from "$lib/api";
import { NEW_MOVE_KIND, NEW_MOVE_SIZE, TEXT_MAX, TEXT_MIN, TOAST_MS } from "$lib/constants";
import { isolate } from "$lib/format";
import { i18n } from "$lib/i18n/index.svelte";
import { nav } from "$lib/stores/nav.svelte";
import { terms } from "$lib/stores/terms.svelte";
import type {
  Candidate,
  Config,
  GhUser,
  Move,
  MoveKind,
  MoveState,
  Note,
  NoteKind,
  NotePatch,
  Patch,
  Presence,
  Project,
  ProjectView,
  ReviewItem,
  Size,
  Stage,
  SyncReport,
  Today,
  Update,
} from "$lib/types";

/** What the project page says right after a move is finished there. */
export interface Flash {
  projectId: string;
  text: string;
}

/** Everything the window shows, and the actions that change it. One write path: `patch`. */
class FieldStore {
  projects = $state<ProjectView[]>([]);
  warnings = $state<string[]>([]);
  config = $state<Config | null>(null);
  hasRemote = $state(false);
  me = $state<GhUser | null>(null);
  people = $state<GhUser[]>([]);
  candidates = $state<Candidate[]>([]);
  presence = $state<Presence[]>([]);
  /** My day, the other people's, and what is suggested for today. */
  today = $state<Today | null>(null);
  /** `all`, or one login: only projects that person owns or collaborates on. */
  who = $state<string>("all");
  loading = $state(true);
  review = $state<ReviewItem[]>([]);
  toast = $state<string | null>(null);
  flash = $state<Flash | null>(null);
  /** A newer release than this build, when GitHub has one. */
  update = $state<Update | null>(null);
  updating = $state(false);
  private toastTimer: ReturnType<typeof setTimeout> | null = null;

  /** The people filter applied. */
  get visible(): ProjectView[] {
    if (this.who === "all") return this.projects;
    return this.projects.filter(
      (p) => p.project.owner === this.who || p.project.collaborators.includes(this.who),
    );
  }

  /** My login as the core knows it; moves and runs are compared against it. */
  get login(): string {
    return this.today?.me.login ?? this.config?.user ?? "";
  }

  /** What my moves add up to so far, as the core derived it. */
  get xp(): number {
    return this.today?.me.standing.xp ?? 0;
  }

  /** The project whose page is on screen. */
  get open(): ProjectView | null {
    return this.find(nav.projectId) ?? null;
  }

  /** The project with this id, if it is on the field. */
  find(id: string | null | undefined): ProjectView | undefined {
    return id ? this.projects.find((p) => p.project.id === id) : undefined;
  }

  /** Everyone on a project except me; empty when it is mine alone. */
  sharedWith(view: ProjectView): string[] {
    return [view.project.owner, ...view.project.collaborators].filter((l) => l !== this.login);
  }

  /** Every category a project here uses, alphabetically. */
  get categories(): string[] {
    const named = this.projects.map((p) => p.project.category?.trim()).filter((c) => !!c);
    return [...new Set(named as string[])].sort((a, b) => a.localeCompare(b));
  }

  /** The visible projects in one stage, most recently touched first. */
  byStage(stage: Stage): ProjectView[] {
    return this.visible
      .filter((p) => p.stage === stage)
      .sort((a, b) => lastTouch(b).localeCompare(lastTouch(a)));
  }

  /** Reads the whole field from the core. */
  async load(): Promise<void> {
    try {
      const f = await api.loadField();
      this.projects = f.projects;
      this.warnings = f.warnings;
      this.config = f.config;
      this.hasRemote = f.hasRemote;
      this.me = f.me ?? null;
      this.people = f.people;
      this.candidates = f.candidates;
      this.presence = f.presence;
      this.today = f.today;
      this.applyConfig(f.config);
      // The window is usable from here; the review list is only read on its own screen.
      this.loading = false;
      this.review = await api.loadReview();
    } catch (e) {
      this.say(String(e));
    } finally {
      this.loading = false;
    }
  }

  /** Puts language, theme and the look presets on the document. */
  applyConfig(c: Config): void {
    const root = document.documentElement;
    if (c.theme === "auto") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", c.theme);
    this.applyLook(c.textScale, c.contrast);
  }

  /** Text size zooms the whole window; quiet-text brightness is a preset the CSS keys on. */
  applyLook(textScale: number, contrast: number): void {
    void api.setZoom(textScale);
    document.documentElement.setAttribute(
      "data-quiet",
      contrast >= 80 ? "bright" : contrast >= 50 ? "normal" : "dim",
    );
  }

  /** Zooms the window to `scale`, within what stays usable, and remembers it without a toast. */
  async zoomTo(scale: number): Promise<void> {
    if (!this.config) return;
    const textScale = Math.round(Math.min(TEXT_MAX, Math.max(TEXT_MIN, scale)) * 100) / 100;
    this.config = { ...this.config, textScale };
    this.applyLook(textScale, this.config.contrast);
    try {
      await api.saveConfig({ textScale });
    } catch (e) {
      this.say(String(e));
    }
  }

  /** One step bigger or smaller than the window is now. */
  zoomBy(step: number): void {
    if (this.config) void this.zoomTo(this.config.textScale + step);
  }

  /** Stores the settings named in the patch, leaving the others as they are, and applies them. */
  async saveConfig(patch: Partial<Config>): Promise<void> {
    try {
      this.config = await api.saveConfig(patch);
      this.applyConfig(this.config);
      this.say(i18n.t("saved"));
    } catch (e) {
      this.say(String(e));
    }
  }

  /** Whether the person said no to this for good (see `Config.dismissed`). */
  isDismissed(key: string): boolean {
    return this.config?.dismissed.includes(key) ?? false;
  }

  /** Says no to something for good: it is saved in the config, so it outlives the window. */
  async dismiss(key: string): Promise<void> {
    await this.dismissAll([key]);
  }

  /** Says no to many things for good with one config write. */
  async dismissAll(keys: string[]): Promise<void> {
    const fresh = keys.filter((key) => !this.isDismissed(key));
    if (!this.config || fresh.length === 0) return;
    const dismissed = [...this.config.dismissed, ...fresh];
    this.config = { ...this.config, dismissed };
    try {
      this.config = await api.saveConfig({ dismissed });
    } catch (e) {
      this.say(String(e));
    }
  }

  /** Applies a patch to one project and swaps the fresh view in place. */
  async patch(id: string, patch: Patch): Promise<boolean> {
    try {
      const r = await api.patchProject(id, patch);
      this.swap(r.view);
      this.reportSync(r.sync);
      this.review = await api.loadReview();
      return true;
    } catch (e) {
      this.say(String(e));
      return false;
    }
  }

  /**
   * Patches any project, the other person's too. One that is not on the field stays off it: the
   * field holds only this person's own.
   */
  async patchAny(id: string, patch: Patch): Promise<boolean> {
    if (this.find(id)) return this.patch(id, patch);
    try {
      this.reportSync((await api.patchProject(id, patch)).sync);
      return true;
    } catch (e) {
      this.say(String(e));
      return false;
    }
  }

  /** Applies a pasted envelope as it is. */
  async applyText(text: string): Promise<boolean> {
    try {
      const r = await api.applyText(text, "paste");
      this.swap(r.view);
      this.reportSync(r.sync);
      return true;
    } catch (e) {
      this.say(String(e));
      return false;
    }
  }

  /** Pulls plan numbers from GitHub (slow), then reloads so progress and creatures update. */
  async refreshGithub(): Promise<void> {
    try {
      const plans = await api.refreshGithub();
      if (Object.keys(plans).length) await this.load();
    } catch (e) {
      this.say(String(e));
    }
  }

  /** Stores a project record exactly as given. */
  async replace(p: Project): Promise<boolean> {
    try {
      const r = await api.replaceProject(p);
      this.swap(r.view);
      this.reportSync(r.sync);
      return true;
    } catch (e) {
      this.say(String(e));
      return false;
    }
  }

  /** Turns a found repo into a project. Returns its id, or `null` when it could not be added. */
  private async adopt(path: string): Promise<string | null> {
    try {
      const r = await api.addCandidate(path);
      this.swap(r.view);
      this.candidates = this.candidates.filter((c) => c.path !== path);
      this.reportSync(r.sync);
      return r.view.project.id;
    } catch (e) {
      this.say(String(e));
      return null;
    }
  }

  /** Turns a found repo into a project and opens it on its details. */
  async addCandidate(path: string): Promise<void> {
    const id = await this.adopt(path);
    if (id) nav.openProject(id, "details");
  }

  /**
   * Turns several found repos into projects and says how many. It stays on the screen it was
   * called from; one that fails stays in the found list with its reason shown.
   */
  async addCandidates(paths: string[]): Promise<number> {
    let added = 0;
    for (const path of paths) {
      if (await this.adopt(path)) added += 1;
    }
    if (added) this.say(i18n.t("discover.added", { n: added }));
    return added;
  }

  /** Applies envelopes in order and stops at the first that fails, which stays reported. */
  async applyAll(envelopes: string[]): Promise<boolean> {
    for (const envelope of envelopes) {
      if (!(await this.applyText(envelope))) return false;
    }
    return true;
  }

  /** Stops offering a found repo. */
  async excludePath(path: string): Promise<void> {
    try {
      this.config = await api.excludePath(path);
      this.candidates = this.candidates.filter((c) => c.path !== path);
    } catch (e) {
      this.say(String(e));
    }
  }

  /** Drops a project from the field and leaves its page. */
  async archive(id: string): Promise<void> {
    try {
      const r = await api.archiveProject(id);
      this.projects = this.projects.filter((p) => p.project.id !== id);
      this.reportSync(r.sync);
      nav.forget(id);
    } catch (e) {
      this.say(String(e));
    }
  }

  /** Opens the user's terminal app in the project folder, resuming `session` when given. */
  async continueInTerminal(id: string, session?: string): Promise<boolean> {
    try {
      await api.continueInTerminal(id, session);
      return true;
    } catch (e) {
      this.say(String(e));
      return false;
    }
  }

  /**
   * The one way a move of kind claude or answer starts: marks it doing, opens the project on its
   * Session tab and hands the move to a Claude session there.
   */
  async startMove(projectId: string, move: Move): Promise<void> {
    if (!(await this.setMoveState(projectId, move, "doing"))) return;
    nav.openProject(projectId, "session");
    const session = await terms.begin(projectId, move);
    this.say(session ? i18n.t("move.handed") : (terms.error ?? i18n.t("error")));
  }

  /** Starts or resumes a move a person does away from the terminal: it is only marked doing. */
  async startOwnMove(projectId: string, move: Move): Promise<void> {
    const resumed = move.state === "back";
    if (!(await this.setMoveState(projectId, move, "doing"))) return;
    nav.closeSheet();
    this.say(i18n.t(resumed ? "move.resumed" : "move.started"));
  }

  /** Marks a move finished and says what it earned and how much the creature grew. */
  async finishMove(projectId: string, move: Move): Promise<void> {
    const before = this.find(projectId);
    const xp = this.xp;
    if (!(await this.setMoveState(projectId, move, "done"))) return;
    await this.load();
    const after = this.find(projectId);
    const text = before && after ? this.doneText(before, after, this.xp - xp) : "";
    this.flash = { projectId, text };
    this.say(text || i18n.t("flash.done"));
  }

  /** Sets a started move aside to come back to; the core gives part of its reward now. */
  async pauseMove(projectId: string, move: Move): Promise<void> {
    const xp = this.xp;
    if (!(await this.setMoveState(projectId, move, "back"))) return;
    await this.load();
    this.say(i18n.t("move.kept", { n: Math.max(0, this.xp - xp) }));
  }

  /** Adds a move at the end of a project's list. */
  addMove(
    projectId: string,
    text: string,
    size: Size = NEW_MOVE_SIZE,
    kind: MoveKind = NEW_MOVE_KIND,
  ): Promise<boolean> {
    return this.patch(projectId, { moves: [{ text, size, kind }] });
  }

  /** Saves an idea, a link or a doc in a project's notebook. A link keeps its address as `url`. */
  addNote(projectId: string, kind: NoteKind, text: string): Promise<boolean> {
    const note: NotePatch =
      kind === "link"
        ? { kind, title: text.replace(/^https?:\/\//, ""), url: text }
        : { kind, title: text };
    return this.patch(projectId, { notes: [note] });
  }

  /** Turns an idea into a move: the note goes, a move with its text arrives, in one write. */
  async promoteNote(projectId: string, note: Note): Promise<void> {
    const ok = await this.patch(projectId, {
      notes: [{ id: note.id, dropped: true }],
      moves: [{ text: note.title }],
    });
    if (ok) this.say(i18n.t("note.promoted"));
  }

  /** Pushes and pulls now, at the user's request, then reloads. */
  async sync(): Promise<void> {
    try {
      this.reportSync(await api.syncNow(), true);
      await this.load();
    } catch (e) {
      this.say(String(e));
    }
  }

  /** After a background sync: reload when someone else's changes arrived, and show a warning. */
  async synced(report: SyncReport): Promise<void> {
    if (report.changed) await this.load();
    this.reportSync(report);
  }

  /** Quiet on failure: no release access is not worth interrupting anyone for. */
  async checkUpdate(): Promise<void> {
    try {
      this.update = await api.checkUpdate();
    } catch {
      this.update = null;
    }
  }

  /** Installs the release found by `checkUpdate`; the app restarts itself when it is in place. */
  async installUpdate(): Promise<void> {
    if (!this.update || this.updating) return;
    this.updating = true;
    try {
      await api.applyUpdate();
    } catch (e) {
      this.say(i18n.t("update.failed", { e: String(e) }));
    } finally {
      this.updating = false;
    }
  }

  /** Shows a short message at the bottom of the window. */
  say(msg: string): void {
    this.toast = msg;
    if (this.toastTimer) clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => (this.toast = null), TOAST_MS);
  }

  private setMoveState(projectId: string, move: Move, state: MoveState): Promise<boolean> {
    this.flash = null;
    return this.patch(projectId, { moves: [{ id: move.id, state }] });
  }

  /** "+10 XP · Dorcula grew 3 px": the gain is the core's own number, read before and after. */
  private doneText(before: ProjectView, after: ProjectView, gain: number): string {
    const lit = (v: ProjectView) => Math.round(v.cells.length * v.progress);
    const params = { g: gain, p: isolate(after.project.title), n: lit(after) - lit(before) };
    if (params.n <= 0) return gain > 0 ? i18n.t("move.done.plain", params) : "";
    return i18n.t(
      after.progress >= 1 && before.progress < 1 ? "move.hatched" : "move.done",
      params,
    );
  }

  private swap(v: ProjectView): void {
    const i = this.projects.findIndex((p) => p.project.id === v.project.id);
    if (i >= 0) this.projects[i] = v;
    else this.projects = [...this.projects, v];
  }

  private reportSync(s: SyncReport, loud = false): void {
    if (s.warnings.length) this.say(s.warnings[0]!);
    else if (loud) this.say(i18n.t("synced"));
  }
}

function lastTouch(p: ProjectView): string {
  return (
    [p.lastSessionAt, p.project.workedAt, p.project.touched?.at].filter(Boolean).sort().at(-1) ?? ""
  );
}

export const field = new FieldStore();
