<script lang="ts">
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { nav } from "$lib/stores/nav.svelte";
  import { notToday } from "$lib/stores/notToday.svelte";
  import { matchesQuery } from "$lib/search";
  import { terms } from "$lib/stores/terms.svelte";
  import { advice, lastActive } from "$lib/terminal/describe";
  import type { Mood, Term } from "$lib/terminal/types";
  import Monster from "../shared/Monster.svelte";
  import MemoryMeter from "../terminal/MemoryMeter.svelte";
  import StatePill from "../terminal/StatePill.svelte";
  import TermPane from "../terminal/TermPane.svelte";
  import NotesPane from "./NotesPane.svelte";
  import OutsideGroup from "./OutsideGroup.svelte";
  import OutsideRowItem from "./OutsideRowItem.svelte";
  import PrsPanel from "./PrsPanel.svelte";
  import { outsideRows, type OutsideRow } from "./outsideRows";
  import SessionRow from "./SessionRow.svelte";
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

  /** Whether a session is found by the search: its app, its goal or the conversation shown. */
  function found(term: Term): boolean {
    const app = terms.shownApp(term);
    return matchesQuery(query, [app, field.find(app)?.project.title, terms.shownGoal(term)]);
  }

  /** Whether the search holds text; the rail lists sessions only then. */
  const searching = $derived(query.trim() !== "");

  /** Open sessions the search finds, newest activity first. */
  const foundTerms = $derived(
    searching ? terms.list.filter(found).sort((a, b) => lastActive(b) - lastActive(a)) : [],
  );

  function moodOf(term: Term): Mood {
    const activity = terms.activity(term);
    if (activity === "needs" || activity === "running") return activity;
    return terms.ready(term) ? "ready" : "resting";
  }

  const shown = $derived(terms.byId(terms.current) ?? terms.needing[0] ?? terms.list[0] ?? null);
  const view = $derived(shown ? field.find(terms.shownApp(shown)) : undefined);
  /** Whether the terminal shows Claude's agents list rather than any one conversation. */
  const onList = $derived(shown ? terms.onAgentsList(shown) : false);
  /** Whose notes the Notes tab shows: follows the conversation on screen, like the title. */
  const notesId = $derived(shown ? terms.notesOwner(shown) : null);
  /** A pane started here has a Notes tab; so does any pane showing a session started here. */
  const hasNotesTab = $derived(shown?.kind === "claude" || notesId !== null);
  const advised = $derived(shown ? advice(shown, terms.tokens(shown)) : null);
  const thousands = $derived(Math.round((shown ? terms.tokens(shown) : 0) / 1000));

  // The session on screen counts as looked at, and stays quiet while it is being watched.
  $effect(() => {
    if (shown) terms.focus(shown.id);
    terms.onScreen = shown?.id ?? null;
    return () => (terms.onScreen = null);
  });

  function pick(id: string) {
    terms.focus(id);
    tab = "claude";
    const term = terms.byId(id);
    if (term && terms.wandered(term)) void terms.reattach(term);
  }

  /** Claude's agents not open here, by section, and everything that ended. */
  const outside = $derived(outsideRows(query));
  const outsideOf = (mood: Mood): OutsideRow[] => outside.byMood[mood] ?? [];
  /** Claude's agents and ended conversations the search finds, after the open sessions. */
  const foundOutside = $derived(
    searching ? [...groups.flatMap((group) => outsideOf(group.mood)), ...outside.done] : [],
  );

  /** "Not today" for a waiting session found by the search, or bringing it back. */
  function moveOf(term: Term, mood: Mood): { label: Key; run: () => void } | undefined {
    if (mood !== "needs") return undefined;
    return notToday.has(term.id)
      ? { label: "sessions.notToday.back", run: () => notToday.back(term.id) }
      : { label: "sessions.notToday.put", run: () => notToday.put(term.id) };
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
  <div class="sx" class:bare={nav.railHidden}>
    <aside class="rail" hidden={nav.railHidden}>
      <UsagePanel />
      <input
        class="search"
        type="search"
        dir="auto"
        placeholder={t("sessions.search")}
        aria-label={t("sessions.search")}
        bind:value={query}
        onkeydown={(e) => e.key === "Escape" && (query = "")}
      />
      <PrsPanel />
      {#if searching}
        <div class="found">
          {#each foundTerms as term (term.id)}
            {@const mood = moodOf(term)}
            <SessionRow
              {term}
              view={field.find(terms.rowApp(term))}
              {mood}
              on={term.id === shown.id && !terms.wandered(term)}
              choosing={false}
              chosen={false}
              onpick={() => pick(term.id)}
              move={moveOf(term, mood)}
            />
          {/each}
          {#each foundOutside as row (row.key)}
            <OutsideRowItem {row} group="search" />
          {/each}
          {#if !foundTerms.length && !foundOutside.length}
            <p class="hint">{t("sessions.search.none")}</p>
          {/if}
        </div>
      {:else}
        <p class="hint">{t("sessions.search.hint")}</p>
      {/if}
    </aside>
    <section class="main">
      <div class="head2">
        <button
          class="btn quiet sm railbtn"
          title={t(nav.railHidden ? "sessions.rail.show" : "sessions.rail.hide")}
          aria-label={t(nav.railHidden ? "sessions.rail.show" : "sessions.rail.hide")}
          aria-expanded={!nav.railHidden}
          onclick={() => nav.toggleRail()}>{nav.railHidden ? "»" : "«"} <kbd>⌘\</kbd></button
        >
        {#if onList}
          <Monster view={undefined} mood={moodOf(shown)} px={5} list />
          <div class="title">
            <span class="mono">{t("sessions.agentsList.app")}</span>
            <b>{t("sessions.agentsList.title")}</b>
          </div>
        {:else}
          <Monster {view} mood={moodOf(shown)} px={5} />
          <div class="title">
            <span class="mono"
              ><bdi>{view?.project.title ?? (terms.shownApp(shown) || t("sessions.noApp"))}</bdi
              ></span
            >
            <b dir="auto">{terms.shownGoal(shown) ?? t("sessions.noGoal")}</b>
          </div>
        {/if}
        <MemoryMeter term={shown} />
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
        {#if hasNotesTab}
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
      <div class="pane" class:hidden={tab !== "claude" && hasNotesTab}>
        {#key shown.id}<TermPane term={shown} fill />{/key}
      </div>
      {#if tab === "notes" && hasNotesTab}
        <div class="pane">
          {#if notesId}
            {#key notesId}<NotesPane id={notesId} />{/key}
          {:else}
            <p class="mono nonotes">{t(onList ? "notes.list" : "notes.none")}</p>
          {/if}
        </div>
      {/if}
    </section>
  </div>
{/if}

<style>
  .sx {
    block-size: 100%;
    display: grid;
    grid-template-columns: minmax(230px, 300px) minmax(0, 1fr);
    min-block-size: 0;
  }
  .sx.bare {
    grid-template-columns: minmax(0, 1fr);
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
  .found {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }
  .hint {
    margin: 0;
    font-size: 12px;
    color: var(--fg3);
    line-height: 1.45;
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
  .nonotes {
    padding: 16px;
    color: var(--fg2);
  }
  @media (max-width: 760px) {
    .sx {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr);
    }
    .rail {
      border-inline-end: 0;
      border-block-end: 1px solid var(--line);
      max-block-size: 34vh;
    }
  }
</style>
