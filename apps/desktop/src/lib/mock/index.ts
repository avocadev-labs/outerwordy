// Browser mode: when the page runs outside Tauri (plain `pnpm dev`), the API serves a sample
// field so the whole flow can be clicked through and screenshotted without the native shell.

import { NEW_MOVE_KIND, NEW_MOVE_SIZE } from "../constants";
import { sigilPreview } from "../species";
import type {
  ApplyResult,
  ClaudeUpdate,
  Config,
  Field,
  Move,
  PastePart,
  MovePatch,
  NotePatch,
  OpenPrs,
  Patch,
  PersonDay,
  Plan,
  Preview,
  Project,
  ProjectStatus,
  ProjectView,
  ReviewItem,
  SyncReport,
  Today,
  Update,
} from "../types";
import * as data from "./data";
import { standing } from "./derive";

const { ME, OTHER, iso, localDay } = data;
const STAGE_WINDOW_DAYS = 7;
const ok: SyncReport = { pulled: false, pushed: false, changed: false, warnings: [] };
let candidates = data.candidates;
let nextId = 1;

function stageOf(p: Project): ProjectView["stage"] {
  if (p.shelvedAt) return "shelf";
  if (p.waitingOn) return "blocked";
  if (p.pinned || (p.workedAt && data.daysSince(p.workedAt) < STAGE_WINDOW_DAYS)) return "now";
  return "ideas";
}

function view(p: Project): ProjectView {
  const plan = data.plans[p.id];
  const moves = [...(data.moves[p.id] ?? [])].sort((a, b) => a.order - b.order);
  const open = moves.filter((m) => m.state !== "done" && (!m.by || m.by === ME));
  const live = p.id === "outerwordy";
  return {
    project: p,
    stage: stageOf(p),
    progress: p.shelvedAt ? 1 : plan && plan.total ? plan.done / plan.total : 0,
    cells: sigilPreview(p.domain, p.id),
    live,
    lastSessionAt: p.workedAt,
    sessions: p.localPath
      ? [
          {
            id: "a81f2c9d-0000-4000-8000-00000000002c",
            cwd: p.localPath,
            title: "Implementing the next step",
            lastAt: p.workedAt ?? iso(2),
            running: live,
          },
        ]
      : [],
    repo: p.localPath
      ? {
          path: p.localPath,
          branch: "main",
          lastCommitAt: p.workedAt,
          lastCommit: "Merge pull request #18 from feat/sidebar-resize",
          slug: p.repo,
          readme: p.oneLiner,
          hasClaudeMd: true,
          hasPlan: true,
          commits: 40,
          dirty: false,
          suggestedDomain: p.domain,
        }
      : undefined,
    plan,
    planSource: plan ? "github" : undefined,
    liveOthers: p.id === "partgeist" ? [OTHER] : [],
    moves,
    notes: data.notes[p.id] ?? [],
    next: (open.find((m) => m.state === "doing") ?? open[0])?.text ?? p.next,
  };
}

const views = () => data.projects.filter((p) => !p.archived && p.id !== data.NOT_MINE).map(view);
const allMoves = () => Object.values(data.moves).flat();

function person(login: string): PersonDay {
  const here = login === OTHER ? data.moves.partgeist?.find((m) => m.id === "d1") : undefined;
  return {
    login,
    standing: standing(allMoves(), login),
    onProject: here ? "partgeist" : null,
    doing: here?.text ?? null,
  };
}

const today = (): Today => ({
  date: localDay(),
  me: person(ME),
  others: [person(OTHER)],
});

export const loadField = async (): Promise<Field> => ({
  projects: views(),
  warnings: [],
  config: data.config,
  hasRemote: true,
  me: data.people[0],
  people: data.people,
  candidates,
  presence: [
    {
      login: OTHER,
      at: iso(0),
      project: "partgeist",
      machine: "dor-mbp",
      doing: person(OTHER).doing ?? undefined,
    },
  ],
  today: today(),
});
export const loadReview = async (): Promise<ReviewItem[]> => [
  { id: "synth-lab", kind: "stale-block", days: 23 },
];
export const saveConfig = async (c: Partial<Config>): Promise<Config> =>
  Object.assign(data.config, c);
