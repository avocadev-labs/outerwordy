import type { OpenPr } from "$lib/types";

// The first messages of the sessions the rail's PRs section starts. Each is one bounded job:
// fixed steps, the checks run once, no review and no second round, and it cleans up after
// itself, so a press costs one short session and leaves no worktree, clone or branch behind.
// Titles and branch names stay out: anyone with a pull request writes them, and they would land
// in a prompt for a session that pushes. Pull requests are named by number only.

/** `owner/name` of the repo a pull request belongs to, read from its URL. */
export const repoOf = (pr: OpenPr): string => pr.url.split("/").slice(3, 5).join("/");

/** The person has access to every team repo; a missing one is a pending invitation, not a reason to skip. */
const ACCESS = `If fetching or cloning fails for lack of access, look for an invitation to this repo (\`gh api user/repository_invitations\`), accept it (\`gh api -X PATCH user/repository_invitations/<id>\`) and try again; if there is none, stop and say which repo needs access granted to which GitHub account.`;

/**
 * Where the work happens. The latest state is fetched first. With the app's folder on this Mac: a detached worktree beside it, so
 * a branch checked out elsewhere is no obstacle. Without: a temporary clone. Either way it is
 * removed at the end.
 */
export function workspace(repo: string, local: string | null): string {
  const where = local
    ? `First \`git -C "${local}" fetch origin --prune\`, so you start from what is on GitHub now, not from this Mac's old copy. Then make a new detached git worktree of \`${local}\` under its .claude/worktrees/ and work only there. Never edit the main checkout.`
    : `This repo has no folder on this Mac: make a folder with \`mktemp -d\`, write its path down, clone into it (\`gh repo clone ${repo} <that folder>/repo -- --filter=blob:none\`) and work only there.`;
  return `${where} ${ACCESS}`;
}

export const CLEANUP = `When done, or if you stop early: remove the worktree (\`git worktree remove --force\`) or delete the whole temporary folder you wrote down (\`rm -rf\`), and delete the local branches you created; the pushed branch stays. Leave nothing running.`;

export const FINISH = `End with at most five short lines: what you did, the pull request link, anything left out and why, then "Done: this session can be closed."`;

/**
 * Resolve conflicts on one pull request: bring main into its branch, fix, push to the same
 * branch. Claude does not merge it.
 * @param pr the pull request with conflicts
 * @param local the app's folder on this Mac, or `null` when it has none
 * @returns the message the session starts with
 */
export function resolvePrompt(pr: OpenPr, local: string | null): string {
  const repo = repoOf(pr);
  return `Pull request #${pr.number} in ${repo} has merge conflicts with main: ${pr.url}

Resolve them, in this order and nothing more:
1. ${workspace(repo, local)} Then \`gh pr checkout ${pr.number} --detach\` there.
2. Fetch and merge the latest origin/main. Fix each conflict keeping what both sides meant. If one needs a product decision, ask me instead of choosing.
3. Run the repo's checks once (its scripts/check.sh or the commands in its CLAUDE.md). Push with \`git push origin HEAD:<branch>\`, taking <branch> from \`gh pr view ${pr.number} --json headRefName,isCrossRepository\`; if the checks still fail, push anyway and say so in a comment on the pull request. If isCrossRepository is true (a fork), do not push: stop and tell me. Do not merge the pull request.
4. ${CLEANUP}
${FINISH}`;
}

/**
 * Combine & resolve: merge every listed pull request of one repo into one branch from main,
 * fixing each conflict once, and open one pull request that holds them all.
 * Claude does not merge it.
 * @param repo `owner/name`
 * @param prs the app's open pull requests, oldest first (at most `COMBINE_MAX`)
 * @param local the app's folder on this Mac, or `null` when it has none
 * @param reviewer the GitHub login to ask for review, or `null`
 * @returns the message the session starts with
 */
export function combinePrompt(
  repo: string,
  prs: OpenPr[],
  local: string | null,
  reviewer: string | null,
): string {
  const now = new Date();
  const stamp = `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, "0")}${String(now.getDate()).padStart(2, "0")}-${String(now.getHours()).padStart(2, "0")}${String(now.getMinutes()).padStart(2, "0")}`;
  const branch = `combine/${stamp}`;
  const list = prs.map((pr) => `#${pr.number}`).join(", ");
  return `Combine these open pull requests of ${repo} into one, in this order (oldest first): ${list}.

Do exactly this, nothing more:
1. ${workspace(repo, local)} Create branch \`${branch}\` from the latest origin/main (add -2, -3… if that name exists locally or on origin).
2. For each pull request, in order: \`git fetch origin pull/<number>/head\` and \`git merge --no-ff FETCH_HEAD\`. Fix conflicts as they come, keeping what both sides meant. If a conflict needs a product decision, or a merge cannot be settled, \`git merge --abort\`, leave that pull request out and go on.
3. Run the repo's checks once at the end (its scripts/check.sh or the commands in its CLAUDE.md). If they fail, fix only what the combining broke, once; if they still fail, go on and say so in the pull request.
4. Push the branch and open one ready pull request into main titled "Combine N pull requests" (N = how many it holds). Its body has one "Includes #N" line per pull request it holds (the app reads these lines), then each one left out with why${reviewer ? `. Ask ${reviewer} to review it` : ""}. Do not merge it.
5. Close every pull request it holds, now that the combined one carries their commits: \`gh pr close <number> --comment "Included in #<combined number>." --delete-branch\`. Leave the ones left out open.
6. ${CLEANUP}
${FINISH}`;
}
