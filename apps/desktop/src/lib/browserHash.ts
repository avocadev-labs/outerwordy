import { tick } from "svelte";
import { field } from "$lib/stores/field.svelte";
import { nav, PROJECT_TABS, SCREENS, SHEET_TABS } from "$lib/stores/nav.svelte";
import type { Lang, Theme } from "$lib/types";

const LANGS: readonly Lang[] = ["en"];
const THEMES: readonly Theme[] = ["auto", "dark", "light"];

/** The value when it is one of the allowed ones, so nothing unchecked comes in from the URL. */
const oneOf = <T extends string>(allowed: readonly T[], value: string | null): T | undefined =>
  allowed.find((x) => x === value);

/**
 * Browser mode only, for screenshots: `#view=field&lang=he&theme=light`,
 * `#project=partgeist&tab=session`, `#sheet=dorcula&tab=notebook`,
 * and `&press=<label>` to click the button with that exact text or aria-label once the screen
 * is up.
 */
export async function applyHash(): Promise<void> {
  if ("__TAURI_INTERNALS__" in window || !location.hash) return;
  const q = new URLSearchParams(location.hash.slice(1));
  const lang = oneOf(LANGS, q.get("lang"));
  const theme = oneOf(THEMES, q.get("theme"));
  if (field.config && (lang || theme)) {
    await field.saveConfig({
      lang: lang ?? field.config.lang,
      theme: theme ?? field.config.theme,
    });
  }
  const screen = oneOf(SCREENS, q.get("view"));
  if (screen) nav.go(screen);
  const project = field.find(q.get("project"));
  if (project) nav.openProject(project.project.id, oneOf(PROJECT_TABS, q.get("tab")));
  const sheet = field.find(q.get("sheet"));
  if (sheet) nav.openSheet(sheet.project.id, oneOf(SHEET_TABS, q.get("tab")));
  const press = q.get("press");
  if (press) {
    // Once the screen asked for has rendered, so the button exists.
    await tick();
    const buttons = [...document.querySelectorAll("button")];
    const labelled = (b: HTMLButtonElement) =>
      b.textContent?.trim() === press || b.getAttribute("aria-label") === press;
    buttons.find(labelled)?.click();
  }
}
