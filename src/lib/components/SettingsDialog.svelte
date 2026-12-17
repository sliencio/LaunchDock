<script lang="ts">
  import { onMount } from "svelte";
  import { dismissOnBackdrop } from "../backdrop";
  import { locales, type Locale } from "../messages";
  import { languageLabel, preferences, savePreferences, t } from "../preferences.svelte";
  import type { LocaleChoice, Theme } from "../preferences.svelte";

  let { onClose }: { onClose: () => void } = $props();
  let themeSelect: HTMLSelectElement;
  let error = $state(false);
  const languages = Object.keys(locales) as Locale[];
  const themes: Theme[] = ["light", "dark", "auto"];

  onMount(() => themeSelect.focus());

  function update(change: Partial<typeof preferences>) {
    const previous = { ...preferences };
    Object.assign(preferences, change);
    try {
      savePreferences();
      error = false;
    } catch {
      Object.assign(preferences, previous);
      error = true;
    }
  }
</script>

<svelte:window onkeydown={(event) => {
  if (event.key === "Escape" && !event.isComposing) onClose();
}} />

<div class="overlay" role="presentation" use:dismissOnBackdrop={onClose}>
  <div class="dialog settings" role="dialog" aria-modal="true" aria-labelledby="settings-title">
    <header class="dialog-header">
      <h2 class="dialog-title" id="settings-title">{t("settings")}</h2>
    </header>
    <div class="dialog-body">
      <h3>{t("personalization")}</h3>
      <div class="field">
        <label for="settings-theme">{t("appearance")}</label>
        <select class="input select" id="settings-theme" bind:this={themeSelect} value={preferences.theme} onchange={(event) => update({ theme: event.currentTarget.value as Theme })}>
          {#each themes as theme (theme)}
            <option value={theme}>{t(theme)}</option>
          {/each}
        </select>
      </div>
      <div class="field">
        <label for="settings-language">{t("language")}</label>
        <select class="input select" id="settings-language" value={preferences.language} onchange={(event) => update({ language: event.currentTarget.value as LocaleChoice })}>
          <option value="system">{t("systemLanguage")}</option>
          {#each languages as code (code)}
            <option value={code}>{languageLabel(code)}</option>
          {/each}
        </select>
      </div>
      <label class="close-setting">
        <input type="checkbox" checked={preferences.minimizeOnClose}
          onchange={(event) => {
            update({ minimizeOnClose: event.currentTarget.checked });
            event.currentTarget.checked = preferences.minimizeOnClose;
          }} />
        {t("minimizeOnClose")}
      </label>
      {#if error}<p class="form-error" role="alert">{t("saveSettingsFailed")}</p>{/if}
    </div>
    <footer class="dialog-footer">
      <button type="button" class="btn primary" onclick={onClose}>{t("done")}</button>
    </footer>
  </div>
</div>

<style>
  .settings {
    width: min(420px, 100%);
  }
  .close-setting {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  h3 {
    margin: 0;
    font-size: 14px;
  }
</style>