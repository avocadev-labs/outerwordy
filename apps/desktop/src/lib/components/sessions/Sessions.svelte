<script lang="ts">
  import { tick } from "svelte";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { bulk } from "$lib/stores/bulk.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { nav } from "$lib/stores/nav.svelte";
  import { notToday } from "$lib/stores/notToday.svelte";
  import { rail } from "$lib/stores/rail.svelte";
  import { matchesQuery } from "$lib/search";
  import { terms } from "$lib/stores/terms.svelte";
  import { advice, lastActive } from "$lib/terminal/describe";
  import type { Mood, Term } from "$lib/terminal/types";
  import Monster from "../shared/Monster.svelte";
  import MemoryMeter from "../terminal/MemoryMeter.svelte";
  import StatePill from "../terminal/StatePill.svelte";
  import TermPane from "../terminal/TermPane.svelte";
  import GroupHead from "./GroupHead.svelte";
  import MoreRows from "./MoreRows.svelte";
  import NotesPane from "./NotesPane.svelte";
  import OutsideGroup from "./OutsideGroup.svelte";
  import OutsideRowItem from "./OutsideRowItem.svelte";
  import { outsideRows, removeOutside, type OutsideRow } from "./outsideRows";
  import SessionRow from "./SessionRow.svelte";
  import SessionSide from "./SessionSide.svelte";
  import NextStepBar from "./NextStepBar.svelte";
  import SessionStrip from "./SessionStrip.svelte";
  import UsagePanel from "./UsagePanel.svelte";

  // Grouped by what each session needs from the person, most urgent first.
  const groups: { mood: Mood; label: Key; color: string }[] = [
    { mood: "needs", label: "sessions.needs", color: "amber" },
    { mood: "running", label: "sessions.running", color: "cyan" },
    { mood: "ready", label: "sessions.ready", color: "violet" },
    { mood: "resting", label: "sessions.resting", color: "fg3" },
  ];
  type Tab = "claude" | "notes";
  let tab = $state<Tab>("claude");
  /** What is typed in the rail's search; empty shows every session. */
  let query = $state("");
  /** The hidden rail laid over the terminal for a moment, opened from the strip. */
  let peek = $state(false);
  const stripNeeds = $derived(rowsOf("needs"));
  const stripRunning = $derived(rowsOf("running"));

  /** Whether a session is found by the search: its app, its goal or the conversation shown. */
  function found(term: Term): boolean {
    const app = terms.shownApp(term);
    return matchesQuery(query, [app, field.find(app)?.project.title, terms.shownGoal(term)]);
  }

  /** The rows of one rail section, newest activity first; a section holds none put aside today. */
  function rowsOf(mood: Mood): Term[] {
    return terms.list
      .filter((term) => moodOf(term) === mood && !aside(term) && found(term))
      .sort((a, b) => lastActive(b) - lastActive(a));
  }

  /** A session moved out of "Needs you" for today, while it still waits. */
  function aside(term: Term): boolean {
    return moodOf(term) === "needs" && notToday.has(term.id);
  }

  const asideRows = $derived(
    terms.list
      .filter((term) => aside(term) && found(term))
      .sort((a, b) => lastActive(b) - lastActive(a)),
  );

  function moodOf(term: Term): Mood {
    const activity = terms.activity(term);
    if (activity === "needs" || activity === "running") return activity;
    return terms.ready(term) ? "ready" : "resting";
  }

  const shown = $derived(terms.byId(terms.current) ?? terms.needing[0] ?? terms.list[0] ?? null);
  /** The session on screen when the strip would not name it: a resting or a ready one. */
  const stripOther = $derived(
    shown && ![...stripNeeds, ...stripRunning].some((term) => term.id === shown.id) ? shown : null,
  );
  const view = $derived(shown ? field.find(terms.shownApp(shown)) : undefined);
  const advised = $derived(shown ? advice(shown) : null);
  const thousands = $derived(Math.round((shown?.state?.contextTokens ?? 0) / 1000));

  // The session on screen counts as looked at, and stays quiet while it is being watched.
  $effect(() => {
    if (shown) terms.focus(shown.id);
    terms.onScreen = shown?.id ?? null;
    return () => (terms.onScreen = null);
  });

  function pick(group: string, id: string) {
    if (bulk.choosing(group)) return bulk.toggle(id);
    peek = false;
    terms.focus(id);
    tab = "claude";
    const term = terms.byId(id);
    if (term && terms.wandered(term)) void terms.reattach(term);
  }

  /** The next-step button points at the terminal: bring it forward with the cursor in it. */
  async function toTerminal() {
    tab = "claude";
    await tick();
    document.querySelector<HTMLElement>(".pane .xterm-helper-textarea")?.focus();
  }

  /** Claude's agents not open here, by section, and everything that ended. */
  const outside = $derived(outsideRows(query));
  const outsideOf = (mood: Mood): OutsideRow[] => outside.byMood[mood] ?? [];

  /** A section's rows: sessions open here first, then Claude's agents in the same state. */
  type Item =
    { key: string; term: Term; row?: never } | { key: string; row: OutsideRow; term?: never };
  function itemsOf(mood: Mood): Item[] {
    return [
      ...rowsOf(mood).map((term) => ({ key: term.id, term })),
      ...outsideOf(mood).map((row) => ({ key: row.key, row })),
    ];
  }

  /** Deletes the chosen rows: open sessions one by one (each rewrites the config), then agents. */
  async function removeAll(mood: Mood, keys: string[]) {
    for (const id of keys) {
      const term = terms.byId(id);
      if (term) await terms.remove(id, term.kind === "agent" ? id : null);
    }
    await removeOutside(outsideOf(mood).filter((row) => keys.includes(row.key)));
  }
