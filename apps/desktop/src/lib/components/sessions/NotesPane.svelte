<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { parseLines } from "$lib/lines";
  import { field } from "$lib/stores/field.svelte";
  import * as api from "$lib/terminal/api";

  interface Props {
    /** The session whose notes are shown. Key the component on it. */
    id: string;
  }
  let { id }: Props = $props();

  /** Claude rewrites the file as it works, so an open pane reads it again this often. */
  const REFRESH_MS = 3000;

  let text = $state("");
  /** The text being edited; `null` while the notes are only being read. */
  let draft = $state<string | null>(null);

  // The file's own title says nothing the tab does not.
  const lines = $derived(parseLines(text).filter((l, i) => !(i === 0 && l.kind === "heading")));

  async function load() {
    // An edit in progress is never overwritten by a refresh.
    if (draft === null) text = await api.notesRead(id);
  }

  async function save() {
    if (draft === null) return;
    try {
      await api.notesWrite(id, draft);
      text = draft;
      draft = null;
    } catch (e) {
      field.say(String(e));
    }
  }

  onMount(() => {
    void load();
    const timer = setInterval(() => void load(), REFRESH_MS);
    return () => clearInterval(timer);
  });
</script>

<div class="notes">
  <div class="row bar">
    <span class="mono grow">{t("notes.sub")}</span>
    {#if draft === null}
      <button class="btn ghost sm" onclick={() => (draft = text)}>{t("notes.edit")}</button>
    {:else}
      <button class="btn ghost sm" onclick={() => (draft = null)}>{t("notes.cancel")}</button>
      <button class="btn fin sm" onclick={save}>{t("notes.save")}</button>
    {/if}
  </div>
  {#if draft !== null}
    <textarea bind:value={draft} dir="auto" spellcheck="false"></textarea>
  {:else if !lines.length}
    <p class="mono">{t("notes.empty")}</p>
  {:else}
    <div class="body" dir="auto">
      {#each lines as line, i (i)}
        {#if line.kind === "heading"}
          <div class="pixel h">{line.text}</div>
        {:else if line.kind === "step"}
          <div class="step" class:done={line.done}>
            <i class="box" aria-hidden="true">{line.done ? "✓" : ""}</i><span>{line.text}</span>
          </div>
        {:else if line.kind === "bullet"}
          <div class="bullet"><i aria-hidden="true">·</i><span>{line.text}</span></div>
        {:else}
          <p>{line.text}</p>
        {/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .notes {
    block-size: 100%;
    min-block-size: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 14px 16px;
    background: var(--term);
    color: var(--tfg);
    border-radius: 0 10px 10px 10px;
    overflow: auto;
  }
  .bar {
    flex: none;
  }
  .body {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 13.5px;
    line-height: 1.5;
  }
  .h {
    color: var(--cyan);
    margin-block-start: 10px;
  }
  .h:first-child {
    margin-block-start: 0;
  }
  .step,
  .bullet {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .box {
    flex: none;
    inline-size: 14px;
    block-size: 14px;
    border-radius: 3px;
    box-shadow: inset 0 0 0 1px var(--line2);
    font-style: normal;
    font-size: 10px;
    line-height: 14px;
    text-align: center;
    color: var(--on-accent);
    transform: translateY(2px);
  }
  .done .box {
    background: var(--green);
    box-shadow: none;
  }
  .done span {
    color: var(--tdim);
  }
  .bullet i {
    color: var(--tdim);
    font-style: normal;
  }
  textarea {
    flex: 1;
    min-block-size: 200px;
    resize: none;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--bg);
    color: var(--fg);
    font: 12.5px/1.55 var(--mono);
    box-shadow: inset 0 0 0 1px var(--line2);
  }
</style>
