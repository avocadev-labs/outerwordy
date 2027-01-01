import * as api from "$lib/api";
import { PERSON_NAME } from "$lib/constants";
import { t, type Key } from "$lib/i18n/index.svelte";
import { nextSteps, readyToTry, stuck, type ReadyItem, type StuckItem } from "$lib/status";
import { dropPrompt, finishPrompt, planPrompt, startPrompt } from "$lib/statusPrompts";
import type { GhUser, Move, Patch, ProjectStatus, Release } from "$lib/types";
import { field } from "./field.svelte";
import { nav } from "./nav.svelte";
import { prs } from "./prs.svelte";
import { terms } from "./terms.svelte";

/** The three groups of the Status layout. */
export type StatusGroup = "ready" | "stuck" | "next";

/** One row, for remembering what was answered on it. */
export const rowKey = (group: StatusGroup, project: string) => `${group}:${project}`;

/** What a row says instead of its buttons. */
export interface Answer {
  text: string;
  /** Shows the session the answer started. */
  show?: () => void;
}

interface StoredAnswer extends Answer {
  /** The project as it was when answered, so the row can stay although it no longer belongs. */
  project: ProjectStatus;
  /** Whether the session it started is still open. An answer without a session has none. */
  open?: () => boolean;
}

/** What is being typed about a release, and which release it was when typing began. */
interface Draft {
  text: string;
  release: Release;
}

const sameStep = (a: ProjectStatus, b: ProjectStatus) =>
  a.next === b.next && a.nextMove?.id === b.nextMove?.id;

/**
 * The Apps screen's Status layout: what to try, what is stuck and what comes next, for
 * everyone's projects. `load` reads what is on this Mac and is cheap; `refresh` asks GitHub.
 * An answered row stays, saying what was answered, until the next refresh.
 */
class StatusStore {
  /** `null` until the first read. */
  projects = $state<ProjectStatus[] | null>(null);
  failed = $state(false);
  /** Whether GitHub has said what the newest releases are. */
  releases = $state<"asking" | "read" | "failed">("asking");
  /**
   * Rows being saved or starting a session, as they were when that began: their buttons wait, and
   * the row stays although what is saved already takes it out of its group.
   */
  busy = $state.raw<Record<string, ProjectStatus>>({});
  /** What is being typed, by row, so closing a box or leaving the screen loses nothing. */
  drafts = $state<Record<string, Draft>>({});
  private answers = $state.raw<Record<string, StoredAnswer>>({});
  private reading: Promise<void> | null = null;
  private readAgain = false;
  private refreshing = false;

  /** The people the filter offers: the two of us, not the organization that owns some repos. */
  get people(): GhUser[] {
    return field.people.filter((p) => p.login in PERSON_NAME);
  }

  /** Whose projects are shown. */
  get who(): string {
    return this.people.some((p) => p.login === field.who) ? field.who : "all";
  }

  /** The projects the people filter leaves: by who owns them. */
  private get visible(): ProjectStatus[] {
    const all = this.projects ?? [];
    return this.who === "all" ? all : all.filter((p) => p.owner === this.who);
  }

  /** The visible projects, those answered or being answered in `group` as they were then. */
  private held(group: StatusGroup): ProjectStatus[] {
    return this.visible.map((p) => {
      const key = rowKey(group, p.id);
      return this.busy[key] ?? (this.said(group, p) ? this.answers[key]!.project : p);
    });
  }

  get ready(): ReadyItem[] {
    return readyToTry(this.held("ready"));
  }

  get stuck(): StuckItem[] {
    return stuck(this.held("stuck"), prs.byProject);
  }

  get next(): ProjectStatus[] {
    return nextSteps(this.visible);
  }

  /** Who else is on a project's next step, by name. */
  takenBy({ nextMove }: ProjectStatus): string | null {
    const by = nextMove?.by;
    return by && by !== field.login ? (PERSON_NAME[by] ?? by) : null;
  }

  /** What was answered on a row, while that still holds. */
  said(group: StatusGroup, project: ProjectStatus): Answer | undefined {
    const answer = this.answers[rowKey(group, project.id)];
    if (!answer || answer.open?.() === false) return undefined;
    // Another step than the one that was started has its own Start.
    if (group === "next" && !sameStep(answer.project, project)) return undefined;
    return answer;
  }

  /**
   * Reads what is on this Mac. Asked during a read, it reads once more after it, so nothing
   * saved meanwhile is missed. A failed read keeps what is on screen.
   */
  load(): Promise<void> {
    this.readAgain = true;
    this.reading ??= this.readAll().finally(() => (this.reading = null));
    return this.reading;
  }

  private async readAll(): Promise<void> {
    while (this.readAgain) {
      this.readAgain = false;
      try {
        this.projects = await api.readStatus();
        this.failed = false;
      } catch {
        this.failed = true;
      }
    }
  }

  /** Asks GitHub for the newest releases, reads again, and lets answered rows go. */
  async refresh(): Promise<void> {
    if (this.refreshing) return;
    this.refreshing = true;
    const answered = new Set(Object.keys(this.answers));
    try {
      this.releases = (await api.refreshStatus().catch(() => false)) ? "read" : "failed";
      await this.load();
      if (this.failed) return;
      this.answers = Object.fromEntries(
        Object.entries(this.answers).filter(([key, a]) => !answered.has(key) || a.open?.()),
      );
    } finally {
      this.refreshing = false;
    }
  }

