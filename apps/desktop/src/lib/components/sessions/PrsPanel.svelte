<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { ago } from "$lib/format";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { mergeable, prs, type Scope } from "$lib/stores/prs.svelte";
  import { rail } from "$lib/stores/rail.svelte";
  import type { PrState } from "$lib/types";
  import Sigil from "../shared/Sigil.svelte";

  // The colour of each review state: green ready, amber waiting, coral needs work.
  const COLOR: Record<PrState, string> = {
    approved: "green",
    reviewRequested: "amber",
    open: "fg2",
    changesRequested: "coral",
    conflicts: "coral",
    draft: "fg3",
  };
  // Each author keeps one colour, apart from the state colours, so whose PR it is reads at a glance.
  const AUTHOR = ["cyan", "pink", "sky", "violet"];
  const authorColor = (login: string) =>
    AUTHOR[[...login].reduce((n, ch) => n + ch.charCodeAt(0), 0) % AUTHOR.length];
  const SECTION = "prs";
  const groupKey = (id: string) => `prs:${id}`;
  const open = (url: string) => void openUrl(url);
</script>

{#snippet bulkBar(scope: Scope, count: number, quiet: boolean)}
  {#if prs.bulk?.scope === scope}
    <span class="progress" aria-live="polite">{t("sessions.prs.all.progress", prs.bulk)}</span>
  {:else if prs.bulkAsking === scope}
    <button class="btn fin sm" disabled={prs.busy} onclick={() => void prs.pressAll(scope)}
      >{t("sessions.prs.all.ask", { n: count })}</button
    >
    <button class="btn quiet sm" onclick={() => prs.cancelAll()}>{t("sessions.prs.keep")}</button>
  {:else}
    <button
      class="btn sm"
      class:all={!quiet}
      class:these={quiet}
      disabled={prs.busy}
      title={t("sessions.prs.all.tip")}
      onclick={() => void prs.pressAll(scope)}
      >{t(quiet ? "sessions.prs.these" : "sessions.prs.all", { n: count })}</button
    >
  {/if}
{/snippet}

{#snippet combineBar(id: string)}
  {#if prs.combineAsking === id}
    <button class="btn sm resolve" onclick={() => void prs.combine(id)}
      >{t("sessions.prs.combine.ask", { n: prs.combinable(id).length })}</button
    >
    <button class="btn quiet sm" onclick={() => prs.cancelCombine()}
      >{t("sessions.prs.keep")}</button
    >
  {:else}
    <button
      class="btn sm combine"
      title={t("sessions.prs.combine.tip")}
      onclick={() => void prs.combine(id)}
      >{prs.combiningTerm(id)
        ? t("sessions.prs.combine.started")
        : t(prs.combineLeft(id) ? "sessions.prs.combine.more" : "sessions.prs.combine", {
            n: prs.combinable(id).length,
            left: prs.combineLeft(id),
          })}</button
    >
  {/if}
{/snippet}

{#if prs.total || prs.failed.length}
  <section class="prs">
    <div class="top">
      <button
        class="head grow"
        aria-expanded={!rail.isFolded(SECTION)}
        onclick={() => rail.toggle(SECTION)}
      >
        <span class="arrow mono">{rail.isFolded(SECTION) ? "▸" : "▾"}</span>
        <span class="pixel grow">{t("sessions.prs")}</span>
        <span class="mono">{prs.total}</span>
      </button>
      <button
        class="refresh"
        aria-label={t("sessions.prs.refresh")}
        title={t("sessions.prs.refresh")}
        disabled={prs.loading}
        onclick={() => void prs.load()}
      >
        <svg
          class:spin={prs.loading}
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="2.2"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
          ><path d="M21 12a9 9 0 1 1-2.64-6.36"></path><path d="M21 3v6h-6"></path></svg
        >
      </button>
    </div>
    {#if !rail.isFolded(SECTION)}
      <span class="read mono"
        >{prs.loading
          ? t("sessions.prs.reading")
          : t("sessions.prs.read", { ago: ago(prs.readAt ?? undefined, "en") })}</span
      >
      {#if prs.failed.length}
        <span class="failed mono" title={prs.failed.map((f) => `${f.repo}: ${f.why}`).join("\n")}
          >{t("sessions.prs.failed", {
            n: prs.failed.length,
            repos: prs.failed.map((f) => f.repo.split("/")[1]).join(", "),
          })}</span
        >
      {/if}
      {#if prs.ready("all").length}
        <div class="bulk">{@render bulkBar("all", prs.ready("all").length, false)}</div>
      {/if}
      {#each prs.groups as group (group.id)}
        {@const view = field.find(group.id)}
        {@const folded = rail.isFolded(groupKey(group.id))}
        {@const domain = view?.project.domain ?? prs.apps[group.id]?.domain}
        <div class="card" style="--c:{domain ? `var(--c-${domain})` : 'var(--fg3)'}">
          <button
            class="app"
            aria-expanded={!folded}
            onclick={() => rail.toggle(groupKey(group.id))}
          >
            <span class="arrow mono">{folded ? "▸" : "▾"}</span>
            {#if view}
              <Sigil cells={view.cells} progress={1} color="var(--c)" px={2} frame={false} />
            {/if}
            <b class="grow" dir="auto">{prs.title(group.id)}</b>
            <span class="count mono">{group.prs.length}</span>
          </button>
          {#if !folded}
            {#if prs.combinable(group.id).length > 1}
              <div class="bulk">
                {@render combineBar(group.id)}
                {#if prs.ready(group.id).length > 1}
                  {@render bulkBar(group.id, prs.ready(group.id).length, true)}
                {/if}
              </div>
            {/if}
            {#each group.prs as pr (pr.number)}
              <div class="pr">
                <span class="title" dir="auto"><i class="mono">#{pr.number}</i> {pr.title}</span>
                <span class="meta mono"
                  ><span style="color:var(--{authorColor(pr.author)})">{pr.author}</span> · {ago(
                    pr.createdAt,
                    "en",
                  )} ·
                  <span style="color:var(--{COLOR[pr.state]})"
                    >{t(`sessions.prs.state.${pr.state}` as Key)}</span
                  ></span
                >
                <div class="row">
                  {#if prs.isMerged(group.id, pr)}
                    <span class="done">{t("sessions.prs.merged")}</span>
                  {:else if mergeable(pr)}
                    {#if prs.isAsking(group.id, pr)}
                      <button class="btn quiet sm" onclick={() => prs.cancel()}
                        >{t("sessions.prs.keep")}</button
                      >
                    {/if}
                    <button
                      class="btn fin sm"
                      disabled={prs.busy}
                      title={t("sessions.prs.merge.tip")}
                      onclick={() => void prs.press(group.id, pr)}
                      >{t(
                        prs.isMerging(group.id, pr)
                          ? "sessions.prs.merging"
                          : prs.isAsking(group.id, pr)
                            ? "sessions.prs.merge.ask"
                            : "sessions.prs.merge",
                      )}</button
                    >
                  {/if}
                  {#if pr.state === "conflicts"}
                    <button
                      class="btn sm resolve"
                      title={t("sessions.prs.resolve.tip")}
                      onclick={() => void prs.resolve(group.id, pr)}
                      >{t(
                        prs.resolvingTerm(group.id, pr)
                          ? "sessions.prs.resolve.started"
                          : "sessions.prs.resolve",
                      )}</button
                    >
                  {/if}
                  <button class="btn ghost sm" onclick={() => open(pr.url)}
                    >{t("sessions.prs.open")}</button
                  >
                </div>
              </div>
            {/each}
          {/if}
        </div>
      {/each}
    {/if}
  </section>
{/if}

<style>
  .prs {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 9px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--violet) 8%, transparent);
  }
  .head,
  .app {
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: start;
    cursor: pointer;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .head {
    color: var(--violet);
    font-size: 12px;
  }
  .refresh {
    display: grid;
    place-items: center;
    inline-size: 26px;
    block-size: 26px;
    border-radius: 7px;
    border: 1px solid color-mix(in srgb, var(--violet) 40%, transparent);
    color: var(--violet);
    cursor: pointer;
  }
  .refresh:disabled {
    cursor: default;
  }
  .spin {
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .read {
    font-size: 10.5px;
    color: var(--fg3);
    margin-block-start: -6px;
  }
  .resolve {
    background: var(--coral);
    color: var(--on-accent);
    font-weight: 600;
  }
  .arrow {
    inline-size: 10px;
    font-size: 11px;
    color: var(--fg2);
  }
  .head .arrow {
    color: inherit;
  }
  .card {
    border: 1px solid color-mix(in srgb, var(--c) 40%, transparent);
    border-radius: 11px;
    overflow: hidden;
    background: var(--bg);
  }
  .app {
    inline-size: 100%;
    padding: 8px 10px;
    background: color-mix(in srgb, var(--c) 12%, transparent);
    color: var(--fg);
    font-size: 13.5px;
  }
  .app b {
    font-weight: 600;
  }
  .count {
    font-size: 11.5px;
    padding: 1px 7px;
    border-radius: 7px;
    background: color-mix(in srgb, var(--bg) 60%, transparent);
  }
  .pr {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 9px 10px;
    border-block-start: 1px solid var(--line);
  }
  .title {
    font-size: 12.5px;
    line-height: 1.3;
  }
  .title i {
    font-style: normal;
    color: var(--fg3);
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    flex-wrap: wrap;
  }
  .meta {
    font-size: 10.5px;
    color: var(--fg2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .bulk {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 6px;
    flex-wrap: wrap;
  }
  .card .bulk {
    padding: 6px 10px;
    border-block-start: 1px solid var(--line);
  }
  .prs > .bulk {
    justify-content: flex-start;
  }
  .all {
    background: var(--violet);
    color: var(--on-accent);
    font-weight: 600;
  }
  .these {
    background: transparent;
    border: 1px solid color-mix(in srgb, var(--violet) 50%, transparent);
    color: var(--violet);
  }
  .combine {
    background: transparent;
    border: 1px solid color-mix(in srgb, var(--coral) 60%, transparent);
    color: var(--coral);
  }
  .progress {
    font-size: 12px;
    color: var(--violet);
  }
  .failed {
    font-size: 10.5px;
    color: var(--amber);
    margin-block-start: -6px;
  }
  .done {
    font-size: 11.5px;
    color: var(--violet);
  }
</style>
