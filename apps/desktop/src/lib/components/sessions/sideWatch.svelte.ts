import { onMount } from "svelte";
import { t } from "$lib/i18n/index.svelte";
import { nav } from "$lib/stores/nav.svelte";
import { terms } from "$lib/stores/terms.svelte";
import * as api from "$lib/terminal/api";
import type { Term, Unsaved } from "$lib/terminal/types";
import { nextStep, parseNotes, type NextStep } from "./sessionSide";

/** Claude rewrites the notes as it works; git changes under it too. Read both this often. */
const REFRESH_MS = 5000;

/** The words on a next-step button. */
export const stepLabel = (step: NextStep): string =>
  "text" in step.label ? step.label.text : t(step.label.key, { n: step.label.n ?? 0 });

/** Why that step is the next one. */
export const stepWhy = (step: NextStep): string =>
  "text" in step.why ? step.why.text : t(step.why.key);

/**
 * Keeps one session's notes and unsaved work read, and derives its next step from them. Call
 * while a component starts; the component is keyed on the session's id.
 * `term` returns the selected session.
 * `onterminal` brings the terminal forward with the cursor in it.
 * Returns the parsed notes, the session's activity, the next step and `go`, which carries it out.
 */
export function watchSide(term: () => Term, onterminal: () => void) {
  let notesText = $state("");
  let unsaved = $state<Unsaved | null>(null);

  const notes = $derived(parseNotes(notesText));
  const activity = $derived(terms.activity(term()));
  const step = $derived(nextStep(term(), notes, unsaved));

  async function load() {
    const session = term();
    // An agent from Claude's list has no notes; its folder may still be a repo.
    const [text, git] = await Promise.all([
      session.kind === "claude" ? api.notesRead(session.id) : Promise.resolve(""),
      api.termUnsaved(session.id).catch(() => null),
    ]);
    notesText = text;
    unsaved = git;
  }

  onMount(() => {
    const timer = setInterval(() => void load(), REFRESH_MS);
    return () => clearInterval(timer);
  });
  // A turn that ends is when the notes and the repo have most likely changed.
  $effect(() => {
    void activity;
    void load();
  });

  return {
    get notes() {
      return notes;
    },
    get activity() {
      return activity;
    },
    get step() {
      return step;
    },
    /** Whether the step's button has to wait: it would type into a session that is working. */
    get busy() {
      return activity === "running" && step.action.kind === "say";
    },
    go() {
      if (step.action.kind === "moves") return nav.go("today");
      if (step.action.kind === "say") void terms.say(term().id, step.action.prompt);
      onterminal();
    },
  };
}
