<script lang="ts">
  import type { Note, NoteKind, ProjectView } from "$lib/types";
  import { NOTE_KINDS } from "$lib/constants";
  import { field } from "$lib/stores/field.svelte";
  import { nav } from "$lib/stores/nav.svelte";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import NoteLine from "../shared/NoteLine.svelte";

  interface Props {
    view: ProjectView;
  }
  let { view }: Props = $props();

  let kind = $state<NoteKind>("idea");
  let text = $state("");

  async function save() {
    const body = text.trim();
    if (!body) return;
    if (await field.addNote(view.project.id, kind, body)) {
      text = "";
      field.say(t("note.saved"));
    }
  }
  async function promote(note: Note) {
    await field.promoteNote(view.project.id, note);
    nav.openSheet(view.project.id, "moves");
  }
</script>

<form class="card tint" style="--c:var(--pink)" onsubmit={(e) => (e.preventDefault(), save())}>
  <div class="pixel lab">{t("note.save")}</div>
  <div class="row">
    <div class="seg" role="group" aria-label={t("note.label")}>
      {#each NOTE_KINDS as k (k)}
        <button
          type="button"
          class:on={kind === k}
          aria-pressed={kind === k}
          onclick={() => (kind = k)}>{t(`note.kind.${k}` as Key)}</button
        >
      {/each}
    </div>
    <input
      class="grow"
      type="text"
      dir="auto"
      placeholder={t(`note.ph.${kind}` as Key)}
      aria-label={t("note.label")}
      bind:value={text}
    />
    <button class="btn pinkb sm" type="submit">{t("save")}</button>
  </div>
</form>

<div class="card">
  {#each view.notes as note (note.id)}
    <NoteLine {note} meta>
      {#snippet actions()}
        {#if note.kind === "idea"}
          <button class="btn t sm" style="--c:var(--cyan)" onclick={() => promote(note)}
            >{t("note.promote")}</button
          >
        {/if}
      {/snippet}
    </NoteLine>
  {:else}
    <p class="mono">{t("notebook.empty")}</p>
  {/each}
</div>
