// What the Status layout puts in each of its three groups. Plain functions of what was read, so
// the rules can be tested without a window.

import { STUCK_AFTER_DAYS, TRY_WITHIN_DAYS } from "$lib/constants";
import type { Domain, OpenPr, ProjectStatus, Release } from "$lib/types";

const DAY_MS = 86_400_000;
const daysSince = (iso: string, now: number) => (now - new Date(iso).getTime()) / DAY_MS;

/** Domains where a step a person does is a step at the instrument. */
const HANDS_ON: readonly Domain[] = ["music", "electronics", "hardware"];

export interface ReadyItem {
  project: ProjectStatus;
  release: Release;
}
export interface StuckItem {
  project: ProjectStatus;
  /** Finished changes nobody added, oldest first. Never empty. */
  prs: OpenPr[];
}

/** Recent releases nobody has answered for yet, newest first. */
export function readyToTry(projects: ProjectStatus[], now = Date.now()): ReadyItem[] {
  return projects
    .flatMap((project) => (project.release ? [{ project, release: project.release }] : []))
    .filter(
      ({ project, release }) =>
        release.version !== project.triedVersion &&
        daysSince(release.publishedAt, now) <= TRY_WITHIN_DAYS,
    )
    .sort((a, b) => b.release.publishedAt.localeCompare(a.release.publishedAt));
}

/**
 * Projects with finished changes that have waited too long for a decision, longest first.
 * Drafts are not finished, and parked ones were decided on.
 */
export function stuck(
  projects: ProjectStatus[],
  openPrs: Record<string, OpenPr[]>,
  now = Date.now(),
): StuckItem[] {
  return projects
    .map((project) => ({
      project,
      prs: (openPrs[project.id] ?? [])
        .filter(
          (pr) =>
            pr.state !== "draft" &&
            !project.parkedPrs.includes(pr.number) &&
            daysSince(pr.createdAt, now) >= STUCK_AFTER_DAYS,
        )
        .sort((a, b) => a.createdAt.localeCompare(b.createdAt)),
    }))
    .filter(({ prs }) => prs.length > 0)
    .sort((a, b) => a.prs[0]!.createdAt.localeCompare(b.prs[0]!.createdAt));
}

/** Projects still being worked on: those with a next step first, then by name. */
export function nextSteps(projects: ProjectStatus[]): ProjectStatus[] {
  return projects
    .filter((p) => !p.shelved)
    .sort((a, b) => Number(!a.next) - Number(!b.next) || a.title.localeCompare(b.title));
}

/** Whether the next step is a person's, at the instrument. */
export const needsHands = (p: ProjectStatus): boolean =>
  p.nextMove?.kind === "own" && HANDS_ON.includes(p.domain);

/** The codes commit titles start with. Any other "Word:" is part of what the title says. */
const CODE = /^(feat|fix|docs|chore|refactor|perf|test|style|build|ci|revert)(\([^)]*\))?!?:\s+/i;

/** A pull request's title without its `feat(scope):` code. */
export const plainTitle = (title: string): string => title.replace(CODE, "").replace(/\.$/, "");
