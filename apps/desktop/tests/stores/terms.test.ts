import { beforeEach, expect, test, vi } from "vitest";
import { outsideRows } from "$lib/components/sessions/outsideRows";
import { field } from "$lib/stores/field.svelte";
import { terms } from "$lib/stores/terms.svelte";
import type { Agent } from "$lib/terminal/types";
import { agent, AGENTS_LIST, app, conversation, reported, term } from "./build";

const claude = vi.hoisted(() => ({
  agents: [] as unknown[],
  failing: false,
  slow: [] as Promise<void>[],
}));
vi.mock("$lib/terminal/api", () => ({
  agentsList: async () => {
    if (claude.failing) throw new Error("no list this time");
    const { agents } = claude;
    await claude.slow.shift();
    return agents;
  },
  termReattach: async () => undefined,
  notify: async () => undefined,
}));

/** Claude's agents list says this from now on, and the window has read it. */
async function agentsAre(...agents: Agent[]) {
  claude.agents = agents;
  await terms.loadAgents();
}
/** Claude's agents list changed, and the window has not read it yet. */
const agentsBecome = (...agents: Agent[]) => (claude.agents = agents);

const pane = (id = "one") => terms.byId(id)!;
const shows = (lines: string[], id = "one") => terms.readAgentScreen(pane(id), lines);
/** The header above the terminal and the notes under it, as the Sessions screen asks for them. */
const screen = (id = "one") => ({
  app: terms.shownApp(pane(id)),
  title: terms.shownGoal(pane(id)),
  notes: terms.notesOwner(pane(id)),
});

const ONE = agent("a1", "First job", { term: "one" });
const TWO = agent("b2", "Second job", { term: "two" });

beforeEach(async () => {
  // Every pane forgets what its screen showed.
  for (const id of ["one", "two"]) await terms.reattach(term(id));
  field.projects = [app("app"), app("other")];
  terms.list = [
    term("one", { state: reported("one", "a1-session") }),
    term("two", { project: "other", state: reported("two", "b2-session") }),
  ];
  terms.current = "one";
  await agentsAre(ONE, { ...TWO, project: "other" });
});

// Switching sessions

test("a pane on its own conversation shows its own app, title and notes", () => {
  shows(conversation("First job"));
  expect(screen()).toEqual({ app: "app", title: "First job", notes: "one" });
});

test("switching through Claude's agents list moves app, title and notes together", () => {
  shows(conversation("First job"));
  shows(AGENTS_LIST);
  expect(terms.notesOwner(pane())).toBeNull();
  shows(conversation("Second job"));
  expect(screen()).toEqual({ app: "other", title: "Second job", notes: "two" });
  shows(AGENTS_LIST);
  shows(conversation("First job"));
  expect(screen()).toEqual({ app: "app", title: "First job", notes: "one" });
});

test("a half-drawn frame changes nothing", () => {
  shows(conversation("Second job"));
  shows(["──── Sec"]);
  expect(screen()).toEqual({ app: "other", title: "Second job", notes: "two" });
});

test("an agent Claude has not listed yet never shows the pane's own notes under its title", async () => {
  shows(conversation("First job"));
  shows(AGENTS_LIST);
  agentsBecome(ONE, TWO, agent("c3", "Brand new"));
  shows(conversation("Brand new"));
  expect(screen()).toMatchObject({ title: "Brand new", notes: null });
  // The window asks Claude at once, without waiting for its timer.
  await vi.waitFor(() => expect(terms.agents).toHaveLength(3));
  expect(screen()).toEqual({ app: "app", title: "Brand new", notes: null });
});

test("the next read of Claude's list settles a pane whose screen stays still", async () => {
  terms.list = [...terms.list, term("three", { project: "other" })];
  shows(AGENTS_LIST);
  shows(conversation("Brand new"));
  await agentsAre(ONE, TWO, agent("c3", "Brand new", { term: "three", project: "other" }));
  expect(screen()).toEqual({ app: "other", title: "Brand new", notes: "three" });
});

test("a conversation Claude never lists is the pane's own once the list was read again", async () => {
  shows(AGENTS_LIST);
  shows(conversation("Unlisted"));
  await agentsAre(ONE, TWO);
  expect(screen()).toEqual({ app: "app", title: "Unlisted", notes: "one" });
});

test("two agents with one name show neither's notes nor the last conversation's app", () => {
  terms.agents = [ONE, { ...TWO, project: "other" }, agent("c3", "Twin"), agent("d4", "Twin")];
  shows(conversation("Second job"));
  shows(AGENTS_LIST);
  shows(conversation("Twin"));
  expect(screen()).toEqual({ app: "app", title: "Twin", notes: null });
  expect(terms.shownSession(pane())).toBeNull();
});

test("notes stay put whichever of a pane's conversations reported last", async () => {
  // Started from pane one's agents view, so Claude gave it pane one's notes file.
  await agentsAre(ONE, TWO, agent("c3", "Side job", { term: "one", startedAt: 2 }));
  shows(conversation("Side job"));
  for (const session of ["a1-session", "c3-session"]) {
    terms.list = [term("one", { state: reported("one", session) }), pane("two")];
    expect(screen()).toMatchObject({ title: "Side job", notes: "one" });
  }
});

