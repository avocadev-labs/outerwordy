<script lang="ts">
  import { onMount } from "svelte";
  import { ago } from "$lib/format";
  import { promptFor, ruleOf } from "$lib/coach/prompts";
  import type { Finding, FindingKind, HabitId } from "$lib/coach/types";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { parseLines } from "$lib/lines";
  import { coach } from "$lib/stores/coach.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { terms } from "$lib/stores/terms.svelte";

  // One colour per kind of thing a suggestion creates.
  const COLOR: Record<FindingKind, string> = {
    rule: "cyan",
    skill: "violet",
    agent: "pink",
    claudeMd: "amber",
    supervisor: "green",
    task: "sky",
  };
  /** Kinds about one app, whose title and reason name the app rather than a habit. */
  const perApp = (f: Finding) => f.kind === "claudeMd" || f.kind === "supervisor";
  /** The finding being turned into a session, so its button cannot be pressed twice. */
  let starting = $state<string | null>(null);
  /** `starting` while "Optimize all" runs, which holds every card's button. */
  const ALL = "*";
  /** The finding whose details are open; one at a time keeps the grid readable. */
  let opened = $state<string | null>(null);
  const toggle = (id: string) => (opened = opened === id ? null : id);

  const appTitle = (f: Finding) =>
    (f.project && field.find(f.project)?.project.title) || f.project || "";
  const title = (f: Finding) =>
    f.task
      ? f.task.title
      : perApp(f)
        ? t(`coach.${f.kind}.title` as Key, { p: appTitle(f), n: f.sessions })
        : t(`coach.${f.id}.title` as Key);
  const why = (f: Finding) =>
    f.task
      ? f.task.why
      : perApp(f)
        ? t(`coach.${f.kind}.why` as Key, { n: f.sessions })
        : t(`coach.${f.id}.why` as Key, { n: f.sessions });
  /** The line under a closed card: what accepting it does. */
  const makes = (f: Finding) => f.task?.does ?? t(`coach.makes.${f.kind}` as Key);

  async function create(finding: Finding) {
    starting = finding.id;
    if (!(await coach.create(finding))) field.say(terms.error ?? t("coach.failed"));
    starting = null;
  }

  async function createAll() {
    starting = ALL;
    if (await coach.createAll()) field.say(terms.error ?? t("coach.failed"));
    starting = null;
  }

  const reportLines = $derived(parseLines(coach.details));
  let scanning = $state(false);

  async function rescan() {
    scanning = true;
    await coach.rescan();
    scanning = false;
  }

  // Opening the screen looks again: a rule added a minute ago should already be gone from it.
  onMount(() => void coach.load());
</script>

