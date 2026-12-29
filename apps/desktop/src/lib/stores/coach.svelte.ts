import { invoke } from "@tauri-apps/api/core";
import {
  analysisPrompt,
  habitsPrompt,
  optimizeAllPrompt,
  promptFor,
  titleOf,
  type Ledger,
  type Part,
} from "$lib/coach/prompts";
import { readReport } from "$lib/coach/tasks";
import type { Finding } from "$lib/coach/types";
import { i18n } from "$lib/i18n/index.svelte";
import * as terminal from "$lib/terminal/api";
import { field } from "./field.svelte";
import { nav } from "./nav.svelte";
import { terms } from "./terms.svelte";

const native = "__TAURI_INTERNALS__" in window;
/** "Not now" hides a suggestion for a week. */
const SNOOZE_MS = 7 * 24 * 60 * 60 * 1000;
const STORAGE_KEY = "ow.coach.snoozed";
const STARTED_KEY = "ow.coach.started";
const REPORT_KEY = "ow.coach.report";
/** The shared config repo, where a rule or a skill for every project is written. */
const SHARED_CONFIG_ID = /claude-infra/;

/** What a plain browser shows, so the screen can be looked at without the shell. */
const PREVIEW: Finding[] = [
  {
    id: "keep-what-works",
    kind: "rule",
    project: null,
    sessions: 136,
    examples: ["add a mute button, preserve existing functionality", "don't break the mixer"],
  },
  {
    id: "hardware-steps",
    kind: "skill",
    project: null,
    sessions: 22,
    examples: ["the card is in", "i flashed it, still no sound"],
  },
  {
    id: "claude-md:partgeist",
    kind: "claudeMd",
    project: "partgeist",
    sessions: 0,
    examples: [],
  },
];

function loadSnoozed(): Record<string, number> {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Record<string, number>;
  } catch {
    return {};
  }
}

/** A suggestion handed to a session: which terminal carries it out, and since when. */
export interface Started {
  term: string;
  at: number;
}

const isStarted = (value: unknown): value is Started =>
  !!value &&
  typeof (value as Partial<Started>).term === "string" &&
  typeof (value as Partial<Started>).at === "number";

/** The latest "Analyze with Claude" report: Claude's words, and when the run finished. */
export interface Report {
  text: string;
  at: number;
}

const isReport = (value: unknown): value is Report =>
  !!value &&
  typeof (value as Partial<Report>).text === "string" &&
  typeof (value as Partial<Report>).at === "number";

function loadReport(): Report | null {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(REPORT_KEY) ?? "null");
    return isReport(saved) ? saved : null;
  } catch {
    return null;
  }
}

function loadStarted(): Record<string, Started> {
  try {
    const saved: unknown = JSON.parse(localStorage.getItem(STARTED_KEY) ?? "{}");
    if (!saved || typeof saved !== "object") return {};
    return Object.fromEntries(
      Object.entries(saved).filter((entry): entry is [string, Started] => isStarted(entry[1])),
    );
  } catch {
    return {};
  }
}

function save(key: string, value: unknown): void {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Without storage the state lasts until the window closes.
  }
}

/** A session the Coach starts: which findings it carries out, and with what text. */
interface Job {
  findings: Finding[];
  prompt: string;
  /** Other apps the session may write in. */
  also?: string[];
}

/** The Coach: what on this Mac is worth setting up in Claude, and the button that does it. */
class CoachStore {
  findings = $state<Finding[]>([]);
  error = $state<string | null>(null);
  /** When each hidden suggestion may come back, by finding id. */
  private snoozed = $state<Record<string, number>>(loadSnoozed());
  /**
   * Suggestions handed to a session, by finding id. They stay listed as in progress until the
   * scan stops finding them, so a session closed before the fix landed is not lost.
   */
  private started = $state<Record<string, Started>>(loadStarted());
  /** The latest "Analyze with Claude" report, kept across restarts. */
  report = $state<Report | null>(loadReport());
  /** Whether an analysis is running; in the store so it survives a change of screen. */
  analyzing = $state(false);
  /** Why the latest analysis failed, shown on the Coach screen. */
  analysisError = $state<string | null>(null);
  /** The latest report read as task cards plus the text shown under "More details". */
  private read = $derived(
    this.report
      ? readReport(this.report.text, (id) => field.find(id) !== undefined)
      : { tasks: [], details: "" },
  );

