import { t, type Key } from "$lib/i18n/index.svelte";
import { CONTEXT_HOT, CONTEXT_WARN } from "./constants";
import type { Activity, Advice, Need, SoundName, Term } from "./types";

/** The colour token each activity shows in, the same on every screen. */
export const ACTIVITY_COLOR: Record<Activity, string> = {
  needs: "amber",
  running: "violet",
  idle: "fg3",
  ended: "fg3",
};

export const ACTIVITY_LABEL: Record<Activity, Key> = {
  needs: "term.state.needs",
  running: "term.state.running",
  idle: "term.state.idle",
  ended: "term.state.ended",
};

/** What a session is doing. A shell, or a Claude session that has not reported yet, is idle. */
/** When a session last did something: its latest event, or when it was opened. */
export const lastActive = (term: Term): number => Date.parse(term.state?.at ?? term.createdAt);

export const activityOf = (term: Term): Activity => term.state?.activity ?? "idle";

/** The label for what a waiting session wants, and whether Enter alone answers it. */
export function describeNeed(need: Need): { key: Key; acceptWithEnter: boolean } {
  switch (need.kind) {
    case "plan":
      return { key: "term.need.plan", acceptWithEnter: true };
    case "permission":
      return { key: "term.need.permission", acceptWithEnter: true };
    case "question":
      return { key: "term.need.question", acceptWithEnter: false };
    case "notice":
      return { key: "term.need.notice", acceptWithEnter: false };
  }
}

/** In words, what a waiting session wants; empty when it is not waiting. */
export function needLine(term: Term): string {
  const need = term.state?.need;
  return need ? t(describeNeed(need).key, { tool: need.text }) : "";
}

/**
 * What the memory buttons recommend. Only for a paused session: compacting or replacing one in
 * the middle of a turn would cut its work short.
 * @param term the session
 * @param tokens the size of the conversation on its screen (`terms.tokens`)
 */
export function advice(term: Term, tokens: number): Advice | null {
  const activity = activityOf(term);
  if (term.kind !== "claude" || (activity !== "idle" && activity !== "needs")) return null;
  if (tokens >= CONTEXT_HOT) return "fresh";
  return tokens >= CONTEXT_WARN ? "compact" : null;
}

/** The sound a waiting session makes (both are the "ready" bell reversed); each has its own switch. */
export const needSound = (need: Need): Extract<SoundName, "permission" | "question"> =>
  need.kind === "permission" ? "permission" : "question";

/** The colour of a context size: calm, worth compacting, nearly full. */
export function contextColor(tokens: number): string {
  if (tokens >= CONTEXT_HOT) return "coral";
  return tokens >= CONTEXT_WARN ? "amber" : "cyan";
}

/** A short name for a session's tab: its kind, numbered when a project has several of it. */
export function tabName(term: Term, siblings: Term[]): string {
  const same = siblings.filter((t) => t.kind === term.kind);
  const at = same.findIndex((t) => t.id === term.id) + 1;
  return same.length > 1 ? `${term.kind} ${at}` : term.kind;
}
