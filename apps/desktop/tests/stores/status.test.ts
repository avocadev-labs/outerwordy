import { beforeEach, expect, test, vi } from "vitest";
import { nextSteps, needsHands, plainTitle, readyToTry, stuck } from "$lib/status";
import { dropPrompt, finishPrompt, planPrompt, startPrompt } from "$lib/statusPrompts";
import { field } from "$lib/stores/field.svelte";
import { prs } from "$lib/stores/prs.svelte";
import { status, type StatusGroup } from "$lib/stores/status.svelte";
import { terms } from "$lib/stores/terms.svelte";
import type { ReadyItem } from "$lib/status";
import type { GhUser, OpenPr, Patch, ProjectStatus } from "$lib/types";
import { term } from "./build";

/** What a project's row says it was answered with. */
const said = (group: StatusGroup, id: string) =>
  status.said(
    group,
    status.projects!.find((p) => p.id === id)!,
  )?.text;

const core = vi.hoisted(() => ({
  projects: [] as unknown[],
  failing: false,
  gate: null as Promise<void> | null,
  patches: [] as { id: string; patch: unknown }[],
  prompts: [] as { project: string; prompt?: string }[],
  github: true,
}));
vi.mock("$lib/api", () => ({
  readStatus: async () => {
    const read = core.projects;
    await core.gate;
    if (core.failing) throw new Error("no gh");
    return read;
  },
  refreshStatus: async () => core.github,
  patchProject: async (id: string, patch: Patch) => {
    if (core.failing) throw new Error("no disk");
    core.patches.push({ id, patch });
    return { view: {}, sync: { warnings: [] } };
  },
}));
vi.mock("$lib/terminal/api", () => ({
  termStart: async (project: string, _kind: string, options: { prompt?: string }) => {
    if (core.failing) throw new Error("no claude");
    core.prompts.push({ project, prompt: options.prompt });
    return term(`t${core.prompts.length}`);
  },
}));

const NOW = new Date("2027-01-01T12:00:00Z").getTime();
const daysAgo = (n: number) => new Date(NOW - n * 86_400_000).toISOString();

const project = (id: string, more: Partial<ProjectStatus> = {}): ProjectStatus => ({
  id,
  title: id,
  owner: "alina",
  collaborators: [],
  domain: "software",
  repo: `team/${id}`,
  shelved: false,
  waitingOn: null,
  next: null,
  nextMove: null,
  firstOpenMove: null,
  triedVersion: null,
  parkedPrs: [],
  release: null,
  ...more,
});
const released = (id: string, version: string, days: number, more: Partial<ProjectStatus> = {}) =>
  project(id, { release: { version, publishedAt: daysAgo(days) }, ...more });
const pr = (number: number, days: number, state: OpenPr["state"] = "open"): OpenPr => ({
  number,
  title: `feat(x): change ${number}`,
  author: "dor",
  url: `https://github.com/team/app/pull/${number}`,
  createdAt: daysAgo(days),
  state,
  branch: `b${number}`,
});

beforeEach(() => {
  vi.useFakeTimers({ now: NOW });
  Object.assign(core, {
    projects: [],
    failing: false,
    gate: null,
    patches: [],
    prompts: [],
    github: true,
  });
  Object.assign(status, { projects: null, answers: {}, drafts: {}, busy: {}, failed: false });
  Object.assign(field, { projects: [], people: [], who: "all", toast: null });
  prs.byProject = {};
  terms.list = [];
});

test("a release waits to be tried until someone answers for that version", () => {
  const all = [
    released("old", "1.0", 31),
    released("tried", "2.0", 2, { triedVersion: "2.0" }),
    released("again", "2.1", 3, { triedVersion: "2.0" }),
    released("new", "0.1", 1),
    project("none"),
  ];
  expect(readyToTry(all).map((r) => r.project.id)).toEqual(["new", "again"]);
});

test("finished changes are stuck after a week, drafts and parked ones are not", () => {
  const all = [project("a", { parkedPrs: [3] }), project("b"), project("c")];
  const open = {
    a: [pr(1, 8), pr(2, 6), pr(3, 40), pr(4, 30, "draft")],
    b: [pr(5, 7), pr(6, 12)],
    c: [pr(7, 1)],
    gone: [pr(8, 90)],
  };
  const found = stuck(all, open).map((s) => [s.project.id, s.prs.map((p) => p.number)]);
  expect(found).toEqual([
    ["b", [6, 5]],
    ["a", [1]],
  ]);
});

test("next steps leave shelved projects out and put unwritten ones last", () => {
  const all = [project("a"), project("c", { next: "x" }), project("b", { next: "y" })];
  const shelved = project("s", { next: "z", shelved: true });
  expect(nextSteps([...all, shelved]).map((p) => p.id)).toEqual(["b", "c", "a"]);
});

