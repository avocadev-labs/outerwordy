import * as api from "$lib/terminal/api";
import { COMPACT_COMMAND, ENTER_AFTER_MS, FRESH_PROMPT, KEY_ENTER } from "$lib/terminal/constants";
import { agentKey, readView, sameName, shownAgent } from "$lib/terminal/agentScreen";
import { activityOf, needLine } from "$lib/terminal/describe";
import { t } from "$lib/i18n/index.svelte";
import { field } from "$lib/stores/field.svelte";
import { notToday } from "$lib/stores/notToday.svelte";
import type { Activity, Agent, StartOptions, Term, TermKind } from "$lib/terminal/types";
import type { Move } from "$lib/types";

/** Activity ranks for picking the session that most deserves the screen. */
const URGENCY = { needs: 0, running: 1, idle: 2, ended: 3 } as const;

/** What a session is called: its conversation's name once it has one, else its first words. */
const named = (term: Term): string | null => term.title ?? term.goal ?? null;

/**
 * What a pane's screen last showed for sure: Claude's agents list, or a conversation by the
 * name on screen. `agent` is the agent that conversation belongs to (`agentKey`), `null` for
 * the pane's own; it stays put on the list and when a name fits several agents.
 */
type Seen = { list: boolean; name: string | null; agent: string | null };

const sameSeen = (a: Seen | undefined, b: Seen) =>
  a !== undefined && a.list === b.list && a.name === b.name && a.agent === b.agent;

/** A copy of a by-term record with one entry set, or taken out when `value` is `null`. */
function withEntry<T>(record: Record<string, T>, id: string, value: T | null): Record<string, T> {
  const rest = Object.fromEntries(Object.entries(record).filter(([key]) => key !== id));
  return value === null ? rest : { ...rest, [id]: value };
}

/** The terminals this Mac has open and what each Claude session is doing. */
class TermStore {
  list = $state<Term[]>([]);
  /** Claude's own agents on this Mac, as its agents view lists them. */
  agents = $state<Agent[]>([]);
  /** The last failure, for the caller to show; cleared by the next success. */
  error = $state<string | null>(null);
  /** The session each project's Session tab was last pointed at. */
  private chosen = $state<Record<string, string>>({});
  /** Moves typed into a session that was already open, by move id. */
  private handed = $state<Record<string, string>>({});
  /** Sessions seen ending a turn since they last started working. */
  private turnEnded = $state<Record<string, boolean>>({});
  /**
   * What each pane's screen last showed for sure, by term id: the one word on which
   * conversation is on screen, read by the title, the notes and the rail alike.
   */
  private seen = $state<Record<string, Seen>>({});
  /** Panes whose last screen read found a conversation without a name; nothing shows it. */
  private nameless = new Set<string>();
  /** Bumped when a pane is pointed back at its own agent, so its terminal reconnects. */
  reattached = $state<Record<string, number>>({});
  /** Sessions whose finished turn the person has not looked at yet. */
  private unseen = $state<Record<string, boolean>>({});
  /** The session the Sessions screen shows, when one was picked. */
  current = $state<string | null>(null);
  /** The session whose terminal is on screen, set by the screen that shows it. */
  onScreen = $state<string | null>(null);
  /** Told about every fresh list before it replaces the old one; the alerts listen here. */
  onChange: ((before: Term[], after: Term[]) => void) | null = null;
  private stop: (() => void) | null = null;

  /** Loads the list and keeps it current. Safe to call again; it listens only once. */
  async watch(): Promise<void> {
    await this.load();
    this.stop ??= await api.onSessions((terms) => this.receive(terms));
  }

  /**
   * Takes a fresh list. A session that just started needing the person raises one system
   * notification, but only while the window is in the background: in front, the strip shows it.
   */
  private receive(terms: Term[]): void {
    const already = new Set(this.needing.map((t) => t.id));
    for (const term of terms) this.noteTurn(this.byId(term.id), term);
    this.onChange?.(this.list, terms);
    this.list = terms;
    if (document.hasFocus()) return;
    for (const term of this.needing) {
      if (!already.has(term.id))
        void api.notify(t("needs.notify", { p: term.project }), needLine(term));
    }
  }

  async load(): Promise<void> {
    await this.attempt(async () => {
      this.list = await api.termList();
    });
  }

