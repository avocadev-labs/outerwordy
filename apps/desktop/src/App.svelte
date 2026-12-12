<script lang="ts">
  import { onMount } from "svelte";
  import { startBackground } from "$lib/background";
  import { handleKey, handleZoom } from "$lib/shortcuts";
  import { field } from "$lib/stores/field.svelte";
  import { nav } from "$lib/stores/nav.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import Coach from "$lib/components/coach/Coach.svelte";
  import FieldBoard from "$lib/components/field/FieldBoard.svelte";
  import Hatchery from "$lib/components/hatchery/Hatchery.svelte";
  import Discover from "$lib/components/manage/Discover.svelte";
  import ListView from "$lib/components/manage/ListView.svelte";
  import Review from "$lib/components/manage/Review.svelte";
  import Settings from "$lib/components/manage/Settings.svelte";
  import ProjectPage from "$lib/components/project/ProjectPage.svelte";
  import Sessions from "$lib/components/sessions/Sessions.svelte";
  import ProjectSheet from "$lib/components/sheet/ProjectSheet.svelte";
  import Overlay from "$lib/components/shell/Overlay.svelte";
  import Toast from "$lib/components/shell/Toast.svelte";
  import TopBar from "$lib/components/shell/TopBar.svelte";

  const screen = $derived(nav.place.screen);
  const sheet = $derived(nav.sheet ? field.find(nav.sheet.id) : undefined);

  onMount(startBackground);
</script>

<svelte:window onkeydown={handleKey} onkeydowncapture={handleZoom} />

<div class="app">
  <TopBar />
  <div class="body">
    <main>
      {#if field.loading}
        <p class="mono center">{t("loading")}</p>
      {:else if screen === "project" && field.open}
        {#key field.open.project.id}<ProjectPage view={field.open} />{/key}
      {:else if screen === "field"}
        <FieldBoard />
      {:else if screen === "coach"}
        <Coach />
      {:else if screen === "hatchery"}
        <Hatchery />
      {:else if screen === "review"}
        <Review />
      {:else if screen === "list"}
        <ListView />
      {:else if screen === "settings"}
        <Settings />
      {:else if screen === "discover"}
        <Discover />
      {:else}
        <Sessions />
      {/if}
    </main>
  </div>
  {#if sheet && nav.sheet}<ProjectSheet view={sheet} tab={nav.sheet.tab} />{/if}
  <Overlay />
  <Toast />
</div>

<style>
  .app {
    height: 100%;
    display: grid;
    grid-template-rows: 48px minmax(0, 1fr);
  }
  .body {
    display: flex;
    min-height: 0;
  }
  main {
    flex: 1;
    min-width: 0;
    min-height: 0;
  }
  .center {
    text-align: center;
    padding-top: 60px;
  }
</style>
