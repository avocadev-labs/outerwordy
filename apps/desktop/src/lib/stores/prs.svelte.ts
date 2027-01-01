import * as api from "$lib/api";
import { t } from "$lib/i18n/index.svelte";
import { combinePrompt, repoOf, resolvePrompt } from "$lib/prPrompts";
import type { OpenPr, PrApp, PrReadFailure } from "$lib/types";
import { field } from "./field.svelte";
import { nav } from "./nav.svelte";
import { terms } from "./terms.svelte";

/** One pull request in one app: what the merge button and its question are about. */
const keyOf = (project: string, pr: OpenPr) => `${project}#${pr.number}`;

/** Whether Merge can be offered: anything without conflicts, approved or not, drafts too. */
export const mergeable = (pr: OpenPr) => pr.state !== "conflicts";

/** The most pull requests one Combine & resolve takes, so one session stays short. */
export const COMBINE_MAX = 15;

/** What Merge all, or one app's Merge these, covers: every app, or that app's id. */
export type Scope = "all" | string;

/**
 * "PRs waiting for merge" in the Sessions rail: every app's open pull requests, both people's and
 * drafts too, read through `gh` with the GitHub refresh or Refresh, and the Merge and Resolve
 * conflicts buttons. Merging asks first; a merged one stays marked until the next read drops it.
 * Merge all merges every pull request without conflicts, one after another, in the app itself.
 */
class PrsStore {
  /** Open pull requests by app id; apps with none are left out. */
  byProject = $state<Record<string, OpenPr[]>>({});
  /** The pull request whose Merge was pressed once and now asks to be confirmed. */
  asking = $state<string | null>(null);
  /** The pull request being merged now. */
  merging = $state<string | null>(null);
  /** The name and colour of each app in the last read. */
  apps = $state<Record<string, PrApp>>({});
  /** Repos whose pull requests could not be read in the last read. */
  failed = $state<PrReadFailure[]>([]);
  /** The Merge all (or Merge these) that was pressed once and now asks to be confirmed. */
  bulkAsking = $state<Scope | null>(null);
  /** How far a running Merge all has got. */
  bulk = $state<{ scope: Scope; done: number; total: number } | null>(null);
  /** Whether a read is on its way. */
  loading = $state(false);
  /** When the list was last read, for the line under the heading. */
  readAt = $state<string | null>(null);
  /** Whether the last read failed altogether: `gh` missing, signed out or offline. */
  readFailed = $state(false);
  private merged = $state<string[]>([]);
  /** The app whose Combine & resolve was pressed once and now asks to be confirmed. */
  combineAsking = $state<string | null>(null);
  /**
   * The session each job started, by job: `<app>#<number>` for Resolve conflicts, `<app>` for
   * Combine & resolve. A job never gets a second session while its first is open.
   */
  private sessions = $state<Record<string, string>>({});
  /** Jobs whose session is being started right now. */
  private starting = new Set<string>();

  /**
   * Every app with open pull requests, the other person's too: this person's own in field
   * order first, then the rest by name. The field holds only this person's apps, so the list
   * comes from the read, not from it.
   */
  get groups(): { id: string; prs: OpenPr[] }[] {
    const order = new Map(field.projects.map(({ project }, i) => [project.id, i]));
    const rank = (id: string) => order.get(id) ?? Number.MAX_SAFE_INTEGER;
    return Object.entries(this.byProject)
      .filter(([, prs]) => prs.length)
      .sort(([a], [b]) => rank(a) - rank(b) || this.title(a).localeCompare(this.title(b)))
      .map(([id, prs]) => ({ id, prs }));
  }

  /** An app's name for its card: the field's when it is this person's, else the read's. */
  title(id: string): string {
    return field.find(id)?.project.title ?? this.apps[id]?.title ?? id;
  }

  get total(): number {
    return this.groups.reduce((n, g) => n + g.prs.length, 0);
  }

  /** Reads them again. Without `gh` the section just stays as it was. */
  async load(): Promise<void> {
    if (this.loading) return;
    this.loading = true;
    try {
      const read = await api.openPrs();
      this.byProject = read.byProject;
      this.apps = read.apps;
      this.failed = read.failed;
      this.merged = [];
      this.readAt = new Date().toISOString();
      this.readFailed = false;
    } catch {
      // `gh` missing or signed out: the list stays as it was.
      this.readFailed = true;
    } finally {
      this.loading = false;
    }
  }

  /** The session a job started, while it is still open. */
  sessionOf(job: string): string | null {
    const id = this.sessions[job];
    return id && terms.byId(id) ? id : null;
  }

  /** The session Resolve conflicts started on a pull request, while it is still open. */
  resolvingTerm(project: string, pr: OpenPr): string | null {
    return this.sessionOf(keyOf(project, pr));
  }

  /** The session Combine & resolve started for an app, while it is still open. */
  combiningTerm(project: string): string | null {
    return this.sessionOf(project);
  }

  /**
   * Shows the job's open session, or starts one with `prompt` and shows it. An app with a
   * folder on this Mac gets the session there; one without (the other person's) gets it in the
   * shared workspace, where the prompt clones the repo for the job. A press while one is
   * starting does nothing, so a double press never makes two. Returns whether a session is open.
   */
  async run(
    job: string,
    project: string,
    prompt: (local: string | null) => string,
  ): Promise<boolean> {
    if (this.starting.has(job)) return true;
    const open = this.sessionOf(job);
    const local = field.find(project)?.project.localPath ?? null;
    this.starting.add(job);
    let term;
    try {
      term = open
        ? terms.byId(open)
        : await terms.start(local ? project : "", "claude", { prompt: prompt(local) });
    } finally {
      this.starting.delete(job);
    }
    if (!term) return false;
    this.sessions = { ...this.sessions, [job]: term.id };
    terms.focus(term.id);
    nav.go("sessions");
    return true;
  }

