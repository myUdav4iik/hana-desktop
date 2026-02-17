<script lang="ts">
  import { Palette, Sun } from "@lucide/svelte";
  import { fade } from "svelte/transition";
  import { appSettingsState, type ColorTheme, type AccentColor } from "../../../states/settings.svelte";

  // ---- Theme definitions ----
  const themes: { id: ColorTheme; label: string; colors: [string, string, string] }[] = [
    { id: 'midnight', label: 'Midnight',  colors: ['#000000', '#161616', '#313131'] },
    { id: 'ocean',    label: 'Ocean',     colors: ['#0a1018', '#0f1923', '#1a3050'] },
    { id: 'forest',   label: 'Forest',    colors: ['#0a120c', '#121a14', '#1a3520'] },
    { id: 'rose',     label: 'Rose',      colors: ['#120a0d', '#1a1215', '#352030'] },
    { id: 'amber',    label: 'Amber',     colors: ['#120e0a', '#1a1510', '#35301a'] },
    { id: 'violet',   label: 'Violet',    colors: ['#0d0a12', '#151218', '#2a2035'] },
    { id: 'arctic',   label: 'Arctic',    colors: ['#0c0e12', '#141618', '#2a3040'] },
  ];

  // ---- Accent color definitions ----
  const accents: { id: AccentColor; label: string; swatch: string }[] = [
    { id: 'white',  label: 'White',  swatch: '#ffffff' },
    { id: 'blue',   label: 'Blue',   swatch: '#3b82f6' },
    { id: 'green',  label: 'Green',  swatch: '#22c55e' },
    { id: 'rose',   label: 'Rose',   swatch: '#f43f5e' },
    { id: 'amber',  label: 'Amber',  swatch: '#f59e0b' },
    { id: 'violet', label: 'Violet', swatch: '#8b5cf6' },
    { id: 'cyan',   label: 'Cyan',   swatch: '#06b6d4' },
  ];

  // ---- Reactive state ----
  let currentTheme = $derived(appSettingsState.colorTheme);
  let currentAccent = $derived(appSettingsState.accentColor);

  function selectTheme(id: ColorTheme) {
    appSettingsState.set('colorTheme', id);
  }

  function selectAccent(id: AccentColor) {
    appSettingsState.set('accentColor', id);
  }
</script>

<div class="space-y-5" in:fade={{ duration: 100 }}>
  <!-- Color Theme -->
  <div class="space-y-3">
    <div class="flex items-center gap-2">
      <Palette class="size-3.5 text-muted-foreground" />
      <span class="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">Color Theme</span>
    </div>

    <div class="grid grid-cols-2 gap-2">
      {#each themes as theme (theme.id)}
        <button
          onclick={() => selectTheme(theme.id)}
          class="group relative flex items-center gap-2.5 p-2.5 rounded-lg border transition-all duration-200
            {currentTheme === theme.id
              ? 'border-primary/60 bg-primary/5 shadow-[0_0_12px_-4px] shadow-primary/20'
              : 'border-border/50 hover:border-border/80 hover:bg-secondary/20'}"
        >
          <!-- Color preview strip -->
          <div class="flex rounded-md overflow-hidden shrink-0 shadow-sm">
            {#each theme.colors as color}
              <div class="w-3.5 h-7" style:background={color}></div>
            {/each}
          </div>
          <span class="text-[11px] font-medium text-foreground/80 group-hover:text-foreground transition-colors truncate">
            {theme.label}
          </span>

          <!-- Active indicator -->
          {#if currentTheme === theme.id}
            <div
              class="absolute top-1.5 right-1.5 size-1.5 rounded-full bg-primary"
              in:fade={{ duration: 150 }}
            ></div>
          {/if}
        </button>
      {/each}
    </div>
  </div>

  <!-- Accent Color -->
  <div class="space-y-3">
    <div class="flex items-center gap-2">
      <Sun class="size-3.5 text-muted-foreground" />
      <span class="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">Accent Color</span>
    </div>

    <div class="flex items-center gap-2 flex-wrap">
      {#each accents as accent (accent.id)}
        <button
          onclick={() => selectAccent(accent.id)}
          aria-label="Set accent color to {accent.label}"
          title={accent.label}
          class="relative size-7 rounded-full transition-all duration-200 shrink-0
            {currentAccent === accent.id
              ? 'ring-2 ring-offset-2 ring-offset-background scale-110'
              : 'hover:scale-110 opacity-70 hover:opacity-100'}"
          style:background={accent.swatch}
          style:--tw-ring-color={accent.swatch}
        >
          {#if currentAccent === accent.id}
            <div class="absolute inset-0 flex items-center justify-center">
              <svg class="size-3" viewBox="0 0 24 24" fill="none" stroke={accent.id === 'white' || accent.id === 'amber' || accent.id === 'green' ? '#000' : '#fff'} stroke-width="3" stroke-linecap="round" stroke-linejoin="round">
                <polyline points="20 6 9 17 4 12" />
              </svg>
            </div>
          {/if}
        </button>
      {/each}
    </div>
  </div>
</div>
