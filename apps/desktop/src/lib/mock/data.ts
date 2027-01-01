// The sample field browser mode serves. Everything here is an example; nothing persists.

import type {
  Candidate,
  Config,
  GhUser,
  Move,
  MoveKind,
  MoveState,
  Note,
  NoteKind,
  OpenPr,
  Plan,
  Project,
  Release,
  Size,
} from "../types";

const DAY_MS = 86_400_000;
export const ME = "Alina-sul";
export const OTHER = "dorefraim-dev";

/** An ISO timestamp `daysAgo` days back from now. */
export const iso = (daysAgo: number) => new Date(Date.now() - daysAgo * DAY_MS).toISOString();
/** The local calendar day of a moment, `YYYY-MM-DD`, as the core's `local_day` gives it. */
export function localDay(at: Date = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
}
/** Whole days between an ISO timestamp and now. */
export const daysSince = (at: string) => Math.floor((Date.now() - new Date(at).getTime()) / DAY_MS);

export const config: Config = {
  dataDir: "~/outerwordy-data",
  user: ME,
  lang: "he",
  terminal: "terminal",
  theme: "auto",
  textScale: 1,
  contrast: 60,
  scanRoots: ["~/private-projects"],
  excludedPaths: [],
  updateRepo: "Alina-sul/outerwordy",
  dismissed: [],
};

export const people: GhUser[] = [
  { login: ME, avatarUrl: "" },
  { login: OTHER, avatarUrl: "" },
];

/** A project record with the defaults the core fills in. */
export function project(p: Partial<Project> & Pick<Project, "id" | "title" | "domain">): Project {
  return {
    owner: ME,
    collaborators: [],
    pinned: false,
    archived: false,
    decisions: [],
    resources: [],
    tags: [],
    ...p,
  };
}

/** The one sample project that is only the other person's: on the Status layout, not the field. */
export const NOT_MINE = "instant-wave-trim";

export const projects: Project[] = [
  project({
    id: "outerwordy",
    title: "Outerwordy",
    domain: "software",
    collaborators: [OTHER],
    oneLiner: "The map screen for everything we build",
    description:
      "A Mac app and CLI that holds every project we work on with ChatGPT and Claude. The data is a git repo; the app reads Claude sessions and local repos to know what is moving.",
    workedAt: iso(0),
    localPath: "~/private-projects/outerwordy",
    repo: "Alina-sul/outerwordy",
    resources: [
      { label: "Design page", url: "https://claude.ai/artifact/4XLkTUANgk7zV2dqvE5G7X" },
      { label: "Data repo", path: "~/outerwordy-data" },
    ],
    decisions: [{ date: "2026-11-17", text: "Four stages, two derived", by: "claude" }],
  }),
  project({
    id: "partgeist",
    title: "Partgeist",
    domain: "software",
    collaborators: [OTHER],
    oneLiner: "Claude-powered catalogue of the parts bin",
    workedAt: iso(1),
    localPath: "~/private-projects/partgeist",
    repo: "Alina-sul/partgeist",
  }),
  project({
    id: "dorcula",
    title: "Dorcula",
    domain: "music",
    owner: OTHER,
    collaborators: [ME],
    oneLiner: "LXR drum synth engine for the Deluge",
    workedAt: iso(3),
  }),
  project({
    id: "cv-expander",
    title: "CV expander",
    domain: "electronics",
    owner: OTHER,
    oneLiner: "8-channel CV/gate expander",
    next: "Order the DAC and op-amps",
    waitingOn: "parts order",
    waitingSince: iso(5),
  }),
  project({
    id: "synth-lab",
    title: "SYNTH LAB",
    domain: "music",
    oneLiner: "LCXL3 remote script for Live 12",
    waitingOn: "a free evening with the hardware",
    waitingSince: iso(23),
  }),
  project({
    id: "erel-image-perf",
    title: "Erel image perf",
    domain: "web",
    collaborators: [OTHER],
    oneLiner: "Faster images on the Erel Antiques site",
    workedAt: iso(19),
  }),
  project({
    id: "cymatik",
    title: "cymatik",
    domain: "software",
    oneLiner: "Native Rust synth and visualizer",
    workedAt: iso(9),
  }),
  project({
    id: "eurorack-case",
    title: "Eurorack case",
    domain: "electronics",
    oneLiner: "Powered 104hp case, wood sides",
  }),
  project({
    id: "deluge-skins",
    title: "Deluge skins",
    domain: "design",
    oneLiner: "Pixel-art OLED themes for the Deluge",
  }),
  project({
    id: "kicad-deep-dive",
    title: "KiCad deep dive",
    domain: "learning",
    oneLiner: "Four-layer boards and impedance control",
  }),
  project({
    id: "cable-tray",
    title: "Cable tray",
    domain: "hardware",
    oneLiner: "Under-desk tray, 3D printed clips",
  }),
  project({
    id: "kitsmith",
    title: "kitsmith",
    domain: "music",
    oneLiner: "Smart dashboard for the Analog Rytm",
    shelvedAt: "2026-09-13",
  }),
  project({
    id: "shift-cipher",
    title: "Shift cipher tool",
    domain: "learning",
    shelvedAt: "2025-10-28",
  }),
  project({
    id: NOT_MINE,
    title: "InstantWaveTrim",
    domain: "music",
    owner: OTHER,
    repo: "avocadev-labs/instant-wave-trim",
    next: "Listen to the trimmed kicks on the Rytm.",
  }),
];