test("only a person's own step on an instrument needs the instrument", () => {
  const own = { nextMove: { id: "m", kind: "own" as const, by: null } };
  expect(needsHands(project("a", { ...own, domain: "music" }))).toBe(true);
  expect(needsHands(project("a", { ...own, domain: "web" }))).toBe(false);
  expect(needsHands(project("a", { domain: "music" }))).toBe(false);
});

test("a change is named without its code", () => {
  expect(plainTitle("feat(export): Analog Rytm export.")).toBe("Analog Rytm export");
  expect(plainTitle("Rail: waiting for merge")).toBe("Rail: waiting for merge");
  expect(plainTitle("Export kits")).toBe("Export kits");
});

test("confirming a version saves it and the row says so until the next refresh", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  await status.works(status.ready[0]!);
  expect(core.patches).toEqual([{ id: "app", patch: { triedVersion: "1.2" } }]);
  expect(said("ready", "app")).toBe("Confirmed");
  expect(status.ready).toHaveLength(1);

  core.projects = [released("app", "1.2", 1, { triedVersion: "1.2" })];
  await status.load();
  expect(status.ready).toHaveLength(1);
  await status.refresh();
  expect(status.ready).toHaveLength(0);
  expect(said("ready", "app")).toBeUndefined();
});

const type = (item: ReadyItem, text: string) => {
  status.openDraft(item);
  status.drafts[`ready:${item.project.id}`]!.text = text;
};

test("what went wrong becomes the first thing to fix", async () => {
  core.projects = [released("app", "1.2", 1, { firstOpenMove: "m1" })];
  await status.load();
  type(status.ready[0]!, " No sound ");
  expect(await status.wrong(status.ready[0]!.project)).toBe(true);
  const fix = { text: "No sound", kind: "claude", before: "m1" };
  expect(core.patches[0]!.patch).toEqual({ triedVersion: "1.2", moves: [fix] });
});

test("a save that fails keeps the row's buttons", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  core.failing = true;
  type(status.ready[0]!, "No sound");
  expect(await status.wrong(status.ready[0]!.project)).toBe(false);
  expect(said("ready", "app")).toBeUndefined();
  expect(status.drafts["ready:app"]!.text).toBe("No sound");
  expect(field.toast).toContain("no disk");
});

test("an answer given while reading is not lost", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  let open = () => {};
  core.gate = new Promise((done) => (open = done));
  const reading = status.load();
  await status.works(status.ready[0]!);
  open();
  await reading;
  expect(said("ready", "app")).toBe("Confirmed");
});

test("parking sends only the new numbers, for the core to add", async () => {
  core.projects = [project("app", { parkedPrs: [9] })];
  prs.byProject = { app: [pr(1, 10), pr(2, 20)] };
  await status.load();
  await status.park(status.stuck[0]!);
  expect(core.patches[0]!.patch).toEqual({ parkedPrs: [2, 1] });
});

test("finishing opens one session, and a second press shows the same one", async () => {
  core.projects = [project("app")];
  prs.byProject = { app: [pr(1, 10)] };
  await status.load();
  const [item] = status.stuck;
  await status.finish(item!);
  await status.finish(item!);
  expect(core.prompts).toHaveLength(1);
  expect(core.prompts[0]!.project).toBe("");
  expect(said("stuck", "app")).toBe("Claude will finish it");
});

test("a session that could not open does not claim it did", async () => {
  core.projects = [project("app", { next: "Record" })];
  await status.load();
  core.failing = true;
  await status.start(status.next[0]!);
  expect(said("next", "app")).toBeUndefined();
  expect(field.toast).not.toBeNull();
});

test("the people filter goes by who owns the project", async () => {
  core.projects = [
    project("a", { owner: "Alina-sul" }),
    project("d", { owner: "dorefraim-dev", collaborators: ["Alina-sul"] }),
  ];
  await status.load();
  field.people = ["Alina-sul", "dorefraim-dev", "avocadev-labs"].map((login) => ({
    login,
  })) as GhUser[];
  expect(status.people.map((p) => p.login)).toEqual(["Alina-sul", "dorefraim-dev"]);
  field.who = "avocadev-labs";
  expect(status.next).toHaveLength(2);
  field.who = "Alina-sul";
  expect(status.next.map((p) => p.id)).toEqual(["a"]);
});

test("a failed read keeps what was on screen", async () => {
  core.projects = [project("a")];
  await status.load();
  core.failing = true;
  await status.load();
  expect(status.failed).toBe(true);
  expect(status.next).toHaveLength(1);
});