  /** The report's text without its tasks, for "More details". */
  get details(): string {
    return this.read.details;
  }

  /** How many cards the latest report turned into. */
  get taskCount(): number {
    return this.read.tasks.length;
  }

  /** The scan's suggestions and the analysis's tasks, as one list of cards. */
  private get all(): Finding[] {
    return [...this.findings, ...this.read.tasks];
  }

  /** Scans again. Cheap: it reads the prompt history and looks for a file per project. */
  async load(): Promise<void> {
    try {
      this.findings = native ? await invoke<Finding[]>("coach_scan") : PREVIEW;
      this.error = null;
      this.finishLanded();
    } catch (e) {
      this.error = String(e);
    }
  }

  /** A started suggestion the scan no longer reports has landed: its marker is in place. */
  private finishLanded(): void {
    const ids = new Set(this.all.map((f) => f.id));
    const kept = Object.entries(this.started).filter(([id]) => ids.has(id));
    if (kept.length === Object.keys(this.started).length) return;
    this.started = Object.fromEntries(kept);
    save(STARTED_KEY, this.started);
  }

  /** Scans again and says how many suggestions are on offer, for the person who asked. */
  async rescan(): Promise<void> {
    await this.load();
    if (!this.error) field.say(i18n.t("coach.rescanned", { n: this.open.length }));
  }

  /** Every suggestion the scan reports and where it stands: what the analysis session starts from. */
  get ledger(): Ledger[] {
    const now = Date.now();
    return this.all.map((finding) => {
      const started = this.started[finding.id];
      const standing = field.isDismissed(finding.id)
        ? "never"
        : started
          ? terms.byId(started.term)
            ? "in progress"
            : "session closed before it landed"
          : (this.snoozed[finding.id] ?? 0) >= now
            ? "snoozed"
            : "offered";
      return { finding, standing };
    });
  }

  /**
   * "Analyze with Claude": a headless run that reads the rules and recent prompts, checks what
   * the Coach suggested against what landed, and reports what to improve next. It runs where the
   * habits do (the shared config), in the background: no terminal, no rail row. The report, or
   * why there is none, lands on the Coach screen.
   */
  async analyze(): Promise<void> {
    if (this.analyzing) return;
    const host = this.hostOf(null);
    if (!host) {
      this.analysisError = i18n.t("coach.analyze.noHost");
      return;
    }
    this.analyzing = true;
    this.analysisError = null;
    try {
      const apps = field.projects.map((p) => p.project.id);
      const reply = await terminal.ask(host, "coach", analysisPrompt(this.ledger, apps));
      this.report = { text: reply.text, at: Date.now() };
      save(REPORT_KEY, this.report);
      this.finishLanded();
    } catch (e) {
      this.analysisError = String(e);
    } finally {
      this.analyzing = false;
    }
  }

  /** The suggestions on offer right now. */
  get open(): Finding[] {
    const now = Date.now();
    return this.all.filter(
      (f) => (this.snoozed[f.id] ?? 0) < now && !this.started[f.id] && !field.isDismissed(f.id),
    );
  }

  /** Suggestions a session was started for and that have not landed yet. */
  get inProgress(): { finding: Finding; started: Started }[] {
    return this.all.flatMap((finding) => {
      const started = this.started[finding.id];
      return started && !field.isDismissed(finding.id) ? [{ finding, started }] : [];
    });
  }

  /** "Not now": the suggestion comes back in a week if it still applies. */
  snooze(id: string): void {
    this.snoozed = { ...this.snoozed, [id]: Date.now() + SNOOZE_MS };
    save(STORAGE_KEY, this.snoozed);
  }

  /** Puts a started suggestion back among the open ones. */
  forget(id: string): void {
    this.started = Object.fromEntries(Object.entries(this.started).filter(([key]) => key !== id));
    save(STARTED_KEY, this.started);
  }

  /** Brings the session carrying a started suggestion to the screen. */
  openSession(termId: string): void {
    this.show(termId);
  }

