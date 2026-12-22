// What a Claude session is told when the person accepts a Coach suggestion. This is text Claude
// reads, so it stays as written here and is not translated or shortened in the window.

import type { Term } from "$lib/terminal/types";
import { SHARED_APP, TASKS_HEADING } from "./tasks";
import type { AnalysisTask, Finding, HabitId } from "./types";

/** How a session finds the shared config repo and what it must not do there. */
const SHARED_CONFIG_LOOKUP = `the shared Claude config repo is the clone of the "alina-infra" marketplace listed in ~/.claude/plugins/known_marketplaces.json`;
const SHARED_CONFIG = `Find the shared Claude config repo: read ~/.claude/plugins/known_marketplaces.json, take the "alina-infra" marketplace and use that clone. Its global/CLAUDE.md is what ~/.claude/CLAUDE.md links to, so every Claude session on this Mac reads that clone's working copy: never switch its branch or edit files in it. Instead fetch origin, add a temporary git worktree of that clone on a new branch from origin/main, and do all the work there. Commit, push the branch and open a pull request that requests the other member listed in the clone's team.json as reviewer. Then remove the temporary worktree. Do not merge the pull request, and do not edit ~/.claude/CLAUDE.md directly. If you cannot find the clone, say so in one sentence and stop.`;

/** The rule each habit becomes, as it should read in the shared CLAUDE.md. */
const RULES: Record<HabitId, string> = {
  "keep-what-works":
    "Preserve existing behaviour. A change must not break or remove what already works unless the request says so.",
  "inspect-first":
    "Inspect before changing. Read the existing code for the area first and build on what is there.",
  "extend-not-rebuild":
    "Extend the existing app. Never start a parallel app, copy or rewrite when the project already exists.",
  "explain-simply":
    "Explain results in short plain sentences for a person who is not a developer: what was done, whether it is installed and running, and what to try.",
  "hardware-steps":
    "When work needs a physical step (a card, a cable, a flash, a button on a device), use the hardware-step skill.",
  "role-agent":
    "When a task needs a specialist role (a reviewer, a tester, a researcher), hand it to a subagent for that role instead of describing the role in the prompt.",
  "check-before-done":
    'Before saying an app change is done: build it, install it, reopen the app and confirm the running version is the new one. List what you could not test under "Untested".',
};

const HARDWARE_SKILL = `Also create a skill named "hardware-step" in the shared config's plugin folder, in the same layout as the skills already there. It tells Claude to: give device steps as a short numbered list, one action per line; detect what it can by itself before asking (mounted cards with diskutil, USB and MIDI devices with system_profiler or ioreg) instead of asking whether something is plugged in; accept one-word replies such as "done"; and, when the result is wrong, form a hypothesis from what the person observed before blaming the setup.`;

/** Subagents: general ones go to the shared config, app-specific ones stay in their app. */
const agentTask = (
  examples: string[],
): string => `Also create the subagents these roles call for. The owner typed, for example:
${examples.map((e) => `- "${e}"`).join("\n")}

Look at the agents that already exist first (the shared config's plugin agents folders and ~/.claude/agents) and extend one rather than add a near copy. A role that fits any project is general: add it to the shared config's plugin agents folder, in the layout the agents already there use, in the same pull request. A role tied to one app belongs in that app's .claude/agents/ on a new branch of that app instead; say which you chose for each and why.`;

/** Where Outerwordy keeps a session's notes; the shape lives in crates/core/src/notes.rs. */
const notesFile = (id: string) => `~/.outerwordy/notes/${id}/NOTES.md`;

const supervisorPrompt = (open: Term[]): string =>
  `You supervise ${open.length} Claude sessions that are working on this app at the same time. Each keeps a notes file with its goal, plan and handover:
${open.map((term) => `- ${notesFile(term.id)}${term.goal ? ` (${term.goal})` : ""}`).join("\n")}

Read every notes file, then git status, the branches and git log --oneline -15. Report in short plain lines:
1. What each session is doing and how far it is.
2. Where two sessions touch the same files or contradict each other.
3. The order they should finish in, and which one should pause or be ended.

Do not change code yourself and do not type into the other sessions. Keep your own notes file as the overview, and update it whenever I ask again.`;

