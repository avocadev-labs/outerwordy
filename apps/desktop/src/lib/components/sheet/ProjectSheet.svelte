<script lang="ts">
  import type { ProjectView } from "$lib/types";
  import { isolate } from "$lib/format";
  import { nextMove, openMoves } from "$lib/moves";
  import { field } from "$lib/stores/field.svelte";
  import { nav, SHEET_TABS, type SheetTab } from "$lib/stores/nav.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import AskBar from "../ask/AskBar.svelte";
  import MoveButtons from "../shared/MoveButtons.svelte";
  import DropProject from "../project/DropProject.svelte";
  import MoveList from "../shared/MoveList.svelte";
  import Sigil from "../shared/Sigil.svelte";
  import SheetNotebook from "./SheetNotebook.svelte";
  import SheetOverview from "./SheetOverview.svelte";

  interface Props {
    view: ProjectView;
    tab: SheetTab;
  }
  let { view, tab }: Props = $props();

  const p = $derived(view.project);
  const others = $derived(field.sharedWith(view));
  const next = $derived(nextMove(view, field.login));
  const tabs: Record<SheetTab, { color: string; label: Key }> = {
    overview: { color: "cyan", label: "sheet.overview" },
    moves: { color: "violet", label: "tab.moves" },
    notebook: { color: "pink", label: "notebook.n" },
  };
  /**
   * Any project, any time, whatever today's run says: lands on its Session tab with a Claude
   * session ready, the one already open there or a new one.
   */
  async function workNow() {
    nav.openProject(p.id, "session");
    if (terms.shown(p.id)) return;
    if (!(await terms.open(p.id, "claude")) && terms.error) field.say(terms.error);
  }
  const count = (which: SheetTab) =>
    which === "moves" ? openMoves(view, field.login).length : view.notes.length;
</script>

<button class="scrim" aria-label={t("close")} onclick={() => nav.closeSheet()}></button>
<div class="sheetp" role="dialog" aria-modal="true" aria-label={p.title}>
  <div class="shead">
    <div class="row">
      <Sigil
        cells={view.cells}
        progress={view.progress}
        color="var(--c-{p.domain})"
        px={6}
        live={view.live}
        frame={false}
      />
      <div class="grow">
        <div class="mono">
          {t(`domain.${p.domain}` as Key)} · {t(`stage.${view.stage}` as Key)}{#if others.length}
            · {t("shared.with", { who: others.map(isolate).join(", ") })}{/if}
        </div>
        <h3><bdi>{p.title}</bdi></h3>
      </div>
      <button class="btn quiet" aria-label={t("close")} onclick={() => nav.closeSheet()}>✕</button>
    </div>
    <div class="seg big" role="tablist">
      {#each SHEET_TABS as which (which)}
        <button
          role="tab"
          class:on={tab === which}
          aria-selected={tab === which}
          style="--c:var(--{tabs[which].color})"
          onclick={() => nav.openSheet(p.id, which)}
          >{t(tabs[which].label, { n: count(which) })}</button
        >
      {/each}
    </div>
  </div>

  <div class="sbody">
    <!-- First on every tab: asking Claude is what the popup is most often opened for. -->
    <AskBar {view} lead={tab === "moves" ? "moves" : "ask"} />
    {#if tab === "overview"}
      <SheetOverview {view} />
    {:else if tab === "moves"}
      <div class="card stack"><MoveList {view} /></div>
    {:else}
      <SheetNotebook {view} />
    {/if}
  </div>

  <div class="sfoot">
    <span class="mono">{t("sheet.esc")}</span>
    <DropProject project={p} inline />
    <span class="grow"></span>
    <button class="btn t sm" style="--c:var(--violet)" onclick={() => nav.openProject(p.id)}
      >{t("open.project")}</button
    >
    <!-- One way to start: the next move with Claude when there is one, else a plain session. -->
    {#if !next}
      <button class="btn vio sm" onclick={workNow}>{t("work.now")}</button>
    {/if}
    {#if next}<MoveButtons projectId={p.id} move={next} small />{/if}
  </div>
</div>
