// Hand-mirrored from crates/core. Keep in step when the Rust model changes.

export type Domain =
  "software" | "music" | "electronics" | "web" | "hardware" | "design" | "learning";
export const DOMAINS: Domain[] = [
  "software",
  "music",
  "electronics",
  "web",
  "hardware",
  "design",
  "learning",
];

export type Stage = "now" | "blocked" | "ideas" | "shelf";
export const STAGES: Stage[] = ["now", "blocked", "ideas", "shelf"];

export type Terminal = "terminal" | "iterm" | "ghostty";
export type Lang = "en" | "he";
export type Theme = "auto" | "dark" | "light";

export interface Cell {
  x: number;
  y: number;
  eye: boolean;
}

export interface Decision {
  date: string;
  text: string;
  by: string;
}

export interface Resource {
  label: string;
  url?: string;
  path?: string;
}

export interface Plan {
  done: number;
  total: number;
  openPrs: number;
  mergedPrs: number;
}

/**
 * Where an open pull request stands (`github::PrState`); only "approved" can be merged here, and
 * "conflicts" (a draft's too) gets Resolve conflicts.
 */
export type PrState =
  "approved" | "changesRequested" | "reviewRequested" | "conflicts" | "draft" | "open";

/** A repo whose pull requests could not be read, and why (`commands::prs::PrReadFailure`). */
export interface PrReadFailure {
  project: string;
  repo: string;
  why: string;
}

/** Every app's open pull requests and the repos that could not be read (`commands::prs::OpenPrs`). */
export interface OpenPrs {
  byProject: Record<string, OpenPr[]>;
  /** The name and colour of each app listed, since the field holds only the person's own. */
  apps: Record<string, PrApp>;
  failed: PrReadFailure[];
}

/** What a PR card shows of its app (`commands::prs::PrApp`). */
export interface PrApp {
  title: string;
  domain: Domain;
}

/** One open pull request of an app, drafts too (`github::OpenPr`). */
export interface OpenPr {
  number: number;
  title: string;
  author: string;
  url: string;
  createdAt: string;
  state: PrState;
  /** The branch it merges from. */
  branch: string;
}

/** A repo's newest release (`github::Release`). */
export interface Release {
  version: string;
  publishedAt: string;
  /** One plain sentence, when whoever landed the change wrote one. */
  whatsNew?: string;
}

/** One project on the Status layout, whoever owns it (`commands::status::ProjectStatus`). */
export interface ProjectStatus {
  id: string;
  title: string;
  owner: string;
  collaborators: string[];
  domain: Domain;
  /** `owner/name`, for the team's own repos only. */
  repo: string | null;
  shelved: boolean;
  waitingOn: string | null;
  next: string | null;
  /** The move the next step comes from, when it has one, and who is on it. */
  nextMove: { id: string; kind: MoveKind; by: string | null } | null;
  firstOpenMove: string | null;
  triedVersion: string | null;
  parkedPrs: number[];
  release: Release | null;
}

export interface RepoInfo {
  path: string;
  branch?: string;
  lastCommitAt?: string;
  lastCommit?: string;
  slug?: string;
  readme?: string;
  hasClaudeMd: boolean;
  hasPlan: boolean;
  planMd?: Plan;
  commits: number;
  dirty: boolean;
  suggestedDomain: Domain;
}

export interface Candidate {
  path: string;
  name: string;
  info: RepoInfo;
}

export interface GhUser {
  login: string;
  avatarUrl: string;
}

export interface Presence {
  login: string;
  at: string;
  project?: string;
  machine: string;
  /** The move this person has in progress, as text. */
  doing?: string;
}

export interface Project {
  id: string;
  title: string;
  oneLiner?: string;
  description?: string;
  domain: Domain;
  /** The person's own grouping on the Apps screen; free text. */
  category?: string;
  owner: string;
  collaborators: string[];
  next?: string;
  waitingOn?: string;
  waitingSince?: string;
  shelvedAt?: string;
  pinned: boolean;
  archived: boolean;
  /** The released version someone answered for on the Status layout, good or bad. */
  triedVersion?: string;
  /** Open pull requests parked for later. */
  parkedPrs?: number[];
  decisions: Decision[];
  repo?: string;
  localPath?: string;
  resources: Resource[];
  tags: string[];
  effort?: string;
  workedAt?: string;
  plan?: Plan;
  touched?: { at: string; by: string; via: string };
}

export type MoveState = "todo" | "doing" | "back" | "done";
export type Size = "S" | "M" | "L";
/** Who does the work: a Claude session, a person away from the terminal, or an answer to a waiting session. */
export type MoveKind = "claude" | "own" | "answer";

