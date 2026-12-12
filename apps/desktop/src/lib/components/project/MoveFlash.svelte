<script lang="ts">
  import type { Flash } from "$lib/stores/field.svelte";
  import { t } from "$lib/i18n/index.svelte";

  interface Props {
    flash: Flash;
  }
  let { flash }: Props = $props();
</script>

<div class="banner flash" style="--c:var(--green)">
  <div class="m">
    <b>{t("flash.done")}</b>
    <span dir="auto">{flash.text}</span>
  </div>
</div>
