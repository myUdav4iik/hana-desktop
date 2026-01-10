<script lang="ts">
  import { Dialog } from "bits-ui";
  import { fade } from "svelte/transition";
  import { quintOut } from "svelte/easing";
  import { X } from "@lucide/svelte";
  import { cn } from "$lib/utils";

  let {
    open = $bindable(false),
    title = "",
    size = "md",
    closeOnOutsideClick = true,
    class: className = "",
    onclose,
    children,
    footer,
    ...restProps
  } = $props<{
    open?: boolean;
    title?: string;
    size?: "sm" | "md" | "lg" | "xl";
    closeOnOutsideClick?: boolean;
    class?: string;
    onclose?: () => void;
    children?: import("svelte").Snippet;
    footer?: import("svelte").Snippet;
  }>();

  function handleOpenChange(isOpen: boolean) {
    if (!isOpen && onclose && open) {
      // Only call onclose if we are actually closing (open was true)
      onclose();
    }
    open = isOpen;
  }

  const sizeClasses: Record<string, string> = {
    sm: "max-w-sm",
    md: "max-w-md",
    lg: "max-w-lg",
    xl: "max-w-xl",
  };

  type TransitionParams = {
    y?: number;
    x?: number;
    start?: number;
    duration?: number;
  };

  function scaleConversion(
    value: number,
    [minSrc, maxSrc]: number[],
    [minDst, maxDst]: number[]
  ) {
    return minDst + ((value - minSrc) * (maxDst - minDst)) / (maxSrc - minSrc);
  }

  function flyAndScale(
    node: Element,
    params: TransitionParams = { y: -8, x: 0, start: 0.95, duration: 150 }
  ) {
    const style = getComputedStyle(node);
    const transform = style.transform === "none" ? "" : style.transform;

    return {
      duration: params.duration ?? 200,
      delay: 0,
      css: (t: number) => {
        const y = scaleConversion(t, [0, 1], [params.y ?? -8, 0]);
        const x = scaleConversion(t, [0, 1], [params.x ?? 0, 0]);
        const scale = scaleConversion(t, [0, 1], [params.start ?? 0.95, 1]);

        return `
					transform: ${transform} translate3d(${x}px, ${y}px, 0) scale(${scale});
					opacity: ${t};
				`;
      },
      easing: quintOut,
    };
  }
</script>

<Dialog.Root bind:open onOpenChange={handleOpenChange} {...restProps}>
  <Dialog.Portal>
    <Dialog.Overlay forceMount>
      {#snippet child({ props, open })}
        {#if open}
          <div
            {...props}
            transition:fade={{ duration: 200 }}
            class="fixed inset-0 z-50 bg-black/60 backdrop-blur-sm"
          ></div>
        {/if}
      {/snippet}
    </Dialog.Overlay>
    <Dialog.Content
      forceMount
      interactOutsideBehavior={closeOnOutsideClick ? "close" : "ignore"}
    >
      {#snippet child({ props, open })}
        {#if open}
          <div
            {...props}
            transition:flyAndScale={{ start: 0.96, duration: 200, y: 0 }}
            class={cn(
              "fixed left-[50%] top-[50%] z-50 translate-x-[-50%] translate-y-[-50%] w-[calc(100%-2rem)] outline-none",
              "bg-[#1e1e1e] border border-[#333] rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]",
              sizeClasses[size],
              className
            )}
          >
            <!-- Header -->
            <div
              class="flex items-center justify-between px-6 py-4 border-b border-[#333]"
            >
              <Dialog.Title
                class="text-lg font-semibold text-white tracking-tight"
              >
                {title}
              </Dialog.Title>
              <Dialog.Close
                class="text-gray-400 hover:text-white hover:bg-[#333] transition-all p-1.5 rounded-md cursor-pointer flex items-center justify-center"
              >
                <X size={18} />
              </Dialog.Close>
            </div>

            <!-- Content -->
            <div class="p-6 overflow-y-auto text-gray-300">
              {@render children?.()}
            </div>

            <!-- Footer -->
            {#if footer}
              <div
                class="px-6 py-4 bg-[#252525] border-t border-[#333] flex justify-end gap-3"
              >
                {@render footer()}
              </div>
            {/if}
          </div>
        {/if}
      {/snippet}
    </Dialog.Content>
  </Dialog.Portal>
</Dialog.Root>