  /** The box under a release is opening: what was typed before is kept, with its release. */
  openDraft({ project, release }: ReadyItem): void {
    const key = rowKey("ready", project.id);
    if (!this.drafts[key]?.text.trim()) this.drafts[key] = { text: "", release };
  }

  /** Someone tried the release and it works. */
  async works({ project, release }: ReadyItem): Promise<void> {
    const patch = { triedVersion: release.version };
    if (await this.save("ready", project, patch, "board.works.done"))
      delete this.drafts[rowKey("ready", project.id)];
  }

  /** Someone tried the release and it does not: the words typed become the first thing to fix. */
  async wrong(project: ProjectStatus): Promise<boolean> {
    const key = rowKey("ready", project.id);
    const draft = this.drafts[key];
    const text = draft?.text.trim();
    if (!draft || !text) return false;
    const before = project.firstOpenMove ? { before: project.firstOpenMove } : {};
    const fix = { text, kind: "claude" as const, ...before };
    const patch = { triedVersion: draft.release.version, moves: [fix] };
    const saved = await this.save("ready", project, patch, "board.wrong.done");
    if (saved) delete this.drafts[key];
    return saved;
  }

  /** Stops calling these changes stuck. They stay open on GitHub. */
  async park({ project, prs: waiting }: StuckItem): Promise<void> {
    // The core adds these to what is parked already, by either person.
    const parkedPrs = waiting.map((pr) => pr.number);
    await this.save("stuck", project, { parkedPrs }, "board.park.done");
  }

  /** Opens a session that finishes the changes and asks before adding them. */
  async finish({ project, prs: waiting }: StuckItem): Promise<void> {
    const numbers = waiting.map((pr) => pr.number);
    await this.once("stuck", project, () =>
      this.hand("stuck", project, "board.finish.done", (local) =>
        finishPrompt(project.repo ?? project.id, numbers, local),
      ),
    );
  }

  /** Opens a session that says what would be lost and asks before dropping anything. */
  async drop({ project, prs: waiting }: StuckItem): Promise<void> {
    const numbers = waiting.map((pr) => pr.number);
    await this.once("stuck", project, () =>
      this.hand("stuck", project, "board.drop.done", () =>
        dropPrompt(project.repo ?? project.id, numbers),
      ),
    );
  }

  /**
   * Starts a project's next step, or plans one when none is written. Looks first whether the
   * step is still the one on screen: finished elsewhere, it must not start again.
   */
  async start(shown: ProjectStatus): Promise<void> {
    await this.once("next", shown, async () => {
      await this.load();
      if (this.failed) return field.say(t("board.failed"));
      const project = this.projects?.find((p) => p.id === shown.id);
      const taken = project && this.takenBy(project);
      if (!project || !sameStep(project, shown) || taken !== this.takenBy(shown))
        return field.say(t("board.start.changed"));
      const move = field.find(project.id)?.moves.find((m) => m.id === project.nextMove?.id);
      if (move && move.kind !== "own" && !taken) return this.startMove(project, move);
      await this.hand("next", project, "board.start.done", (local) =>
        project.next ? startPrompt(project, local, taken || null) : planPrompt(project, local),
      );
    });
  }

  /**
   * A move of this person's for Claude starts the way it does on its project's page, so it is
   * marked as being worked on. One already in a session shows that session.
   */
  private async startMove(project: ProjectStatus, move: Move): Promise<void> {
    const show = () => {
      const term = terms.forMove(move.id);
      if (term) terms.select(project.id, term.id);
      nav.openProject(project.id, "session");
    };
    if (terms.forMove(move.id)) show();
    else await field.startMove(project.id, move);
    const open = () => terms.forMove(move.id) !== null;
    if (open()) this.answer("next", { text: t("board.start.done"), show, project, open });
  }

  private answer(group: StatusGroup, answer: StoredAnswer): void {
    this.answers = { ...this.answers, [rowKey(group, answer.project.id)]: answer };
  }

  /** Runs one thing at a time per row, so a second press never does it, or another, as well. */
  private async once<T>(
    group: StatusGroup,
    project: ProjectStatus,
    work: () => Promise<T>,
  ): Promise<T | undefined> {
    const key = rowKey(group, project.id);
    if (this.busy[key]) return undefined;
    this.busy = { ...this.busy, [key]: project };
    try {
      return await work();
    } finally {
      const { [key]: _, ...others } = this.busy;
      this.busy = others;
    }
  }

  private async save(
    group: StatusGroup,
    project: ProjectStatus,
    patch: Patch,
    done: Key,
  ): Promise<boolean> {
    const saved = await this.once(group, project, async () => {
      if (!(await field.patchAny(project.id, patch))) return false;
      // While the row is still held: between the two it would leave and take the focus with it.
      this.answer(group, { text: t(done), project });
      return true;
    });
    if (!saved) return false;
    // Not waited for: the row already says it, and the next step may have changed.
    void this.load();
    return true;
  }

  private async hand(
    group: StatusGroup,
    project: ProjectStatus,
    done: Key,
    prompt: (local: string | null) => string,
  ): Promise<void> {
    const step = `${project.nextMove?.id}:${project.next}`;
    const job = `${rowKey(group, project.id)}:${done}:${group === "next" ? step : ""}`;
    const show = () => void prs.run(job, project.id, prompt);
    const open = () => prs.sessionOf(job) !== null;
    if (await prs.run(job, project.id, prompt))
      this.answer(group, { text: t(done), show, project, open });
    else field.say(t("error"));
  }
}

export const status = new StatusStore();
