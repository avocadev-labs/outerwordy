import type { ProjectStatus } from "$lib/types";
import { CLEANUP, FINISH, workspace } from "./prPrompts";

// The first messages of the sessions the Status layout starts. Pull requests are named by number
// only, for the reason given in prPrompts.ts.

const numbers = (prs: number[]) => prs.map((n) => `#${n}`).join(", ");

const PLAIN = `I may not be a developer: speak in plain words about what the app does, not about branches or code.`;

/**
 * Finish the changes that were never added: bring them up to date, check them, then ask once
 * whether to add them.
 * @param repo `owner/name`
 * @param prs the pull request numbers, oldest first
 * @param local the app's folder on this Mac, or `null` when it has none
 * @returns the message the session starts with
 */
export function finishPrompt(repo: string, prs: number[], local: string | null): string {
  return `These finished changes of ${repo} were never added to the app: ${numbers(prs)}. Help me finish them. ${PLAIN}

Do exactly this, nothing more:
1. ${workspace(repo, local)}
2. For each pull request, in order: check it out detached (\`gh pr checkout <number> --detach -R ${repo}\`), merge the latest origin/main into it, fix conflicts keeping what both sides meant, run the repo's checks once (its scripts/check.sh or the commands in its CLAUDE.md), and push to the same branch. If one is already in main or no longer makes sense, say so and go on.
3. Tell me in one sentence each what they add and whether the checks passed, then ask me one question: add them to the app, or leave them. Merge only the ones I say yes to, and only after I say it.
4. ${CLEANUP}
${FINISH}`;
}

/**
 * Drop the changes that were never added, after showing what would be lost and asking.
 * @param repo `owner/name`
 * @param prs the pull request numbers, oldest first
 * @returns the message the session starts with
 */
export function dropPrompt(repo: string, prs: number[]): string {
  return `I am thinking of dropping these finished changes of ${repo}, which were never added to the app: ${numbers(prs)}. ${PLAIN}

Do exactly this, nothing more:
1. Read each one on GitHub (\`gh pr view <number> -R ${repo}\` and \`gh pr diff <number> -R ${repo}\`). Change nothing yet.
2. Tell me in one sentence each what would be lost, and which of it is already in the app. Then ask me one question: drop them all, keep some, or keep them all.
3. Only for the ones I say to drop, and only after I say it: \`gh pr close <number> -R ${repo} --comment "Dropped on purpose."\`. Keep the branches, so this can be undone, unless I ask you to delete them.
End with at most three short lines: what was closed, what stayed, then "Done: this session can be closed."`;
}

/** Where a session about a project works: its team repo, else its folder here, else it asks. */
function place(p: ProjectStatus, local: string | null): string {
  if (p.repo) return workspace(p.repo, local);
  return local
    ? `Its folder on this Mac is \`${local}\`. If that is a git repo, work in a new worktree under its .claude/worktrees/, never in the main checkout.`
    : "I have no folder or GitHub repo of ours written for it: ask me where it is.";
}

const ASK = `Merge, close or delete nothing without asking me.`;
/** How changed files reach the app: saved where the other person sees them, added only when asked. */
const DELIVER = `If you changed files: run the repo's checks (its scripts/check.sh or the commands in its CLAUDE.md), commit on a new branch, push it and open a ready pull request, unless the repo's CLAUDE.md says to deliver another way. Then ask me one question: add it to the app now, or leave it. ${ASK}`;
/** The same where the repo may be someone else's: nothing leaves this Mac unasked. */
const KEEP_LOCAL = `If you changed files: run its checks if it has any and commit on a new local branch. This is not one of our own GitHub repos: push nothing and open no pull request before I say so. ${ASK}`;

/**
 * Do a project's next step.
 * @param p the project, with `next` written
 * @param local the app's folder on this Mac, or `null` when it has none
 * @param other who else is already on this step, or `null`
 * @returns the message the session starts with
 */
export function startPrompt(
  p: ProjectStatus,
  local: string | null,
  other: string | null = null,
): string {
  const taken = other
    ? `\n${other} already started this step. Before doing anything, look for their open branches and pull requests, tell me what is there, and ask me whether to go on from it.\n`
    : "";
  return `The next step for ${p.title} is: ${p.next}
${taken}
${PLAIN} Do this one step. If it needs me at the instrument or anywhere away from the screen, do not do it for me: guide me one short step at a time and wait for my answer.
If files have to change: ${place(p, local)}
${p.repo ? DELIVER : KEEP_LOCAL}
Tell me what changed and how to try it, and suggest the next step in one sentence.
${CLEANUP}
${FINISH}`;
}

/**
 * Work out a next step for a project that has none.
 * @param p the project
 * @param local the app's folder on this Mac, or `null` when it has none
 * @returns the message the session starts with
 */
export function planPrompt(p: ProjectStatus, local: string | null): string {
  return `${p.title} has no next step written. Help me choose one. ${PLAIN}

1. Read only what says where it stands: its README, docs/PLAN.md, open pull requests and recent commits. ${place(p, local)} Change no files of the project.
2. Offer me two or three possible next steps, one sentence each, with your recommendation first, and ask me to choose.
3. Save my choice with \`ow move add ${p.id} "<the step>"\`.
4. ${CLEANUP}`;
}
