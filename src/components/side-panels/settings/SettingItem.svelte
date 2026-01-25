<script lang="ts">
  import { Sparkles } from "@lucide/svelte";
  import { slide } from "svelte/transition";
  import type { SettingDefinition, AppSettings } from "../../../states/settings.svelte";
  import { appSettingsState } from "../../../states/settings.svelte";

  let { setting }: { setting: SettingDefinition } = $props();

  let value = $derived(appSettingsState.settings[setting.key]);

  function toggle() {
    appSettingsState.toggle(setting.key);
  }

  // Format description with @hana highlighting
  function formatDescription(desc: string): string {
    return desc.replace(/@hana/g, '<span class="text-blue-400 font-medium">@hana</span>');
  }
</script>

<div 
  class="p-3 rounded-lg border border-border hover:border-border/80 transition-colors"
  transition:slide={{ duration: 150 }}
>
  {#if setting.type === 'toggle'}
    <div class="flex items-start justify-between gap-3">
      <div class="flex-1">
        <div class="flex items-center gap-2">
          <Sparkles class="size-3.5 text-blue-400" />
          <span class="text-xs font-medium text-foreground">{setting.label}</span>
        </div>
        <p class="text-[10px] text-muted-foreground mt-1.5 leading-relaxed">
          {@html formatDescription(setting.description)}
        </p>
      </div>
      <button
        onclick={toggle}
        aria-label={value ? `Disable ${setting.label}` : `Enable ${setting.label}`}
        class="relative w-9 h-5 rounded-full transition-colors shrink-0 {value ? 'bg-primary/80' : 'bg-muted-foreground/30'}"
      >
        <div 
          class="absolute top-0.5 size-4 rounded-full shadow-sm transition-transform {value ? 'bg-white translate-x-4' : 'bg-foreground/80 translate-x-0.5'}"
        ></div>
      </button>
    </div>
  {/if}
</div>
