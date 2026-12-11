<script lang="ts">
  import { ago, initial, resetLabel } from "$lib/format";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { rail } from "$lib/stores/rail.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { usage } from "$lib/stores/usage.svelte";
  import { CONTEXT_FULL, HEAVY_MAX, USAGE_GROUP, type AuthAction } from "$lib/terminal/constants";
  import type { UsageWindow } from "$lib/terminal/types";

  interface Props {
    /** Always open, with no Hide: the card under the top bar's chip. */
    pinned?: boolean;
  }
  let { pinned = false }: Props = $props();

  const account = $derived(usage.view.account);
  const limits = $derived(usage.view.limits);
  const plan = $derived(account?.plan?.replaceAll("_", " "));
  /** Hidden: one line with the account and what is left, folded like a rail section. */
  const hidden = $derived(!pinned && rail.isFolded(USAGE_GROUP));

  const meters = $derived<{ label: Key; window: UsageWindow | null }[]>([
    { label: "usage.session", window: limits?.fiveHour ?? null },
    { label: "usage.week", window: limits?.sevenDay ?? null },
  ]);

  // Signed in: switch to someone else, or just sign out. Signed out: sign in.
  const actions = $derived<AuthAction[]>(account ? ["switch", "signOut"] : ["signIn"]);

  /** Green with room to spare, amber when it runs low, coral near the end. */
  function color(left: number): string {
    if (left < 15) return "coral";
    return left < 40 ? "amber" : "green";
  }

  /** The reading's age in words; re-derived on every read, which is every half minute. */
  const read = $derived.by(() => {
    const at = limits?.at;
    if (!at) return t("usage.read.none");
    return (usage.age() ?? 0) < 60_000
      ? t("usage.read.now")
      : t("usage.read", { ago: ago(at, "en") });
  });
  const old = $derived(usage.view.limits !== null && usage.stale());

  const heavy = $derived(
    terms.list
      .filter((term) => term.alive && (term.state?.contextTokens ?? 0) > 0)
      .sort((a, b) => (b.state?.contextTokens ?? 0) - (a.state?.contextTokens ?? 0))
      .slice(0, HEAVY_MAX),
  );
</script>

