<script lang="ts">
  import { sidebarViews } from "$lib/misc";
  import { Bell, X } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import { cn } from "$lib/utils";
  import { gsap } from "gsap";

  let {
    activePanel,
    onPanelToggle,
  }: {
    activePanel: string | null;
    onPanelToggle: (panelId: string) => void;
  } = $props();

  let notificationsOpen = $state(false);
  let notificationPanel: HTMLDivElement;
  let notificationContent: HTMLDivElement;

  $effect(() => {
    if (notificationPanel && notificationContent) {
      if (notificationsOpen) {
        gsap.to(notificationPanel, {
          width: "28rem",
          height: "24rem",
          duration: 0.5,
          ease: "elastic.out(0.4, 0.6)",
        });
        gsap.to(notificationContent, {
          padding: "0.5rem",
          duration: 0.4,
          ease: "power2.out",
        });
      } else {
        gsap.to(notificationPanel, {
          width: "2.5rem",
          height: "2.5rem",
          duration: 0.5,
          ease: "elastic.out(0.4, 0.6)",
        });
        gsap.to(notificationContent, {
          padding: "0rem",
          duration: 0.4,
          ease: "power2.in",
        });
      }
    }
  });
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
  <div 
    bind:this={notificationPanel}
    class={cn("fixed z-20 bottom-2 left-2 rounded-lg overflow-hidden transition-[background-color,box-shadow,backdrop-filter]", notificationsOpen ? "bg-dialog backdrop-blur-lg shadow-xl" : "bg-titlebar-background")}
    style="width: 2.5rem; height: 2.5rem;"
  >
    <div 
      bind:this={notificationContent}
      class="w-md flex flex-col absolute right-0 top-0"
      style="padding: 0rem;"
    >
      <div class="h-10 flex items-center justify-between">
        <span class="font-semibold ml-2 text-lg">Notifications</span>
        <Button
          variant="ghost"
          class="w-10 h-10 p-0! flex items-center justify-center rounded-lg relative"
          onclick={() => (notificationsOpen = !notificationsOpen)}
        >
          <div
            class="absolute flex items-center justify-center transition-all duration-300 ease-in-out"
            style="opacity: {notificationsOpen ? 0 : 1}; transform: scale({notificationsOpen
              ? 0
              : 1}) rotate({notificationsOpen ? 90 : 0}deg);"
          >
            <div class="rounded-full size-2 bg-blue-500 absolute -top-1 -right-1">
              <div class="absolute size-full rounded-full bg-blue-500 animate-ping"></div>
            </div>
            <Bell size={14} />
          </div>
          <div
            class="absolute flex items-center justify-center transition-all duration-300 ease-in-out"
            style="opacity: {notificationsOpen ? 1 : 0}; transform: scale({notificationsOpen
              ? 1
              : 0}) rotate({notificationsOpen ? 0 : -90}deg);"
          >
            <X size={14} />
          </div>
        </Button>
      </div>
      <div class="mt-2">

      </div>
    </div>
  </div>
</div>
