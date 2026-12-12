import type { Screen } from "$lib/stores/nav.svelte";
import type { Key } from "./en";

/** The name of each screen, as the rail and a project's back link show it. */
export const SCREEN_LABEL: Record<Screen, Key> = {
  field: "nav.field",
  sessions: "nav.sessions",
  coach: "nav.coach",
  hatchery: "nav.hatchery",
  review: "review",
  discover: "discover",
  list: "list",
  settings: "settings",
};
