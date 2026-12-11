<script lang="ts">
  import { ago } from "$lib/format";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { usage } from "$lib/stores/usage.svelte";
  import type { UsageWindow } from "$lib/terminal/types";
  import UsagePanel from "../sessions/UsagePanel.svelte";

  let open = $state(false);

  const limits = $derived(usage.view.limits);
  const windows = $derived<{ label: Key; window: UsageWindow | null }[]>([
    { label: "usage.session.short", window: limits?.fiveHour ?? null },
    { label: "usage.week.short", window: limits?.sevenDay ?? null },
  ]);
  const left = (window: UsageWindow | null) =>
    window ? `${Math.round(Math.max(0, 100 - window.usedPercentage))}%` : "–";
  const old = $derived(usage.stale());
  const age = $derived(limits?.at ? ago(limits.at, "en") : "");
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === "Escape") open = false;
  }}
/>

<!-- The account and what is left of the plan, on every screen; the whole card opens under it. -->
<div class="usage">
  <button
    class="chip"
    class:on={open}
    class:off={!usage.view.account}
    aria-expanded={open}
    title={t("usage.chip.title")}
    onclick={() => (open = !open)}
  >
    <i class="dot"></i>
    {#if usage.view.account}
      {#each windows as { label, window } (label)}
        <span class="lbl">{t(label)}</span><b>{left(window)}</b>
      {/each}
      {#if age}<span class="age" class:old>{age}</span>{/if}
    {:else}
      <span>{t("usage.chip.signedOut")}</span>
    {/if}
  </button>
  {#if open}
    <button class="away" aria-label={t("close")} onclick={() => (open = false)}></button>
    <div class="drop"><UsagePanel pinned /></div>
  {/if}
</div>

<style>
  .usage {
    position: relative;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    block-size: 28px;
    padding-inline: 10px;
    border-radius: 999px;
    font-size: 12.5px;
    color: var(--fg);
    background: var(--dim);
  }
  .chip.on {
    box-shadow: inset 0 0 0 1px var(--cyan);
  }
  .dot {
    inline-size: 7px;
    block-size: 7px;
    border-radius: 50%;
    background: var(--green);
  }
  .off .dot {
    background: var(--fg3);
  }
  .lbl,
  .age {
    color: var(--fg2);
  }
  .age.old {
    color: var(--amber);
  }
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
    inline-size: 300px;
    border-radius: 14px;
    box-shadow: 0 18px 50px rgba(0, 0, 0, 0.45);
  }
  @media (max-width: 720px) {
    .lbl {
      display: none;
    }
  }
</style>
