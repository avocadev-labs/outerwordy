// Which background agent an attached pane shows. `claude attach` lets the person go back to
// Claude's agents view (←) and open another agent in the same terminal, and so does a plain
// session; Claude tells no one: no status line, no title. Its screen does say it: the prompt
// box's top border carries the conversation's name, and the footer points to the agents view.

import type { Agent } from "./types";

/** The prompt box's top border with the agent's name: `──── octatrack sidecar ─`. */
const NAMED_BORDER = /^─{3,} (.+?) ─+$/;
/** The footer's pointer to the agents view: `← 5 agents`, `← 1 agent` or `← for agents`. */
const BACK_TO_AGENTS = /← (?:\d+ agents?|for agents)\b/;

/** One count of the agents view's count line. Claude puts any of its statuses first. */
const COUNT =
  "\\d+ (?:working|completed|blocked|waiting|idle|stopped|failed|needs input|awaiting input)";
/**
 * The agents view's count line: `1 awaiting input · 2 working · 1 completed`, `1 completed`.
 * Every count names a status of Claude's, or a test summary (`3 passed · 1 failed`) reads as it.
 */
const AGENTS_COUNT = new RegExp(`^${COUNT}(?: · ${COUNT})*$`);

/** Whether the screen is Claude's agents list itself (after ←), not any one conversation. */
export function onAgentsList(lines: string[]): boolean {
  if (lines.some((line) => BACK_TO_AGENTS.test(line))) return false;
  return lines.some((line) => AGENTS_COUNT.test(line.trim()));
}

/** The agent name an attached screen shows, or `null` when the screen is not an agent's. */
export function attachedName(lines: string[]): string | null {
  if (!lines.some((line) => BACK_TO_AGENTS.test(line))) return null;
  for (const line of [...lines].reverse()) {
    const name = NAMED_BORDER.exec(line.trim())?.[1];
    if (name) return name;
  }
  return null;
}

/** Whether a name on screen is this agent's; a long name Claude cut short ends in "…". */
export function sameName(agentName: string, onScreen: string): boolean {
  if (!onScreen.endsWith("…")) return agentName === onScreen;
  return agentName.startsWith(onScreen.slice(0, -1).trimEnd());
}

/** How a pane remembers the agent it shows: Claude's short id, else its conversation. */
export function agentKey(agent: Agent): string | null {
  return agent.id ?? agent.sessionId;
}

/** What one read of a pane's screen says for sure: Claude's agents list, or a conversation. */
export type ScreenView = { list: true } | { list: false; name: string | null };

/**
 * What a screen shows, or `null` when it cannot say: a frame half drawn, or a menu or prompt
 * over the footer. `null` is no news, never "nothing on screen".
 */
export function readView(lines: string[]): ScreenView | null {
  if (onAgentsList(lines)) return { list: true };
  // The footer says a conversation is on screen; a border without a name is one not named yet.
  if (!lines.some((line) => BACK_TO_AGENTS.test(line))) return null;
  return { list: false, name: attachedName(lines) };
}

/**
 * The agent a pane shows, by the name on its screen. `current` wins a tie, then a live agent
 * over an ended one, so two agents with one name never move the pane's row by mistake.
 * `"none"` when the name is no agent's (the pane's own conversation is not always listed);
 * `null` when several agents fit.
 */
export function shownAgent(
  name: string,
  agents: Agent[],
  current: string | null,
): Agent | "none" | null {
  const named = agents.filter((a) => agentKey(a) && a.name !== null && sameName(a.name, name));
  if (!named.length) return "none";
  const mine = named.find((a) => agentKey(a) === current);
  if (mine) return mine;
  const live = named.filter((a) => a.state !== "ended");
  const pool = live.length ? live : named;
  return pool.length === 1 ? (pool[0] ?? null) : null;
}
