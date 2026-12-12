import * as api from "$lib/api";
import type { OpenPr } from "$lib/types";
import { field } from "./field.svelte";

/** One pull request in one app: what the merge button and its question are about. */
const keyOf = (project: string, pr: OpenPr) => `${project}#${pr.number}`;

/**
 * "PRs waiting for merge" in the Sessions rail: every app's open pull requests, read through
 * `gh` with the GitHub refresh, and the Merge button. Merging asks first; a merged one stays
 * marked until the next read drops it.
 */
class PrsStore {
  /** Open pull requests by app id; apps with none are left out. */
  byProject = $state<Record<string, OpenPr[]>>({});
  /** The pull request whose Merge was pressed once and now asks to be confirmed. */
  asking = $state<string | null>(null);
  /** The pull request being merged now. */
  merging = $state<string | null>(null);
  private merged = $state<string[]>([]);

  /** The apps with open pull requests that are on this person's field, in field order. */
  get groups(): { id: string; prs: OpenPr[] }[] {
    return field.projects.flatMap(({ project }) => {
      const prs = this.byProject[project.id];
      return prs?.length ? [{ id: project.id, prs }] : [];
    });
  }

  get total(): number {
    return this.groups.reduce((n, g) => n + g.prs.length, 0);
  }

  /** Reads them again. Without `gh` the section just stays as it was. */
  async load(): Promise<void> {
    try {
      this.byProject = await api.openPrs();
      this.merged = [];
    } catch {
      // `gh` missing or signed out: nothing to list.
    }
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

  /** First press asks, the second merges; any other Merge pressed meanwhile asks instead. */
  async press(project: string, pr: OpenPr): Promise<void> {
    const key = keyOf(project, pr);
    if (this.asking !== key) {
      this.asking = key;
      return;
    }
    this.asking = null;
    this.merging = key;
    try {
      await api.mergePr(project, pr.number);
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
