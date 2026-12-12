import * as api from "$lib/api";
import { t } from "$lib/i18n/index.svelte";
import { resolvePrompt } from "$lib/resolvePrompt";
import type { OpenPr, PrApp, PrReadFailure } from "$lib/types";
import { field } from "./field.svelte";
import { nav } from "./nav.svelte";
import { terms } from "./terms.svelte";

/** One pull request in one app: what the merge button and its question are about. */
const keyOf = (project: string, pr: OpenPr) => `${project}#${pr.number}`;

/** Whether Merge can be offered: anything without conflicts, approved or not, drafts too. */
export const mergeable = (pr: OpenPr) => pr.state !== "conflicts";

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
  private merged = $state<string[]>([]);
  /** The session started to resolve each pull request's conflicts, by pull request. */
  private resolving = $state<Record<string, string>>({});
  /** Pull requests whose Resolve conflicts session is being started right now. */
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
    } catch {
      // `gh` missing or signed out: nothing to list.
    } finally {
      this.loading = false;
    }
  }

  /** The session already started on a pull request's conflicts, while it is still open. */
  resolvingTerm(project: string, pr: OpenPr): string | null {
    const id = this.resolving[keyOf(project, pr)];
    return id && terms.byId(id) ? id : null;
  }

  /**
   * Starts a Claude session in the app, told to bring main into the pull request's branch, fix
   * the conflicts and push to the same branch, and shows it. A second press shows that session.
   */
  async resolve(project: string, pr: OpenPr): Promise<void> {
    const key = keyOf(project, pr);
    // A second press while the session is still starting would start another one.
    if (this.starting.has(key)) return;
    const running = this.resolvingTerm(project, pr);
    this.starting.add(key);
    let term;
    try {
      term = running
        ? terms.byId(running)
        : await terms.start(project, "claude", { prompt: resolvePrompt(pr) });
    } finally {
      this.starting.delete(key);
    }
    if (!term) return;
    this.resolving = { ...this.resolving, [key]: term.id };
    terms.focus(term.id);
    nav.go("sessions");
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
