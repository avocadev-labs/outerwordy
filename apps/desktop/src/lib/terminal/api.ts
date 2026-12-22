import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as mock from "./mock";
import type {
  Agent,
  AskMode,
  Clip,
  AskReply,
  DigestKind,
  SoundName,
  SoundVoice,
  StartOptions,
  Term,
  TermKind,
  Unsaved,
  UsageView,
} from "./types";

/** Outside the Tauri shell the terminal layer serves a small imitation, so the UI stays clickable. */
const native = "__TAURI_INTERNALS__" in window;

/** What a host sends an attached window: bytes the program printed, or its exit code. */
export interface TermHandlers {
  onOutput: (bytes: Uint8Array) => void;
  onExit: (code: number) => void;
}

/** Every terminal this Mac remembers, oldest first. */
export const termList = () => (native ? invoke<Term[]>("term_list") : mock.termList());

/** Starts a session in a project's folder (or reopens an existing Claude conversation). */
export const termStart = (project: string, kind: TermKind, options: StartOptions = {}) =>
  native
    ? invoke<Term>("term_start", {
        project,
        kind,
        prompt: options.prompt ?? null,
        moveId: options.moveId ?? null,
        resume: options.resume ?? null,
        notesFrom: options.notesFrom ?? null,
        also: options.also ?? null,
        coach: options.coach ?? null,
      })
    : mock.termStart(project, kind, options);

/**
 * The bytes in a channel message. The shell hands them over as a buffer, a typed array or a
 * plain list of numbers depending on their size, and an empty one may be none of those.
 */
function bytesOf(message: unknown): Uint8Array | null {
  if (message instanceof ArrayBuffer) return new Uint8Array(message);
  if (ArrayBuffer.isView(message))
    return new Uint8Array(message.buffer, message.byteOffset, message.byteLength);
  return Array.isArray(message) ? Uint8Array.from(message as number[]) : null;
}

/** Only a message that names an exit code ends a session; anything else unreadable is dropped. */
const isExit = (message: unknown): message is { exit: number } =>
  typeof message === "object" &&
  message !== null &&
  typeof (message as { exit?: unknown }).exit === "number";

/**
 * Connects to a terminal and streams its output, starting with the recent scrollback. A session
 * whose program is gone is started again first. Call `termDetach` when it leaves the screen.
 */
export async function termAttach(
  id: string,
  cols: number,
  rows: number,
  handlers: TermHandlers,
): Promise<void> {
  if (!native) return mock.termAttach(id, handlers);
  const onEvent = new Channel<unknown>();
  onEvent.onmessage = (message) => {
    const bytes = bytesOf(message);
    if (bytes) handlers.onOutput(bytes);
    else if (isExit(message)) handlers.onExit(message.exit);
  };
  await invoke<void>("term_attach", { id, cols, rows, onEvent });
}

/** Types into a terminal, on screen or not. */
export const termWrite = (id: string, data: string) =>
  native ? invoke<void>("term_write", { id, data }) : mock.termWrite(id, data);

export const termResize = (id: string, cols: number, rows: number) =>
  native ? invoke<void>("term_resize", { id, cols, rows }) : Promise.resolve();

/** Lets go of a terminal that left the screen. Its program keeps running. */
export const termDetach = (id: string) =>
  native ? invoke<void>("term_detach", { id }) : mock.termDetach(id);

/** Ends the program and forgets the terminal. */
/** Claude's own agents running on this Mac. A plain browser has none. */
export const agentsList = () => (native ? invoke<Agent[]>("agents_list") : Promise.resolve([]));

/** Opens one of Claude's background agents in a terminal here. */
export const agentOpen = (id: string) =>
  native ? invoke<Term>("agent_open", { id }) : Promise.reject(new Error("no agents here"));

/** The extension each image type Claude reads is saved under. */
export const IMAGE_EXT: Record<string, string> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
};

/** Saves a pasted image to a file Claude can read and returns its path. */
export const imageSave = (bytes: Uint8Array, ext: string) =>
  native
    ? invoke<string>("image_save", bytes, { headers: { ext } })
    : Promise.resolve(`/tmp/pasted.${ext}`);