  /** Reads Claude's agents list again. A failed read keeps the last one. */
  async loadAgents(): Promise<void> {
    try {
      this.agents = await api.agentsList();
    } catch {
      // Claude's list could not be read this time; the next read tries again.
    }
  }

  /**
   * What a session is doing. A Claude session started here reports through its hooks; an agent
   * opened from Claude's list has none, so Claude's own word for it is used.
   */
  activity(term: Term): Activity {
    const shown = this.shownAgent(term);
    if (!shown) return activityOf(term);
    const state = this.agentBy(shown)?.state;
    return state === "blocked" ? "needs" : state === "working" ? "running" : "idle";
  }

  /**
   * The agent Claude moved this session into, when it did. The pane then talks to that agent,
   * and both the pane's own Claude and the agent report to it, so the agent's word is the one
   * that holds. Several agents can name one pane (one started from its agents view inherits
   * its settings), so the one it was started as wins, then the oldest: the pane's own came first.
   */
  movedTo(term: Term): Agent | null {
    if (term.kind !== "claude") return null;
    const mine = this.agents.filter((a) => a.term === term.id && a.state !== "ended");
    const started = (a: Agent) => a.startedAt ?? Number.MAX_SAFE_INTEGER;
    return (
      mine.find((a) => a.id === term.agent) ??
      mine.reduce<Agent | null>(
        (oldest, a) => (!oldest || started(a) < started(oldest) ? a : oldest),
        null,
      )
    );
  }

  /**
   * The agent a pane talks to now (`agentKey`): one picked in Claude's agents view (←), else
   * the one it was opened on or moved into. `null` while a pane shows its own conversation.
   */
  shownAgent(term: Term): string | null {
    if (term.kind === "shell") return null;
    const own = term.kind === "agent" ? term.id : (this.movedTo(term)?.id ?? null);
    return this.seen[term.id]?.agent ?? own;
  }

  /** The agent a pane belongs to: the one it was opened on, started as, or moved into. */
  private ownAgent(term: Term): string | null {
    if (term.kind === "agent") return term.id;
    return term.agent ?? this.movedTo(term)?.id ?? null;
  }

  /** Whether ← inside Claude took this pane to an agent other than its own. */
  wandered(term: Term): boolean {
    const shown = this.seen[term.id]?.agent;
    if (shown == null || shown === this.ownAgent(term)) return false;
    // An agent started from this pane's agents view names the pane: it lives here, and the row
    // follows it instead of pulling the pane back to the first one.
    return this.agentBy(shown)?.term !== term.id;
  }

  /** The pane showing a conversation now, when one does. */
  showingTerm(sessionId: string): Term | null {
    return this.list.find((t) => this.shownSession(t) === sessionId) ?? null;
  }

  /** Points a pane that wandered off back at its own agent. */
  async reattach(term: Term): Promise<void> {
    await this.attempt(() => api.termReattach(term.id));
    this.seen = withEntry(this.seen, term.id, null);
    this.nameless.delete(term.id);
    this.reattached[term.id] = (this.reattached[term.id] ?? 0) + 1;
  }

  /** The app a session's own rail row names: never the agent its pane wandered to. */
  rowApp(term: Term): string {
    return this.wandered(term) ? term.project : this.shownApp(term);
  }

  /** What a session's own rail row says it is for. */
  rowGoal(term: Term): string | null {
    return this.wandered(term) ? named(term) : this.shownGoal(term);
  }

  private agentBy(key: string): Agent | null {
    return this.agents.find((a) => a.id === key || a.sessionId === key) ?? null;
  }

  /** Opens one of Claude's background agents in a terminal here; `null` when it could not. */
  async openAgent(id: string): Promise<Term | null> {
    return this.attempt(async () => {
      const term = await api.agentOpen(id);
      if (!this.byId(term.id)) this.list = [...this.list, term];
      return term;
    });
  }

  forProject(project: string): Term[] {
    return this.list.filter((t) => t.project === project);
  }

  byId(id: string | null): Term | null {
    return this.list.find((t) => t.id === id) ?? null;
  }

  /** The conversation a terminal shows now: its own, or one switched to inside Claude. */
  shownSession(term: Term): string {
    const own = term.state?.sessionId ?? term.id;
    const id = this.shownAgent(term);
    if (!id) return own;
    return this.agentBy(id)?.sessionId ?? (term.kind === "agent" ? id : own);
  }

