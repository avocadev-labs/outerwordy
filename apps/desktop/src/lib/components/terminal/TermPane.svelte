<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import * as api from "$lib/terminal/api";
  import type { DigestKind, Term } from "$lib/terminal/types";
  import DigestCard from "./DigestCard.svelte";
  import ReadActions from "./ReadActions.svelte";
  import Terminal from "./Terminal.svelte";

  interface Props {
    term: Term;
    /** Take all the height the parent gives, instead of a fixed share of the window. */
    fill?: boolean;
  }
  let { term, fill = false }: Props = $props();

  /** Why the terminal is covered: its program ended, or it could not be reached. */
  let stopped = $state<{ code: number } | { error: string } | null>(null);
  /** Bumped to mount a fresh terminal, which starts the session's program again. */
  let round = $state(0);

  // Pointed back at its own agent: the old attach ended on purpose, so reconnect without a cover.
  const seen: Record<string, number> = {};
  $effect(() => {
    const now = terms.reattached[term.id] ?? 0;
    if ((seen[term.id] ??= now) === now) return;
    seen[term.id] = now;
    again();
  });

  function again() {
    stopped = null;
    round += 1;
  }

  /** The retelling on screen, if one was asked for. */
  let digest = $state<{ kind: DigestKind; text: string | null; error: string | null } | null>(null);
  /** Counts requests, so a slow answer never replaces a newer one or reopens a closed card. */
  let asked = 0;

  async function retell(kind: DigestKind) {
    const session = terms.shownSession(term);
    if (session === null) return field.say(t("term.session.unknown"));
    const mine = ++asked;
    digest = { kind, text: null, error: null };
    const result = await api.digest(term.id, session, kind).then(
      (text) => ({ kind, text, error: null }),
      (e: unknown) => ({ kind, text: null, error: String(e) }),
    );
    if (mine === asked) digest = result;
  }

  function closeDigest() {
    asked += 1;
    digest = null;
  }
</script>

<div class="pane" class:fill>
  {#key round}
    <Terminal
      id={term.id}
      onexit={(code) => (stopped = { code })}
      onerror={(error) => (stopped = { error })}
      onscreen={term.kind === "shell" ? undefined : (lines) => terms.readAgentScreen(term, lines)}
    />
  {/key}
  {#if stopped}
    <div class="over">
      <b dir="auto"
        >{"error" in stopped ? stopped.error : t("term.exited", { code: stopped.code })}</b
      >
      {#if term.kind === "claude"}<p>{t("term.exited.sub")}</p>{/if}
      <div class="row">
        <button class="btn vio" onclick={again}>{t("term.again")}</button>
        <button class="btn ghost" onclick={() => terms.end(term.id)}>{t("term.end")}</button>
      </div>
    </div>
  {/if}
  {#if digest}
    <DigestCard {...digest} onswitch={retell} onclose={closeDigest} />
  {/if}
</div>
{#if !stopped}<ReadActions {term} ondigest={retell} />{/if}

<style>
  .pane {
    position: relative;
    block-size: clamp(300px, 54vh, 680px);
  }
  .pane.fill {
    flex: 1;
    block-size: auto;
    min-block-size: 220px;
  }
  .over {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 24px;
    text-align: center;
    border-radius: 0 10px 10px 10px;
    background: color-mix(in srgb, var(--term) 88%, transparent);
    color: var(--tfg);
  }
  .over p {
    color: var(--tdim);
  }
  .over .ghost {
    color: var(--tfg);
  }
</style>
