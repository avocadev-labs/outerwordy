<script lang="ts">
  import { tick, type Snippet } from "svelte";
  import { PERSON_NAME } from "$lib/constants";
  import { t } from "$lib/i18n/index.svelte";
  import type { Answer } from "$lib/stores/status.svelte";
  import type { ProjectStatus } from "$lib/types";

  interface Props {
    project: ProjectStatus;
    /** Shown after the owner's name. */
    when?: string;
    text: string | null;
    /** What to say instead when nobody wrote the text. */
    missing: string;
    meta: string;
    /** What was answered on this row; it replaces the buttons. */
    said?: Answer;
    actions: Snippet;
    /** What opens under the row, over its full width. */
    drawer?: Snippet;
    /** The open drawer is done with: Escape was pressed, or the row was answered. */
    onclose?: () => void;
  }
  let { project, when, text, missing, meta, said, actions, drawer, onclose }: Props = $props();
  const owner = $derived(PERSON_NAME[project.owner] ?? project.owner);
  /** Whether a button here was pressed, so only that row's answer takes the focus. */
  let acted = false;

  /** Escape closes the drawer and returns to the button that opened it. */
  function keyboard(line: HTMLElement) {
    const press = () => (acted = true);
    const key = async (e: KeyboardEvent) => {
      if (e.key !== "Escape" || !drawer || !onclose) return;
      e.stopPropagation();
      const opener = line.querySelector<HTMLElement>('[aria-expanded="true"]');
      onclose();
      await tick();
      opener?.focus();
    };
    line.addEventListener("click", press);
    line.addEventListener("keydown", key);
    return {
      destroy() {
        line.removeEventListener("click", press);
        line.removeEventListener("keydown", key);
      },
    };
  }

  /**
   * The pressed button is gone: the keyboard goes on from the answer that replaced it. The drawer
   * is answered too, and must not be open when the row next has buttons.
   */
  const land = (node: HTMLElement) => {
    if (drawer) onclose?.();
    if (acted) node.focus();
  };
</script>

<div class="line" use:keyboard>
  <div>
    <div class="name" dir="auto">{project.title}</div>
    <div class="meta">{owner}{when ? `, ${when}` : ""}</div>
  </div>
  <div class="say">
    {#if text}<div dir="auto">{text}</div>{:else}<div class="none">{missing}</div>{/if}
    {#if meta}<div class="meta" dir="auto">{meta}</div>{/if}
  </div>
  <div class="acts">
    {#if said}
      <span class="done" role="status" tabindex="-1" use:land>{said.text}</span>
      {#if said.show}
        <button class="btn quiet" onclick={said.show}>{t("board.show")}</button>
      {/if}
    {:else}{@render actions()}{/if}
  </div>
  {#if drawer && !said}<div class="drawer">{@render drawer()}</div>{/if}
</div>

<style>
  .line {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr) auto;
    gap: 4px 18px;
    align-items: center;
    padding-block: 13px;
    border-top: 1px solid var(--line);
    font-size: 15px;
  }
  .name {
    font-weight: 600;
    /* As its owner wrote it: the app-wide style is capitals. */
    text-transform: none;
    letter-spacing: 0;
    overflow-wrap: anywhere;
  }
  .meta {
    font-size: 13px;
    color: var(--fg3);
  }
  .say {
    min-width: 0;
    overflow-wrap: anywhere;
    text-wrap: pretty;
  }
  .none {
    color: var(--fg3);
  }
  .acts {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
  }
  .done {
    color: var(--green);
  }
  .drawer {
    grid-column: 1 / -1;
    background: var(--panel2);
    border-radius: 8px;
    padding: 14px;
    margin-top: 8px;
  }
  @media (max-width: 720px) {
    .line {
      grid-template-columns: minmax(0, 1fr);
    }
    .acts {
      justify-content: flex-start;
      margin-top: 6px;
    }
  }
</style>
