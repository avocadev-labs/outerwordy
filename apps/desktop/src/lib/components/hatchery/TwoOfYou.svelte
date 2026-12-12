<script lang="ts">
  import type { Today } from "$lib/types";
  import { OTHER_COLOR } from "$lib/constants";
  import { t } from "$lib/i18n/index.svelte";
  import Avatar from "../shared/Avatar.svelte";

  interface Props {
    today: Today;
  }
  let { today }: Props = $props();
  const line = (level: number, streak: number) => t("standing.line", { a: level, b: streak });
</script>

<div class="panel tint stack tight" style="--c:var(--{OTHER_COLOR})">
  <div class="pixel lab flat">{t("hatch.two")}</div>
  <div class="row">
    <Avatar login={today.me.login} />
    <span class="mono">{line(today.me.standing.level, today.me.standing.streak)}</span>
  </div>
  {#each today.others as other (other.login)}
    <div class="row">
      <Avatar login={other.login} live={!!other.onProject} />
      <span class="mono">{line(other.standing.level, other.standing.streak)}</span>
    </div>
  {/each}
</div>
