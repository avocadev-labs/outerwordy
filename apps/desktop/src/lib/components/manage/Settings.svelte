<script lang="ts">
  import { field } from "$lib/stores/field.svelte";
  import { t, type Key } from "$lib/i18n/index.svelte";
  import { ALERT_SOUNDS, alerts } from "$lib/stores/alerts.svelte";
  import { SOUND_VOICES, type SoundVoice } from "$lib/terminal/types";
  import { DOMAINS, type Config, type Terminal, type Theme } from "$lib/types";
  import Sigil from "../shared/Sigil.svelte";
  import Avatar from "../shared/Avatar.svelte";
  import { sigilPreview } from "$lib/species";

  const cfg = $derived(field.config);
  const save = (patch: Partial<Config>) => field.saveConfig(patch);
  const themes: Theme[] = ["auto", "dark", "light"];
  const terminals: Terminal[] = ["terminal", "iterm", "ghostty"];
  /** The folders typed into one box, comma between them. */
  const folders = (typed: string) =>
    typed
      .split(",")
      .map((folder) => folder.trim())
      .filter(Boolean);
</script>

{#if cfg}
  <section class="settings">
    <div class="set">
      <span class="pixel">{t("settings.theme")}</span>
      <div class="seg">
        {#each themes as th (th)}<button
            class:on={cfg.theme === th}
            onclick={() => save({ theme: th })}>{t(`settings.theme.${th}` as Key)}</button
          >{/each}
      </div>
    </div>
    <div class="set">
      <span class="pixel">{t("settings.text")}</span>
      <div class="seg">
        {#each [["s", 1], ["m", 1.15], ["l", 1.3], ["xl", 1.8]] as [k, v] (k)}
          <button
            class:on={(cfg.textScale >= 1.8
              ? "xl"
              : cfg.textScale >= 1.3
                ? "l"
                : cfg.textScale >= 1.15
                  ? "m"
                  : "s") === k}
            onclick={() => save({ textScale: Number(v) })}>{t(`settings.text.${k}` as Key)}</button
          >
        {/each}
      </div>
    </div>
    <div class="set">
      <span class="pixel">{t("settings.quiet")}</span>
      <div class="seg">
        {#each [["dim", 30], ["normal", 60], ["bright", 90]] as [k, v] (k)}
          <button
            class:on={(cfg.contrast >= 80 ? "bright" : cfg.contrast >= 50 ? "normal" : "dim") === k}
            onclick={() => save({ contrast: Number(v) })}>{t(`settings.quiet.${k}` as Key)}</button
          >
        {/each}
      </div>
    </div>
    <div class="set">
      <span class="pixel">{t("settings.sounds")}</span>
      <div class="sounds">
        <div class="volume">
          <button
            class="mute"
            class:on={alerts.muted}
            aria-pressed={alerts.muted}
            aria-label={t("settings.sounds.mute")}
            title={t("settings.sounds.mute")}
            onclick={() => alerts.toggleMute()}
          >
            <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true">
              <path d="M11 5L6 9H2v6h4l5 4z" />
              <path d={alerts.muted ? "M22 9l-6 6M16 9l6 6" : "M15.5 8.5a5 5 0 010 7"} />
            </svg>
          </button>
          <label
            >{t("settings.sounds.volume")}
            <input
              type="range"
              min="0"
              max="100"
              value={alerts.volume}
              oninput={(e) => alerts.setVolume(Number(e.currentTarget.value))}
            /></label
          >
          <span class="mono">{alerts.volume}%</span>
        </div>
        {#each ALERT_SOUNDS as name (name)}
          {@const label = t(`alert.${name}` as Key)}
          <div class="alert" class:off={!alerts.sounds[name]}>
            <button
              class="switch"
              aria-pressed={alerts.sounds[name]}
              aria-label={t("settings.sounds.on", { name: label })}
              onclick={() => alerts.toggle(name)}><span></span></button
            >
            <span class="name">{label}</span>
            <select
              aria-label={t("settings.sounds.voice", { name: label })}
              value={alerts.voices[name]}
              onchange={(e) => alerts.setVoice(e.currentTarget.value as SoundVoice, name)}
            >
              {#each SOUND_VOICES as voice (voice)}
                <option value={voice}>{t(`voice.${voice}` as Key)}</option>
              {/each}
            </select>
            <button onclick={() => alerts.test(name)}>▶ {t("settings.sounds.test")}</button>
          </div>
        {/each}
        <label class="all"
          >{t("settings.sounds.all")}
          <select
            value=""
            onchange={(e) => {
              const voice = e.currentTarget.value as SoundVoice | "";
              if (voice) alerts.setVoice(voice);
              e.currentTarget.value = "";
            }}
          >
            <option value="">{t("settings.sounds.choose")}</option>
            {#each SOUND_VOICES as voice (voice)}
              <option value={voice}>{t(`voice.${voice}` as Key)}</option>
            {/each}
          </select></label
        >
        <span class="mono">{t("settings.sounds.note")}</span>
      </div>
    </div>
    <div class="set">
      <span class="pixel">{t("settings.terminal")}</span>
      <div class="seg">
        {#each terminals as tm (tm)}<button
            class:on={cfg.terminal === tm}
            onclick={() => save({ terminal: tm })}>{tm}</button
          >{/each}
      </div>
    </div>
    <div class="set">
      <span class="pixel">{t("settings.github")}</span>
      {#if field.me}
        <span class="id"><Avatar login={field.me.login} size={18} /> {field.me.login}</span>
      {:else}
        <span class="mono">{t("github.signedOut")} · <code>gh auth login</code></span>
      {/if}
    </div>
    <div class="set">
      <span class="pixel">{t("settings.user")}</span>
      <input
        id="user"
        value={cfg.user}
        onchange={(e) => save({ user: (e.currentTarget as HTMLInputElement).value.trim() })}
      />
    </div>
    <div class="set">
      <span class="pixel">{t("settings.data")}</span>
      <span class="mono">{cfg.dataDir}</span>
    </div>
    <div class="set">
      <span class="pixel">{t("settings.remote")}</span>
      <span class="mono">{field.hasRemote ? "origin" : t("settings.remote.none")}</span>
      <button class="btn ghost" onclick={() => field.sync()}>{t("sync")}</button>
    </div>
    <div class="set">
      <span class="pixel">{t("settings.scan")}</span>
      <!-- Folders differ on every Mac; a comma separates them. One that does not exist here is
           skipped, and with none left the home folder is scanned. -->
      <input
        id="scan"
        class="wide"
        dir="ltr"
        value={cfg.scanRoots.join(", ")}
        onchange={(e) => save({ scanRoots: folders((e.currentTarget as HTMLInputElement).value) })}
      />
    </div>
    {#if cfg.excludedPaths.length}
      <div class="set">
        <span class="pixel">{t("settings.excluded")}</span>
        <div class="excl">
          {#each cfg.excludedPaths as p (p)}
            <span class="mono"
              >{p}
              <button
                onclick={() => save({ excludedPaths: cfg.excludedPaths.filter((x) => x !== p) })}
                >×</button
              ></span
            >
          {/each}
        </div>
      </div>
    {/if}
    <div class="set species">
      <span class="pixel">{t("settings.species")}</span>
      <div class="list">
        {#each DOMAINS as d (d)}
          <figure>
            <Sigil cells={sigilPreview(d)} progress={1} color="var(--c-{d})" px={5} />
            <figcaption class="mono">{t(`domain.${d}` as Key)}</figcaption>
          </figure>
        {/each}
      </div>
    </div>
  </section>
{/if}

<style>
  .settings {
    padding: 26px 36px;
    display: grid;
    gap: 22px;
    align-content: start;
    max-width: 640px;
    overflow: auto;
    height: 100%;
  }
  .set {
    display: grid;
    grid-template-columns: 110px 1fr auto;
    gap: 16px;
    align-items: center;
    color: var(--fg3);
  }
  .seg {
    justify-self: start;
  }
  input {
    max-width: 240px;
  }
  input.wide {
    max-width: none;
  }
  .species .list {
    display: flex;
    gap: 24px;
    flex-wrap: wrap;
    padding-top: 10px;
  }
  .id {
    display: inline-flex;
    gap: 8px;
    align-items: center;
    color: var(--fg);
  }
  .excl {
    display: grid;
    gap: 4px;
  }
  figure {
    margin: 0;
    display: grid;
    gap: 10px;
    justify-items: center;
  }
  .sounds {
    display: grid;
    gap: 8px;
  }
  .volume,
  .volume label,
  .alert,
  .all {
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .volume label {
    flex: 1;
  }
  .volume input {
    flex: 1;
    max-width: 260px;
  }
  .mute svg {
    display: block;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
  }
  .mute.on {
    background: var(--coral);
    color: var(--on-accent);
  }
  .alert {
    background: var(--panel2);
    border-radius: 10px;
    padding: 6px 10px;
    color: var(--fg);
  }
  .alert.off {
    opacity: 0.55;
  }
  .alert .name {
    flex: 1 1 140px;
  }
  .switch {
    position: relative;
    width: 40px;
    height: 22px;
    padding: 0;
    border-radius: 11px;
    background: var(--bg);
  }
  .switch span {
    position: absolute;
    top: 3px;
    inset-inline-start: 3px;
    width: 14px;
    height: 14px;
    border-radius: 7px;
    background: var(--fg3);
    transition: inset-inline-start 0.15s;
  }
  .switch[aria-pressed="true"] {
    background: var(--cyan);
  }
  .switch[aria-pressed="true"] span {
    inset-inline-start: 21px;
    background: var(--on-accent);
  }
  @media (prefers-reduced-motion: reduce) {
    .switch span {
      transition: none;
    }
  }
</style>
