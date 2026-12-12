<script lang="ts">
  import type { ProjectView } from "$lib/types";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { advice, needLine } from "$lib/terminal/describe";
  import type { Mood, Term } from "$lib/terminal/types";
  import Monster from "../shared/Monster.svelte";
  import ChooseMark from "./ChooseMark.svelte";
  import DeleteSession from "./DeleteSession.svelte";

  interface Props {
    term: Term;
    /** The app of the conversation on screen, when it is still a project here. */
    view: ProjectView | undefined;
    mood: Mood;
    /** Whether this row's terminal is the one on screen. */
    on: boolean;
    /** Whether its section is choosing rows to delete, and whether this one is chosen. */
    choosing: boolean;
    chosen: boolean;
    /** Opens it, or while choosing, toggles it. */
    onpick: () => void;
    /** Moves it to another rail section, such as "Not today" and back. */
    move?: { label: Key; run: () => void };
  }
  let { term, view, mood, on, choosing, chosen, onpick, move }: Props = $props();

  const MOOD_LINE: Record<Mood, Key> = {
    needs: "term.state.needs",
    running: "sessions.line.working",
    ready: "sessions.line.ready",
    resting: "sessions.line.idle",
  };
  // What the session wants or is doing, most specific first.
  const line = $derived(
    needLine(term) ||
      (mood === "running" && term.state?.tool) ||
      t(term.alive ? MOOD_LINE[mood] : "sessions.line.ended"),
  );
  const tokens = $derived(terms.tokens(term));
</script>

<div class="srow" class:on class:chosen>
  <button class="pick" aria-pressed={choosing ? chosen : on} onclick={onpick}>
    <Monster {view} {mood} px={4} />
    <span class="tx">
      <span class="mono app"
        ><bdi>{view?.project.title ?? (terms.rowApp(term) || t("sessions.noApp"))}</bdi></span
      >
      <b dir="auto">{terms.rowGoal(term) ?? t("sessions.noGoal")}</b>
      <span class="line" dir="auto">{line}</span>
    </span>
    {#if advice(term, tokens)}
      <span class="pill" style="--c:var(--amber)"
        ><bdi dir="ltr">{Math.round(tokens / 1000)}k</bdi></span
      >
    {/if}
  </button>
  {#if choosing}
    <ChooseMark {chosen} />
  {:else}
    {#if move}
      <button class="move" onclick={move.run}>{t(move.label)}</button>
    {/if}
    <DeleteSession
      ondelete={() => terms.remove(term.id, term.agent ?? (term.kind === "agent" ? term.id : null))}
    />
  {/if}
</div>

<style>
  .srow {
    position: relative;
    border-radius: 10px;
    background: var(--surface);
    box-shadow: 0 0 0 1px var(--line);
  }
  .srow.on {
    background: var(--panel2);
    box-shadow: 0 0 0 1.5px var(--fg);
  }
  .srow.chosen {
    box-shadow: 0 0 0 1.5px var(--pink);
  }
  .pick {
    display: flex;
    gap: 12px;
    align-items: center;
    inline-size: 100%;
    text-align: start;
    border-radius: 10px;
    padding: 9px 10px;
    padding-inline-end: 28px;
  }
  .tx {
    flex: 1;
    min-inline-size: 0;
    display: grid;
    gap: 1px;
  }
  .app {
    font-size: 11px;
  }
  .tx b {
    font-weight: 600;
    font-size: 13.5px;
    line-height: 1.3;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  /* Quiet until the row is hovered, like the ×, so the rail stays calm. */
  .move {
    position: absolute;
    inset-block-end: 6px;
    inset-inline-end: 6px;
    padding: 1px 6px;
    border-radius: 6px;
    font-size: 11px;
    color: var(--fg3);
    background: var(--surface);
    opacity: 0;
  }
  .srow:hover .move,
  .move:focus-visible {
    opacity: 1;
  }
  .move:hover {
    color: var(--fg);
    background: var(--line2);
  }
  .line {
    font-size: 12px;
    color: var(--fg2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
