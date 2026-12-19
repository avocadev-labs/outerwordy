import * as api from "$lib/api";
import { i18n } from "$lib/i18n/index.svelte";
import { field } from "$lib/stores/field.svelte";
import type { ClaudeUpdate } from "$lib/types";

/** A newer Claude Code on Homebrew, offered in the top bar beside Outerwordy's own update. */
class ClaudeUpdateStore {
  available = $state<ClaudeUpdate | null>(null);
  upgrading = $state(false);

  /**
   * Quiet on failure, like the app's own update check. `refresh` also refreshes Homebrew's list
   * (hourly); the quick form follows an upgrade made elsewhere. Skipped mid-upgrade so the
   * button cannot flicker back.
   */
  async check(refresh: boolean): Promise<void> {
    if (this.upgrading) return;
    try {
      const found = await api.checkClaudeUpdate(refresh);
      if (!this.upgrading) this.available = found;
    } catch {
      if (!this.upgrading) this.available = null;
    }
  }

  /** Runs `brew upgrade`; open sessions keep their version, new ones get the upgrade. */
  async install(): Promise<void> {
    if (!this.available || this.upgrading) return;
    this.upgrading = true;
    try {
      const installed = await api.applyClaudeUpdate();
      this.available = null;
      field.say(
        installed ? i18n.t("claudeUpdate.done", { v: installed }) : i18n.t("claudeUpdate.current"),
      );
    } catch (e) {
      field.say(i18n.t("claudeUpdate.failed", { e: String(e) }));
    } finally {
      this.upgrading = false;
    }
    // Whatever happened, show what brew says now rather than what was assumed.
    await this.check(false);
    await this.restartOutdatedAgents();
  }

  /**
   * Restarts resting agents that still run an older Claude (Claude keeps each conversation), so
   * an upgrade made here or elsewhere shows in them. Working ones are left alone. Quiet on failure.
   */
  async restartOutdatedAgents(): Promise<void> {
    try {
      const restarted = await api.restartOutdatedAgents();
      if (restarted.length) field.say(i18n.t("claudeUpdate.restarted", { n: restarted.length }));
    } catch {
      // Nothing restarted; the sessions keep running as they were.
    }
  }
}

export const claudeUpdate = new ClaudeUpdateStore();
