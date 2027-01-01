import { getCurrentWebview } from "@tauri-apps/api/webview";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import * as mock from "./mock";
import type {
  ApplyResult,
  ClaudeUpdate,
  Config,
  Field,
  Op,
  OpenPrs,
  Patch,
  Plan,
  PastePart,
  Project,
  ProjectStatus,
  ReviewItem,
  SyncReport,
  Update,
} from "./types";

export const SCHEMA = "outerwordy/v1";

/** Outside the Tauri shell (plain `pnpm dev` in a browser) the API serves sample data. */
const native = "__TAURI_INTERNALS__" in window;

export const loadField = () => (native ? invoke<Field>("load_field") : mock.loadField());
/** Pasted text as envelopes (one, or a list from a file), each with what applying it would do. */
export const previewAll = (text: string) =>
  native ? invoke<PastePart[]>("preview_all", { text }) : mock.previewAll(text);
export const applyText = (text: string, via = "app") =>
  native ? invoke<ApplyResult>("apply", { text, via }) : mock.applyText(text);
export const syncNow = () => (native ? invoke<SyncReport>("sync") : mock.syncNow());
export const continueInTerminal = (id: string, session?: string) =>
  native
    ? invoke<void>("continue_in_terminal", { id, session: session ?? null })
    : mock.continueInTerminal();
/** Changes the named settings only and returns them all, as they now are on disk. */
export const saveConfig = (patch: Partial<Config>) =>
  native ? invoke<Config>("save_config", { patch }) : mock.saveConfig(patch);
/** Scales the whole window the way a browser's zoom does. A plain browser scales the page. */
export const setZoom = (scale: number): Promise<void> => {
  if (native) return getCurrentWebview().setZoom(scale);
  document.documentElement.style.zoom = String(scale);
  return Promise.resolve();
};
export const loadReview = () => (native ? invoke<ReviewItem[]>("review") : mock.loadReview());
export const refreshGithub = () =>
  native ? invoke<Record<string, Plan>>("refresh_github") : mock.refreshGithub();
/** Each app's open, non-draft pull requests, by app id. Slow: one `gh` call per repo. */
export const openPrs = () => (native ? invoke<OpenPrs>("prs_open") : mock.openPrs());
/** Everyone's projects with their last known release and next step. Asks nothing of GitHub. */
export const readStatus = () =>
  native ? invoke<ProjectStatus[]>("status_read") : mock.readStatus();
/** Asks GitHub for everyone's newest releases, for the next `readStatus`. False when it did not answer. */
export const refreshStatus = () =>
  native ? invoke<boolean>("status_refresh") : mock.refreshStatus();
export const mergePr = (project: string, number: number, draft: boolean) =>
  native ? invoke<void>("pr_merge", { project, number, draft }) : mock.mergePr();
export const addCandidate = (path: string) =>
  native ? invoke<ApplyResult>("add_candidate", { path }) : mock.addCandidate(path);
export const excludePath = (path: string) =>
  native ? invoke<Config>("exclude_path", { path }) : mock.excludePath(path);
export const reveal = (path: string) => (native ? invoke<void>("reveal", { path }) : mock.reveal());

/**
 * Calls `handler` after every background sync with GitHub. `changed` on the report means someone
 * else's edits arrived. Returns the function that stops listening.
 */
export async function onSynced(handler: (report: SyncReport) => void): Promise<() => void> {
  if (!native) return () => {};
  return listen<SyncReport>("synced", (event) => handler(event.payload));
}

export const appVersion = () => (native ? invoke<string>("app_version") : mock.appVersion());
export const checkUpdate = () =>
  native ? invoke<Update | null>("update_check") : mock.checkUpdate();
export const applyUpdate = () => (native ? invoke<void>("update_apply") : mock.applyUpdate());
/** `refresh` asks the source again (seconds with Homebrew); without it the answer is what is already known. */
export const checkClaudeUpdate = (refresh: boolean) =>
  native
    ? invoke<ClaudeUpdate | null>("claude_update_check", { refresh })
    : mock.checkClaudeUpdate();
/** The version now installed, or null when Claude was already current. */
export const applyClaudeUpdate = () =>
  native ? invoke<string | null>("claude_update_apply") : mock.applyClaudeUpdate();
/** Restarts quiet Claude agents that run an older Claude; returns their names. */
export const restartOutdatedAgents = () =>
  native ? invoke<string[]>("claude_agents_restart_outdated") : mock.restartOutdatedAgents();

/** Every edit the window makes goes through the same envelope as a ChatGPT paste. */
export function envelope(id: string, patch: Patch, op: Op = "upsert"): string {
  return JSON.stringify({ schema: SCHEMA, op, project: { id, ...patch } });
}

export const patchProject = (id: string, patch: Patch) => applyText(envelope(id, patch));
export const archiveProject = (id: string) => applyText(envelope(id, {}, "archive"));
/** The raw editor: stores the record exactly as given. */
export const replaceProject = (p: Project) =>
  applyText(JSON.stringify({ schema: SCHEMA, op: "replace", project: p }));
