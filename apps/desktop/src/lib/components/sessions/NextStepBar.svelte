<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import type { Term } from "$lib/terminal/types";
  import SessionSide from "./SessionSide.svelte";
  import { stepLabel, stepWhy, watchSide } from "./sideWatch.svelte";

  interface Props {
    /** The selected session. Key the component on its id. */
    term: Term;
    /** Brings the terminal forward with the cursor in it. */
    onterminal: () => void;
  }
  let { term, onterminal }: Props = $props();

  const side = watchSide(
    () => term,
    () => onterminal(),
  );
  /** Whether the whole panel is open above the line. */
  let open = $state(false);

  const on = $derived(side.notes.handover[0] ?? side.notes.goal ?? stepWhy(side.step));
  const done = $derived(side.notes.steps.filter((step) => step.done).length);
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") open = false;
  }}
/>

<!-- The session panel in one line, for a window too narrow to give it a column. -->
<div class="bar" aria-label={t("side.label")}>
  <button
    class="go"
    class:calm={side.step.calm}
    disabled={side.busy}
    title={stepWhy(side.step)}
    onclick={() => side.go()}><bdi>{stepLabel(side.step)}</bdi></button
  >
  <span class="on" dir="auto" title={on}>{on}</span>
  <button class="btn quiet sm" aria-expanded={open} onclick={() => (open = !open)}>
    {side.notes.steps.length
      ? t("bar.plan", { n: done, m: side.notes.steps.length })
      : t("bar.more")}
    {open ? "▾" : "▴"}
  </button>
  {#if open}
    <button class="away" aria-label={t("close")} onclick={() => (open = false)}></button>
    <div class="pop">
      <SessionSide
        {term}
        onterminal={() => {
          open = false;
          onterminal();
        }}
      />
    </div>
  {/if}
</div>

<style>
  .bar {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    padding-block-start: 10px;
    min-inline-size: 0;
  }
  .go {
    flex: none;
    max-inline-size: 45%;
    padding: 7px 14px;
    border-radius: 9px;
    border: 1px solid var(--pink);
    background: var(--pink);
    color: var(--on-accent);
    font: inherit;
    font-size: 13.5px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
    box-shadow: 0 0 14px color-mix(in srgb, var(--pink) 50%, transparent);
  }
  .go:hover {
    filter: brightness(1.1);
  }
  .go:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .go.calm {
    background: transparent;
    color: var(--fg2);
    border-color: var(--line2);
    box-shadow: none;
  }
  .on {
    flex: 1;
    min-inline-size: 0;
    font-size: 13px;
    color: var(--fg2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .away {
    position: fixed;
    inset: 0;
    z-index: 19;
    cursor: default;
  }
  .pop {
    position: absolute;
    inset-block-end: calc(100% + 6px);
    inset-inline-end: 0;
    z-index: 20;
    inline-size: min(340px, 100%);
    max-block-size: 70vh;
    display: flex;
    border-radius: 12px;
    overflow: hidden;
    box-shadow:
      0 0 0 1px var(--line2),
      0 18px 50px rgba(0, 0, 0, 0.45);
  }
  .pop > :global(*) {
    flex: 1;
  }
</style>