export const plans: Record<string, Plan> = {
  outerwordy: { done: 6, total: 12, openPrs: 0, mergedPrs: 0 },
  partgeist: { done: 7, total: 12, openPrs: 2, mergedPrs: 18 },
  dorcula: { done: 10, total: 12, openPrs: 1, mergedPrs: 2 },
  "cv-expander": { done: 2, total: 10, openPrs: 0, mergedPrs: 0 },
  "synth-lab": { done: 6, total: 12, openPrs: 0, mergedPrs: 0 },
  "erel-image-perf": { done: 3, total: 10, openPrs: 0, mergedPrs: 4 },
  cymatik: { done: 3, total: 10, openPrs: 0, mergedPrs: 0 },
};

const hoursAgo = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();

export const releases: Record<string, Release> = {
  outerwordy: { version: "0.11.6", publishedAt: iso(1), whatsNew: "See what to try next." },
  cymatik: { version: "0.3.0", publishedAt: iso(4) },
  [NOT_MINE]: {
    version: "1.2.0",
    publishedAt: iso(6),
    whatsNew: "Export straight to the Analog Rytm.",
  },
};

export const openPrs: Record<string, OpenPr[]> = {
  [NOT_MINE]: [
    {
      number: 4,
      title: "feat(export): Analog Rytm export",
      author: OTHER,
      url: "https://github.com/avocadev-labs/instant-wave-trim/pull/4",
      createdAt: iso(20),
      state: "open",
      branch: "rytm-export",
    },
    {
      number: 5,
      title: "fix: silence at the end is trimmed",
      author: OTHER,
      url: "https://github.com/avocadev-labs/instant-wave-trim/pull/5",
      createdAt: iso(12),
      state: "conflicts",
      branch: "trim-tail",
    },
  ],
  partgeist: [
    {
      number: 27,
      title: "Rail: PRs waiting for merge",
      author: "alina",
      url: "https://github.com",
      createdAt: hoursAgo(2),
      state: "reviewRequested",
      branch: "rail-prs",
    },
    {
      number: 26,
      title: "Title follows the conversation on screen",
      author: "dor",
      url: "https://github.com",
      createdAt: hoursAgo(26),
      state: "approved",
      branch: "live-title",
    },
    {
      number: 25,
      title: "Sigil colours per domain",
      author: "dor",
      url: "https://github.com",
      createdAt: hoursAgo(50),
      state: "conflicts",
      branch: "sigil-colours",
    },
  ],
  dorcula: [
    {
      number: 8,
      title: "CLAUDE.md with commands table",
      author: "dor",
      url: "https://github.com",
      createdAt: hoursAgo(120),
      state: "changesRequested",
      branch: "claude-md",
    },
    {
      number: 9,
      title: "Drum synth presets",
      author: "dor",
      url: "https://github.com",
      createdAt: hoursAgo(30),
      state: "draft",
      branch: "drum-presets",
    },
  ],
};

interface MoveSeed {
  state?: MoveState;
  by?: string;
  /** Days ago it was finished, for a done move. */
  doneAgo?: number;
}

function move(id: string, text: string, size: Size, kind: MoveKind, seed: MoveSeed = {}): Move {
  const done = seed.doneAgo !== undefined;
  return {
    id,
    text,
    size,
    kind,
    state: done ? "done" : (seed.state ?? "todo"),
    order: 0,
    by: done ? undefined : seed.by,
    createdAt: iso(14),
    createdBy: seed.by ?? ME,
    updatedAt: iso(seed.doneAgo ?? 1),
    doneAt: done ? iso(seed.doneAgo ?? 0) : undefined,
    doneBy: done ? (seed.by ?? ME) : undefined,
  };
}

