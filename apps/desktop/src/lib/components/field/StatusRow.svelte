<script lang="ts">
  import type { Snippet } from "svelte";
  import { PERSON_NAME } from "$lib/constants";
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
    said?: string;
    actions: Snippet;
    /** What opens under the row, over its full width. */
    drawer?: Snippet;
  }
  let { project, when, text, missing, meta, said, actions, drawer }: Props = $props();
  const owner = $derived(PERSON_NAME[project.owner] ?? project.owner);
</script>

<div class="line">
  <div>
    <div class="name" dir="auto">{project.title}</div>
    <div class="meta">{owner}{when ? `, ${when}` : ""}</div>
  </div>
  <div class="say">
    {#if text}<div dir="auto">{text}</div>{:else}<div class="none">{missing}</div>{/if}
    {#if meta}<div class="meta" dir="auto">{meta}</div>{/if}
  </div>
  <div class="acts">
    {#if said}<span class="done" role="status">{said}</span>{:else}{@render actions()}{/if}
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
