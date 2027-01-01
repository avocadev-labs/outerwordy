import * as api from "$lib/api";
import { t, type Key } from "$lib/i18n/index.svelte";
import { nextSteps, readyToTry, stuck, type ReadyItem, type StuckItem } from "$lib/status";
import { dropPrompt, finishPrompt, planPrompt, startPrompt } from "$lib/statusPrompts";
import type { Patch, ProjectStatus } from "$lib/types";
import { field } from "./field.svelte";
import { prs } from "./prs.svelte";

/** The three groups of the Status layout. */
export type StatusGroup = "ready" | "stuck" | "next";

/** One row, for remembering what was answered on it. */
export const rowKey = (group: StatusGroup, project: string) => `${group}:${project}`;

/**
 * The Apps screen's Status layout: what to try, what is stuck and what comes next, for
 * everyone's projects. An answered row stays, saying what was answered, until the next read.
 */
class StatusStore {
  /** `null` until the first read. */
  projects = $state<ProjectStatus[] | null>(null);
  failed = $state(false);
  /** What each answered row says instead of its buttons. */
  said = $state<Record<string, string>>({});
  private loading = false;

  /** The projects the people filter leaves: by who owns them. */
  private get visible(): ProjectStatus[] {
    const all = this.projects ?? [];
    return field.who === "all" ? all : all.filter((p) => p.owner === field.who);
  }

  get ready(): ReadyItem[] {
    return readyToTry(this.visible);
  }

  get stuck(): StuckItem[] {
    return stuck(this.visible, prs.byProject);
  }

  get next(): ProjectStatus[] {
    return nextSteps(this.visible);
  }

  /** Reads everything again. A failed read keeps what is on screen. */
  async load(): Promise<void> {
    if (this.loading) return;
    this.loading = true;
    const answered = new Set(Object.keys(this.said));
    try {
      this.projects = await api.readStatus();
      this.failed = false;
      // An answer given while this was reading is not in it yet, so its row keeps saying so.
      this.said = Object.fromEntries(
        Object.entries(this.said).filter(([key]) => !answered.has(key)),
      );
    } catch {
      this.failed = true;
    } finally {
      this.loading = false;
    }
  }

  /** Someone tried the release and it works. */
  async works({ project, release }: ReadyItem): Promise<void> {
    await this.save("ready", project, { triedVersion: release.version }, "board.works.done");
  }

  /** Someone tried the release and it does not: their words become the first thing to fix. */
  async wrong({ project, release }: ReadyItem, text: string): Promise<boolean> {
    const before = project.firstOpenMove ? { before: project.firstOpenMove } : {};
    const fix = { text, kind: "claude" as const, ...before };
    return this.save(
      "ready",
      project,
      { triedVersion: release.version, moves: [fix] },
      "board.wrong.done",
    );
  }

  /** Stops calling these changes stuck. They stay open on GitHub. */
  async park({ project, prs: waiting }: StuckItem): Promise<void> {
    const parkedPrs = [...new Set([...project.parkedPrs, ...waiting.map((pr) => pr.number)])];
    await this.save("stuck", project, { parkedPrs }, "board.park.done");
  }

  /** Opens a session that finishes the changes and asks before adding them. */
  async finish({ project, prs: waiting }: StuckItem): Promise<void> {
    const numbers = waiting.map((pr) => pr.number);
    await this.hand("stuck", project, "board.finish.done", (local) =>
      finishPrompt(project.repo ?? project.id, numbers, local),
    );
  }

  /** Opens a session that says what would be lost and asks before dropping anything. */
  async drop({ project, prs: waiting }: StuckItem): Promise<void> {
    const numbers = waiting.map((pr) => pr.number);
    await this.hand("stuck", project, "board.drop.done", () =>
      dropPrompt(project.repo ?? project.id, numbers),
    );
  }

  /**
   * Starts a project's next step, or plans one when none is written. A move of this person's for
   * Claude starts the way it does on its project's page, so it is marked as being worked on.
   */
  async start(project: ProjectStatus): Promise<void> {
    const move = field.find(project.id)?.moves.find((m) => m.id === project.nextMove?.id);
    if (move && move.kind !== "own") {
      await field.startMove(project.id, move);
      return;
    }
    await this.hand("next", project, "board.start.done", (local) =>
      project.next ? startPrompt(project, local) : planPrompt(project, local),
    );
  }

  private answer(group: StatusGroup, project: ProjectStatus, text: Key): void {
    this.said = { ...this.said, [rowKey(group, project.id)]: t(text) };
  }

  private async save(
    group: StatusGroup,
    project: ProjectStatus,
    patch: Patch,
    done: Key,
  ): Promise<boolean> {
    const saved = await field.patchAny(project.id, patch);
    if (saved) this.answer(group, project, done);
    return saved;
  }

  private async hand(
    group: StatusGroup,
    project: ProjectStatus,
    done: Key,
    prompt: (local: string | null) => string,
  ): Promise<void> {
    const opened = await prs.run(`${rowKey(group, project.id)}:${done}`, project.id, prompt);
    if (opened) this.answer(group, project, done);
    else field.say(t("error"));
  }
}

export const status = new StatusStore();