test("a failed read of Claude's list leaves the pane as it was", async () => {
  shows(conversation("Second job"));
  claude.failing = true;
  await terms.loadAgents();
  claude.failing = false;
  expect(screen()).toEqual({ app: "other", title: "Second job", notes: "two" });
});

test("a list asked for before the name appeared settles nothing and never comes back late", async () => {
  let finish = () => {};
  claude.slow = [new Promise((resolve) => (finish = resolve))];
  const old = terms.loadAgents();
  shows(AGENTS_LIST);
  agentsBecome(ONE, TWO, agent("c3", "Brand new", { term: "two", project: "other" }));
  shows(conversation("Brand new"));
  const settled = { app: "other", title: "Brand new", notes: "two" };
  await vi.waitFor(() => expect(screen()).toEqual(settled));
  finish();
  await old;
  expect(screen()).toEqual(settled);
});

test("a list asked for before the name appeared does not make it the pane's own", async () => {
  let finish = () => {};
  claude.slow = [new Promise((resolve) => (finish = resolve)), new Promise(() => {})];
  const old = terms.loadAgents();
  shows(AGENTS_LIST);
  shows(conversation("Brand new"));
  finish();
  await old;
  expect(screen()).toMatchObject({ title: "Brand new", notes: null });
});

test("back on its own unlisted conversation without the list seen, a pane lets go of the other", async () => {
  terms.list = [term("one", { state: reported("one", "one") }), pane("two")];
  await agentsAre({ ...TWO, project: "other" });
  shows(conversation("Second job"));
  shows(conversation("Mine again"));
  await terms.loadAgents();
  await terms.loadAgents();
  expect(screen()).toEqual({ app: "app", title: "Mine again", notes: "one" });
});

test("Claude's list is seen whichever status its count line starts with", () => {
  shows(conversation("Second job"));
  // A conversation waiting on a question puts "awaiting input" first.
  shows(["Working", "1 awaiting input · 2 working · 5 completed"]);
  expect(terms.onAgentsList(pane())).toBe(true);
  // Not yet in the window's copy of the list: a new conversation, not the last one renamed.
  shows(conversation("Brand new"));
  expect(screen()).toMatchObject({ title: "Brand new", notes: null });
});

test("a line of numbers that names no status is not Claude's list", () => {
  shows(conversation("Second job"));
  shows(["Tests", "3 passed · 1 skipped"]);
  expect(terms.onAgentsList(pane())).toBe(false);
});

test.each(["3 passed · 1 failed", "10 files changed · 3 failed"])(
  "a line where only some counts name a status is not Claude's list: %s",
  (line) => {
    shows(conversation("Second job"));
    shows(["Tests", line]);
    expect(terms.onAgentsList(pane())).toBe(false);
  },
);

test("memory is the shown conversation's, also when it reports to another pane", () => {
  const sizes = { ...reported("two", "b2-session"), contextBySession: { "b2-session": 98_000 } };
  terms.list = [pane("one"), { ...pane("two"), state: sizes }];
  shows(conversation("Second job"));
  expect(terms.tokens(pane())).toBe(98_000);
});

test("the freshest report wins when two panes hold a size for one conversation", () => {
  const sized = (id: string, size: number, at: string | null) => ({
    ...pane(id),
    state: { ...reported(id, `${id}-own`), contextBySession: { "b2-session": size }, at },
  });
  terms.list = [
    pane("one"),
    sized("two", 40_000, null),
    term("three", { state: sized("two", 98_000, "2026-12-22T11:00:00Z").state }),
    term("four", { state: sized("two", 70_000, "2026-12-22T10:30:00Z").state }),
  ];
  shows(conversation("Second job"));
  expect(terms.tokens(pane())).toBe(98_000);
});

test("a pane with no report of its own shows the size reported elsewhere", () => {
  const sizes = { ...reported("two", "b2-session"), contextBySession: { "b2-session": 98_000 } };
  terms.list = [term("one"), { ...pane("two"), state: sizes }];
  shows(conversation("Second job"));
  expect(terms.tokens(pane())).toBe(98_000);
});

// A session that runs in its pane, with an agent started from the pane's agents view

test.each([
  ["listed by Claude", [agent("x", "app-53", { id: null, sessionId: "one", kind: "interactive" })]],
  ["not listed", []],
])("a side agent never takes over a plain session %s", async (_, listed) => {
  const side = agent("c3", "Side job", { term: "one", startedAt: 2 });
  terms.list = [term("one", { title: "Main job", state: reported("one", "one") }), pane("two")];
  await agentsAre(...listed, side);
  shows(conversation("Main job"));
  for (const session of ["one", "c3-session"]) {
    terms.list = [{ ...pane(), state: reported("one", session) }, pane("two")];
    expect(screen()).toEqual({ app: "app", title: "Main job", notes: "one" });
    expect(terms.rowGoal(pane())).toBe("Main job");
    expect(terms.shownSession(pane())).toBe("one");
    expect(terms.hasRow(side)).toBe(false);
  }
});

