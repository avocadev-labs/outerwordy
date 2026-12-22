import type { Terminal } from "@xterm/xterm";
import { WebLinksAddon } from "@xterm/addon-web-links";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { clipboardRead, clipboardWrite, imageSave } from "$lib/terminal/api";

const native = "__TAURI_INTERNALS__" in window;

/** The clipboard image types Claude reads, by the extension `image_save` accepts. */
const IMAGE_EXT: Record<string, string> = {
  "image/png": "png",
  "image/jpeg": "jpg",
  "image/gif": "gif",
  "image/webp": "webp",
};

/** A path as a shell would accept it typed, the way Terminal.app writes a dropped file. */
const quotePath = (path: string) => path.replace(/([^A-Za-z0-9_./~@+-])/g, "\\$1");

/**
 * Opens links in the browser: plain URLs on screen and OSC 8 hyperlinks alike. The webview would
 * otherwise swallow the click.
 * @param term the terminal whose links open
 */
export function openLinks(term: Terminal): void {
  const open = (_e: MouseEvent, uri: string) => void openUrl(uri);
  term.loadAddon(new WebLinksAddon(open));
  term.options.linkHandler = { activate: open, allowNonHttpProtocols: false };
}

/** A web address in terminal text; trailing punctuation is trimmed after the match. */
const URL_IN_TEXT = /https?:\/\/[^\s"'<>`]+/g;
const TRAILING = /[.,;:!?)\]]+$/;

/** The logical line (soft-wrapped rows joined) under a buffer row, and where that row starts in it. */
function wrappedLine(term: Terminal, row: number): { text: string; rowStart: number } {
  const buffer = term.buffer.active;
  let start = row;
  while (start > 0 && buffer.getLine(start)?.isWrapped) start--;
  let text = "";
  for (let y = start; y === start || buffer.getLine(y)?.isWrapped; y++) {
    const line = buffer.getLine(y);
    if (!line) break;
    text += line.translateToString(false);
  }
  return { text, rowStart: (row - start) * term.cols };
}

/** The web address drawn under the pointer, or `null`. */
function urlAt(term: Terminal, e: MouseEvent): string | null {
  const screen = term.element?.querySelector(".xterm-screen");
  if (!screen) return null;
  const box = screen.getBoundingClientRect();
  const col = Math.floor(((e.clientX - box.left) / box.width) * term.cols);
  const row = Math.floor(((e.clientY - box.top) / box.height) * term.rows);
  if (col < 0 || row < 0 || col >= term.cols || row >= term.rows) return null;
  const { text, rowStart } = wrappedLine(term, term.buffer.active.viewportY + row);
  const at = rowStart + col;
  for (const match of text.matchAll(URL_IN_TEXT)) {
    const url = match[0].replace(TRAILING, "");
    if (at >= match.index && at < match.index + url.length) return url;
  }
  return null;
}

/**
 * ⌘-click opens the web address under the pointer. Claude Code turns on mouse tracking, which
 * hands every click to Claude and leaves the link handlers above deaf, so this listens first.
 * @param host the element around the terminal
 * @param term the terminal whose text is read
 * @returns stops listening
 */
export function cmdClickLinks(host: HTMLElement, term: Terminal): () => void {
  const onDown = (e: MouseEvent) => {
    if (!e.metaKey || e.button !== 0) return;
    const url = urlAt(term, e);
    if (!url) return;
    e.preventDefault();
    e.stopPropagation();
    void openUrl(url);
  };
  // Capture: xterm's own mouse handling would send the click to Claude instead.
  host.addEventListener("mousedown", onDown, true);
  return () => host.removeEventListener("mousedown", onDown, true);
}

/** OSC 52: a program in the terminal setting the clipboard. */
const OSC_CLIPBOARD = 52;

/** Decodes an OSC 52 payload (`c;<base64>`) as UTF-8 text, or null for a query or bad data. */
function clipboardPayload(data: string): string | null {
  const encoded = data.slice(data.indexOf(";") + 1);
  if (!encoded || encoded === "?") return null;
  try {
    const bytes = Uint8Array.from(atob(encoded), (c) => c.charCodeAt(0));
    return new TextDecoder().decode(bytes);
  } catch {
    return null;
  }
}

/** ⌘V through the app: text as typed-in paste, an image as a path Claude Code attaches. */
async function pasteClipboard(term: Terminal): Promise<void> {
  const clip = await clipboardRead();
  if (clip.kind === "text") term.paste(clip.text);
  else if (clip.kind === "image") term.paste(`${quotePath(clip.path)} `);
}