/** The exact line a habit adds to the shared rules, shown before the person accepts it. */
export const ruleOf = (id: HabitId): string => RULES[id];

/**
 * One session for one or more habits: every rule line, skill and subagent lands in the same
 * shared-config pull request, so accepting several does not open a pull request each.
 */
export function habitsPrompt(habits: Finding[]): string {
  const one = habits.length === 1;
  const sessions = Math.max(...habits.map((h) => h.sessions));
  const rules = habits
    .map(({ id }) => `${one ? "" : "- "}${RULES[id as HabitId]} <!-- outerwordy:${id} -->`)
    .join("\n");
  const extras = habits.map(({ id, examples }) => extraTask(id as HabitId, examples)).join("");
  return `The owner keeps typing the same ${one ? "instruction" : "instructions"} into their requests (${one ? "" : "up to "}${sessions} sessions so far). Make ${one ? "it a standing rule" : "them standing rules"} so they never have to type ${one ? "it" : "them"} again.

${SHARED_CONFIG}

Add ${one ? "this rule" : "these rules"} to global/CLAUDE.md, ${one ? "in the section it belongs to" : "each in the section it belongs to"} and in the file's own style. Keep the <!-- outerwordy:… --> comment at the end of each line exactly as given, so the app knows the rule exists:

${rules}
${extras}
Use one branch and one pull request for all of it. Finish with two short plain sentences: what you added and the pull request link.`;
}

/** What a finding is called in a session's goal and in a part's heading. */
export function titleOf({ id, kind, project, task }: Finding): string {
  if (task) return task.title;
  if (kind === "claudeMd") return `CLAUDE.md for ${project}`;
  if (kind === "supervisor") return `Supervise the sessions open on ${project}`;
  return `Standing rule: ${id}`;
}

/** How one CLAUDE.md is written, whoever writes it. */
const CLAUDE_MD_TASK = `Read the code, the README and any docs first. Then write a CLAUDE.md of at most 60 lines: what the project is in two sentences; a commands table (build, run, test, install) with only commands you checked exist; the structure; and the conventions you can see in the code. Leave out anything you cannot verify, and do not invent commands.

Work on a new branch, commit it, and push the branch if the repo has a remote. Do not merge.`;

const CLAUDE_MD_PROMPT = `This project has no CLAUDE.md, so every Claude session starts cold here. Write one.

${CLAUDE_MD_TASK} Finish with two short plain sentences: what you wrote and where it is.`;

/** One piece of an "Optimize all" session: its own instruction, and where it runs. */
export interface Part {
  title: string;
  /** The app's local folder, or `null` for work in the shared config. */
  folder: string | null;
  prompt: string;
}

const partBlock = (part: Part, n: number): string =>
  `### Part ${n}: ${part.title}
Where: ${part.folder ?? "shared config"}

${part.prompt}`;

/**
 * "Optimize all": one coordinating session for every open suggestion, so the owner watches one
 * session instead of one per suggestion. Each part runs in a fresh subagent, one at a time;
 * the shared-config parts go to one subagent together so they land in one pull request.
 */
export const optimizeAllPrompt = (parts: Part[]): string =>
  `The Outerwordy Coach found ${parts.length} things worth doing. Do all of them from this one session.

You coordinate and do not do the work yourself. Give each part below to its own fresh subagent, one at a time, in the order given, and start the next as soon as one finishes. Hand the subagent its part exactly as written, with its folder. Give every part whose "Where" is the shared config to one subagent together, so they land in one branch and one pull request, opened once after the last of them.

Do not stop to ask me about each part; decide routine questions yourself. When a part cannot be done, note why and go on. Finish with one short line per part: done or not, and the branch or pull request.

${parts.map((part, i) => partBlock(part, i + 1)).join("\n\n")}`;

/**
 * The session for one task the analysis named. `shared` when it belongs in the shared config,
 * which has its own branch-and-pull-request rules; otherwise it runs in its app.
 */
