<script lang="ts" generics="T">
  import { tick, type Snippet } from "svelte";
  import { STATUS_ROWS } from "$lib/constants";
  import { t } from "$lib/i18n/index.svelte";

  interface Props {
    title: string;
    sub: string;
    /** What to say when there is nothing in it. */
    empty: string;
    /** What is not known yet, or could not be read: said instead of `empty`, or under the rows. */
    note?: string;
    /** Offered beside the note, to read again. */
    onretry?: () => void;
    color: string;
    items: T[];
    keyOf: (item: T) => string;
    row: Snippet<[T]>;
  }
  let { title, sub, empty, note, onretry, color, items, keyOf, row }: Props = $props();
  let all = $state(false);
  const shown = $derived(all ? items : items.slice(0, STATUS_ROWS));
  const hidden = $derived(items.length - shown.length);
  let section: HTMLElement;

  /** Shows every row; the button goes, so the keyboard goes on from the first new row. */
  async function more() {
    all = true;
    await tick();
    section.querySelectorAll(".line")[STATUS_ROWS]?.querySelector("button")?.focus();
  }
</script>

<section bind:this={section} style="--c:var(--{color})">
  <h3>{title}</h3>
  <p>{sub}</p>
  {#each shown as item (keyOf(item))}
    {@render row(item)}
  {:else}
    {#if !note}<p class="empty">{empty}</p>{/if}
  {/each}
  {#if note}
    <p class="empty" role="status">
      {note}
      {#if onretry}<button class="btn quiet" onclick={onretry}>{t("board.retry")}</button>{/if}
    </p>
  {/if}
  {#if hidden > 0}
    <button class="btn quiet" onclick={more}>{t("board.more", { n: hidden })}</button>
  {/if}
</section>

<style>
  section {
    margin-top: 24px;
  }
  h3 {
    font: 400 15px/1.3 var(--pixel);
    color: var(--c);
  }
  p {
    margin: 2px 0 8px;
    font-size: 14px;
    color: var(--fg3);
  }
  .empty {
    margin: 0;
    padding-block: 13px;
    border-top: 1px solid var(--line);
  }
</style>