test("a problem typed about one release is saved for that one, kept while the box is closed", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  type(status.ready[0]!, "No sound");
  core.projects = [released("app", "1.3", 0)];
  await status.refresh();
  status.openDraft(status.ready[0]!);
  await status.wrong(status.ready[0]!.project);
  expect(core.patches[0]!.patch).toMatchObject({ triedVersion: "1.2" });
});

test("a step finished elsewhere does not start again", async () => {
  core.projects = [project("app", { next: "Record" })];
  await status.load();
  const shown = status.next[0]!;
  core.projects = [project("app", { next: "Mix" })];
  await status.start(shown);
  expect(core.prompts).toHaveLength(0);
  expect(field.toast).toContain("has changed");
  expect(status.next[0]!.next).toBe("Mix");
});

test("a step is not started when it cannot be checked first", async () => {
  core.projects = [project("app", { next: "Record" })];
  await status.load();
  core.failing = true;
  await status.start(status.next[0]!);
  expect(field.toast).toContain("could not be read");
});

test("confirming a version forgets what was typed about it", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  type(status.ready[0]!, "No sound");
  await status.works(status.ready[0]!);
  expect(status.drafts).toEqual({});
});

test("a started step says so until the step changes or its session closes", async () => {
  core.projects = [project("app", { next: "Record" })];
  await status.load();
  await status.start(status.next[0]!);
  await status.refresh();
  expect(said("next", "app")).toBe("Started");
  const open = terms.list;
  terms.list = [];
  expect(said("next", "app")).toBeUndefined();
  terms.list = open;
  core.projects = [project("app", { next: "Mix" })];
  await status.load();
  expect(said("next", "app")).toBeUndefined();
});

test("finish and drop pressed together open one session", async () => {
  core.projects = [project("app")];
  prs.byProject = { app: [pr(1, 10)] };
  await status.load();
  const item = status.stuck[0]!;
  await Promise.all([status.finish(item), status.drop(item)]);
  expect(core.prompts).toHaveLength(1);
  expect(said("stuck", "app")).toBe("Claude will finish it");
});

test("a row stays in place while its answer is saved", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  const answering = status.works(status.ready[0]!);
  // The patch reaches the field, and the board reads again, before the answer is written.
  status.projects = [released("app", "1.2", 1, { triedVersion: "1.2" })];
  expect(status.ready).toHaveLength(1);
  await answering;
  expect(said("ready", "app")).toBe("Confirmed");
  expect(status.ready).toHaveLength(1);
});

test("a step the other person is on says so, and a session looks at their work first", async () => {
  const step = { id: "m", kind: "claude" as const };
  core.projects = [project("app", { next: "Record", nextMove: { ...step, by: null } })];
  await status.load();
  const shown = status.next[0]!;
  expect(status.takenBy(shown)).toBeNull();
  core.projects = [project("app", { next: "Record", nextMove: { ...step, by: "dorefraim-dev" } })];
  await status.start(shown);
  expect(core.prompts).toEqual([]);
  expect(status.takenBy(status.next[0]!)).toBe("Dor");
  await status.start(status.next[0]!);
  expect(core.prompts[0]!.prompt).toContain("Dor already started this step");
});

test("GitHub out of reach is told apart from nothing new", async () => {
  core.github = false;
  await status.refresh();
  expect(status.releases).toBe("failed");
  core.github = true;
  await status.refresh();
  expect(status.releases).toBe("read");
});

test("prompts name changes by number and repo, ask before merging or dropping, and carry no titles", () => {
  const finish = finishPrompt("team/app", [1, 2], null);
  const drop = dropPrompt("team/app", [1, 2]);
  for (const prompt of [finish, drop]) {
    expect(prompt).toContain("#1, #2");
    expect(prompt).toContain("only after I say it");
    for (const [command] of prompt.matchAll(/gh pr [^`]*/g))
      expect(command).toContain("-R team/app");
  }
});

test("a started step is saved, asks before merging and cleans up; planning cleans up too", () => {
  const start = startPrompt(project("app", { next: "Record a loop" }), null);
  expect(start).toContain("Record a loop");
  expect(start).toContain("open a ready pull request");
  expect(start).toContain("nothing without asking me");
  const plan = planPrompt(project("app"), null);
  expect(plan).toContain("ow move add app");
  for (const prompt of [start, plan]) expect(prompt).toContain("remove the worktree");
});

test("a project without a repo of ours works in its folder, or asks", () => {
  const other = project("app", { repo: null, next: "x" });
  expect(startPrompt(other, "~/app")).toContain("`~/app`");
  expect(startPrompt(other, null)).toContain("ask me where it is");
  expect(startPrompt(other, "~/app")).not.toContain("open a ready pull request");
  expect(startPrompt(other, "~/app")).toContain("push nothing");
});