<div class="page">
  <div class="head">
    <h2><b>▶</b> {t("nav.coach")}</h2>
    <p>{t("coach.sub")}</p>
    <div class="row tools">
      {#if coach.open.length > 1}
        <button class="btn fin" disabled={starting !== null} onclick={createAll}
          >{t("coach.all", { n: coach.open.length })}</button
        >
      {/if}
      <button
        class="btn ghost"
        title={t("coach.analyze.tip")}
        disabled={coach.analyzing}
        onclick={() => void coach.analyze()}
        >{t(coach.report ? "coach.analyze.again" : "coach.analyze")}</button
      >
      <button class="btn quiet sm" disabled={scanning} onclick={rescan}>{t("coach.rescan")}</button>
    </div>
  </div>
  {#if coach.error}<p class="mono" dir="auto">{coach.error}</p>{/if}
  {#if coach.analyzing || coach.analysisError || coach.report}
    <section class="report panel">
      <div class="row">
        <h3 class="pixel grow">{t("coach.analyze.title")}</h3>
        {#if coach.report && !coach.analyzing}
          <span class="mono when"
            >{t("coach.analyze.when", {
              ago: ago(new Date(coach.report.at).toISOString(), "en"),
            })}</span
          >
        {/if}
      </div>
      {#if coach.analyzing}
        <p class="mono">{t("coach.analyze.running")}</p>
      {/if}
      {#if coach.analysisError}
        <p class="mono" dir="auto">
          {t("coach.analyze.failed", { error: coach.analysisError })}
        </p>
      {/if}
      {#if coach.report}
        {#if coach.taskCount}<p class="mono">{t("coach.analyze.tasks")}</p>{/if}
        {#if reportLines.length}
          <details>
            <summary>{t("coach.analyze.details")}</summary>
            <div class="lines" class:stale={coach.analyzing} dir="auto">
              {#each reportLines as line, i (i)}
                {#if line.kind === "heading"}
                  <h4 class="pixel">{line.text}</h4>
                {:else if line.kind === "text"}
                  <p>{line.text}</p>
                {:else}
                  <div class="bullet"><i aria-hidden="true">·</i><span>{line.text}</span></div>
                {/if}
              {/each}
            </div>
          </details>
        {/if}
      {/if}
    </section>
  {/if}
  {#if coach.inProgress.length}
    <section class="going">
      <h3 class="pixel">{t("coach.going")}</h3>
      <p class="sub">{t("coach.going.sub")}</p>
      {#each coach.inProgress as { finding, started } (finding.id)}
        {@const live = terms.byId(started.term)}
        <div class="goingrow tint" style="--c:var(--{COLOR[finding.kind]})">
          <span class="grow">
            <b dir="auto">{title(finding)}</b>
            <span class="mono when"
              >{t(live ? "coach.going.open" : "coach.going.closed", {
                ago: ago(new Date(started.at).toISOString(), "en"),
              })}</span
            >
          </span>
          {#if live}
            <button class="btn fin sm" onclick={() => coach.openSession(started.term)}
              >{t("coach.going.show")}</button
            >
          {:else}
            <button class="btn fin sm" disabled={starting !== null} onclick={() => create(finding)}
              >{t("coach.going.again")}</button
            >
          {/if}
          <button class="btn quiet sm" onclick={() => coach.forget(finding.id)}
            >{t("coach.going.back")}</button
          >
        </div>
      {/each}
    </section>
  {/if}
  {#if !coach.open.length}
    <p class="mono">{t("coach.empty")}</p>
  {:else}
    <div class="cards">
      {#each coach.open as finding (finding.id)}
        {@const open = opened === finding.id}
        <article class="panel tint" class:open style="--c:var(--{COLOR[finding.kind]})">
          <button class="face" aria-expanded={open} onclick={() => toggle(finding.id)}>
            <span class="row">
              <span class="pill">{t(`coach.kind.${finding.kind}` as Key)}</span>
              <span class="pill" style="--c:var(--fg2)"
                ><bdi>{finding.project ? appTitle(finding) : t("coach.scope.all")}</bdi></span
              >
              <span class="grow"></span>
              <span class="mono more">{t(open ? "coach.less" : "coach.more")}</span>
            </span>
            <h3 dir="auto">{title(finding)}</h3>
            <p dir="auto">{why(finding)}</p>
          </button>
          {#if open}
            <div class="detail">
              <b>{t("coach.adds")}</b>
              {#if finding.task}
                <p dir="auto">{finding.task.does}</p>
              {:else if perApp(finding)}
                <p>{t(`coach.${finding.kind}.adds` as Key)}</p>
              {:else}
                <blockquote dir="auto">{ruleOf(finding.id as HabitId)}</blockquote>
              {/if}
              <b>{t("coach.where")}</b>
              <p>{t(`coach.where.${finding.kind}` as Key)}</p>
              {#if finding.examples.length}
                <b
                  >{t(
                    finding.kind === "supervisor" ? "coach.supervisor.open" : "coach.evidence",
                  )}</b
                >
                {#if finding.kind !== "supervisor"}
                  <p>{t("coach.evidence.sub", { n: finding.sessions })}</p>
                {/if}
                <ul>
                  {#each finding.examples as example, i (i)}<li dir="auto">“{example}”</li>{/each}
                </ul>
              {/if}
              <details>
                <summary>{t("coach.told")}</summary>
                <pre dir="ltr">{promptFor(finding, terms.list)}</pre>
              </details>
            </div>
          {:else}
            <p class="makes" dir="auto">{makes(finding)}</p>
          {/if}
          <div class="row acts">
            <button
              class="btn fin"
              disabled={starting === finding.id || starting === ALL}
              onclick={() => create(finding)}>{t("coach.create")}</button
            >
            <button class="btn ghost" onclick={() => coach.snooze(finding.id)}
              >{t("coach.later")}</button
            >
            <span class="grow"></span>
            <button class="btn quiet sm" onclick={() => coach.dismiss(finding.id)}
              >{t("coach.never")}</button
            >
          </div>
        </article>
      {/each}
    </div>
  {/if}
</div>

<style>
  .report {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .report h3 {
    margin: 0;
  }
  .lines {
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 13.5px;
    line-height: 1.5;
  }
  .lines.stale {
    opacity: 0.55;
  }
  .lines h4 {
    margin: 10px 0 0;
    color: var(--cyan);
    font-size: 13px;
  }
  .lines h4:first-child {
    margin-block-start: 0;
  }
  .lines p {
    color: var(--fg);
  }
  .bullet {
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .bullet i {
    color: var(--fg2);
    font-style: normal;
  }
  .going {
    display: flex;
    flex-direction: column;
    gap: 7px;
    margin-block-end: 16px;
  }
  .going h3 {
    margin: 0;
  }
  .going .sub,
  .when {
    color: var(--fg2);
    font-size: 12px;
  }
  .goingrow {
    display: flex;
    align-items: center;
    gap: 8px;
    border-radius: 10px;
    padding: 8px 12px;
  }
  .goingrow .grow {
    display: grid;
    min-inline-size: 0;
  }
  .tools {
    flex-wrap: wrap;
    gap: 8px;
    margin-block-start: 10px;
  }
  .page {
    padding: 20px 22px 26px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    block-size: 100%;
    overflow: auto;
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
    gap: 12px;
    align-items: stretch;
  }
  article {
    display: flex;
    flex-direction: column;
    gap: 9px;
  }
  article.open {
    grid-column: 1 / -1;
  }
  .face {
    display: flex;
    flex-direction: column;
    gap: 9px;
    text-align: start;
    cursor: pointer;
  }
  .face:hover h3 {
    text-decoration: underline;
  }
  .more {
    font-size: 11px;
    color: var(--fg2);
  }
  .detail {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--bg);
  }
  .detail b {
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--c);
    margin-block-start: 4px;
  }
  blockquote {
    margin: 0;
    padding-inline-start: 10px;
    border-inline-start: 3px solid var(--c);
    font-size: 14px;
  }
  ul {
    margin: 0;
    padding-inline-start: 18px;
    color: var(--fg2);
    font-size: 13px;
  }
  summary {
    cursor: pointer;
    font-size: 13px;
    color: var(--fg2);
  }
  pre {
    white-space: pre-wrap;
    font: 12px/1.45 var(--mono);
    color: var(--fg2);
    max-block-size: 40vh;
    overflow: auto;
  }
  h3 {
    font-size: 16px;
    font-weight: 600;
    line-height: 1.3;
  }
  p {
    color: var(--fg2);
    font-size: 13.5px;
  }
  .makes {
    color: var(--fg);
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--bg);
  }
  .acts {
    margin-block-start: auto;
    padding-block-start: 4px;
  }
</style>
