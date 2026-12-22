<script lang="ts">
  import { isolate } from "$lib/format";
  import { claudeUpdate } from "$lib/stores/claudeUpdate.svelte";
  import { coach } from "$lib/stores/coach.svelte";
  import { field } from "$lib/stores/field.svelte";
  import { nav, NUMBERED_SCREENS, type Screen } from "$lib/stores/nav.svelte";
  import { terms } from "$lib/stores/terms.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import { SCREEN_LABEL } from "$lib/i18n/screens";
  import Avatar from "../shared/Avatar.svelte";
  import Bell from "./Bell.svelte";
  import MoreMenu from "./MoreMenu.svelte";

  const screen = $derived(nav.place.screen);
  const filtered = (login: string) => field.who !== "all" && field.who !== login;
  /** The small number beside a screen's name: what is there to look at, ended sessions not included. */
  const count = (s: Screen) =>
    s === "sessions" ? terms.live.length : s === "coach" ? coach.open.length : 0;
</script>

<header class="top" data-tauri-drag-region>
  <span class="wm" dir="ltr">OUTERWORDY</span>
  <nav class="tabs" aria-label={t("nav.sections")}>
    {#each NUMBERED_SCREENS as s (s)}
      <button
        class:on={screen === s}
        aria-current={screen === s ? "page" : undefined}
        onclick={() => nav.go(s)}
      >
        {t(SCREEN_LABEL[s])}{#if count(s)}<span class="mono">{count(s)}</span>{/if}
      </button>
    {/each}
  </nav>
  <span class="grow"></span>
  {#if screen === "field"}
    <span class="people">
      {#each field.people as who (who.login)}
        <button
          class="person"
          aria-pressed={field.who === who.login}
          aria-label={t("top.people", { who: isolate(who.login) })}
          onclick={() => (field.who = field.who === who.login ? "all" : who.login)}
        >
          <Avatar login={who.login} size={18} dim={filtered(who.login)} />
        </button>
      {/each}
    </span>
  {/if}
  {#if field.update}
    <button class="update" disabled={field.updating} onclick={() => field.installUpdate()}>
      {field.updating ? t("update.busy") : t("update.get", { v: field.update.version })}
    </button>
  {/if}
  {#if claudeUpdate.available}
    <button
      class="update claude"
      disabled={claudeUpdate.upgrading}
      onclick={() => claudeUpdate.install()}
    >
      {claudeUpdate.upgrading
        ? t("claudeUpdate.busy")
        : t("claudeUpdate.get", { v: claudeUpdate.available.latest })}
    </button>
  {/if}
  <button class="btn sm" aria-label={t("new.button")} onclick={() => (nav.overlay = "new")}
    >+ <span class="lbl">{t("new.button")}</span> <kbd>⌘N</kbd></button
  >
  <Bell />
  <MoreMenu />
</header>

<style>
  .top {
    display: flex;
    align-items: center;
    gap: 12px;
    /* The start side leaves room for the window's traffic lights. */
    padding-inline: 84px 14px;
    border-bottom: 1px solid var(--line);
    min-width: 0;
    /* One row at any zoom: nothing wraps, and the screen names give way first. */
    white-space: nowrap;
  }
  .top > :global(*) {
    flex: none;
  }
  .top > .tabs {
    flex: 0 1 auto;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .top > .grow {
    flex: 1 1 0;
  }
  /* A zoomed-in or narrow window keeps the controls and drops their words. */
  @media (max-width: 900px) {
    .wm,
    .top kbd {
      display: none;
    }
  }
  @media (max-width: 720px) {
    .top {
      gap: 8px;
    }
    .tabs button {
      padding-inline: 9px;
    }
  }
  .wm {
    font-family: "Silkscreen", ui-monospace, monospace;
    font-size: 10.5px;
    letter-spacing: 0.2em;
    color: var(--green);
  }
  .tabs {
    display: flex;
    gap: 4px;
    min-width: 0;
  }
  .tabs button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 12px;
    border-radius: 999px;
    font-size: 13px;
    color: var(--fg2);
    white-space: nowrap;
  }
  .tabs button:hover {
    color: var(--fg);
  }
  .tabs button.on {
    background: var(--cyan);
    color: var(--on-accent);
    font-weight: 600;
  }
  .tabs button.on .mono {
    color: inherit;
  }
  .update {
    color: var(--on-accent);
    background: var(--green);
    padding: 3px 10px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }
  .update.claude {
    background: var(--amber);
  }
  .update:hover {
    filter: brightness(1.1);
  }
  .people {
    display: inline-flex;
    gap: 6px;
    align-items: center;
  }
  .person {
    display: inline-grid;
    border-radius: 5px;
  }
</style>