const ordered = (list: Move[]): Move[] => list.map((m, i) => ({ ...m, order: i + 1 }));

/** Moves per project id, in list order. */
export const moves: Record<string, Move[]> = {
  partgeist: ordered([
    move("m5", "Answer Claude: approve the used_for plan", "S", "answer"),
    move("m6", "Sketch import for bulk parts", "M", "claude"),
    move("d1", "Photo pipeline for bulk parts", "M", "claude", { state: "doing", by: OTHER }),
  ]),
  dorcula: ordered([
    move("m13", "Watch the drag-soldering video before the mod", "S", "own"),
    move("m7", "Flash the .bin on the Deluge and play it", "S", "own"),
    move("m8", "Merge PR #1 after the flash test", "S", "claude"),
    move("d3", "Record demo patterns", "M", "own", { by: OTHER, doneAgo: 0 }),
  ]),
  outerwordy: ordered([
    move("m1", "Embed the terminal: pty host and xterm pane", "L", "claude"),
    move("m2", "Sync session state from Claude hooks", "M", "claude"),
    move("m3", "Context pill and Compact button", "S", "claude"),
    move("d4", "Install the app and run ow init", "S", "own", { state: "back", by: OTHER }),
    move("o1", "Split the model into a folder", "M", "claude", { doneAgo: 1 }),
    move("o2", "Envelope ops for moves and notes", "M", "claude", { doneAgo: 1 }),
    move("o3", "Derive next from the first open move", "S", "claude", { doneAgo: 2 }),
    move("o4", "Debounce commit and push", "S", "claude", { doneAgo: 3 }),
    move("o5", "Ranked suggestions for today", "L", "claude", { doneAgo: 5 }),
    move("d5", "Review the sync conflict rule", "M", "own", { by: OTHER, doneAgo: 1 }),
    move("d6", "Try the CLI on a second Mac", "L", "own", { by: OTHER, doneAgo: 2 }),
  ]),
  "erel-image-perf": ordered([move("d2", "Decide the image variants", "S", "own")]),
  cymatik: ordered([move("m11", "Re-read the plan and pick the next step", "S", "claude")]),
  "synth-lab": ordered([move("m12", "Run the remote script inside Live 12", "M", "own")]),
};

function note(
  id: string,
  kind: NoteKind,
  title: string,
  by: string,
  daysAgo: number,
  url?: string,
): Note {
  return { id, kind, title, url, body: "", by, at: iso(daysAgo) };
}

/** Notebook entries per project id, newest first. */
export const notes: Record<string, Note[]> = {
  partgeist: [
    note("n1", "idea", "Scan a parts bag with the phone camera", OTHER, 3),
    note("n2", "link", "Octopart API reference", ME, 7, "https://octopart.com/api/v4/reference"),
  ],
  dorcula: [
    note("n3", "link", "YouTube · drag soldering for fine pitch", ME, 2, "https://youtube.com"),
    note("n4", "doc", "Flash checklist", ME, 2),
    note("n5", "idea", "Per-voice swing amount", ME, 5),
  ],
  outerwordy: [
    note("n6", "idea", "Weekly recap creature for the two of us", ME, 1),
    note("n7", "doc", "Hook events to session states", ME, 1),
    note("n8", "idea", "Voice capture for ideas", ME, 4),
  ],
  cymatik: [
    note("n9", "idea", "Chladni plate mode for the visualiser", ME, 14),
    note("n10", "idea", "MPE input", ME, 21),
  ],
};

export const candidates: Candidate[] = [
  {
    path: "~/private-projects/agent-deck",
    name: "agent-deck",
    info: {
      path: "~/private-projects/agent-deck",
      branch: "main",
      lastCommitAt: iso(12),
      lastCommit: "Dark theme",
      slug: "Alina-sul/agent-deck",
      readme: "Desktop app for launching Claude agents and watching them work.",
      hasClaudeMd: true,
      hasPlan: true,
      commits: 43,
      dirty: false,
      suggestedDomain: "software",
    },
  },
  {
    path: "~/private-projects/music-production/petkeeper",
    name: "petkeeper",
    info: {
      path: "~/private-projects/music-production/petkeeper",
      branch: "main",
      lastCommitAt: iso(40),
      lastCommit: "Initial import",
      readme: "Desktop librarian for hardware synth presets and samples.",
      hasClaudeMd: false,
      hasPlan: false,
      commits: 8,
      dirty: true,
      suggestedDomain: "music",
    },
  },
];
