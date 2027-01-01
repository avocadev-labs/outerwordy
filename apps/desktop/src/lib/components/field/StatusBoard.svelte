<script lang="ts">
  import { untrack } from "svelte";
  import { PERSON_NAME } from "$lib/constants";
  import { dayMonth, isolate } from "$lib/format";
  import { t } from "$lib/i18n/index.svelte";
  import { needsHands, plainTitle, type ReadyItem, type StuckItem } from "$lib/status";
  import { field } from "$lib/stores/field.svelte";
  import { prs } from "$lib/stores/prs.svelte";
  import { rowKey, status } from "$lib/stores/status.svelte";
  import type { ProjectStatus } from "$lib/types";
  import StatusRow from "./StatusRow.svelte";
  import StatusSection from "./StatusSection.svelte";

  /** The row whose box is open under it. */
  let opened = $state<string | null>(null);

  // Read again when the board opens and whenever one of this person's projects changes, however
  // it was changed: another screen, a paste, Claude's answer.
  $effect(() => {
    field.projects.forEach((view) => view);
    untrack(() => void status.load());
  });

  const close = () => (opened = null);
  const toggle = (key: string) => (opened = opened === key ? null : key);

  function toggleWrong(item: ReadyItem) {
    status.openDraft(item);
    toggle(rowKey("ready", item.project.id));
  }

  async function saveProblem(item: ReadyItem) {
    // A failed save leaves the words in the box.
    if ((await status.wrong(item.project)) && opened === rowKey("ready", item.project.id)) close();
  }

  const readyNote = $derived(
    status.releases === "failed"
      ? t("board.ready.offline")
      : status.releases === "asking" && !status.ready.length
        ? t("board.asking")
        : undefined,
  );
  const stuckNote = $derived.by(() => {
    if (prs.readFailed) return t("board.stuck.offline");
    if (!prs.readAt) return t("board.asking");
    const [first, ...more] = prs.failed;
    if (!first) return undefined;
    return more.length
      ? t("board.stuck.partMany", { n: more.length + 1 })
      : t("board.stuck.partOne", { p: isolate(prs.title(first.project)) });
  });

  const focus = (node: HTMLElement) => node.focus();

  const stuckText = ({ prs }: StuckItem) => {
    const what = isolate(plainTitle(prs[0]!.title));
    return prs.length === 1
      ? t("board.stuck.one", { what })
      : t("board.stuck.many", { n: prs.length, what });
  };
  const nextMeta = (p: ProjectStatus) => {
    if (p.waitingOn) return t("board.next.waiting", { w: isolate(p.waitingOn) });
    return needsHands(p) ? t("board.next.hands") : "";
  };
</script>