  /**
   * Notes which conversation a pane shows now, from the name on its screen: another agent picked
   * in Claude's agents view, or the session's own conversation again.
   */
  readAgentScreen(term: Term, lines: string[]): void {
    const view = readView(lines);
    // A frame that cannot say keeps what was last seen for sure; reading it as "nothing on
    // screen" made the notes jump to a stale conversation and back.
    if (!view) return;
    const before = this.seen[term.id];
    // A redraw can blank the name for a frame while the footer stays; only a name missing on
    // two reads in a row is a conversation without one.
    const nameless = !view.list && view.name === null;
    const confirmed =
      !nameless || this.nameless.has(term.id) || (before?.list === false && before.name === null);
    if (nameless) this.nameless.add(term.id);
    else this.nameless.delete(term.id);
    if (!confirmed) return;
    const kept = before?.agent ?? null;
    const next: Seen = view.list
      ? { list: true, name: null, agent: kept }
      : { list: false, name: view.name, agent: this.agentNamed(term, view.name, kept) };
    if (!sameSeen(before, next)) this.seen = withEntry(this.seen, term.id, next);
  }

  /**
   * The agent a pane shows by the name on its screen: `null` for its own conversation, `kept`
   * when the name cannot say (several agents fit, or none and the pane is no session of ours).
   */
  private agentNamed(term: Term, name: string | null, kept: string | null): string | null {
    // A conversation with no name yet (a fresh one, after /clear) is taken for the session's
    // own: Claude names the agents it runs.
    if (name === null) return term.kind === "claude" ? null : kept;
    const seen = shownAgent(name, this.agents, kept ?? this.shownAgent(term));
    if (!seen) return kept;
    // A name no agent has is the pane's own conversation: Claude does not always list it.
    if (seen === "none") return term.kind === "claude" ? null : kept;
    const key = agentKey(seen);
    const ownAgent = this.ownAgent(term);
    if (ownAgent !== null) return key === ownAgent ? null : key;
    // A pane with no agent of its own: its hooks name its own conversation. With an agent, they
    // name whichever conversation reported last, which says nothing about which one is its own.
    const ownSession = term.kind === "claude" ? (term.state?.sessionId ?? term.id) : null;
    return seen.sessionId !== null && seen.sessionId === ownSession ? null : key;
  }

  /**
   * The size of the conversation a pane shows now. Several conversations can report to one
   * pane (one started from its agents view does), so the pane's latest report may be another's.
   */
  tokens(term: Term): number {
    const state = term.state;
    if (!state) return 0;
    const shown = this.shownSession(term);
    return (
      state.contextBySession?.[shown] ??
      (state.sessionId === shown || !state.sessionId ? (state.contextTokens ?? 0) : 0)
    );
  }

  /** Whether a pane shows Claude's agents list, where no one conversation is on screen. */
  onAgentsList(term: Term): boolean {
    return this.seen[term.id]?.list === true;
  }

  /** Whether a conversation is on screen in one of this window's terminals. */
  showing(sessionId: string | null): boolean {
    return sessionId !== null && this.list.some((t) => this.shownSession(t) === sessionId);
  }

  /**
   * What a terminal shows after a switch inside Claude: the other conversation's app and title.
   * `null` while it shows its own conversation.
   */
  switchedTo(term: Term): { project: string; title: string | null } | null {
    const shown = this.shownAgent(term);
    if (shown !== null && shown === this.ownAgent(term)) return null;
    const id = this.shownSession(term);
    if (id === term.id) return null;
    const agent = this.agents.find((a) => a.sessionId === id);
    if (agent) return { project: agent.project ?? term.project, title: agent.name };
    for (const app of field.projects) {
      const session = app.sessions.find((s) => s.id === id);
      if (session) return { project: app.project.id, title: session.title ?? null };
    }
    return { project: term.project, title: null };
  }

  /** The app of the conversation a terminal shows now. */
  shownApp(term: Term): string {
    return this.switchedTo(term)?.project ?? term.project;
  }

  /** What the conversation a terminal shows now is for. */
  shownGoal(term: Term): string | null {
    const switched = this.switchedTo(term);
    const known = switched ? switched.title : named(term);
    // The name on screen wins when what we know is a different conversation's (a stale switch).
    const onScreen = this.seen[term.id]?.name;
    return onScreen && !(known && sameName(known, onScreen)) ? onScreen : known;
  }

