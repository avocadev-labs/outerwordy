<script lang="ts">
  import type { ProjectView } from "$lib/types";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { nav } from "$lib/stores/nav.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import type { AskMode, AskReply } from "$lib/terminal/types";

  interface Props {
    view: ProjectView;
    question: string;
    mode: AskMode;
    reply: AskReply;
    /** Called when the card is finished with: applied, saved, continued or dismissed. */
    onclose: () => void;
  }
  let { view, question, mode, reply, onclose }: Props = $props();
  const id = $derived(view.project.id);
  // The record's own bookkeeping fields are noise in a proposal about moves. An assessment is
  // about the record too (description, next step), so there everything it would change shows.
  const changes = $derived(
    (reply.preview?.changes ?? []).filter(
      (c) => mode === "assess" || c.field === "move" || c.field === "note",
    ),
  );
  const TITLE: Record<AskMode, Key> = {
    moves: "ask.suggests",
    ask: "ask.answers",
    assess: "ask.assessed",
    coach: "coach.analyze.title",
  };
  /** The label of one proposed change: a new move, a changed move, a note, or a record field. */
  function kindOf(change: { field: string; before?: string | null }): string {
    if (change.field === "note") return t("ask.change.note");
    if (change.field === "move") return t(change.before ? "ask.change.move" : "ask.change.new");
    return change.field;
  }

  /** Writes Claude's proposal through the same path as a paste. */
  async function apply() {
    if (reply.envelope && (await field.applyText(reply.envelope))) {
      field.say(t("ask.applied"));
      onclose();
    }
  }

  /** Keeps the answer as a doc in the project's notebook, titled with the question. */
  async function save() {
    if (await field.patch(id, { notes: [{ kind: "doc", title: question, body: reply.text }] })) {
      field.say(t("ask.saved"));
      onclose();
    }
  }

  /** Carries the same conversation on in a terminal on the project's Session tab. */
  async function continueInSession() {
    const options = reply.sessionId ? { resume: reply.sessionId } : { prompt: question };
    if (await terms.open(id, "claude", options)) {
      nav.openProject(id, "session");
      onclose();
    } else if (terms.error) field.say(terms.error);
  }
</script>

<div class="card stack tight">
  <div class="pixel lab flat">{t(TITLE[mode])}</div>
  <div class="mono" dir="auto">{question}</div>
  {#each changes as change, i (i)}
    <div class="note">
      <span class="pill" style="--c:var(--{change.before ? 'cyan' : 'green'})"
        >{kindOf(change)}</span
      >
      <span class="tt" dir="auto">{change.after ?? ""}</span>
    </div>
  {/each}
  {#if reply.text}<p dir="auto">{reply.text}</p>{/if}
  {#if reply.previewError}
    <p class="mono" dir="auto">{t("ask.noPreview", { e: reply.previewError })}</p>
  {:else if mode !== "ask" && !changes.length}
    <p class="mono">{t("ask.empty")}</p>
  {/if}
  <div class="row">
    {#if changes.length}
      <button class="btn fin sm" onclick={apply}>{t("ask.apply")}</button>
    {:else if mode === "ask"}
      <button class="btn pinkb sm" onclick={save}>{t("ask.save")}</button>
    {/if}
    <button class="btn t sm" style="--c:var(--violet)" onclick={continueInSession}
      >{t("ask.continue")}</button
    >
    <button class="btn quiet sm" onclick={onclose}
      >{t(changes.length ? "ask.discard" : "ask.dismiss")}</button
    >
  </div>
</div>
