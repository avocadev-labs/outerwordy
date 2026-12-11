<script lang="ts">
  import { ago } from "$lib/format";
  import { t } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { lastActive } from "$lib/terminal/describe";
  import type { Term } from "$lib/terminal/types";

  interface Props {
    /** Sessions waiting for the person, most recent first. */
    needs: Term[];
    /** Sessions Claude is working in. */
    running: Term[];
    /** The session on screen when it is in neither list, so the strip still names it. */
    other: Term | null;
    /** The id of the session on screen. */
    shownId: string;
    /** How many sessions the strip leaves out. */
    more: number;
    /** Opens a session. */
    onpick: (id: string) => void;
    /** Opens the whole sessions list. */
    onmore: () => void;
  }
  let { needs, running, other, shownId, more, onpick, onmore }: Props = $props();

  const name = (term: Term) =>
    terms.rowGoal(term) ?? field.find(terms.rowApp(term))?.project.title ?? t("sessions.noGoal");
  const waited = (term: Term) => ago(new Date(lastActive(term)).toISOString(), "en");
</script>

<!-- The rail in one row, for when it is hidden: only what needs the person or is working. -->
<nav class="strip" aria-label={t("strip.label")}>
  {#if needs.length}
    <span class="pixel lbl">{t("sessions.needs")}</span>
  {/if}
  {#each needs as term (term.id)}
    <button
      class="chip needs"
      class:on={term.id === shownId}
      aria-current={term.id === shownId ? "true" : undefined}
      onclick={() => onpick(term.id)}
    >
      <i></i><bdi class="name">{name(term)}</bdi><span class="wait">{waited(term)}</span>
    </button>
  {/each}
  {#if needs.length && running.length}<span class="sep"></span>{/if}
  {#each running as term (term.id)}
    <button
      class="chip running"
      class:on={term.id === shownId}
      aria-current={term.id === shownId ? "true" : undefined}
      onclick={() => onpick(term.id)}
    >
      <i></i><bdi class="name">{name(term)}</bdi><span class="wait">{t("sessions.running")}</span>
    </button>
  {/each}
  {#if other}
    <button class="chip on" aria-current="true" onclick={() => onpick(other.id)}>
      <i></i><bdi class="name">{name(other)}</bdi>
    </button>
  {/if}
  <span class="grow"></span>
  <button class="chip all" title={t("strip.all.title")} onclick={onmore}>
    {more ? t("strip.more", { n: more }) : t("strip.all")} ▾
  </button>
</nav>

<style>
  .strip {
    display: flex;
    align-items: center;
    gap: 8px;
    padding-block-end: 10px;
    overflow-x: auto;
    scrollbar-width: none;
    white-space: nowrap;
  }
  .strip > * {
    flex: none;
  }
  .strip > .grow {
    flex: 1 1 0;
  }
  .lbl {
    font-size: 10px;
    color: var(--amber);
  }
  .sep {
    inline-size: 1px;
    block-size: 20px;
    background: var(--line2);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    padding: 6px 10px;
    border-radius: 9px;
    font-size: 13px;
    color: var(--fg2);
    box-shadow: inset 0 0 0 1px var(--line);
  }
  .chip:hover {
    color: var(--fg);
    background: var(--dim);
  }
  .chip {
    --c: var(--fg3);
  }
  .chip i {
    inline-size: 8px;
    block-size: 8px;
    border-radius: 50%;
    background: var(--c);
  }
  .all {
    box-shadow: inset 0 0 0 1px var(--line2);
  }
  .needs {
    --c: var(--amber);
    color: var(--fg);
  }
  .needs i {
    border-radius: 2px;
  }
  .running {
    --c: var(--cyan);
  }
  .running i {
    border-radius: 50%;
  }
  .chip.on {
    color: var(--fg);
    background: color-mix(in srgb, var(--c) 14%, transparent);
    box-shadow: inset 0 0 0 1px var(--c);
  }
  .name {
    max-inline-size: 22ch;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .wait {
    font-size: 12px;
    color: var(--fg3);
  }
</style>
