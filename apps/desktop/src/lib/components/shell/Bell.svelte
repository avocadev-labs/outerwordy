<script lang="ts">
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { alerts, type Alert, type AlertKind } from "$lib/stores/alerts.svelte";
  import { coach } from "$lib/stores/coach.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { nav } from "$lib/stores/nav.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { needLine } from "$lib/terminal/describe";

  let open = $state(false);

  const TITLE: Record<AlertKind, Key> = {
    permission: "alert.permission",
    question: "alert.question",
    ready: "alert.ready",
    long: "alert.long",
    coach: "alert.coach",
  };
  // One colour per meaning, the same as the session groups.
  const COLOR: Record<AlertKind, string> = {
    permission: "amber",
    question: "amber",
    ready: "violet",
    long: "cyan",
    coach: "green",
  };

  /** The second line: which app, and what exactly. */
  function detail(alert: Alert): string {
    const term = alert.term;
    if (!term) return t("alert.coach.sub", { n: coach.open.length });
    const app = field.find(term.project)?.project.title ?? term.project;
    if (alert.kind === "long")
      return `${app} · ${t("alert.long.sub", { k: Math.round(terms.tokens(term) / 1000) })}`;
    return [app, needLine(term) || terms.rowGoal(term)].filter(Boolean).join(" · ");
  }

  function go(alert: Alert) {
    open = false;
    if (!alert.term) return nav.go("coach");
    terms.focus(alert.term.id);
    nav.go("sessions");
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") open = false;
  }}
/>

<div class="bell">
  <button
    class="knob"
    class:on={open}
    aria-expanded={open}
    aria-label={t("bell.title")}
    onclick={() => (open = !open)}
  >
    <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"
      ><path
        d="M12 2a6 6 0 0 0-6 6v4.5L4 16v1h16v-1l-2-3.5V8a6 6 0 0 0-6-6zm-2.5 17a2.5 2.5 0 0 0 5 0z"
      /></svg
    >
    {#if alerts.count}<span class="count">{alerts.count}</span>{/if}
  </button>
  {#if open}
    <button class="away" aria-label={t("close")} onclick={() => (open = false)}></button>
    <div class="drop" role="menu">
      <div class="pixel lab">{t("bell.title")}</div>
      {#each alerts.list as alert (alert.id)}
        <button
          class="item"
          role="menuitem"
          style="--c:var(--{COLOR[alert.kind]})"
          onclick={() => go(alert)}
        >
          <b>{t(TITLE[alert.kind])}</b>
          <span dir="auto">{detail(alert)}</span>
        </button>
      {:else}
        <p class="mono">{t("bell.empty")}</p>
      {/each}
    </div>
  {/if}
</div>

<style>
  .bell {
    position: relative;
  }
  .knob {
    position: relative;
    display: grid;
    place-items: center;
    inline-size: 32px;
    block-size: 28px;
    border-radius: 999px;
    color: var(--fg);
    background: var(--dim);
  }
  .knob.on {
    background: var(--cyan);
    color: var(--on-accent);
  }
  .count {
    position: absolute;
    inset-block-start: -6px;
    inset-inline-end: -6px;
    min-inline-size: 17px;
    block-size: 17px;
    padding-inline: 4px;
    border-radius: 999px;
    display: grid;
    place-items: center;
    font: 700 11px/1 var(--mono);
    background: var(--coral);
    color: var(--on-accent);
  }
  /* A full-window button under the list: a click anywhere else closes it. */
  .away {
    position: fixed;
    inset: 0;
    z-index: 29;
    cursor: default;
  }
  .drop {
    position: absolute;
    inset-block-start: calc(100% + 8px);
    inset-inline-end: 0;
    z-index: 30;
    inline-size: min(330px, 86vw);
    max-block-size: 70vh;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    border-radius: 12px;
    background: var(--bg);
    box-shadow:
      0 0 0 1px var(--line2),
      0 18px 50px rgba(0, 0, 0, 0.5);
  }
  .drop .lab {
    margin: 0 0 2px;
  }
  .item {
    display: grid;
    gap: 1px;
    text-align: start;
    padding: 8px 10px;
    border-radius: 8px;
    border-inline-start: 4px solid var(--c);
    background: color-mix(in srgb, var(--c) 10%, var(--surface));
    font-size: 12.5px;
  }
  .item b {
    font-size: 13px;
  }
  .item span {
    color: var(--fg2);
  }
</style>