const taskPrompt = (task: AnalysisTask, shared: boolean): string =>
  `The Outerwordy Coach's analysis of how I work with Claude found this worth doing:

${task.title}
Why: ${task.why}
What to do: ${task.does}

${shared ? SHARED_CONFIG : "Read the relevant code and docs first. Work on a new branch, commit it, and push the branch if the repo has a remote. Do not merge."}
Finish with two short plain sentences: what you changed and where it is.`;

/** What a habit asks for beyond its rule line. */
function extraTask(id: HabitId, examples: string[]): string {
  if (id === "hardware-steps") return `\n${HARDWARE_SKILL}\n`;
  if (id === "role-agent") return `\n${agentTask(examples)}\n`;
  return "";
}

/**
 * The first message of the session that carries out a finding. `open` is the Claude sessions
 * open in this window, which a supervisor coordinates.
 */
export function promptFor(finding: Finding, open: Term[]): string {
  if (finding.task) return taskPrompt(finding.task, finding.project === null);
  if (finding.kind === "claudeMd") return CLAUDE_MD_PROMPT;
  if (finding.kind === "supervisor")
    return supervisorPrompt(
      open.filter((term) => term.kind === "claude" && term.project === finding.project),
    );
  return habitsPrompt([finding]);
}

/** Where a suggestion stands, as the analysis session is told it. */
export type Standing =
  "offered" | "in progress" | "session closed before it landed" | "snoozed" | "never";

/** One line of what the Coach has suggested so far, for the analysis session. */
export interface Ledger {
  finding: Finding;
  standing: Standing;
}

const ledgerLine = ({ finding, standing }: Ledger): string =>
  `- [${standing}] ${finding.kind} ${finding.id}${finding.project ? ` (app ${finding.project})` : ""}${finding.sessions ? `, ${finding.sessions} sessions` : ""}`;

/**
 * "Analyze with Claude": one read-only headless run that goes past the Coach's phrase counts. It
 * checks whether each suggestion landed, finds habits the scan does not know, and ranks what to
 * do next. Its answer is the report the Coach screen shows, so it is shaped for that page: `##`
 * headings and `- ` lines. The run cannot write anything, so it names steps and files none.
 */
export const analysisPrompt = (ledger: Ledger[], apps: string[]): string =>
  `Review how I work with Claude Code and what the Outerwordy Coach has suggested, then tell me what to improve next. This is a report that runs in the background and is shown on a page: you cannot change files, open pull requests or ask me anything, so do not offer to and do not end with a question.

The Coach counts phrases in ~/.claude/history.jsonl and looks for CLAUDE.md files. What it has suggested so far:
${ledger.length ? ledger.map(ledgerLine).join("\n") : "- nothing right now"}

Read:
1. ~/.claude/CLAUDE.md, the shared rules. A <!-- outerwordy:<id> --> marker means a habit landed there.
2. The latest 400 lines of ~/.claude/history.jsonl (one JSON object per line: what I typed, the project, the time).
3. For every suggestion that is not landed: whether its marker or CLAUDE.md exists, and whether a pull request for it is waiting (${SHARED_CONFIG_LOOKUP}, then gh pr list there).

Reply with the report only, no preamble. Use exactly these four headings, each a line starting with "## ", and under each one short plain line per point starting with "- ". No bold, no tables, no numbered lists. The page turns each line under the last heading into a card with a button that starts a Claude session for it.
## Suggested, not done yet
Each suggestion: whether it landed, is stuck (and on what) or never started, and the one action that finishes it.
## Worth improving next
Instructions I keep retyping, corrections and frustrations in my prompts that no rule, skill, agent or CLAUDE.md covers yet. For each: how often, one or two of my own words as evidence, and what to add.
## Rules I keep repeating anyway
Rules already in place that I still type, and why they may not be working.
## ${TASKS_HEADING}
At most five steps worth doing next, most valuable first, each exactly one line of four fields separated by " | ":
- app | what to do, as a short title | why, with how often or my own words as evidence | what a Claude session should do, concretely
The app is "${SHARED_APP}" for a rule, a skill, an agent or a hook in the shared config; otherwise one of these app ids: ${apps.join(", ") || "none"}. Leave out steps the Coach already suggested above. No "|" inside a field.`;
