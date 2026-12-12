<script lang="ts">
  import type { Move } from "$lib/types";
  import { takenByOther } from "$lib/moves";
  import { field } from "$lib/stores/field.svelte";
  import { nav } from "$lib/stores/nav.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { t, type Key } from "$lib/i18n/index.svelte";

  interface Props {
    projectId: string;
    move: Move;
    small?: boolean;
  }
  let { projectId, move, small = false }: Props = $props();

  // One write at a time per move, so a second click cannot start the same move twice.
  let busy = $state(false);
  const mine = $derived(move.state !== "done" && !takenByOther(move, field.login));
  const onSession = $derived(nav.projectId === projectId && nav.tab === "session" && !nav.sheet);
  const startLabel = $derived<Key>(
    move.state === "back"
      ? "move.resume"
      : move.kind === "own"
        ? "move.start"
        : move.kind === "answer"
          ? "move.answer"
          : "move.startClaude",
  );

  async function run(action: () => Promise<void>) {
    busy = true;
    await action();
    busy = false;
  }
  const start = () =>
    run(() =>
      move.kind === "own" ? field.startOwnMove(projectId, move) : field.startMove(projectId, move),
    );
</script>

{#if mine}
  {#if move.state === "doing"}
    {#if terms.turnDone(move.id)}
      <span class="pill" style="--c:var(--green)">{t("move.turnDone")}</span>
    {/if}
    {#if move.kind !== "own" && !onSession}
      <button class="btn vio" class:sm={small} onclick={() => nav.openProject(projectId, "session")}
        >{t("move.session")}</button
      >
    {/if}
    <button
      class="btn fin"
      class:sm={small}
      disabled={busy}
      onclick={() => run(() => field.finishMove(projectId, move))}>{t("move.finished")}</button
    >
    <button
      class="btn t"
      class:sm={small}
      style="--c:var(--amber)"
      disabled={busy}
      onclick={() => run(() => field.pauseMove(projectId, move))}>{t("move.pause")}</button
    >
  {:else}
    <button
      class="btn"
      class:sm={small}
      class:amber={move.kind === "answer"}
      disabled={busy}
      onclick={start}>{t(startLabel)}</button
    >
  {/if}
{/if}