/**
 * ⌘C and ⌘V in the terminal. The webview's own Copy finds nothing in xterm's drawn selection and
 * its Paste does not reliably reach the terminal, so in the app both go through the Mac's
 * clipboard directly. Claude Code's copy, sent as OSC 52, reaches the clipboard too, and
 * Option-drag selects even while Claude is listening to the mouse. ⌘A and ⌘⇧A are `answerKey`.
 * @param term the terminal to copy from and paste into
 */
export function clipboardKeys(term: Terminal): void {
  term.options.macOptionClickForcesSelection = true;
  term.attachCustomKeyEventHandler((e) => {
    if (e.type !== "keydown" || !e.metaKey || e.altKey || e.ctrlKey) return true;
    const key = e.key.toLowerCase();
    if (key === "c" && term.hasSelection()) void clipboardWrite(term.getSelection());
    else if (key === "v" && native) void pasteClipboard(term);
    else return true;
    e.preventDefault();
    return false;
  });
  term.parser.registerOscHandler(OSC_CLIPBOARD, (data) => {
    const text = clipboardPayload(data);
    if (text) void clipboardWrite(text);
    return true;
  });
}

/** Whether the person is typing in a text box outside the terminal, where ⌘A selects its text. */
function typingElsewhere(host: HTMLElement): boolean {
  const el = document.activeElement;
  if (!(el instanceof HTMLElement) || host.contains(el)) return false;
  return (
    el.isContentEditable || el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement
  );
}

/**
 * ⌘A copies the whole conversation and ⌘⇧A only Claude's latest answer, while this terminal is
 * on screen, focused or not. Without it ⌘A after a click on the rail fell to the webview's
 * Select All and copied the whole window. A text box keeps its own ⌘A.
 * @param host the element around the terminal
 * @param copy what to do; `whole` is true for ⌘A, false for ⌘⇧A
 * @returns stops listening
 */
export function answerKey(host: HTMLElement, copy: (whole: boolean) => void): () => void {
  const onKey = (e: KeyboardEvent) => {
    if (!e.metaKey || e.altKey || e.ctrlKey || e.key.toLowerCase() !== "a") return;
    if (!host.checkVisibility() || typingElsewhere(host)) return;
    e.preventDefault();
    // Two panes on screen copy once.
    e.stopImmediatePropagation();
    copy(!e.shiftKey);
  };
  // Capture: it runs before xterm's own handler and before the webview selects anything.
  window.addEventListener("keydown", onKey, true);
  return () => window.removeEventListener("keydown", onKey, true);
}

/**
 * Paste from the Edit menu with an image on the clipboard saves it and pastes its path, which
 * Claude Code attaches as an image. Text pastes are left to the terminal; ⌘V is `clipboardKeys`.
 * @param host the element around the terminal
 * @param term the terminal the path goes into
 * @returns stops listening
 */
export function pasteImages(host: HTMLElement, term: Terminal): () => void {
  const onPaste = (e: ClipboardEvent) => {
    const file = [...(e.clipboardData?.files ?? [])].find((f) => IMAGE_EXT[f.type]);
    const ext = file && IMAGE_EXT[file.type];
    if (!file || !ext) return;
    e.preventDefault();
    e.stopPropagation();
    void file
      .arrayBuffer()
      .then((buf) => imageSave(new Uint8Array(buf), ext))
      .then((path) => term.paste(`${quotePath(path)} `));
  };
  // Capture: xterm's own textarea handles paste and would paste nothing for an image.
  host.addEventListener("paste", onPaste, true);
  return () => host.removeEventListener("paste", onPaste, true);
}

/**
 * Files dropped on the window go into the terminal as paths, so Claude can read them (and
 * attaches images). The window has a single terminal on screen, so no hit test is needed.
 * @param term the terminal the paths go into
 * @returns stops listening
 */
export function dropFiles(term: Terminal): () => void {
  if (!native) return () => {};
  let stopped = false;
  let unlisten = () => {};
  void getCurrentWebview()
    .onDragDropEvent(({ payload }) => {
      if (payload.type !== "drop" || payload.paths.length === 0) return;
      term.paste(`${payload.paths.map(quotePath).join(" ")} `);
      term.focus();
    })
    .then((stop) => {
      if (stopped) stop();
      else unlisten = stop;
    });
  return () => {
    stopped = true;
    unlisten();
  };
}
