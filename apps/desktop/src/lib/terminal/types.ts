// Hand-mirrored from crates/core (`terms.rs`, `session_state.rs`, `ask.rs`) and the Tauri
// terminal commands. Keep in step when the Rust side changes.

import type { Preview } from "$lib/types";

export type TermKind = "claude" | "shell" | "agent";

/** One session Claude Code is running on this Mac, from its own agents list. */
export interface Agent {
  /** The short id it is opened with; only a background agent has one. */
  id: string | null;
  sessionId: string | null;
  name: string | null;
  cwd: string;
  kind: "background" | "interactive";
  /** `ended`: finished, stopped or failed, with nothing left running. */
  state: "working" | "blocked" | "resting" | "ended";
  /** When Claude started it, in ms since 1970. */
  startedAt: number | null;
  /** The app whose folder it works in, when it is one of the apps here. */
  project: string | null;
  /** The terminal here whose session Claude moved into this agent; that pane shows it. */
  term: string | null;
}
export type Activity = "idle" | "running" | "needs" | "ended";
/** What a waiting session wants from the person. */
export type NeedKind = "plan" | "question" | "permission" | "notice";

export interface Need {
  kind: NeedKind;
  text: string;
}

/** Work in a session's folder that is not safe yet (`repo::Unsaved`). */
export interface Unsaved {
  changed: number;
  ahead: number;
  branch: string | null;
}

export interface Todo {
  text: string;
  done: boolean;
}

/** What Claude is doing in one terminal, as its hooks last reported. */
export interface SessionState {
  term: string;
  activity: Activity;
  need: Need | null;
  /** While running: the tool in use, when known. */
  tool: string | null;
  /** Tokens in the conversation after the latest turn. */
  contextTokens: number | null;
  /** The same per conversation that reported here lately (`session_state::context_by_session`). */
  contextBySession?: Record<string, number>;
  todos: Todo[];
  /** Where Claude Code keeps the conversation; absent until a hook has reported it. */
  transcript?: string | null;
  /** The conversation the terminal shows now; another one after a switch inside Claude. */
  sessionId?: string | null;
  at: string | null;
}

/** One terminal this Mac has open. A Claude terminal's id is also its Claude session id. */
export interface Term {
  id: string;
  project: string;
  kind: TermKind;
  cwd: string;
  createdAt: string;
  /** The move this session was started for. */
  moveId?: string;
  /** One line saying what the session is for, taken from its first message. */
  goal?: string;
  /** The background agent a Claude session runs as; its pane only attaches to it. */
  agent?: string;
  /** Whether its program is still running. */
  alive: boolean;
  state: SessionState | null;
  /** The conversation's name: the one given with /rename, else Claude's own title. */
  title?: string | null;
}

/** `assess` needs no words: Claude reads the folder and proposes where the project stands. */
export type AskMode = "moves" | "ask" | "assess" | "coach";
/** How a session's latest message is retold: the short version, or the plain-words one. */
export type DigestKind = "summarize" | "explain";

/** What one Tell Claude run produced. */
export interface AskReply {
  text: string;
  /** Resume this in a terminal to keep talking. */
  sessionId: string | null;
  /** The proposed change, to apply unchanged when accepted. */
  envelope: string | null;
  preview: Preview | null;
  /** Why a proposal could not be previewed. */
  previewError: string | null;
}

/** A Coach suggestion a session carries out, kept in its notes (`notes.rs`). */
export interface CoachTask {
  id: string;
  title: string;
}

/** How to start a session. */
export interface StartOptions {
  /** A Claude session's first message. */
  prompt?: string;
  /** The move it is started for. */
  moveId?: string;
  /** An existing Claude conversation to reopen instead of starting a new one. */
  resume?: string;
  /** A session whose notes the new one inherits: a fresh start. */
  notesFrom?: string;
  /** Other apps whose folders the session may work in without asking. */
  also?: string[];
  /** The Coach suggestions it carries out: they name its goal and are kept in its notes. */
  coach?: CoachTask[];
}

/** The alert sounds, by the name the shell plays them with. */
export type SoundName = "permission" | "question" | "ready" | "long";
/** The voices every alert sound is rendered in (`src-tauri/sounds/<voice>/`). */
export const SOUND_VOICES = ["fm", "pluck", "chip", "marimba", "glass", "soft"] as const;
export type SoundVoice = (typeof SOUND_VOICES)[number];
/** What a session is doing, as its creature acts it out. */
export type Mood = "needs" | "running" | "ready" | "resting";
/** What the memory buttons recommend for a session, if anything. */
export type Advice = "compact" | "fresh";

/** One plan limit window as Claude Code reports it (`usage.rs`). */
export interface UsageWindow {
  /** 0 to 100. */
  usedPercentage: number;
  /** Unix seconds. */
  resetsAt: number;
}

export interface Limits {
  fiveHour: UsageWindow | null;
  sevenDay: UsageWindow | null;
  at: string | null;
  /** The account a refresh read them under; null when a session reported them. */
  account: string | null;
}

export interface Account {
  email: string | null;
  plan: string | null;
}

/** Who is signed in to Claude Code and the last limits a session reported. */
export interface UsageView {
  account: Account | null;
  limits: Limits | null;
}

/** What ⌘V puts into a terminal, from `clipboard_read`. */
export type Clip =
  { kind: "text"; text: string } | { kind: "image"; path: string } | { kind: "empty" };
