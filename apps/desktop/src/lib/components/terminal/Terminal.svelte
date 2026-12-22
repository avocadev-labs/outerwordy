<script lang="ts">
  import { onMount } from "svelte";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";
  import "@xterm/xterm/css/xterm.css";
  import { terms } from "$lib/stores/terms.svelte";
  import * as api from "$lib/terminal/api";
  import {
    answerKey,
    clipboardKeys,
    cmdClickLinks,
    dropFiles,
    openLinks,
    pasteImages,
  } from "$lib/terminal/inputs";
  import { t } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import {
    TERMINAL_BACKGROUND,
    TERMINAL_FONT,
    TERMINAL_FONT_SIZE,
    TERMINAL_FOREGROUND,
    TERMINAL_SCROLLBACK,
    SCREEN_SETTLE_MS,
  } from "$lib/terminal/constants";

  interface Props {
    /** The terminal to show. Change it by keying the component, so each id gets a fresh screen. */
    id: string;
    /** Called once when the program in the terminal ends. */
    onexit?: (code: number) => void;
    /** Called when attaching fails, with the reason. */
    onerror?: (message: string) => void;
    /** Given the visible lines once output pauses, for a caller that reads the screen. */
    onscreen?: (lines: string[]) => void;
  }

  let { id, onexit, onerror, onscreen }: Props = $props();
  let host: HTMLDivElement;

  /**
   * ⌘A: the whole conversation onto the clipboard; ⌘⇧A: Claude's latest answer. Both come from
   * the transcript rather than the screen.
   */
  async function copyAnswer(whole: boolean) {
    try {
      const term = terms.byId(id);
      const session = term ? terms.shownSession(term) : null;
      // Without it the shell would copy whichever conversation reported last.
      if (term && session === null) return field.say(t("term.session.unknown"));
      const text = await (whole ? api.conversation : api.lastAnswer)(id, session);
      if (!text) return field.say(t("term.answer.none"));
      await api.clipboardWrite(text);
      field.say(t(whole ? "term.conversation.copied" : "term.answer.copied", { n: text.length }));
    } catch (e) {
      field.say(String(e));
    }
  }

  onMount(() => {
    const term = new Terminal({
      fontFamily: TERMINAL_FONT,
      fontSize: TERMINAL_FONT_SIZE,
      scrollback: TERMINAL_SCROLLBACK,
      cursorBlink: true,
      // Option as Meta is what Claude Code's word-jump and newline shortcuts expect on a Mac.
      macOptionIsMeta: true,
      theme: { background: TERMINAL_BACKGROUND, foreground: TERMINAL_FOREGROUND },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    openLinks(term);
    clipboardKeys(term);
    term.open(host);
    const stopPaste = pasteImages(host, term);
    const stopLinks = cmdClickLinks(host, term);
    const stopDrop = dropFiles(term);
    const stopAnswer = answerKey(host, (whole) => void copyAnswer(whole));
    fit.fit();

    let settle: ReturnType<typeof setTimeout> | undefined;
    const readScreen = () => {
      settle = undefined;
      const buffer = term.buffer.active;
      const lines: string[] = [];
      for (let row = 0; row < term.rows; row++)
        lines.push(buffer.getLine(buffer.viewportY + row)?.translateToString(true) ?? "");
      onscreen?.(lines);
    };
    // One more read once the output stops, so the screen that stays is always read twice: what
    // a read in the middle of a redraw saw is confirmed or replaced.
    let quiet: ReturnType<typeof setTimeout> | undefined;
    const written = () => {
      if (!onscreen) return;
      clearTimeout(quiet);
      quiet = setTimeout(readScreen, SCREEN_SETTLE_MS * 2);
      // A read already waiting covers this output too. Waiting for quiet alone never read a
      // working session, whose spinner redraws the screen without a pause.
      if (settle === undefined) settle = setTimeout(readScreen, SCREEN_SETTLE_MS);
    };

    api
      .termAttach(id, term.cols, term.rows, {
        onOutput: (bytes) => term.write(bytes, written),
        onExit: (code) => onexit?.(code),
      })
      .catch((e: unknown) => onerror?.(String(e)));

    const typing = term.onData((data) => void api.termWrite(id, data));
    const resizing = term.onResize(({ cols, rows }) => void api.termResize(id, cols, rows));
    // The pane changes size with the window and with the moves sidebar; the terminal follows.
    const observer = new ResizeObserver(() => fit.fit());
    observer.observe(host);
    term.focus();

    return () => {
      clearTimeout(settle);
      clearTimeout(quiet);
      stopPaste();
      stopLinks();
      stopDrop();
      stopAnswer();
      observer.disconnect();
      typing.dispose();
      resizing.dispose();
      void api.termDetach(id);
      term.dispose();
    };
  });
</script>

<!-- A terminal is always left to right, whatever the language of the window around it. -->
<div class="terminal" dir="ltr" bind:this={host}></div>

<style>
  .terminal {
    block-size: 100%;
    min-block-size: 0;
    padding: 10px 12px;
    background: var(--term);
    border-radius: 0 10px 10px 10px;
    overflow: hidden;
  }
  .terminal :global(.xterm-viewport) {
    background: transparent !important;
  }
</style>
