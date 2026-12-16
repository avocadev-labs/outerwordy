import { t } from "$lib/i18n/index.svelte";
import * as api from "$lib/terminal/api";
import { CONTEXT_WARN } from "$lib/terminal/constants";
import { activityOf, advice, needSound } from "$lib/terminal/describe";
import type { SoundName, Term } from "$lib/terminal/types";
import { coach } from "./coach.svelte";
import { field } from "./field.svelte";
import { terms } from "./terms.svelte";

export type AlertKind = "permission" | "question" | "ready" | "long" | "coach";

/** One line in the bell: a session that wants something, or the Coach. */
export interface Alert {
  id: string;
  kind: AlertKind;
  /** The session it is about; the Coach's alert has none. */
  term: Term | null;
}

/** The sounds in use, in the order Settings lists them. */
export const ALERT_SOUNDS: SoundName[] = ["permission", "question", "ready", "long"];
/** "Getting long" is information, not a call for attention, so it starts silent. */
const SOUND_DEFAULTS: Record<SoundName, boolean> = {
  permission: true,
  question: true,
  hands: true,
  ready: true,
  stuck: true,
  long: false,
  alina: true,
};
const STORAGE_KEY = "ow.sounds";
const VOLUME_KEY = "ow.soundVolume";

/** The saved alert volume, 0 to 100; full volume when nothing valid is saved. */
function loadVolume(): number {
  try {
    const saved = Number(localStorage.getItem(VOLUME_KEY) ?? "100");
    return Number.isFinite(saved) ? Math.min(100, Math.max(0, Math.round(saved))) : 100;
  } catch {
    return 100;
  }
}

function loadSounds(): Record<SoundName, boolean> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    return { ...SOUND_DEFAULTS, ...(saved as Partial<Record<SoundName, boolean>>) };
  } catch {
    return { ...SOUND_DEFAULTS };
  }
}

/** What the bell shows and when a sound plays. Everything is derived from the sessions. */
class AlertStore {
  /** Which alert sounds are switched on. Per Mac, like the sessions themselves. */
  sounds = $state<Record<SoundName, boolean>>(loadSounds());
  /** How loud every alert sound plays, 0 to 100. Per Mac. */
  volume = $state<number>(loadVolume());

  /** Starts listening to session changes. Safe to call again. */
  start(): void {
    terms.onChange = (before, after) => this.observe(before, after);
  }

  /** The bell's lines: sessions waiting on the person, finished turns, long sessions, the Coach. */
  get list(): Alert[] {
    const waiting = terms.needing.map((term) => ({
      id: `need:${term.id}`,
      kind: term.state?.need ? needSound(term.state.need) : ("question" as const),
      term,
    }));
    const ready = terms.readyList.map((term) => ({
      id: `ready:${term.id}`,
      kind: "ready" as const,
      term,
    }));
    const long = terms.list
      .filter((term) => advice(term, terms.tokens(term)) && !terms.needing.includes(term))
      .map((term) => ({ id: `long:${term.id}`, kind: "long" as const, term }));
    const tips: Alert[] = coach.open.length ? [{ id: "coach", kind: "coach", term: null }] : [];
    return [...waiting, ...ready, ...long, ...tips];
  }

  /** The number on the bell: only what is waiting for the person. */
  get count(): number {
    return terms.needing.length + terms.readyList.length;
  }

  toggle(name: SoundName): void {
    this.sounds = { ...this.sounds, [name]: !this.sounds[name] };
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(this.sounds));
    } catch {
      // Without storage the choice lasts until the window closes.
    }
  }

  setVolume(value: number): void {
    this.volume = Math.min(100, Math.max(0, Math.round(value)));
    try {
      localStorage.setItem(VOLUME_KEY, String(this.volume));
    } catch {
      // Without storage the choice lasts until the window closes.
    }
  }

  /** Plays a sound whatever its switch says: the Test button. */
  test(name: SoundName): void {
    void api.playSound(name, this.volume);
  }

  private ring(name: SoundName): void {
    if (this.sounds[name]) void api.playSound(name, this.volume);
  }

  /**
   * Compares two lists of sessions and rings for what is new: a session that started waiting, a
   * turn that ended, a memory that crossed into "worth compacting". The session being watched
   * stays quiet, since the person is already looking at it.
   */
  private observe(before: Term[], after: Term[]): void {
    for (const term of after) {
      const prev = before.find((b) => b.id === term.id);
      if (!prev || terms.watching(term.id)) continue;
      const was = activityOf(prev);
      const now = activityOf(term);
      if (now === "needs" && was !== "needs" && term.state?.need) {
        this.ring(needSound(term.state.need));
      } else if (now === "idle" && was === "running") {
        this.ring("ready");
        if (!document.hasFocus()) void api.notify(this.titleOf(term), t("alert.ready"));
      }
      const tokens = terms.tokens(term);
      if (tokens >= CONTEXT_WARN && terms.tokens(prev) < CONTEXT_WARN) {
        this.ring("long");
      }
    }
  }

  private titleOf(term: Term): string {
    return field.find(term.project)?.project.title ?? term.project;
  }
}

export const alerts = new AlertStore();