/** One small piece of work in a project. */
export interface Move {
  id: string;
  text: string;
  state: MoveState;
  size: Size;
  kind: MoveKind;
  order: number;
  /** Who is on it while it is doing or waiting to be come back to. */
  by?: string;
  createdAt: string;
  createdBy: string;
  updatedAt: string;
  startedAt?: string;
  doneAt?: string;
  doneBy?: string;
}

export type NoteKind = "idea" | "link" | "doc";

/** A notebook entry: an idea to come back to, a link, or a doc. */
export interface Note {
  id: string;
  kind: NoteKind;
  title: string;
  url?: string;
  body: string;
  by: string;
  at: string;
}

/** What a person's moves add up to. Derived by the core, never stored. */
export interface Standing {
  login: string;
  xp: number;
  level: number;
  intoLevel: number;
  streak: number;
  doneToday: number;
  /** Finished moves per day for the last seven days, today last. */
  week: number[];
}

export interface PersonDay {
  login: string;
  standing: Standing;
  onProject: string | null;
  doing: string | null;
}

export interface Today {
  date: string;
  me: PersonDay;
  others: PersonDay[];
}

export interface Session {
  id: string;
  cwd: string;
  title?: string;
  lastAt: string;
  running: boolean;
}

export interface ProjectView {
  project: Project;
  stage: Stage;
  progress: number;
  cells: Cell[];
  sessions: Session[];
  live: boolean;
  lastSessionAt?: string;
  repo?: RepoInfo;
  plan?: Plan;
  planSource?: "github" | "plan.md" | "moves" | "record";
  liveOthers: string[];
  /** In list order, without removed ones. */
  moves: Move[];
  /** Newest first, without removed ones. */
  notes: Note[];
  /** The move in hand, else the first open one, else the record's `next`. */
  next?: string;
}

export interface Config {
  dataDir: string;
  user: string;
  lang: Lang;
  terminal: Terminal;
  theme: Theme;
  textScale: number;
  contrast: number;
  scanRoots: string[];
  excludedPaths: string[];
  updateRepo: string;
  /**
   * What the person said no to for good: a Coach finding's id, `assess:<project>` for an
   * analysis, `session:<id>` for a deleted session.
   */
  dismissed: string[];
}

/** A newer release on GitHub than the running build. */
/** A newer Claude Code than the installed one (`ow_core::claude_update::ClaudeUpdate`). */
export interface ClaudeUpdate {
  current: string;
  latest: string;
}

export interface Update {
  tag: string;
  version: string;
  notes: string;
  url: string;
}

export interface Field {
  projects: ProjectView[];
  warnings: string[];
  config: Config;
  hasRemote: boolean;
  me?: GhUser;
  people: GhUser[];
  candidates: Candidate[];
  presence: Presence[];
  today: Today;
}

export interface Change {
  field: string;
  before?: string;
  after?: string;
}

export interface Preview {
  id: string;
  creates: boolean;
  changes: Change[];
  project: Project;
}

/** One envelope out of pasted text, with its preview. */
export interface PastePart {
  /** Applied unchanged when the person accepts. */
  envelope: string;
  preview: Preview;
}

export interface SyncReport {
  pulled: boolean;
  committed?: string;
  pushed: boolean;
  /** The pull brought in someone else's changes. */
  changed: boolean;
  warnings: string[];
}

export interface ApplyResult {
  view: ProjectView;
  sync: SyncReport;
}

export type ReviewKind = "stale-block" | "no-next" | "slipped";

export interface ReviewItem {
  id: string;
  kind: ReviewKind;
  days: number;
}

/** Fields a patch may carry; `null` clears one. `stage` is a hint the core translates into facts. */
export type Patch = { [K in keyof Omit<Project, "id">]?: Project[K] | null } & {
  stage?: Stage;
  moves?: MovePatch[];
  notes?: NotePatch[];
};

/** One item of `project.moves`: with a known `id` it changes that move, without one it adds a move. */
export interface MovePatch {
  id?: string;
  text?: string;
  state?: MoveState;
  size?: Size;
  kind?: MoveKind;
  by?: string | null;
  dropped?: boolean;
  /** Place the move just before this move id. */
  before?: string;
}

/** One item of `project.notes`. */
export interface NotePatch {
  id?: string;
  kind?: NoteKind;
  title?: string;
  url?: string | null;
  body?: string;
  dropped?: boolean;
}
export type Op = "upsert" | "archive" | "replace";