  /** Whether `term` is a session started here whose own conversation is `sessionId`. */
  private owns(term: Term, sessionId: string): boolean {
    if (term.kind !== "claude") return false;
    const agent = this.ownAgent(term);
    return (
      (term.state?.sessionId ?? term.id) === sessionId ||
      (agent !== null && this.agentBy(agent)?.sessionId === sessionId)
    );
  }

  /**
   * Whose notes a pane shows: the session started here whose conversation is on screen now,
   * followed the way the title is (a switch in Claude's agents view, then the name on screen).
   * `null` on the agents list or for a conversation not started here, which has no notes.
   */
  notesOwner(term: Term): string | null {
    if (this.onAgentsList(term)) return null;
    const shown = this.shownSession(term);
    const bySession = this.list.find((t) => this.owns(t, shown)) ?? null;
    const onScreen = this.seen[term.id]?.name;
    if (!onScreen) return bySession?.id ?? null;
    const name = bySession && named(bySession);
    if (name && sameName(name, onScreen)) return bySession.id;
    // Only one session by that name counts: two alike say nothing about which is on screen.
    const byName = this.list.filter((t) => {
      const own = t.kind === "claude" ? named(t) : null;
      return own !== null && sameName(own, onScreen);
    });
    return (byName.length === 1 ? byName[0] : bySession)?.id ?? null;
  }

  /** Sessions still running; ended ones stay listed so they can be reopened, but are not counted. */
  get live(): Term[] {
    return this.list.filter((t) => t.alive);
  }

  /** Claude sessions stopped on something only the person can give, minus those put aside today. */
  get needing(): Term[] {
    return this.list.filter((t) => t.state?.activity === "needs" && !notToday.has(t.id));
  }

  /** Remembers a turn that ended while this window watched: working or waiting, then idle. */
  private noteTurn(before: Term | null, after: Term): void {
    const now = activityOf(after);
    if (now === "running") {
      // Working again means the person picked it back up, so it no longer waits for tomorrow.
      notToday.back(after.id);
      this.turnEnded[after.id] = false;
      this.unseen[after.id] = false;
    } else if (now === "idle" && before && activityOf(before) !== "idle") {
      this.turnEnded[after.id] = true;
      // A turn that ends on the session being watched has been seen already.
      this.unseen[after.id] = !this.watching(after.id);
    }
  }

  /** Whether the person is looking at this session right now. */
  watching(id: string): boolean {
    return document.hasFocus() && this.onScreen === id;
  }

  /** Claude finished a turn here and the person has not looked yet: ready to try. */
  ready(term: Term): boolean {
    return activityOf(term) === "idle" && this.unseen[term.id] === true;
  }

  /** Sessions with a finished turn nobody has looked at. */
  get readyList(): Term[] {
    return this.list.filter((t) => this.ready(t));
  }

  /** Puts a session on the Sessions screen and counts its finished turn as seen. */
  focus(id: string): void {
    this.current = id;
    this.unseen[id] = false;
  }

  /** The session after the current one that is waiting for the person, for the "next" key. */
  nextWaiting(): Term | null {
    const waiting = [...this.needing, ...this.readyList];
    const at = waiting.findIndex((t) => t.id === this.current);
    return waiting[(at + 1) % Math.max(1, waiting.length)] ?? null;
  }

  /**
   * Continues a session's work in a new one that inherits its notes. The old session is left
   * as it is, so nothing is lost if the new one goes wrong.
   */
  async fresh(term: Term): Promise<Term | null> {
    const next = await this.start(term.project, "claude", {
      prompt: FRESH_PROMPT,
      notesFrom: term.id,
    });
    if (next) this.focus(next.id);
    return next;
  }

  /** The live session a move was handed to, when there is one. */
  forMove(moveId: string): Term | null {
    const handed = this.byId(this.handed[moveId] ?? null);
    return handed ?? this.list.find((t) => t.moveId === moveId && t.alive) ?? null;
  }

  /**
   * Whether Claude has ended a turn on a move and now sits idle: the moment to look at the
   * result. It never ticks the move; only the person knows whether the result is good.
   */
  turnDone(moveId: string): boolean {
    const term = this.forMove(moveId);
    return !!term && activityOf(term) === "idle" && this.turnEnded[term.id] === true;
  }

