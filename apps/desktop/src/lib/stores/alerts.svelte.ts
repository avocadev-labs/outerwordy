import { t } from "$lib/i18n/index.svelte";
import * as api from "$lib/terminal/api";
import { CONTEXT_WARN } from "$lib/terminal/constants";
import { activityOf, advice, needSound } from "$lib/terminal/describe";
import { SOUND_VOICES, type SoundName, type SoundVoice, type Term } from "$lib/terminal/types";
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
  ready: true,
  long: false,
};
const STORAGE_KEY = "ow.sounds";
const VOLUME_KEY = "ow.soundVolume";
const VOICES_KEY = "ow.soundVoices";
const MUTED_KEY = "ow.soundMuted";
/** Every alert starts in the FM bell, the only voice before the picker existed. */
const VOICE_DEFAULTS: Record<SoundName, SoundVoice> = {
  permission: "fm",
  question: "fm",
  ready: "fm",
  long: "fm",
};

/** The saved voice per alert; anything missing or no longer offered falls back to the default. */
function loadVoices(): Record<SoundName, SoundVoice> {
  const voices = { ...VOICE_DEFAULTS };
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(VOICES_KEY) ?? "{}");
    if (saved && typeof saved === "object") {
      for (const name of ALERT_SOUNDS) {
        const voice: unknown = (saved as Record<string, unknown>)[name];
        if (SOUND_VOICES.some((v) => v === voice)) voices[name] = voice as SoundVoice;
      }
    }
  } catch {
    // Unreadable storage: the defaults.
  }
  return voices;
}

/** Saves one setting; without storage the choice lasts until the window closes. */
function remember(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Nothing to do: the choice stays in memory.
  }
}

/** The saved alert volume, 0 to 100; full volume when nothing valid is saved. */
function loadVolume(): number {
  try {
    const saved = Number(localStorage.getItem(VOLUME_KEY) ?? "100");
    return Number.isFinite(saved) ? Math.min(100, Math.max(0, Math.round(saved))) : 100;
  } catch {
    return 100;
  }
}

function readMuted(): boolean {
  try {
    return localStorage.getItem(MUTED_KEY) === "true";
  } catch {
    return false;
  }
}

function loadSounds(): Record<SoundName, boolean> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}");
    const sounds = { ...SOUND_DEFAULTS };
    if (saved && typeof saved === "object") {
      for (const name of ALERT_SOUNDS) {
        const on: unknown = (saved as Record<string, unknown>)[name];
        if (typeof on === "boolean") sounds[name] = on;
      }
    }
    return sounds;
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
  /** The voice each alert plays in. Per Mac. */
  voices = $state<Record<SoundName, SoundVoice>>(loadVoices());
  /** Silences every alert sound; the bell and banners carry on. Per Mac. */
  muted = $state<boolean>(readMuted());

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
      // A pane only visiting another's conversation gets no entry of its own for it.
      .filter((term) => !terms.wandered(term) && !terms.needing.includes(term))
      .filter((term) => advice(term, terms.tokens(term)))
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
    remember(STORAGE_KEY, JSON.stringify(this.sounds));
  }

  setVolume(value: number): void {
    this.volume = Math.min(100, Math.max(0, Math.round(value)));
    remember(VOLUME_KEY, String(this.volume));
  }

  /** Picks the voice one alert plays in, or every alert's when `name` is left out. */
  setVoice(voice: SoundVoice, name?: SoundName): void {
    const names = name ? [name] : ALERT_SOUNDS;
    this.voices = { ...this.voices, ...Object.fromEntries(names.map((n) => [n, voice])) };
    remember(VOICES_KEY, JSON.stringify(this.voices));
  }

  toggleMute(): void {
    this.muted = !this.muted;
    remember(MUTED_KEY, String(this.muted));
  }

  /** Plays a sound whatever its switch or mute says: the Test button. */
  test(name: SoundName): void {
    void api.playSound(name, this.voices[name], this.volume);
  }

  private ring(name: SoundName): void {
    if (this.sounds[name] && !this.muted) void api.playSound(name, this.voices[name], this.volume);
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