<section class="usage" class:hidden>
  <header class="who">
    <span class="avatar" class:off={!account}>{account?.email ? initial(account.email) : "?"}</span>
    <span class="id">
      <b dir="auto">{account?.email ?? t("usage.signedOut")}</b>
      <span class="plan">
        {#if account}<span class="ok"></span>{t("usage.signedIn")}{/if}
        {#if plan}· {t("usage.plan", { plan })}{/if}
      </span>
    </span>
    {#if hidden}
      <span class="left">
        {#each meters as meter (meter.label)}
          {@const left = meter.window ? Math.max(0, 100 - meter.window.usedPercentage) : null}
          <b style="--c:var(--{left === null ? 'fg3' : color(left)})" title={t(meter.label)}
            >{left === null ? "–" : `${Math.round(left)}%`}</b
          >
        {/each}
      </span>
    {/if}
    {#if !pinned}
      <button
        class="link fold"
        title={t(hidden ? "usage.show.title" : "usage.hide.title")}
        onclick={() => rail.toggle(USAGE_GROUP)}>{t(hidden ? "usage.show" : "usage.hide")}</button
      >
    {/if}
  </header>
  {#if !hidden}
    <nav class="auth">
      {#each actions as action (action)}
        <button
          class="link"
          title={t(`usage.auth.${action}.title`)}
          onclick={() => usage.auth(action)}>{t(`usage.auth.${action}`)}</button
        >
      {/each}
    </nav>

    <div class="tiles">
      {#each meters as meter (meter.label)}
        {@const left = meter.window ? Math.max(0, 100 - meter.window.usedPercentage) : null}
        <div class="tile" style="--c:var(--{left === null ? 'fg3' : color(left)})">
          <span class="lab">{t(meter.label)}</span>
          {#if meter.window && left !== null}
            <span class="big"><b>{Math.round(left)}%</b> {t("usage.left")}</span>
            <span class="bar"><span style="inline-size:{left}%"></span></span>
            <span class="sub">{t("usage.resets", { when: resetLabel(meter.window.resetsAt) })}</span
            >
          {:else}
            <span class="big"><b>–</b></span>
            <span class="sub">{t("usage.waiting")}</span>
          {/if}
        </div>
      {/each}
    </div>
    {#if account}
      <p class="read" class:old>
        <span>{read}</span>
        <button
          class="link"
          disabled={usage.refreshing}
          title={t("usage.refresh.title")}
          onclick={() => usage.refresh()}
          >{t(usage.refreshing ? "usage.refresh.busy" : "usage.refresh")}</button
        >
      </p>
    {/if}
    <p class="note">{t("usage.noFable")}</p>

    <details>
      <summary>{t("usage.heavy")}</summary>
      <p class="note">{t("usage.heavy.sub")}</p>
      {#each heavy as term (term.id)}
        {@const tokens = term.state?.contextTokens ?? 0}
        <button class="heavy" onclick={() => terms.focus(term.id)}>
          <span class="name" dir="auto"
            >{term.goal ?? field.find(term.project)?.project.title ?? t("sessions.noGoal")}</span
          >
          <bdi class="k" dir="ltr">{Math.round(tokens / 1000)}k</bdi>
          <span class="bar" style="--c:var(--cyan)"
            ><span style="inline-size:{Math.min(100, (tokens / CONTEXT_FULL) * 100)}%"></span></span
          >
        </button>
      {:else}
        <p class="note">{t("usage.heavy.none")}</p>
      {/each}
    </details>
  {/if}
</section>

<style>
  .usage {
    border-radius: 14px;
    padding: 12px;
    display: grid;
    gap: 10px;
    background: var(--surface);
    box-shadow: 0 0 0 1px var(--line);
    font-size: 13px;
  }
  .who {
    display: flex;
    align-items: center;
    gap: 10px;
    min-inline-size: 0;
  }
  .hidden {
    padding-block: 8px;
  }
  .hidden .avatar {
    inline-size: 26px;
    block-size: 26px;
    font-size: 12px;
  }
  .hidden .plan {
    display: none;
  }
  .left {
    display: flex;
    gap: 8px;
    margin-inline-start: auto;
    font-size: 13px;
  }
  .left b {
    color: var(--c);
  }
  .fold {
    flex: none;
    margin-inline-start: auto;
  }
  .left + .fold {
    margin-inline-start: 0;
  }
  .avatar {
    flex: none;
    display: grid;
    place-items: center;
    inline-size: 34px;
    block-size: 34px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--violet) 22%, var(--surface));
    color: var(--violet);
    font-weight: 700;
    font-size: 15px;
  }
  .avatar.off {
    background: var(--dim);
    color: var(--fg3);
  }
  .id {
    display: grid;
    min-inline-size: 0;
  }
  .id b {
    font-weight: 600;
    font-size: 13.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .plan {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 12px;
    color: var(--fg2);
    text-transform: capitalize;
  }
  .ok {
    inline-size: 7px;
    block-size: 7px;
    border-radius: 50%;
    background: var(--green);
  }
  .auth {
    display: flex;
    gap: 14px;
    margin-block-start: -4px;
    padding-inline-start: 44px;
  }
  .link {
    font-size: 12px;
    color: var(--fg2);
    text-decoration: underline;
    text-decoration-color: var(--line2);
    text-underline-offset: 3px;
  }
  .link:hover {
    color: var(--fg);
    text-decoration-color: currentColor;
  }
  .tiles {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .tile {
    display: grid;
    gap: 4px;
    align-content: start;
    padding: 9px 10px;
    border-radius: 10px;
    background: color-mix(in srgb, var(--c) 9%, var(--surface));
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--c) 28%, transparent);
  }
  .lab {
    font-size: 11.5px;
    color: var(--fg2);
  }
  .big {
    font-size: 12px;
    color: var(--fg2);
  }
  .big b {
    font-size: 20px;
    font-weight: 700;
    color: var(--c);
  }
  .bar {
    block-size: 6px;
    border-radius: 3px;
    background: var(--dim);
    overflow: hidden;
  }
  .bar > span {
    display: block;
    block-size: 100%;
    border-radius: 3px;
    background: var(--c);
  }
  .sub {
    font-size: 11px;
    color: var(--fg3);
  }
  .read {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    margin: 0;
    font-size: 12px;
    color: var(--fg2);
  }
  .read.old span {
    color: var(--amber);
  }
  .note {
    margin: 0;
    font-size: 11.5px;
    line-height: 1.4;
    color: var(--fg3);
  }
  details {
    display: grid;
    gap: 6px;
    border-block-start: 1px solid var(--line);
    padding-block-start: 8px;
  }
  summary {
    font-weight: 600;
    color: var(--fg2);
  }
  summary:hover {
    color: var(--fg);
  }
  .heavy {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px 8px;
    inline-size: 100%;
    padding: 6px 8px;
    margin-block-start: 4px;
    border-radius: 8px;
  }
  .heavy:hover {
    background: var(--dim);
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .k {
    font-weight: 600;
    color: var(--cyan);
  }
  .heavy .bar {
    grid-column: 1 / -1;
  }
</style>