  /** A project's most urgent session when it is waiting or working: what a card should flag. */
  busy(project: string): Term | null {
    const term = this.best(project);
    return term && activityOf(term) !== "idle" && activityOf(term) !== "ended" ? term : null;
  }

  /** The session of a project to show first: one that needs an answer, then a running one. */
  best(project: string): Term | null {
    const rank = (t: Term) => URGENCY[t.state?.activity ?? "idle"];
    return [...this.forProject(project)].sort((a, b) => rank(a) - rank(b))[0] ?? null;
  }

  /** Puts one of a project's sessions on its Session tab. */
  select(project: string, id: string): void {
    this.chosen[project] = id;
  }

  /** The session a project's Session tab shows: the one chosen, else the most urgent one. */
  shown(project: string): Term | null {
    const chosen = this.byId(this.chosen[project] ?? null);
    return chosen?.project === project ? chosen : this.best(project);
  }

  /**
   * Hands a move to Claude: an idle session of the project gets it typed in, otherwise a new
   * session starts with it as its first message. Returns the session, selected, or `null`.
   */
  async begin(project: string, move: Move): Promise<Term | null> {
    const idle = this.forProject(project).find(
      (t) => t.kind === "claude" && t.alive && t.state?.activity === "idle",
    );
    if (idle) {
      this.handed[move.id] = idle.id;
      this.turnEnded[idle.id] = false;
      await this.say(idle.id, move.text);
    }
    const term =
      idle ?? (await this.start(project, "claude", { prompt: move.text, moveId: move.id }));
    if (term) this.select(project, term.id);
    return term;
  }

  /** Starts a session, shows it, and returns it; `null` when it could not start (see `error`). */
  async open(project: string, kind: TermKind, options: StartOptions = {}): Promise<Term | null> {
    const term = await this.start(project, kind, options);
    if (term) this.select(project, term.id);
    return term;
  }

  /** Starts a session and returns it, or `null` when it could not start (see `error`). */
  async start(project: string, kind: TermKind, options: StartOptions = {}): Promise<Term | null> {
    return this.attempt(async () => {
      const term = await api.termStart(project, kind, options);
      if (!this.byId(term.id)) this.list = [...this.list, term];
      return term;
    });
  }

  /** Ends a session's program and forgets it. */
  async end(id: string): Promise<void> {
    await this.attempt(async () => {
      await api.termEnd(id);
      this.list = this.list.filter((t) => t.id !== id);
      if (this.current === id) this.current = null;
    });
  }

  /**
   * Deletes a session: its program ends, a background agent is stopped and taken off Claude's
   * list, and it is never shown again here. Claude keeps the conversation file.
   */
  async remove(id: string, agentId: string | null = null): Promise<void> {
    if (this.byId(id)) await this.end(id);
    if (agentId) await this.attempt(() => api.agentRemove(agentId));
    await field.dismiss(`session:${id}`);
  }

  /**
   * Deletes many sessions that have nothing running: ended agents come off Claude's list in one
   * call and every one is hidden here with one config write.
   * @param sessionIds the conversations to hide for good
   * @param agentIds the ended agents among them, by the id Claude lists them under
   */
  async removeEnded(sessionIds: string[], agentIds: string[]): Promise<void> {
    if (agentIds.length) await this.attempt(() => api.agentsRemoveEnded(agentIds));
    await field.dismissAll(sessionIds.map((id) => `session:${id}`));
    await this.loadAgents();
  }

  /** Types text into a session and presses Enter, whether or not it is on screen. */
  async say(id: string, text: string): Promise<void> {
    await this.attempt(async () => {
      await api.termWrite(id, text);
      await new Promise((resolve) => setTimeout(resolve, ENTER_AFTER_MS));
      await api.termWrite(id, KEY_ENTER);
    });
  }

  /** Sends keys as they are: Enter to accept, Escape to interrupt. */
  async press(id: string, keys: string): Promise<void> {
    await this.attempt(() => api.termWrite(id, keys));
  }

  async compact(id: string): Promise<void> {
    await this.say(id, COMPACT_COMMAND);
  }

  private async attempt<T>(work: () => Promise<T>): Promise<T | null> {
    try {
      const result = await work();
      this.error = null;
      return result;
    } catch (e) {
      this.error = String(e);
      return null;
    }
  }
}

export const terms = new TermStore();