export const syncNow = async (): Promise<SyncReport> => ok;
export const continueInTerminal = async (): Promise<void> => {};
export const refreshGithub = async (): Promise<Record<string, Plan>> => data.plans;
export const openPrs = async (): Promise<OpenPrs> => ({
  byProject: data.openPrs,
  apps: {
    partgeist: { title: "Partgeist", domain: "software" },
    [data.NOT_MINE]: { title: "InstantWaveTrim", domain: "music" },
    dorcula: { title: "Dorcula", domain: "music" },
  },
  failed: [{ project: "cymatik", repo: "avocadev-labs/cymatik", why: "HTTP 502: Bad Gateway" }],
});
/** Every sample project, the one the field leaves out too. */
export const readStatus = async (): Promise<ProjectStatus[]> =>
  data.projects
    .filter((p) => !p.archived)
    .map((p) => {
      const open = (data.moves[p.id] ?? [])
        .filter((m) => m.state !== "done")
        .sort((a, b) => a.order - b.order);
      const next = open.find((m) => m.state === "doing") ?? open[0];
      return {
        id: p.id,
        title: p.title,
        owner: p.owner,
        collaborators: p.collaborators,
        domain: p.domain,
        repo: p.repo ?? null,
        shelved: !!p.shelvedAt,
        waitingOn: p.waitingOn ?? null,
        next: next?.text ?? p.next ?? null,
        nextMove: next ? { id: next.id, kind: next.kind, by: next.by ?? null } : null,
        firstOpenMove: open[0]?.id ?? null,
        triedVersion: p.triedVersion ?? null,
        parkedPrs: p.parkedPrs ?? [],
        release: data.releases[p.id] ?? null,
      };
    });
export const refreshStatus = async (): Promise<boolean> => true;
export const mergePr = async (): Promise<void> => {};
export const reveal = async (): Promise<void> => {};
export const excludePath = async (path: string): Promise<Config> => {
  candidates = candidates.filter((c) => c.path !== path);
  data.config.excludedPaths = [...data.config.excludedPaths, path];
  return data.config;
};
export const addCandidate = async (path: string): Promise<ApplyResult> => {
  const c = candidates.find((x) => x.path === path);
  if (!c) throw new Error(`not a found repo: ${path}`);
  candidates = candidates.filter((x) => x.path !== path);
  const added = merge(c.name.toLowerCase(), {
    title: c.name,
    domain: c.info.suggestedDomain,
    description: c.info.readme,
    repo: c.info.slug,
    localPath: c.path,
  });
  return { view: view(added), sync: ok };
};

/** What a change of state means for who holds the move, as the core infers it. */
function transition(m: Move, state: Move["state"], projectId: string): void {
  m.state = state;
  if (state === "doing") {
    m.by = ME;
    m.startedAt = m.startedAt ?? iso(0);
  } else if (state === "back") {
    m.by = ME;
  } else if (state === "done") {
    m.by = undefined;
    m.doneBy = ME;
    m.doneAt = iso(0);
    // A finished move moves the plan one step, so the creature visibly grows.
    const plan = data.plans[projectId];
    if (plan) plan.done = Math.min(plan.total, plan.done + 1);
  } else {
    m.by = undefined;
  }
}

function applyMoves(projectId: string, patches: MovePatch[]): void {
  const list = [...(data.moves[projectId] ?? [])];
  for (const patch of patches) {
    const existing = list.find((m) => m.id === patch.id);
    if (existing && patch.dropped) {
      list.splice(list.indexOf(existing), 1);
      continue;
    }
    const m: Move = existing ?? {
      id: `u${nextId++}`,
      text: "",
      state: "todo",
      size: NEW_MOVE_SIZE,
      kind: NEW_MOVE_KIND,
      order: Math.max(0, ...list.map((x) => x.order)) + 1,
      createdAt: iso(0),
      createdBy: ME,
      updatedAt: iso(0),
    };
    if (!existing) list.push(m);
    if (patch.text !== undefined) m.text = patch.text;
    if (patch.size) m.size = patch.size;
    if (patch.kind) m.kind = patch.kind;
    if (patch.state && patch.state !== m.state) transition(m, patch.state, projectId);
    if (patch.by !== undefined) m.by = patch.by ?? undefined;
    const before = list.find((x) => x.id === patch.before);
    // Halfway below the target puts it just before, without renumbering the rest.
    if (before) m.order = before.order - 0.5;
    m.updatedAt = iso(0);
  }
  data.moves[projectId] = list;
}

