import type { OpenPr } from "$lib/types";

/**
 * The first message of a session started by Resolve conflicts in the rail's PRs section: bring
 * main into the pull request's branch, fix what conflicts and push to that same branch, so the
 * pull request can be merged. Claude does not merge it. The title stays out: anyone with a pull
 * request can write it, and it would land in a prompt for a session that pushes.
 * @param pr the pull request with conflicts
 * @returns the message the session starts with
 */
export function resolvePrompt(pr: OpenPr): string {
  return `Pull request #${pr.number} (branch \`${pr.branch}\`) has merge conflicts with main: ${pr.url}

Resolve them:
1. In a worktree for \`${pr.branch}\`, fetch and merge the latest main into it.
2. Fix each conflict, keeping what both sides meant to do. If a conflict needs a product decision,
   ask me before choosing.
3. Run the repo's checks, then push to \`${pr.branch}\` so the pull request updates.
4. Tell me in a few lines what conflicted and how you settled it. Do not merge the pull request.`;
}
