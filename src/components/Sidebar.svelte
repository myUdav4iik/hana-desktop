<script lang="ts">
  import { sidebarViews } from "$lib/misc";
  import Button from "./ui/Button.svelte";
  import Notifications from "./Notifications.svelte";

  let {
    activePanel,
    onPanelToggle,
  }: {
    activePanel: string | null;
    onPanelToggle: (panelId: string) => void;
  } = $props();

  
</script>

<div
  class="relative flex flex-col justify-center h-full gap-2 items-center py-2"
>
  {#each sidebarViews as item}
    <Button
      variant="ghost"
      class="w-10 aspect-square p-0! flex items-center justify-center rounded-lg {activePanel ===
      item.id
        ? 'bg-white/20'
        : ''}"
      onclick={() => onPanelToggle(item.id)}
    >
      {@const Icon = item.icon}
      <Icon size={14} />
    </Button>
  {/each}

  <!-- Notifications panel -->
  <Notifications />
</div>
