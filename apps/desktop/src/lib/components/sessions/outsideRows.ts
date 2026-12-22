// The rail rows for conversations not open in this window: Claude's agents, each in the section
// its state belongs to (a stuck one in "Needs you"), and everything that ended, in "Completed".

import { ago } from "$lib/format";
import { t, type Key } from "$lib/i18n/index.svelte";
import { matchesQuery } from "$lib/search";
import { field } from "$lib/stores/field.svelte";
import { terms } from "$lib/stores/terms.svelte";
import type { Agent, Mood } from "$lib/terminal/types";
import type { ProjectView, Session } from "$lib/types";

/** One rail row for a conversation not open here. */
export interface OutsideRow {
  key: string;
  app: ProjectView | undefined;
  title: string | null;
  line: string;
  mood: Mood;
  /** When it last did something, for the most recent first. */
  recent: number;
  /** Whether it is the conversation on screen now (a pane went to it with ← inside Claude). */
  on: boolean;
  /** Whether it cannot be opened here. */
  locked: boolean;
  /** The conversation it shows, hidden for good when it is deleted. */
  sessionId: string;
  /** Claude's id for a background agent still running, which deleting stops first. */
  liveAgent: string | null;
  /** Claude's id for an ended agent, which deleting takes off Claude's list. */
  endedAgent: string | null;
  open: () => Promise<unknown>;
}

export interface OutsideRows {
  /** Agents Claude runs now, by the rail section they belong in. */
  byMood: Partial<Record<Mood, OutsideRow[]>>;
  /** Finished agents and ended conversations, most recent first. */
  done: OutsideRow[];
}

type LiveState = Exclude<Agent["state"], "ended">;
const LINE: Record<LiveState, Key> = {
  blocked: "sessions.outside.needs",
  working: "sessions.outside.working",
  resting: "sessions.outside.resting",
};
const MOOD: Record<LiveState, Mood> = { blocked: "needs", working: "running", resting: "resting" };

const deleted = (id: string | null) => id !== null && field.isDismissed(`session:${id}`);
const openHere = (id: string | null) => !!terms.byId(id) || !!terms.showing(id);
const byRecent = (a: OutsideRow, b: OutsideRow) => b.recent - a.recent;

/** Whether the pane on screen shows this conversation now. */
function onScreen(sessionId: string | null): boolean {
  const current = terms.byId(terms.current);
  return !!sessionId && !!current && terms.shownSession(current) === sessionId;
}

/** Opens an agent: the pane already showing it, else a new one attached to it. */
function openAgent(agent: Agent): Promise<unknown> {
  const pane = agent.sessionId ? terms.showingTerm(agent.sessionId) : null;
  if (pane) return Promise.resolve(terms.focus(pane.id));
  return show(terms.openAgent(agent.id ?? ""));
}

/** Opens a session this window now holds, or says why it could not. */
async function show(starting: Promise<{ id: string } | null>) {
  const term = await starting;
  if (!term) return field.say(terms.error ?? t("error"));
  terms.focus(term.id);
}

function allSessions() {
  return field.projects.flatMap((app) => app.sessions.map((session) => ({ app, session })));
}

/**
 * When an agent's conversation last moved; one not seen in any app counts from when Claude
 * started it, so agents outside every app keep Claude's order instead of tying.
 */
function agentRecent(agent: Agent, sessions: { session: Session }[]): number {
  const found = sessions.find(({ session }) => session.id === agent.sessionId);
  return found ? Date.parse(found.session.lastAt) : (agent.startedAt ?? 0);
}

function liveRow(agent: Agent, state: LiveState, recent: number): OutsideRow {
  // One in someone's terminal stays there: two Claudes on one conversation clash.
  const locked = agent.kind === "interactive" || !agent.id;
  return {
    key: agent.id ?? agent.sessionId ?? agent.cwd,
    app: agent.project ? field.find(agent.project) : undefined,
    title: agent.name,
    line: t(locked ? "sessions.outside.running" : LINE[state]),
    mood: MOOD[state],
    recent,
    on: onScreen(agent.sessionId),
    locked: locked && !terms.showingTerm(agent.sessionId ?? ""),
    sessionId: agent.sessionId ?? agent.id ?? "",
    liveAgent: locked ? null : agent.id,
    endedAgent: null,
    open: () => openAgent(agent),
  };
}

/** A finished agent: opening it resumes its conversation in the folder it worked in. */
function endedRow(agent: Agent, recent: number): OutsideRow {
  return {
    key: agent.id ?? agent.sessionId ?? agent.cwd,
    app: agent.project ? field.find(agent.project) : undefined,
    title: agent.name,
    line: t("sessions.done.agent", { ago: ago(new Date(recent).toISOString(), "en") }),
    mood: "resting",
    recent,
    on: false,
    locked: !agent.id || !agent.sessionId,
    sessionId: agent.sessionId ?? agent.id ?? "",
    liveAgent: null,
    endedAgent: agent.id,
    open: () => show(terms.openAgent(agent.id ?? "")),
  };
}

function pastRow(app: ProjectView, session: Session): OutsideRow {
  return {
    key: session.id,
    app,
    title: session.title ?? null,
    line: t("sessions.outside.open", { ago: ago(session.lastAt, "en") }),
    mood: "resting",
    recent: Date.parse(session.lastAt),
    on: false,
    locked: false,
    sessionId: session.id,
    liveAgent: null,
    endedAgent: null,
    open: () => show(terms.start(app.project.id, "claude", { resume: session.id })),
  };
}

/**
 * Every conversation not open in this window, placed where it belongs. Whatever is open here
 * or was deleted is left out.
 * @param query the rail's search text; empty keeps every row
 */
export function outsideRows(query: string): OutsideRows {
  const found = (row: OutsideRow) =>
    matchesQuery(query, [row.title, row.app?.project.title, row.app?.project.id]);
  const sessions = allSessions();
  const known = terms.agents.filter(
    (a) =>
      // One shown in a pane that went to it with ← keeps its own row, lit while on screen.
      !terms.byId(a.id) &&
      !terms.byId(a.sessionId) &&
      !terms.hasRow(a) &&
      !deleted(a.sessionId ?? a.id),
  );
  const byMood: Partial<Record<Mood, OutsideRow[]>> = {};
  const done: OutsideRow[] = [];
  for (const agent of known) {
    const recent = agentRecent(agent, sessions);
    if (agent.state === "ended") {
      done.push(endedRow(agent, recent));
      continue;
    }
    const row = liveRow(agent, agent.state, recent);
    (byMood[row.mood] ??= []).push(row);
  }
  for (const { app, session } of sessions) {
    if (session.running || openHere(session.id) || deleted(session.id)) continue;
    if (terms.agents.some((a) => a.sessionId === session.id)) continue;
    done.push(pastRow(app, session));
  }
  for (const mood of Object.keys(byMood) as Mood[])
    byMood[mood] = byMood[mood]?.filter(found).sort(byRecent);
  return { byMood, done: done.filter(found).sort(byRecent) };
}

/**
 * Deletes rows for good. A running agent is stopped first, one at a time; the rest go together:
 * one call to take ended agents off Claude's list and one config write.
 */
export async function removeOutside(rows: OutsideRow[]): Promise<void> {
  const live = rows.filter((row) => row.liveAgent);
  for (const row of live) await terms.remove(row.sessionId, row.liveAgent);
  const rest = rows.filter((row) => !row.liveAgent);
  if (!rest.length) return;
  await terms.removeEnded(
    rest.map((row) => row.sessionId),
    rest.flatMap((row) => (row.endedAgent ? [row.endedAgent] : [])),
  );
}
