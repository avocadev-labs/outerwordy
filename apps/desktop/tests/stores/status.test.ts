import { beforeEach, expect, test, vi } from "vitest";
import { nextSteps, needsHands, plainTitle, readyToTry, stuck } from "$lib/status";
import { dropPrompt, finishPrompt, planPrompt, startPrompt } from "$lib/statusPrompts";
import { field } from "$lib/stores/field.svelte";
import { prs } from "$lib/stores/prs.svelte";
import { status } from "$lib/stores/status.svelte";
import { terms } from "$lib/stores/terms.svelte";
import type { OpenPr, Patch, ProjectStatus } from "$lib/types";
import { term } from "./build";

const core = vi.hoisted(() => ({
  projects: [] as unknown[],
  failing: false,
  gate: null as Promise<void> | null,
  patches: [] as { id: string; patch: unknown }[],
  prompts: [] as { project: string; prompt?: string }[],
}));
vi.mock("$lib/api", () => ({
  readStatus: async () => {
    const read = core.projects;
    await core.gate;
    if (core.failing) throw new Error("no gh");
    return read;
  },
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
  Object.assign(core, { projects: [], failing: false, gate: null, patches: [], prompts: [] });
  Object.assign(status, { projects: null, said: {}, failed: false });
  Object.assign(field, { projects: [], who: "all", toast: null });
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
  const own = { nextMove: { id: "m", kind: "own" as const } };
  expect(needsHands(project("a", { ...own, domain: "music" }))).toBe(true);
  expect(needsHands(project("a", { ...own, domain: "web" }))).toBe(false);
  expect(needsHands(project("a", { domain: "music" }))).toBe(false);
});

test("a change is named without its code", () => {
  expect(plainTitle("feat(export): Analog Rytm export.")).toBe("Analog Rytm export");
  expect(plainTitle("Rail: waiting for merge")).toBe("Rail: waiting for merge");
  expect(plainTitle("Export kits")).toBe("Export kits");
});

test("confirming a version saves it and the row says so until the next read", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  await status.works(status.ready[0]!);
  expect(core.patches).toEqual([{ id: "app", patch: { triedVersion: "1.2" } }]);
  expect(status.said["ready:app"]).toBe("Confirmed");
  expect(status.ready).toHaveLength(1);

  core.projects = [released("app", "1.2", 1, { triedVersion: "1.2" })];
  await status.load();
  expect(status.ready).toHaveLength(0);
  expect(status.said).toEqual({});
});

test("what went wrong becomes the first thing to fix", async () => {
  core.projects = [released("app", "1.2", 1, { firstOpenMove: "m1" })];
  await status.load();
  expect(await status.wrong(status.ready[0]!, "No sound")).toBe(true);
  const fix = { text: "No sound", kind: "claude", before: "m1" };
  expect(core.patches[0]!.patch).toEqual({ triedVersion: "1.2", moves: [fix] });
});

test("a save that fails keeps the row's buttons", async () => {
  core.projects = [released("app", "1.2", 1)];
  await status.load();
  core.failing = true;
  expect(await status.wrong(status.ready[0]!, "No sound")).toBe(false);
  expect(status.said).toEqual({});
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
  expect(status.said["ready:app"]).toBe("Confirmed");
});

test("parking adds to what was parked before", async () => {
  core.projects = [project("app", { parkedPrs: [9] })];
  prs.byProject = { app: [pr(1, 10), pr(2, 20)] };
  await status.load();
  await status.park(status.stuck[0]!);
  expect(core.patches[0]!.patch).toEqual({ parkedPrs: [9, 2, 1] });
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
  expect(status.said["stuck:app"]).toBe("Claude will finish it");
});

test("a session that could not open does not claim it did", async () => {
  core.projects = [project("app", { next: "Record" })];
  await status.load();
  core.failing = true;
  await status.start(status.next[0]!);
  expect(status.said).toEqual({});
  expect(field.toast).not.toBeNull();
});

test("the people filter goes by who owns the project", async () => {
  core.projects = [project("a"), project("d", { owner: "dor", collaborators: ["alina"] })];
  await status.load();
  field.who = "alina";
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

test("prompts name changes by number, ask before merging or dropping, and carry no titles", () => {
  const finish = finishPrompt("team/app", [1, 2], null);
  const drop = dropPrompt("team/app", [1, 2]);
  for (const prompt of [finish, drop]) {
    expect(prompt).toContain("#1, #2");
    expect(prompt).toContain("only after I say it");
  }
  expect(startPrompt(project("app", { next: "Record a loop" }), null)).toContain("Record a loop");
  expect(planPrompt(project("app"), null)).toContain("ow move add app");
});