test("a side agent in a worktree outside the app keeps its pane's app", async () => {
  await agentsAre(ONE, agent("c3", "Side job", { term: "one", project: null, cwd: "/wt/x" }));
  shows(conversation("Side job"));
  expect(screen()).toEqual({ app: "app", title: "Side job", notes: "one" });
});

test("a session moved into an agent that kept its id follows that agent", async () => {
  terms.list = [term("one", { title: "Main job", state: reported("one", "one") }), pane("two")];
  const moved = agent("a7", "Moved job", { sessionId: "one", term: "one", state: "blocked" });
  await agentsAre(moved);
  expect(terms.rowGoal(pane())).toBe("Moved job");
  expect(terms.activity(pane())).toBe("needs");
  expect(terms.hasRow(moved)).toBe(true);
});

// Renaming

test("renaming a session to a name two agents share keeps its notes", async () => {
  terms.list = [term("one", { title: "Main job", state: reported("one", "one") }), pane("two")];
  await agentsAre(agent("c3", "Twin"), agent("d4", "Twin"));
  shows(conversation("Main job"));
  shows(conversation("Twin"));
  await terms.loadAgents();
  await terms.loadAgents();
  expect(terms.notesOwner(pane())).toBe("one");
});

test("an agent gone from Claude's list is not a rename", async () => {
  shows(conversation("First job"));
  await agentsAre(TWO);
  expect(terms.shownGoal(pane())).toBe("First job");
});

test("a renamed session has its new name in the title and the rail, on screen or not", async () => {
  await agentsAre({ ...ONE, name: "New name" }, TWO);
  expect(terms.shownGoal(pane())).toBe("New name");
  expect(terms.rowGoal(pane())).toBe("New name");
});

test("renaming the conversation a pane switched to keeps its notes and app", async () => {
  terms.agents = [ONE, { ...TWO, project: "other" }];
  shows(conversation("Second job"));
  shows(conversation("Renamed job"));
  expect(screen()).toEqual({ app: "other", title: "Renamed job", notes: "two" });
  await agentsAre(ONE, { ...TWO, name: "Renamed job", project: "other" });
  expect(screen()).toEqual({ app: "other", title: "Renamed job", notes: "two" });
});

test("a session without an agent takes its name from /rename", () => {
  terms.agents = [];
  terms.list = [term("one", { title: "Given name" })];
  expect(terms.rowGoal(pane())).toBe("Given name");
});

test("a pane left behind under its old name follows a later rename", async () => {
  shows(conversation("First job"));
  await agentsAre({ ...ONE, name: "New name" }, TWO);
  expect(screen()).toEqual({ app: "app", title: "New name", notes: "one" });
});

test("a name newer than Claude's list stays when the old list is read again", async () => {
  shows(conversation("First job"));
  shows(conversation("New name"));
  await agentsAre(ONE, TWO);
  expect(screen()).toEqual({ app: "app", title: "New name", notes: "one" });
});

// Projects without a local app

test("a conversation outside every app is not shown under the pane's app", async () => {
  await agentsAre(ONE, agent("c3", "Loose job", { project: null, cwd: "/somewhere" }));
  shows(conversation("Loose job"));
  expect(screen()).toEqual({ app: "", title: "Loose job", notes: null });
});

test("a session keeps its name when neither Claude's list nor an app knows its conversation", () => {
  terms.agents = [];
  terms.list = [term("one", { project: "", state: reported("one", "unknown") })];
  expect(screen()).toEqual({ app: "", title: "one goal", notes: "one" });
});

test("a session in no app switches title and notes like any other", async () => {
  terms.list = [term("one", { project: "" }), term("two", { project: "" })];
  await agentsAre({ ...ONE, project: null }, { ...TWO, project: null });
  shows(conversation("Second job"));
  expect(screen()).toEqual({ app: "", title: "Second job", notes: "two" });
});

// The sidebar and the count

test("every running agent is in the sidebar once: in its pane's row or in its own", async () => {
  const side = agent("c3", "Side job", { term: "one", startedAt: 2 });
  await agentsAre(ONE, TWO, side);
  const titles = () => [
    ...terms.list.map((t) => terms.rowGoal(t)),
    ...Object.values(outsideRows("").byMood).flatMap((rows) => rows.map((row) => row.title)),
  ];
  const all = ["First job", "Second job", "Side job"];
  expect(titles().sort()).toEqual(all);
  shows(conversation("Side job"));
  expect(titles().sort()).toEqual(all);
});

test("the count is the sessions still running, not the ended ones kept in the list", () => {
  terms.list = [term("one"), term("two", { alive: false })];
  expect(terms.live.map((t) => t.id)).toEqual(["one"]);
});

test("switching or renaming never changes the count", async () => {
  shows(conversation("Second job"));
  await agentsAre({ ...ONE, name: "New name" }, TWO);
  expect(terms.live).toHaveLength(2);
});
