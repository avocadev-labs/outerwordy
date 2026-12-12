// The tasks an "Analyze with Claude" report ends with, turned into Coach cards. The report keeps
// them under one heading, one line each, so the window can offer each as a card that "Create it"
// and "Optimize all" carry out like the scan's own suggestions.

import type { Finding } from "./types";

/** The heading the analysis puts its tasks under; everything after it is task lines. */
export const TASKS_HEADING = "Tasks";
/** What a task line names instead of an app when it belongs in the shared config. */
export const SHARED_APP = "shared";

const HEADING = /^#{1,3}\s+(.*?)\s*#*$/;
/** "Tasks", however Claude dresses it: `**Tasks**`, `Tasks:`, `tasks to do`. */
const IS_TASKS = /^[*_\s]*tasks\b/i;
/** `- app | title | why | what Claude does`, the shape the analysis prompt asks for. */
const TASK_LINE = /^\s*[-*]\s+(.+)$/;
const FIELDS = 4;

/**
 * Splits a report into the text shown under "More details" and its task lines.
 * @param text the report as Claude wrote it
 * @returns the report without its task section, and the raw task lines
 */
function split(text: string): { details: string; lines: string[] } {
  const lines = text.split("\n");
  const at = lines.findIndex((line) => IS_TASKS.test(HEADING.exec(line.trim())?.[1] ?? ""));
  if (at < 0) return { details: text, lines: [] };
  const end = lines.findIndex((line, i) => i > at && HEADING.test(line.trim()));
  const taskLines = lines.slice(at + 1, end < 0 ? undefined : end);
  const rest = [...lines.slice(0, at), ...(end < 0 ? [] : lines.slice(end))];
  return { details: rest.join("\n").trim(), lines: taskLines };
}

/**
 * A short id from the task's own words, so "Not now" and "Never" stick to it while a new
 * analysis names it the same way; a reworded title is a new card.
 */
function idOf(app: string, title: string): string {
  let hash = 0;
  for (const char of `${app}|${title}`) hash = (Math.imul(hash, 31) + char.charCodeAt(0)) | 0;
  return `task:${(hash >>> 0).toString(36)}`;
}

/**
 * One task line as a card, or nothing when the line does not have the four fields.
 * @param line a `- app | title | why | does` line
 * @param known whether an app id is one of the person's projects
 */
function taskOf(line: string, known: (app: string) => boolean): Finding | null {
  const body = TASK_LINE.exec(line)?.[1];
  const fields = body?.split("|").map((field) => field.trim());
  if (!fields || fields.length < FIELDS || fields.some((field) => !field)) return null;
  const [app = "", title = "", why = "", ...does] = fields;
  const project = app !== SHARED_APP && known(app) ? app : null;
  return {
    id: idOf(app, title),
    kind: "task",
    project,
    sessions: 0,
    examples: [],
    task: { title, why, does: does.join(" | ") },
  };
}

/**
 * The analysis report as cards plus the rest of its text.
 * @param text the report as Claude wrote it
 * @param known whether an app id is one of the person's projects; an unknown one goes to the
 *   shared config rather than nowhere
 * @returns the cards, and the report text without the task section
 */
export function readReport(
  text: string,
  known: (app: string) => boolean,
): { tasks: Finding[]; details: string } {
  const { details, lines } = split(text);
  const tasks = lines.flatMap((line) => taskOf(line, known) ?? []);
  const unique = tasks.filter((task, i) => tasks.findIndex((t) => t.id === task.id) === i);
  return { tasks: unique, details };
}
