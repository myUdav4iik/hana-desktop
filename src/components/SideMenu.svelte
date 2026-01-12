<script lang="ts">
  import { Pin } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import { isResizingState, platformState } from "../states/misc.svelte";
  import { cn } from "$lib/utils";
  import { sidebarViews, getPreference, setPreference } from "$lib/misc";
  import { onMount } from "svelte";
  import { sideMenuPinnedState } from "../states/misc.svelte";

  let {
    activePanel,
    onClose,
    width = $bindable(320),
  }: {
    activePanel: string | null;
    onClose: () => void;
    width: number;
  } = $props();

  const isLinux = platformState.value === "linux"; // We need to disable some effects on Linux due to performance issues with WebKitGTK

  // Keep track of the last active panel to maintain position during close animation
  let lastActivePanel = $state<string | null>(null);

  $effect(() => {
    if (activePanel) {
      lastActivePanel = activePanel;
    }
  });

  let panelWidth = $state(width);

  onMount(async () => {
    let saved = await getPreference("sideMenu-width");
    if (typeof saved === "number") {
      width = saved;
      panelWidth = saved;
    }
  });

  function onPin() {
    sideMenuPinnedState.value = !sideMenuPinnedState.value;
    setPreference("sideMenuPinned", sideMenuPinnedState.value);
  }

  function startResizing(e: MouseEvent) {
    isResizingState.set(true);
    const startX = e.clientX;
    const startWidth = panelWidth;

    function handleMouseMove(e: MouseEvent) {
      const newWidth = startWidth + (e.clientX - startX);
      if (newWidth >= 240 && newWidth <= 610) {
        panelWidth = newWidth;
        width = newWidth;
      }
    }

    function handleMouseUp() {
      window.removeEventListener("mousemove", handleMouseMove);
      window.removeEventListener("mouseup", handleMouseUp);
      setPreference("sideMenu-width", panelWidth);
      isResizingState.set(false);
    }

    window.addEventListener("mousemove", handleMouseMove);
    window.addEventListener("mouseup", handleMouseUp);
  }

  // Calculate the vertical offset based on active panel
  const getPanelTranslateY = $derived(() => {
    const panelToUse = activePanel || lastActivePanel;
    if (!panelToUse) return 0;
    const index = sidebarViews.findIndex((view) => view.id === panelToUse);
    return index >= 0 ? (-index / sidebarViews.length) * 100 : 0;
  });
</script>

<div class={cn("absolute top-0 bottom-0 flex items-center z-50 group", activePanel ? "visible" : "invisible")} style="left: {panelWidth + (sideMenuPinnedState.value ? 2 : 6)}px;">
  <div
    class="w-[5px] rounded-[5px] h-18 cursor-ew-resize group-hover:bg-muted-foreground/20 active:bg-muted-foreground/40 transition-colors"
    onmousedown={startResizing}
    role="separator"
    aria-orientation="vertical"
  ></div>
</div>

<!-- the translate here when the sidepanel is incremented by 1.3rem because theres the inset which accounts for 0.5rem on both sides and then some because the sidepanel is blurred -->
<div
  class={cn(
    "absolute overflow-hidden rounded-xl bg-titlebar-background backdrop-blur-sm z-10 transform-gpu",
    sideMenuPinnedState.value ?  "inset-0 bg-background" : "inset-2",
    activePanel
      ? ""
      : "-translate-x-[calc(100%+1.3rem)] scale-80 " +
          (isLinux ? "opacity-0" : "blur-xl"),
    isResizingState.value ? "" : "transition-all duration-300"
  )}
  style="width: {panelWidth}px"
>
  <div
    class={cn(
      "flex items-center border-b justify-between p-4",
      isLinux ? "bg-titlebar-background" : "backdrop-blur-sm"
    )}
  >
    <h2 class="text-lg font-semibold">
      {sidebarViews.find((view) => view.id === (lastActivePanel || "hosts"))
        ?.title || lastActivePanel}
    </h2>
    <Button
      variant={sideMenuPinnedState.value ?  "secondary" : "ghost"}
      class="w-8 h-8 p-0 flex items-center justify-center"
      onclick={onPin}
    >
      <Pin size={16} />
    </Button>
  </div>

  <div class="relative -z-10" style="height: calc(100% - 4rem);">
    <div
      class={cn("transform-gpu", isResizingState.value ? "" : "transition-transform duration-300 ease-in-out")}
      style="transform: translateY({getPanelTranslateY()}%);"
    >
      {#each sidebarViews as panel, index}
        <div class={cn("overflow-y-auto", sideMenuPinnedState.value ?  "h-[calc(100vh-7.3rem)]" : "h-[calc(100vh-8.3rem)]", isResizingState.value ? "" : "transition-[height] duration-300")}>
          {#if panel.component}
            {@const PanelComponent = panel.component}
            <PanelComponent isPinned={sideMenuPinnedState.value} />
          {/if}
        </div>
        <div class="h-16"></div>
      {/each}
    </div>
  </div>
</div>