  /**
   * Starts a Claude session told to bring main into the pull request's branch, fix the
   * conflicts and push to the same branch, and shows it. A second press shows that session.
   */
  async resolve(project: string, pr: OpenPr): Promise<void> {
    await this.run(keyOf(project, pr), project, (local) => resolvePrompt(pr, local));
  }

  /** The pull requests Combine & resolve would take for an app, oldest first. */
  combinable(project: string): OpenPr[] {
    return (this.byProject[project] ?? [])
      .filter((pr) => !this.isMerged(project, pr))
      .slice()
      .sort((a, b) => a.createdAt.localeCompare(b.createdAt))
      .slice(0, COMBINE_MAX);
  }

  /**
   * First press asks; the second starts one session that merges the app's open pull requests
   * into one branch, fixes each conflict once and opens one pull request. Once started, a press
   * shows that session.
   */
  async combine(project: string): Promise<void> {
    // A press while its session is still starting would ask again over it.
    if (this.starting.has(project)) return;
    if (!this.combiningTerm(project) && this.combineAsking !== project) {
      this.combineAsking = project;
      this.asking = null;
      this.bulkAsking = null;
      return;
    }
    const list = this.combinable(project);
    const [first] = list;
    // The other person on these pull requests, never a bot, asked to review the combined one.
    const reviewer =
      list
        .map((pr) => pr.author)
        .find((a) => a !== field.login && !/\[bot\]$|^dependabot/.test(a)) ?? null;
    try {
      if (first)
        await this.run(project, project, (local) =>
          combinePrompt(repoOf(first), list, local, reviewer),
        );
    } finally {
      this.combineAsking = null;
    }
  }

  /** How many of an app's open pull requests wait beyond what one Combine & resolve takes. */
  combineLeft(project: string): number {
    const open = (this.byProject[project] ?? []).filter((pr) => !this.isMerged(project, pr));
    return Math.max(0, open.length - COMBINE_MAX);
  }

  /** Takes back a Combine & resolve that is asking. */
  cancelCombine(): void {
    this.combineAsking = null;
  }

  isMerged(project: string, pr: OpenPr): boolean {
    return this.merged.includes(keyOf(project, pr));
  }

  isAsking(project: string, pr: OpenPr): boolean {
    return this.asking === keyOf(project, pr);
  }

  isMerging(project: string, pr: OpenPr): boolean {
    return this.merging === keyOf(project, pr);
  }

  /** The pull requests Merge all (or one app's Merge these) would merge now, oldest first. */
  ready(scope: Scope): { project: string; pr: OpenPr }[] {
    return this.groups
      .filter((g) => scope === "all" || g.id === scope)
      .flatMap((g) => g.prs.map((pr) => ({ project: g.id, pr })))
      .filter(({ project, pr }) => mergeable(pr) && !this.isMerged(project, pr))
      .sort((a, b) => a.pr.createdAt.localeCompare(b.pr.createdAt));
  }

  /**
   * First press asks; the second merges every pull request in `scope` without conflicts, one
   * after another, so a conflict an earlier merge causes stops only that one. Ends with one line:
   * how many merged and which were skipped, with why.
   */
  /** Whether a merge, one or many, is under way: every Merge waits for it. */
  get busy(): boolean {
    return this.merging !== null || this.bulk !== null;
  }

  async pressAll(scope: Scope): Promise<void> {
    if (this.busy) return;
    if (this.bulkAsking !== scope) {
      this.bulkAsking = scope;
      this.asking = null;
      return;
    }
    this.bulkAsking = null;
    const list = this.ready(scope);
    const skipped: string[] = [];
    let done = 0;
    this.bulk = { scope, done, total: list.length };
    for (const { project, pr } of list) {
      try {
        await api.mergePr(project, pr.number, pr.state === "draft");
        this.merged = [...this.merged, keyOf(project, pr)];
      } catch (e) {
        skipped.push(`${project} #${pr.number}: ${String(e).split("\n")[0]}`);
      }
      this.bulk = { scope, done: ++done, total: list.length };
    }
    this.bulk = null;
    const merged = list.length - skipped.length;
    field.say(
      skipped.length
        ? t("sessions.prs.all.doneSkipped", { merged, skipped: skipped.join("; ") })
        : t("sessions.prs.all.done", { merged }),
    );
  }

  /** Takes back a Merge all that is asking. */
  cancelAll(): void {
    this.bulkAsking = null;
  }

  /** First press asks, the second merges; any other Merge pressed meanwhile asks instead. */
  async press(project: string, pr: OpenPr): Promise<void> {
    const key = keyOf(project, pr);
    if (this.busy) return;
    if (this.asking !== key) {
      this.asking = key;
      this.bulkAsking = null;
      return;
    }
    this.asking = null;
    this.merging = key;
    try {
      await api.mergePr(project, pr.number, pr.state === "draft");
      this.merged = [...this.merged, key];
    } catch (e) {
      field.say(String(e));
    } finally {
      this.merging = null;
    }
  }

  /** Takes back a Merge that is asking. */
  cancel(): void {
    this.asking = null;
  }
}

export const prs = new PrsStore();
