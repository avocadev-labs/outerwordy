<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { CONTEXT_CELLS, CONTEXT_FULL, CONTEXT_HOT, CONTEXT_WARN } from "$lib/terminal/constants";
  import { advice, contextColor } from "$lib/terminal/describe";
  import type { Term } from "$lib/terminal/types";
  import Cells from "../shared/Cells.svelte";

  interface Props {
    term: Term;
    /** Only the size, without the two buttons: for a tight row. */
    compact?: boolean;
  }
  let { term, compact = false }: Props = $props();
  // A pane with no report of its own still shows a conversation another pane has the size of.
  const tokens = $derived(term.state || terms.tokens(term) > 0 ? terms.tokens(term) : null);
  const advised = $derived(advice(term, terms.tokens(term)));
  const word = $derived(
    (tokens ?? 0) >= CONTEXT_HOT
      ? t("memory.tooLong")
      : (tokens ?? 0) >= CONTEXT_WARN
        ? t("memory.long")
        : t("memory.light"),
  );

  async function fresh() {
    if (!(await terms.fresh(term)) && terms.error) field.say(terms.error);
  }
</script>

<!-- The two buttons sit beside the number they act on. The one the app recommends is filled
     amber; the other stays an outline, so there is never a choice to weigh. -->
{#if term.kind === "claude"}
  <span class="mem">
    {#if tokens !== null}
      <Cells
        done={Math.max(
          1,
          Math.min(CONTEXT_CELLS, Math.round((tokens / CONTEXT_FULL) * CONTEXT_CELLS)),
        )}
        total={CONTEXT_CELLS}
        color={contextColor(tokens)}
      />
      <span class="mono"
        >{t("term.context")} <bdi dir="ltr">{Math.round(tokens / 1000)}k</bdi> · {word}</span
      >
    {/if}
    {#if !compact}
      <button
        class="btn sm"
        class:amber={advised === "compact"}
        class:t={advised !== "compact"}
        style="--c:var(--cyan)"
        onclick={() => terms.compact(term.id)}>{t("term.compact")}</button
      >
      <button
        class="btn sm"
        class:amber={advised === "fresh"}
        class:t={advised !== "fresh"}
        style="--c:var(--cyan)"
        onclick={fresh}>{t("memory.fresh")}</button
      >
    {/if}
  </span>
{/if}

<style>
  .mem {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
</style>
