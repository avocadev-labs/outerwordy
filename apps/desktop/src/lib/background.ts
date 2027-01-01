import { onSynced } from "$lib/api";
import { applyHash } from "$lib/browserHash";
import {
  COACH_REFRESH_MS,
  FIELD_REFRESH_MS,
  GITHUB_REFRESH_MS,
  CLAUDE_UPDATE_CHECK_MS,
  UPDATE_CHECK_MS,
  UPDATE_FOCUS_GAP_MS,
} from "$lib/constants";
import { alerts } from "$lib/stores/alerts.svelte";
import { claudeUpdate } from "$lib/stores/claudeUpdate.svelte";
import { coach } from "$lib/stores/coach.svelte";
import { field } from "$lib/stores/field.svelte";
import { prs } from "$lib/stores/prs.svelte";
import { status } from "$lib/stores/status.svelte";
import { terms } from "$lib/stores/terms.svelte";
import { usage } from "$lib/stores/usage.svelte";
import { AGENTS_REFRESH_MS, USAGE_REFRESH_MS } from "$lib/terminal/constants";
import { selfTest } from "$lib/terminal/selftest";
import type { SyncReport } from "$lib/types";

const AGENTS_RESTARTED_KEY = "ow.agentsRestartedAtLaunch";

/** What is known already first, then what GitHub says now. */
const loadStatus = () => status.load().then(() => status.refresh());

/** Someone else's changes reach both the field and the Status layout. */
async function synced(report: SyncReport): Promise<void> {
  await field.synced(report);
  if (report.changed) await status.load();
}

/**
 * Loads the field and keeps it fresh while the window lives: on a timer, when the window gains
 * focus, and after each background sync. Returns the function that stops all of it.
 */
export function startBackground(): () => void {
  void field
    .load()
    .then(applyHash)
    // The self-test needs the projects, not GitHub: with many repos that refresh takes minutes.
    .then(() => Promise.all([field.refreshGithub(), prs.load(), loadStatus(), selfTest()]));
  // One small `gh api` call; coming back to the window shows a fresh release within seconds,
  // and the gap keeps quick window switching from repeating it.
  let updateCheckedAt = 0;
  const checkUpdate = (minGap: number) => {
    if (Date.now() - updateCheckedAt < minGap) return false;
    updateCheckedAt = Date.now();
    void field.checkUpdate();
    return true;
  };
  checkUpdate(0);
  void claudeUpdate.check(true);
  // Once per app start: a window reload keeps sessionStorage, quitting the app clears it.
  if (!sessionStorage.getItem(AGENTS_RESTARTED_KEY)) {
    sessionStorage.setItem(AGENTS_RESTARTED_KEY, "1");
    void claudeUpdate.restartOutdatedAgents();
  }
  alerts.start();
  void terms.watch();
  void terms.loadAgents();
  void usage.freshen();
  void coach.load();

  const timers = [
    setInterval(() => field.load(), FIELD_REFRESH_MS),
    setInterval(() => field.refreshGithub(), GITHUB_REFRESH_MS),
    setInterval(() => prs.load(), GITHUB_REFRESH_MS),
    setInterval(() => status.refresh(), GITHUB_REFRESH_MS),
    setInterval(() => checkUpdate(0), UPDATE_CHECK_MS),
    setInterval(() => claudeUpdate.check(true), CLAUDE_UPDATE_CHECK_MS),
    setInterval(() => coach.load(), COACH_REFRESH_MS),
    setInterval(() => terms.loadAgents(), AGENTS_REFRESH_MS),
    setInterval(() => usage.load(), USAGE_REFRESH_MS),
  ];
  const onFocus = () => {
    void field.load();
    void status.load();
    void usage.freshen();
    if (checkUpdate(UPDATE_FOCUS_GAP_MS)) void claudeUpdate.check(false);
  };
  window.addEventListener("focus", onFocus);

  let stopped = false;
  let unlisten = () => {};
  void onSynced((report) => synced(report)).then((stop) => {
    // The listener can arrive after the window is already gone.
    if (stopped) stop();
    else unlisten = stop;
  });

  return () => {
    stopped = true;
    timers.forEach(clearInterval);
    window.removeEventListener("focus", onFocus);
    unlisten();
  };
}