  /** "Never": the suggestion is not offered again, on this Mac, after any restart. */
  dismiss(id: string): Promise<void> {
    return field.dismiss(id);
  }

  /** Where a session about `project` runs: in it, or in the shared config when it spans every app. */
  private hostOf(project: string | null): string | null {
    if (project) return project;
    const withFolder = field.projects.filter((p) => p.project.localPath);
    const shared = withFolder.find((p) => SHARED_CONFIG_ID.test(p.project.id));
    return (shared ?? withFolder[0])?.project.id ?? null;
  }

  /**
   * Carries a suggestion out: a Claude session starts with the instruction and comes to the
   * screen. Returns false when it could not start (`terms.error` says why).
   */
  async create(finding: Finding): Promise<boolean> {
    const termId = await this.start([finding], promptFor(finding, terms.list));
    if (termId) this.show(termId);
    return termId !== null;
  }

  /**
   * "Optimize all": every open suggestion from one session that hands each to a subagent, so
   * one session opens instead of one per suggestion. Only a supervisor suggestion keeps a
   * session of its own: it watches the other sessions rather than doing work. Returns how
   * many sessions could not start.
   */
  async createAll(): Promise<number> {
    const open = this.open;
    const jobs: Job[] = open
      .filter((f) => f.kind === "supervisor")
      .map((f) => ({ findings: [f], prompt: promptFor(f, terms.list) }));
    const work = this.workJob(open.filter((f) => f.kind !== "supervisor"));
    if (work) jobs.unshift(work);
    const started: string[] = [];
    for (const job of jobs) {
      const termId = await this.start(job.findings, job.prompt, job.also);
      if (termId) started.push(termId);
    }
    const [first] = started;
    if (first) this.show(first);
    return jobs.length - started.length;
  }

  /**
   * The one session for every suggestion that does work. A lone suggestion, or habits alone,
   * keep their own plain prompt; anything more becomes a coordinating session that runs in the
   * shared config when some part belongs there, and may write in every app a part names.
   */
  private workJob(work: Finding[]): Job | null {
    const habits = work.filter((f) => !f.project && f.kind !== "task");
    const rest = work.filter((f) => !habits.includes(f));
    const [lone] = rest;
    if (!rest.length)
      return habits.length ? { findings: habits, prompt: habitsPrompt(habits) } : null;
    if (!habits.length && lone && rest.length === 1)
      return { findings: rest, prompt: promptFor(lone, terms.list) };
    const parts: Part[] = rest.map((f) => ({
      title: titleOf(f),
      folder: f.project ? (field.find(f.project)?.project.localPath ?? f.project) : null,
      prompt: promptFor(f, terms.list),
    }));
    if (habits.length)
      parts.unshift({ title: "Standing rules", folder: null, prompt: habitsPrompt(habits) });
    // Only apps with a folder: one without would stop the whole session from starting.
    const apps = [
      ...new Set(
        rest.flatMap((f) =>
          f.project && field.find(f.project)?.project.localPath ? [f.project] : [],
        ),
      ),
    ];
    const findings = [
      ...habits,
      ...rest.filter((f) => !f.project),
      ...rest.filter((f) => f.project),
    ];
    return { findings, prompt: optimizeAllPrompt(parts), also: apps };
  }

  /** Starts one session for findings that share a host, and tracks them as in progress. */
  private async start(
    findings: Finding[],
    prompt: string,
    also?: string[],
  ): Promise<string | null> {
    const [lead] = findings;
    const host = lead && this.hostOf(lead.project);
    if (!host) return null;
    const term = await terms.start(host, "claude", {
      prompt,
      also: also?.filter((id) => id !== host),
      coach: findings.map((f) => ({ id: f.id, title: titleOf(f) })),
    });
    if (!term) return null;
    const at = Date.now();
    this.started = {
      ...this.started,
      ...Object.fromEntries(findings.map((f) => [f.id, { term: term.id, at }])),
    };
    save(STARTED_KEY, this.started);
    return term.id;
  }

  private show(termId: string): void {
    terms.focus(termId);
    nav.go("sessions");
  }
}

export const coach = new CoachStore();