</script>

{#if !shown}
  <div class="empty">
    <span class="pixel">{t("sessions.empty")}</span>
    <p>{t("sessions.empty.sub")}</p>
    <button class="btn big" onclick={() => (nav.overlay = "new")}
      >{t("new.button")} <kbd>⌘N</kbd></button
    >
    <div class="outside">
      {#each groups as group (group.mood)}
        <OutsideGroup
          group={group.mood}
          label={t(group.label)}
          color={group.color}
          rows={outsideOf(group.mood)}
        />
      {/each}
      <OutsideGroup group="done" label={t("sessions.done")} color="fg3" rows={outside.done} />
    </div>
  </div>
{:else}
  <div class="sx" class:bare={nav.railHidden} class:side={!nav.sideHidden}>
    {#if nav.railHidden && peek}
      <button class="shade" aria-label={t("close")} onclick={() => (peek = false)}></button>
    {/if}
    <aside class="rail" class:over={nav.railHidden} hidden={nav.railHidden && !peek}>
      <UsagePanel />
      <input
        class="search"
        type="search"
        dir="auto"
        placeholder={t("sessions.search")}
        aria-label={t("sessions.search")}
        bind:value={query}
        onkeydown={(e) => e.key === "Escape" && ((query = ""), (peek = false))}
      />
      {#each groups as group (group.mood)}
        {@const list = itemsOf(group.mood)}
        {@const drawn = rail.page(group.mood, list, (item) => item.key === shown.id)}
        {#if list.length}
          <div class="grp tint" style="--c:var(--{group.color})">
            <GroupHead
              group={group.mood}
              label={t(group.label)}
              keys={list.map((item) => item.key)}
              ondelete={(keys) => removeAll(group.mood, keys)}
            />
            {#each drawn as { key, term, row } (key)}
              {#if row}
                <OutsideRowItem {row} group={group.mood} />
              {:else if term}
                <SessionRow
                  {term}
                  view={field.find(terms.rowApp(term))}
                  mood={group.mood}
                  on={term.id === shown.id && !terms.wandered(term)}
                  choosing={bulk.choosing(group.mood)}
                  chosen={bulk.has(term.id)}
                  onpick={() => pick(group.mood, term.id)}
                  move={group.mood === "needs"
                    ? { label: "sessions.notToday.put", run: () => notToday.put(term.id) }
                    : undefined}
                />
              {/if}
            {/each}
            <MoreRows group={group.mood} total={list.length} drawn={drawn.length} />
          </div>
        {/if}
        {#if group.mood === "needs" && asideRows.length}
          <details class="grp tint aside" style="--c:var(--fg3)">
            <summary class="pixel"
              ><span class="grow">{t("sessions.notToday")}</span>{asideRows.length}</summary
            >
            {#each asideRows as term (term.id)}
              <SessionRow
                {term}
                view={field.find(terms.rowApp(term))}
                mood="needs"
                on={term.id === shown.id && !terms.wandered(term)}
                choosing={false}
                chosen={false}
                onpick={() => pick("aside", term.id)}
                move={{ label: "sessions.notToday.back", run: () => notToday.back(term.id) }}
              />
            {/each}
          </details>
        {/if}
      {/each}
      <OutsideGroup group="done" label={t("sessions.done")} color="fg3" rows={outside.done} />
      <button class="btn ghost new" onclick={() => (nav.overlay = "new")}
        >+ {t("new.button")} <kbd>⌘N</kbd></button
      >
    </aside>
    <section class="main">
      {#if nav.railHidden}
        <SessionStrip
          needs={stripNeeds}
          running={stripRunning}
          shownId={shown.id}
          other={stripOther}
          more={terms.list.length - stripNeeds.length - stripRunning.length - (stripOther ? 1 : 0)}
          onpick={(id) => pick("strip", id)}
          onmore={() => (peek = true)}
        />
      {/if}
      <div class="head2">
        <button
          class="btn quiet sm railbtn"
          title={t(nav.railHidden ? "sessions.rail.show" : "sessions.rail.hide")}
          aria-label={t(nav.railHidden ? "sessions.rail.show" : "sessions.rail.hide")}
          aria-expanded={!nav.railHidden}
          onclick={() => nav.toggleRail()}>{nav.railHidden ? "»" : "«"} <kbd>⌘\</kbd></button
        >
        <Monster {view} mood={moodOf(shown)} px={nav.railHidden ? 3 : 5} />
        <!-- The strip names the session when the rail is hidden, so the row keeps the creature. -->
        <div class="title" class:gone={nav.railHidden}>
          <span class="mono"
            ><bdi>{view?.project.title ?? (terms.shownApp(shown) || t("sessions.noApp"))}</bdi
            ></span
          >
          <b dir="auto">{terms.shownGoal(shown) ?? t("sessions.noGoal")}</b>
        </div>
        <MemoryMeter term={shown} />
        <button
          class="btn quiet sm railbtn"
          title={t(nav.sideHidden ? "side.panel.show" : "side.panel.hide")}
          aria-label={t(nav.sideHidden ? "side.panel.show" : "side.panel.hide")}
          aria-expanded={!nav.sideHidden}
          onclick={() => nav.toggleSide()}>{nav.sideHidden ? "«" : "»"}</button
        >
      </div>
      {#if advised}
        <p class="tip">
          {t(`memory.tip.${advised}`, { k: thousands })}
        </p>
      {/if}
      <div class="tabs" role="tablist">
        <button
          class="tab"
          class:on={tab === "claude"}
          role="tab"
          aria-selected={tab === "claude"}
          onclick={() => (tab = "claude")}>{t("sessions.tab.claude")}</button
        >
        <!-- Notes belong to sessions started here; an agent from Claude's list has none. -->
        {#if shown.kind === "claude"}
          <button
            class="tab"
            class:on={tab === "notes"}
            role="tab"
            aria-selected={tab === "notes"}
            onclick={() => (tab = "notes")}>{t("sessions.tab.notes")}</button
          >
        {/if}
        <span class="tools">
          <StatePill term={shown} />
          {#if view}
            <button
              class="btn quiet sm"
              onclick={() => nav.openProject(terms.shownApp(shown), "session")}
              >{t("sessions.app")}</button
            >
          {/if}
          <button class="btn quiet sm" onclick={() => terms.end(shown.id)}
            >{t(shown.kind === "agent" ? "term.letGo" : "term.end")}</button
          >
        </span>
      </div>
      <!-- The terminal stays mounted behind the notes, so switching tabs never reconnects it. -->
      <div class="pane" class:hidden={tab !== "claude"}>
        {#key shown.id}<TermPane term={shown} fill />{/key}
      </div>
      {#if tab === "notes" && shown.kind === "claude"}
        <div class="pane">
          {#key shown.id}<NotesPane id={shown.id} />{/key}
        </div>
      {/if}
      {#if nav.sideHidden}
        {#key shown.id}<NextStepBar term={shown} onterminal={toTerminal} />{/key}
      {/if}
    </section>
    {#if !nav.sideHidden}
      {#key shown.id}<SessionSide term={shown} onterminal={toTerminal} />{/key}
    {/if}
  </div>
{/if}

<style>
  .sx {
    block-size: 100%;
    display: grid;
    grid-template-columns: minmax(230px, 300px) minmax(0, 1fr);
    min-block-size: 0;
  }
  .sx {
    position: relative;
  }
  /* Hidden, the rail comes back over the terminal instead of beside it. */
  .rail.over {
    position: absolute;
    inset-block: 0;
    inset-inline-start: 0;
    z-index: 21;
    inline-size: min(320px, 90%);
    background: var(--bg);
    box-shadow: 18px 0 50px rgba(0, 0, 0, 0.45);
  }
  .shade {
    position: absolute;
    inset: 0;
    z-index: 20;
    cursor: default;
    background: color-mix(in srgb, var(--bg) 55%, transparent);
  }
  .sx.bare {
    grid-template-columns: minmax(0, 1fr);
  }
  .sx.side {
    grid-template-columns: minmax(230px, 300px) minmax(0, 1fr) minmax(240px, 320px);
  }
  .sx.bare.side {
    grid-template-columns: minmax(0, 1fr) minmax(240px, 320px);
  }
  /* The rail's own display rule would otherwise beat the hidden attribute. */
  .rail[hidden] {
    display: none;
  }
  .railbtn {
    align-self: flex-start;
  }
  .rail {
    border-inline-end: 1px solid var(--line);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    overflow: auto;
    min-block-size: 0;
  }
  .search {
    padding: 6px 10px;
    border-radius: 8px;
    background: var(--surface);
    color: var(--fg);
    font-size: 13px;
    box-shadow: inset 0 0 0 1px var(--line2);
  }
  .grp {
    border-radius: 12px;
    padding: 9px;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .aside summary {
    display: flex;
    margin: 0;
    color: var(--c);
    cursor: pointer;
  }
  .aside[open] summary {
    margin-block-end: 2px;
  }
  .new {
    justify-content: center;
  }
  .main {
    min-inline-size: 0;
    min-block-size: 0;
    display: flex;
    flex-direction: column;
    padding: 12px 16px 14px;
  }
  .head2 {
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
    padding-block-end: 10px;
  }
  .title {
    flex: 1;
    min-inline-size: 180px;
    display: grid;
  }
  .title.gone {
    visibility: hidden;
    block-size: 0;
    min-inline-size: 0;
  }
  .title b {
    font-size: 17px;
    font-weight: 600;
    line-height: 1.25;
  }
  .tip {
    margin-block-end: 10px;
    padding: 8px 12px;
    border-radius: 9px;
    font-size: 13px;
    background: color-mix(in srgb, var(--amber) 12%, var(--surface));
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--amber) 40%, transparent);
  }
  .tabs {
    display: flex;
    align-items: flex-end;
    gap: 4px;
    flex-wrap: wrap;
  }
  .tab {
    padding: 7px 14px;
    border-radius: 9px 9px 0 0;
    color: var(--fg2);
    font-size: 12.5px;
    background: var(--dim);
  }
  .tab.on {
    background: var(--term);
    color: var(--tfg);
  }
  .tools {
    margin-inline-start: auto;
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding-block-end: 5px;
  }
  .pane {
    flex: 1;
    min-block-size: 0;
    display: flex;
    flex-direction: column;
  }
  .pane.hidden {
    display: none;
  }
  .empty {
    block-size: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    text-align: center;
    padding: 24px;
  }
  .outside {
    inline-size: min(100%, 420px);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .empty p {
    color: var(--fg2);
    max-inline-size: 46ch;
  }
  /* Narrow: both side columns shrink so the terminal keeps the room. The panel still follows
     its button; hiding it here made « do nothing. */
  @media (max-width: 1100px) {
    .sx.side {
      grid-template-columns: minmax(190px, 230px) minmax(0, 1fr) minmax(200px, 240px);
    }
    .sx.bare.side {
      grid-template-columns: minmax(0, 1fr) minmax(200px, 240px);
    }
  }
  @media (max-width: 760px) {
    .sx.side,
    .sx.bare.side,
    .sx {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
    }
    .rail {
      border-inline-end: 0;
      border-block-end: 1px solid var(--line);
      max-block-size: 34vh;
    }
    .sx > :global(.side) {
      border-inline-start: 0;
      border-block-start: 1px solid var(--line);
      max-block-size: 30vh;
    }
  }
</style>