<div>
  {#if status.people.length > 1}
    <div class="seg" role="group" aria-label={t("board.who")}>
      <button
        class:on={status.who === "all"}
        aria-pressed={status.who === "all"}
        onclick={() => (field.who = "all")}>{t("board.who.all")}</button
      >
      {#each status.people as { login } (login)}
        <button
          class:on={status.who === login}
          aria-pressed={status.who === login}
          onclick={() => (field.who = login)}>{PERSON_NAME[login] ?? login}</button
        >
      {/each}
    </div>
  {/if}

  {#if status.projects === null}
    <p class="reading" role="status">
      {#if status.failed}
        {t("board.failed")}
        <button class="btn ghost sm" onclick={() => status.load()}>{t("board.retry")}</button>
      {:else}{t("board.loading")}{/if}
    </p>
  {:else}
    <StatusSection
      title={t("board.ready")}
      sub={t("board.ready.sub")}
      empty={t("board.ready.empty")}
      note={readyNote}
      onretry={status.releases === "failed" ? () => status.refresh() : undefined}
      color="green"
      items={status.ready}
      keyOf={(item) => item.project.id}
    >
      {#snippet row(item)}
        {@const key = rowKey("ready", item.project.id)}
        <StatusRow
          project={item.project}
          when={dayMonth(item.release.publishedAt)}
          text={item.release.whatsNew ?? null}
          missing={t("board.ready.none")}
          meta={t("board.version", { v: item.release.version })}
          said={status.said("ready", item.project)}
          drawer={opened === key ? wrong : undefined}
          onclose={close}
        >
          {#snippet actions()}
            <button
              class="btn sm main"
              disabled={status.busy[key]}
              onclick={() => status.works(item)}>{t("board.works")}</button
            >
            <button
              class="btn ghost sm"
              disabled={status.busy[key]}
              aria-expanded={opened === key}
              onclick={() => toggleWrong(item)}>{t("board.wrong")}</button
            >
          {/snippet}
        </StatusRow>
        {#snippet wrong()}
          {@const draft = status.drafts[key]}
          {#if draft}
            {#if draft.release.version !== item.release.version}
              <p>{t("board.wrong.about", { v: draft.release.version })}</p>
            {/if}
            <textarea
              aria-label={t("board.wrong.label")}
              placeholder={t("board.wrong.ph")}
              dir="auto"
              bind:value={draft.text}
              use:focus
            ></textarea>
            <button
              class="btn sm main"
              disabled={!draft.text.trim() || status.busy[key]}
              onclick={() => saveProblem(item)}>{t("board.wrong.save")}</button
            >
          {/if}
        {/snippet}
      {/snippet}
    </StatusSection>

    <StatusSection
      title={t("board.stuck")}
      sub={t("board.stuck.sub")}
      empty={t("board.stuck.empty")}
      note={stuckNote}
      onretry={prs.readFailed || prs.failed.length ? () => prs.load() : undefined}
      color="amber"
      items={status.stuck}
      keyOf={(item) => item.project.id}
    >
      {#snippet row(item)}
        {@const key = rowKey("stuck", item.project.id)}
        <StatusRow
          project={item.project}
          text={stuckText(item)}
          missing=""
          meta={t("board.since", { d: dayMonth(item.prs[0]?.createdAt) })}
          said={status.said("stuck", item.project)}
          drawer={opened === key ? decide : undefined}
          onclose={close}
        >
          {#snippet actions()}
            <button class="btn sm main" aria-expanded={opened === key} onclick={() => toggle(key)}
              >{t("board.decide")}</button
            >
          {/snippet}
        </StatusRow>
        {#snippet decide()}
          <p>{t("board.decide.ask", { p: isolate(item.project.title) })}</p>
          <div class="row">
            <button
              class="btn sm main"
              disabled={status.busy[key]}
              onclick={() => status.finish(item)}>{t("board.finish")}</button
            >
            <button
              class="btn ghost sm"
              disabled={status.busy[key]}
              onclick={() => status.park(item)}>{t("board.park")}</button
            >
            <button
              class="btn ghost sm"
              disabled={status.busy[key]}
              onclick={() => status.drop(item)}>{t("board.drop")}</button
            >
          </div>
        {/snippet}
      {/snippet}
    </StatusSection>

    <StatusSection
      title={t("board.next")}
      sub={t("board.next.sub")}
      empty={t("board.next.empty")}
      color="cyan"
      items={status.next}
      keyOf={(project) => project.id}
    >
      {#snippet row(project)}
        <StatusRow
          {project}
          text={project.next}
          missing={t("board.next.none")}
          meta={nextMeta(project)}
          said={status.said("next", project)}
        >
          {#snippet actions()}
            <button
              class="btn sm main"
              disabled={status.busy[rowKey("next", project.id)]}
              onclick={() => status.start(project)}
              >{t(project.next ? "board.start" : "board.plan")}</button
            >
          {/snippet}
        </StatusRow>
      {/snippet}
    </StatusSection>
  {/if}
</div>

<style>
  .main {
    background: var(--c);
  }
  .btn {
    text-transform: none;
    letter-spacing: 0;
    font-size: 13.5px;
  }
  p {
    margin: 0 0 10px;
  }
  .reading {
    margin-top: 20px;
    color: var(--fg3);
  }
  textarea {
    display: block;
    width: 100%;
    min-height: 64px;
    margin-bottom: 10px;
    font: inherit;
    resize: vertical;
  }
</style>