/** Puts text on the clipboard. The webview's own Copy does not reach a terminal's selection. */
export const clipboardWrite = (text: string) =>
  native ? invoke<void>("clipboard_write", { text }) : navigator.clipboard.writeText(text);

/**
 * Claude's latest answer in terminal `id`, word for word; null only when it has written nothing.
 * `session` is the conversation the pane shows, when the window knows it.
 */
export const lastAnswer = (id: string, session: string | null) =>
  native ? invoke<string | null>("last_answer", { id, session }) : mock.lastAnswer();

/**
 * The whole conversation in terminal `id`: each prompt and Claude's answer, without progress
 * notes; null only when nothing has been said. `session` is as for `lastAnswer`.
 */
export const conversation = (id: string, session: string | null) =>
  native ? invoke<string | null>("conversation", { id, session }) : mock.conversation();

/** Reads the clipboard for ⌘V: text, or an image saved where Claude can read it. Native only. */
export const clipboardRead = () => invoke<Clip>("clipboard_read");

/** The signed-in account and plan limits. A plain browser has neither. */
export const usageRead = () =>
  native
    ? invoke<UsageView>("usage_read")
    : Promise.resolve<UsageView>({ account: null, limits: null });

/** Asks Claude for the limits now (one tiny request), then reads the view again. */
export const usageRefresh = () =>
  native
    ? invoke<UsageView>("usage_refresh")
    : Promise.resolve<UsageView>({ account: null, limits: null });

/** Stops a background agent and takes it off Claude's list. A plain browser has none. */
export const agentRemove = (id: string) =>
  native ? invoke<void>("agent_remove", { id }) : Promise.resolve();

/** Takes many ended agents off Claude's list in one call. */
export const agentsRemoveEnded = (ids: string[]) =>
  native ? invoke<void>("agents_remove_ended", { ids }) : Promise.resolve();

/** Points a pane back at its own agent; the agents keep running. */
export const termReattach = (id: string) =>
  native ? invoke<void>("term_reattach", { id }) : Promise.resolve();

export const termEnd = (id: string) =>
  native ? invoke<void>("term_end", { id }) : mock.termEnd(id);

/** Shows one system notification. A plain browser has none to show. */
export const notify = (title: string, body: string) =>
  native ? invoke<void>("notify", { title, body }) : Promise.resolve();

/** Plays one alert sound in `voice` at `volume` (0 to 100). A plain browser stays silent. */
export const playSound = (name: SoundName, voice: SoundVoice, volume: number) =>
  native ? invoke<void>("play_sound", { name, voice, volume }) : Promise.resolve();

/** A session's notes file as it is now. */
export const notesRead = (id: string) =>
  native ? invoke<string>("notes_read", { id }) : mock.notesRead(id);

/** What in a session's folder is not committed or not pushed; `null` outside a git repo. */
export const termUnsaved = (id: string) =>
  native ? invoke<Unsaved | null>("term_unsaved", { id }) : mock.termUnsaved(id);

/** Saves an edit the person made to a session's notes. */
export const notesWrite = (id: string, text: string) =>
  native ? invoke<void>("notes_write", { id, text }) : mock.notesWrite(id, text);

/** Whether the app was started to test itself (`OUTERWORDY_SELFTEST`); never in a browser. */
export const selfTestWanted = () =>
  native ? invoke<boolean>("selftest_wanted") : Promise.resolve(false);

/** Hands the self-test's verdict to the shell, which writes it down and quits. */
export const selfTestReport = (report: string) => invoke<void>("selftest_report", { report });

/** One headless Claude run in the project's folder: an answer, or a proposed change to its moves. */
export const ask = (project: string, mode: AskMode, text: string) =>
  native ? invoke<AskReply>("ask", { project, mode, text }) : mock.ask(project, mode, text);

/** A Claude session's latest message, retold short in the app's language. The session is not touched. */
export const digest = (id: string, session: string | null, kind: DigestKind) =>
  native ? invoke<string>("digest", { id, session, kind }) : mock.digest(kind);

/**
 * Calls `handler` with the full terminal list whenever any session changes state. Returns the
 * function that stops listening.
 */
export async function onSessions(handler: (terms: Term[]) => void): Promise<() => void> {
  if (!native) return mock.onSessions(handler);
  return listen<Term[]>("sessions", (event) => handler(event.payload));
}
