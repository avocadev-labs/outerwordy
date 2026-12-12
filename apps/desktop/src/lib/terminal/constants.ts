import type { DigestKind } from "./types";

/**
 * Memory sizes, in tokens. From CONTEXT_WARN a paused session is worth compacting; from
 * CONTEXT_HOT it is better continued in a fresh one. The bands come from the workflow study
 * (243 of 601 sessions passed 150k, 77 passed 300k) and are starting values.
 */
export const CONTEXT_WARN = 150_000;
export const CONTEXT_HOT = 300_000;
/** The size the eight-cell memory bar treats as full. */
export const CONTEXT_FULL = 360_000;
export const CONTEXT_CELLS = 8;

/** Keys a button sends to a terminal. */
export const KEY_ENTER = "\r";
export const KEY_ESCAPE = "\x1b";
/**
 * The pause between typing text and pressing Enter. Claude Code reads text and Enter that arrive
 * in one write as a paste, so the Enter lands in the prompt instead of sending it.
 */
export const ENTER_AFTER_MS = 300;

/** What the Compact button types. The notes file is what must survive it. */
export const COMPACT_COMMAND = `/compact Keep everything that is in the session notes file: the goal, the plan, the decisions and what is still open.`;

/** The first message of a fresh start. Its notes were inherited from the session it replaces. */
export const FRESH_PROMPT =
  "This session continues earlier work. Read the session notes file first, then carry on with the next open step of the plan. Tell me in two short lines where things stand before you start.";

/** What the third reading button types: it makes Claude restate its ask as choices. */
export const NEED_PROMPT =
  "What exactly do you need from me right now? Say it in one short sentence and give me numbered options to pick from.";

/** The colour token of each retelling, on its button and on its card. */
export const DIGEST_COLOR: Record<DigestKind, string> = { summarize: "cyan", explain: "pink" };
/** A retelling's last line starts with this: what the person has to do now. */
export const DIGEST_ACTION_MARK = "→";

export const TERMINAL_FONT = '"IBM Plex Mono", ui-monospace, Menlo, monospace';
export const TERMINAL_FONT_SIZE = 12.5;
export const TERMINAL_BACKGROUND = "#04061a";
export const TERMINAL_FOREGROUND = "#dfe4ff";
export const TERMINAL_SCROLLBACK = 5000;
/** How many rows a rail section draws at first, and how many more each "Show more" adds. */
export const RAIL_PAGE = 8;
/** How often Claude's agents list is read again. */
export const AGENTS_REFRESH_MS = 5000;
/** How long after new output a terminal's screen is read, at most once per this gap (its name). */
export const SCREEN_SETTLE_MS = 150;
/** How often the account and plan limits are read again; sessions save new limits each reply. */
export const USAGE_REFRESH_MS = 30_000;
/** How old a limits reading gets before it is marked old and asked again on window focus. */
export const USAGE_STALE_MS = 10 * 60_000;
/** What the account buttons type into a shell: Claude's own sign-in, which opens the browser. */
// `&& exit` closes the shell once the login worked, so it does not stay behind as a session;
// a failed one stays open to show why.
export const AUTH_COMMANDS = {
  switch: "claude auth logout; claude auth login && exit",
  signOut: "claude auth logout && exit",
  signIn: "claude auth login && exit",
} as const;
/** How often the sign-in shell is checked for having closed, and how long it is waited for. */
export const AUTH_POLL_MS = 1000;
export const AUTH_WAIT_MS = 15 * 60 * 1000;
export type AuthAction = keyof typeof AUTH_COMMANDS;
/** How long a new shell gets to show its prompt before a command is typed into it. */
export const SHELL_READY_MS = 600;
/** How many sessions the "heaviest" list under the limits shows. */
export const HEAVY_MAX = 3;
/** The rail fold key of the account and limits card, so Hide is remembered like a section. */
export const USAGE_GROUP = "usage";

/** Typed into Claude when the session sidebar's next step is to commit or to push. */
export const COMMIT_PROMPT =
  "Commit the work in this folder in small commits whose messages say why, then push.";
export const PUSH_PROMPT = "Push the commits that are not on the remote yet.";
