<script lang="ts">
  import { platformState } from "../states/misc.svelte";
  import { appSettingsState, THEME_VARS, ACCENT_VARS } from "../states/settings.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import "../App.css";
  let { children } = $props();

  $effect(() => {
    invoke("platform").then((platform) => {
      if (typeof platform === "string") {
        platformState.set(platform);
      }
    });
  });

  // Apply color theme and accent color by setting CSS variables directly on :root
  $effect(() => {
    const root = document.documentElement;
    const theme = appSettingsState.colorTheme;
    const accent = appSettingsState.accentColor;

    // Apply theme variables
    const themeVars = THEME_VARS[theme] ?? THEME_VARS.midnight;
    for (const [prop, value] of Object.entries(themeVars)) {
      root.style.setProperty(prop, value);
    }

    // Apply accent variables
    const accentVars = ACCENT_VARS[accent] ?? ACCENT_VARS.white;
    for (const [prop, value] of Object.entries(accentVars)) {
      root.style.setProperty(prop, value);
    }
  });
</script>

{@render children()}