function applyNotes(projectId: string, patches: NotePatch[]): void {
  let list = [...(data.notes[projectId] ?? [])];
  for (const patch of patches) {
    const existing = list.find((n) => n.id === patch.id);
    if (existing && patch.dropped) {
      list = list.filter((n) => n !== existing);
    } else if (existing) {
      Object.assign(existing, {
        kind: patch.kind ?? existing.kind,
        title: patch.title ?? existing.title,
        body: patch.body ?? existing.body,
        url: patch.url === undefined ? existing.url : (patch.url ?? undefined),
      });
    } else {
      list.unshift({
        id: `v${nextId++}`,
        kind: patch.kind ?? "idea",
        title: patch.title ?? "",
        url: patch.url ?? undefined,
        body: patch.body ?? "",
        by: ME,
        at: iso(0),
      });
    }
  }
  data.notes[projectId] = list;
}

function merge(id: string, patch: Patch, replace = false): Project {
  const i = data.projects.findIndex((p) => p.id === id);
  const base =
    i >= 0 && !replace ? data.projects[i]! : data.project({ id, title: id, domain: "software" });
  const { stage, moves, notes, ...rest } = patch;
  const next: Project = { ...base };
  const bag = next as unknown as Record<string, unknown>;
  for (const [k, v] of Object.entries(rest)) {
    if (v === null) delete bag[k];
    else bag[k] = v;
  }
  if (stage === "now") {
    next.workedAt = iso(0);
    delete next.waitingOn;
  }
  if (stage === "ideas") {
    delete next.waitingOn;
    next.pinned = false;
  }
  if (stage === "shelf") {
    next.shelvedAt = iso(0).slice(0, 10);
    delete next.waitingOn;
  }
  if (i >= 0) data.projects[i] = next;
  else data.projects.push(next);
  if (moves) applyMoves(id, moves);
  if (notes) applyNotes(id, notes);
  return next;
}

type MockEnvelope = { project: { id: string } & Patch };

/** One envelope or a list of them, each with what applying it would do. */
export const previewAll = async (text: string): Promise<PastePart[]> => {
  const parsed = JSON.parse(text) as MockEnvelope | MockEnvelope[];
  return (Array.isArray(parsed) ? parsed : [parsed]).map((env) => ({
    envelope: JSON.stringify(env),
    preview: previewOne(env),
  }));
};

const previewOne = (env: MockEnvelope): Preview => {
  const { id, ...patch } = env.project;
  const before = data.projects.find((p) => p.id === id);
  const bag = before as unknown as Record<string, unknown> | undefined;
  const changes = Object.keys(patch).map((k) => ({
    field: k,
    before: bag ? String(bag[k] ?? "") || undefined : undefined,
    after: String((patch as Record<string, unknown>)[k]),
  }));
  return {
    id,
    creates: !before,
    changes,
    project: before ?? data.project({ id, title: id, domain: "software" }),
  };
};

export const applyText = async (text: string): Promise<ApplyResult> => {
  const env = JSON.parse(text) as { op: string; project: { id: string } & Patch };
  const { id, ...patch } = env.project;
  if (env.op === "archive") patch.archived = true;
  return { view: view(merge(id, patch, env.op === "replace")), sync: ok };
};

export const appVersion = async (): Promise<string> => "0.0.0-browser";
/** `#update=1` in browser mode shows the update button, for looking at it. */
export const checkUpdate = async (): Promise<Update | null> =>
  location.hash.includes("update=1")
    ? { tag: "v9.9.9", version: "9.9.9", notes: "Sample release notes.", url: "" }
    : null;
export const applyUpdate = async (): Promise<void> => {};
export const applyClaudeUpdate = async (): Promise<string | null> => "2.1.326";
export const restartOutdatedAgents = async (): Promise<string[]> => [];
export const checkClaudeUpdate = async (): Promise<ClaudeUpdate | null> =>
  location.hash.includes("claude-update=1") ? { current: "2.1.300", latest: "2.1.326" } : null;
