// Browser mode: an imitation of the terminal layer, so `pnpm dev` in a plain browser can show
// session tabs, states and the Tell Claude card. It echoes typing; nothing runs.

import type { TermHandlers } from "./api";
import type { AskMode, AskReply, DigestKind, StartOptions, Term, TermKind, Unsaved } from "./types";

const encoder = new TextEncoder();
const attached = new Map<string, TermHandlers>();
let listener: ((terms: Term[]) => void) | null = null;
let counter = 0;

const terms: Term[] = [
  {
    id: "mock-claude-1",
    project: "partgeist",
    kind: "claude",
    cwd: "~/private-projects/with-dor/partgeist",
    createdAt: new Date().toISOString(),
    goal: "Make used_for optional for simple items",
    alive: true,
    state: {
      term: "mock-claude-1",
      activity: "needs",
      need: { kind: "plan", text: "" },
      tool: null,
      contextTokens: 171_000,
      todos: [
        { text: "Make used_for optional in the model", done: true },
        { text: "Migrate existing rows", done: false },
      ],
      at: new Date().toISOString(),
    },
  },
  {
    id: "mock-claude-2",
    project: "outerwordy",
    kind: "claude",
    cwd: "~/private-projects/with-dor/outerwordy",
    createdAt: new Date().toISOString(),
    goal: "Session rail with the creatures",
    alive: true,
    state: {
      term: "mock-claude-2",
      activity: "running",
      need: null,
      tool: "Edit",
      contextTokens: 148_000,
      todos: [],
      at: new Date().toISOString(),
    },
  },
];

function changed(): void {
  listener?.(terms.map((t) => ({ ...t })));
}

export const termList = async (): Promise<Term[]> => terms.map((t) => ({ ...t }));

export async function termStart(
  project: string,
  kind: TermKind,
  options: StartOptions,
): Promise<Term> {
  const id = options.resume ?? `mock-${kind}-${++counter + 2}`;
  const existing = terms.find((t) => t.id === id);
  if (existing) return { ...existing };
  const term: Term = {
    id,
    project,
    kind,
    cwd: `~/${project}`,
    createdAt: new Date().toISOString(),
    moveId: options.moveId,
    goal: options.prompt?.split("\n")[0]?.slice(0, 90),
    alive: true,
    state:
      kind === "claude"
        ? {
            term: id,
            activity: options.prompt ? "running" : "idle",
            need: null,
            tool: null,
            contextTokens: 12_000,
            todos: [],
            at: new Date().toISOString(),
          }
        : null,
  };
  terms.push(term);
  changed();
  return { ...term };
}

export async function termAttach(id: string, handlers: TermHandlers): Promise<void> {
  attached.set(id, handlers);
  const term = terms.find((t) => t.id === id);
  const banner =
    term?.kind === "shell"
      ? "browser preview: a shell would run here\r\n$ "
      : "browser preview: Claude Code would run here\r\n> ";
  handlers.onOutput(encoder.encode(banner));
}

export async function termWrite(id: string, data: string): Promise<void> {
  attached.get(id)?.onOutput(encoder.encode(data.replace(/\r/g, "\r\n")));
}

export async function termDetach(id: string): Promise<void> {
  attached.delete(id);
}

export async function termEnd(id: string): Promise<void> {
  attached.delete(id);
  const index = terms.findIndex((t) => t.id === id);
  if (index >= 0) terms.splice(index, 1);
  changed();
}

export async function ask(project: string, mode: AskMode, text: string): Promise<AskReply> {
  await new Promise((resolve) => setTimeout(resolve, 900));
  if (mode === "coach") {
    return {
      text: "## Suggested, not done yet\n- keep-what-works: landed.\n## Top 3\n- Browser preview: the report would appear here.",
      sessionId: null,
      envelope: null,
      preview: null,
      previewError: null,
    };
  }
  if (mode === "ask") {
    return {
      text: "Browser preview: Claude's short answer would appear here.",
      sessionId: "mock-ask-session",
      envelope: null,
      preview: null,
      previewError: null,
    };
  }
  const envelope = JSON.stringify({
    schema: "outerwordy/v1",
    op: "upsert",
    project: { id: project, moves: [{ text, size: "S", kind: "claude" }] },
  });
  return {
    text: "Browser preview: added it as one small move.",
    sessionId: "mock-ask-session",
    envelope,
    preview: null,
    previewError: null,
  };
}

export function lastAnswer(): Promise<string | null> {
  return Promise.resolve("used_for is now optional. Tests pass; the migration has not run yet.");
}

export function conversation(): Promise<string | null> {
  return Promise.resolve(
    "You:\nmake used_for optional\n\nClaude:\nused_for is now optional. Tests pass; the migration has not run yet.",
  );
}

export async function digest(kind: DigestKind): Promise<string> {
  await new Promise((resolve) => setTimeout(resolve, 700));
  return kind === "summarize"
    ? "• used_for is now optional in the model\n• The migration for existing rows has not run yet\n• Tests pass\n→ Approve the plan so the migration runs"
    : "Claude wants to change the data so simple items no longer need a reason filled in. That saves typing, but the rows that already exist have to be updated.\n→ Approve or reject the plan";
}

const notes = new Map<string, string>();
const MOCK_NOTES = `# Session notes

## Goal
Make used_for optional for simple items

## Done when
- A simple item saves without used_for
- Existing rows still open

## Plan
- [x] Make the field optional in the model
- [ ] Migrate existing rows
- [ ] Install and reopen

## Decisions
- Simple items are the ones with no parent

## Only a person can test
- Add a resistor in the installed app

## Handover
Model changed, tests pass. The migration waits for the plan to be approved.

## Next for you
Approve the migration plan
`;

export const notesRead = async (id: string): Promise<string> => notes.get(id) ?? MOCK_NOTES;

export const termUnsaved = async (_id: string): Promise<Unsaved | null> => ({
  changed: 3,
  ahead: 0,
  branch: "main",
});

export async function notesWrite(id: string, text: string): Promise<void> {
  notes.set(id, text);
}

export async function onSessions(handler: (terms: Term[]) => void): Promise<() => void> {
  listener = handler;
  return () => {
    listener = null;
  };
}
