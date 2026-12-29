// Short builders for the store tests: a session, one of Claude's agents, an app, a screen.
import type { Agent, SessionState, Term } from "$lib/terminal/types";
import type { ProjectView } from "$lib/types";

export const term = (id: string, more: Partial<Term> = {}): Term => ({
  id,
  project: "app",
  kind: "claude",
  cwd: "/apps/app",
  createdAt: "2026-12-22T10:00:00Z",
  goal: `${id} goal`,
  alive: true,
  state: null,
  ...more,
});

/** What the hooks last reported in a pane: which conversation, doing what. */
export const reported = (
  termId: string,
  sessionId: string,
  activity: SessionState["activity"] = "idle",
): SessionState => ({
  term: termId,
  activity,
  need: null,
  tool: null,
  contextTokens: null,
  todos: [],
  sessionId,
  at: null,
});

export const agent = (id: string, name: string, more: Partial<Agent> = {}): Agent => ({
  id,
  sessionId: `${id}-session`,
  name,
  cwd: "/apps/app",
  kind: "background",
  state: "working",
  startedAt: 1,
  project: "app",
  term: null,
  ...more,
});

export const app = (id: string, sessions: { id: string; title: string }[] = []): ProjectView =>
  ({
    project: { id, title: id.toUpperCase() },
    sessions: sessions.map((s) => ({ ...s, lastAt: "2026-12-22T10:00:00Z", running: false })),
  }) as unknown as ProjectView;

/** A pane showing a conversation by name, with Claude's footer under it. */
export const conversation = (name: string): string[] => [`──── ${name} ─`, "> ", "← 5 agents"];
/** A pane showing Claude's own agents list. */
export const AGENTS_LIST = ["Working", "2 working · 1 completed"];
