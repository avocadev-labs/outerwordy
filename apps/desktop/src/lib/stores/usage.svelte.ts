import { t } from "$lib/i18n/index.svelte";
import { terms } from "$lib/stores/terms.svelte";
import * as api from "$lib/terminal/api";
import {
  AUTH_COMMANDS,
  AUTH_POLL_MS,
  AUTH_WAIT_MS,
  SHELL_READY_MS,
  USAGE_STALE_MS,
  type AuthAction,
} from "$lib/terminal/constants";
import type { UsageView } from "$lib/terminal/types";

/** Whether the shell's program ended within `AUTH_WAIT_MS`; one still open is left as it is. */
async function closed(id: string): Promise<boolean> {
  for (let waited = 0; waited < AUTH_WAIT_MS; waited += AUTH_POLL_MS) {
    await new Promise((resolve) => setTimeout(resolve, AUTH_POLL_MS));
    const term = (await api.termList()).find((each) => each.id === id);
    if (!term) return false;
    if (!term.alive) return true;
  }
  return false;
}

/** The signed-in Claude account and the plan limits, read every so often. */
class UsageStore {
  view = $state<UsageView>({ account: null, limits: null });
  /** True while Claude is being asked for the limits. */
  refreshing = $state(false);
  /** When Claude was last asked, so a failed ask is not repeated at once. */
  #askedAt = 0;

  /** How old the reading is in milliseconds; null when there is none. */
  age(now = Date.now()): number | null {
    const at = this.view.limits?.at;
    return at ? Math.max(0, now - Date.parse(at)) : null;
  }

  /** Signed in with no reading, or one older than `USAGE_STALE_MS`. */
  stale(now = Date.now()): boolean {
    const age = this.age(now);
    return this.view.account !== null && (age === null || age > USAGE_STALE_MS);
  }

  /** Asks Claude for the limits now: one tiny request on the cheapest model. */
  async refresh(): Promise<void> {
    if (this.refreshing) return;
    this.refreshing = true;
    this.#askedAt = Date.now();
    try {
      this.view = await api.usageRefresh();
    } catch {
      // The last reading stays; its age says so.
    } finally {
      this.refreshing = false;
    }
  }

  /** Reads again, then asks Claude when the reading is old and was not asked for recently. */
  async freshen(): Promise<void> {
    await this.load();
    if (this.stale() && Date.now() - this.#askedAt > USAGE_STALE_MS) await this.refresh();
  }

  /** Reads them again. A failed read keeps the last one. */
  async load(): Promise<void> {
    try {
      this.view = await api.usageRead();
    } catch {
      // Claude could not be asked this time; the next read tries again.
    }
  }

  /**
   * Signs in, out, or both in a shell on screen, where Claude's own login shows its link and
   * code. Once it worked the shell closes, leaves the session list and the window goes back to
   * the session it was on. Sessions open now keep the old login until they are started again.
   */
  async auth(action: AuthAction): Promise<void> {
    const before = terms.current;
    const shell = await terms.start("", "shell", { prompt: t(`usage.auth.${action}.goal`) });
    if (!shell) return;
    terms.focus(shell.id);
    await new Promise((resolve) => setTimeout(resolve, SHELL_READY_MS));
    await terms.say(shell.id, AUTH_COMMANDS[action]);
    if (!(await closed(shell.id))) return;
    await terms.end(shell.id);
    if (before && terms.byId(before)) terms.focus(before);
    await this.load();
  }
}

export const usage = new UsageStore();
