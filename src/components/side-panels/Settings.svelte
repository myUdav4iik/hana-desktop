<script lang="ts">
  import { Settings as SettingsIcon, Search, RotateCcw, Sparkles, Palette } from "@lucide/svelte";
  import { fade } from "svelte/transition";
  import { appSettingsState, SETTINGS_DEFINITIONS, type SettingDefinition } from "../../states/settings.svelte";
  import SettingItem from "./settings/SettingItem.svelte";
  import CustomModelsEditor from "./settings/CustomModelsEditor.svelte";
  import Appearance from "./settings/Appearance.svelte";

  let { isPinned = false }: { isPinned?: boolean } = $props();

  // Search
  let searchQuery = $state("");
  
  let filteredSettings = $derived(() => {
    const query = searchQuery.toLowerCase().trim();
    if (!query) return SETTINGS_DEFINITIONS;
    return SETTINGS_DEFINITIONS.filter(s => 
      s.label.toLowerCase().includes(query) ||
      s.description.toLowerCase().includes(query) ||
      s.category.toLowerCase().includes(query)
    );
  });

  // Group by category
  let groupedSettings = $derived(() => {
    const groups: Record<string, SettingDefinition[]> = {};
    for (const setting of filteredSettings()) {
      if (!groups[setting.category]) groups[setting.category] = [];
      groups[setting.category].push(setting);
    }
    return groups;
  });

  // Check if models section matches search
  let showModelsSection = $derived(() => {
    const q = searchQuery.toLowerCase().trim();
    if (!q) return true;
    return ['assistant', 'models', 'custom', 'api', 'openai', 'claude'].some(k => k.includes(q) || q.includes(k));
  });

  // Check if appearance section matches search
  let showAppearanceSection = $derived(() => {
    const q = searchQuery.toLowerCase().trim();
    if (!q) return true;
    return ['appearance', 'theme', 'color', 'accent', 'dark', 'palette'].some(k => k.includes(q) || q.includes(k));
  });

  // Category icons
  const categoryIcons: Record<string, typeof SettingsIcon> = {
    'Terminal': Sparkles,
  };
</script>

<div class="h-full flex flex-col {isPinned ? 'bg-background' : ''}">
  <!-- Search -->
  <div class="px-5 py-3 border-b border-border/50">
    <div class="relative">
      <Search class="absolute left-2.5 top-1/2 -translate-y-1/2 size-3.5 text-muted-foreground pointer-events-none" />
      <input
        type="text"
        bind:value={searchQuery}
        placeholder="Search settings..."
        class="w-full h-8 pl-8 pr-3 text-xs bg-secondary/50 border border-border rounded-lg placeholder:text-muted-foreground/60 focus:outline-none focus:ring-1 focus:ring-primary/50 focus:border-primary/50 transition-colors"
      />
    </div>
  </div>

  <!-- Content -->
  <div class="flex-1 overflow-y-auto p-5 space-y-6">
    <!-- Appearance section -->
    {#if showAppearanceSection()}
      <Appearance />
    {/if}

    <!-- Grouped settings -->
    {#each Object.entries(groupedSettings()) as [category, settings] (category)}
      {@const Icon = categoryIcons[category] ?? SettingsIcon}
      <div class="space-y-3" in:fade={{ duration: 100 }}>
        <div class="flex items-center gap-2">
          <Icon class="size-3.5 text-muted-foreground" />
          <span class="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">{category}</span>
        </div>
        {#each settings as setting (setting.key)}
          <SettingItem {setting} />
        {/each}
      </div>
    {/each}

    <!-- No results -->
    {#if Object.keys(groupedSettings()).length === 0 && !showModelsSection() && !showAppearanceSection()}
      <div class="flex flex-col items-center justify-center py-8 text-center" in:fade={{ duration: 100 }}>
        <Search class="size-6 text-muted-foreground/20 mb-2" />
        <p class="text-xs text-muted-foreground">No settings found for "{searchQuery}"</p>
      </div>
    {/if}

    <!-- Custom models -->
    {#if showModelsSection()}
      <CustomModelsEditor />
    {/if}

    <!-- Reset -->
    <div class="pt-4 border-t border-border/50">
      <button
        onclick={() => appSettingsState.resetToDefaults()}
        class="w-full p-2.5 rounded-lg text-xs text-muted-foreground hover:text-foreground hover:bg-secondary/30 transition-all flex items-center justify-center gap-2"
      >
        <RotateCcw class="size-3.5" />
        Reset to Defaults
      </button>
    </div>
  </div>
</div>