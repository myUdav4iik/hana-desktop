<script lang="ts">
  import { Info, CircleCheck, TriangleAlert } from "@lucide/svelte";
  import { cn } from "$lib/utils";
  import type { Notification } from "$lib/notifications";
  import { fly } from "svelte/transition";
  import gsap from "gsap";

  interface Props {
    notification: Notification;
    onMarkAsRead: (id: string) => void;
    onDismiss: (id: string) => void;
  }

  let { notification, onMarkAsRead, onDismiss }: Props = $props();

  let element: HTMLDivElement;
  let translateX = $state(0);
  let isDragging = $state(false);
  let opacity = $state(1);

  const DISMISS_THRESHOLD = 100;

  function handleWheel(e: WheelEvent) {
    if (Math.abs(e.deltaX) > Math.abs(e.deltaY)) {
      // Horizontal scroll
      if (Math.abs(e.deltaX) > 2) {
        if (!isDragging && e.deltaX > 0) isDragging = true;

        if (isDragging) {
          // deltaX positive means scrolling right (content moves left)
          // We want to move content left, so subtract deltaX
          translateX -= e.deltaX;

          // Clamp: prevent sliding right (translateX > 0)
          if (translateX > 0) translateX = 0;

          opacity = Math.max(
            0,
            1 - Math.abs(translateX) / (DISMISS_THRESHOLD * 2),
          );
          e.preventDefault();
        }
      }
    }
  }

  let wheelTimeout: ReturnType<typeof setTimeout>;

  $effect(() => {
    if (isDragging) {
      clearTimeout(wheelTimeout);
      wheelTimeout = setTimeout(() => {
        handleDragEnd();
      }, 150);
    }
  });

  // Touch handling
  let startX = 0;

  function handleTouchStart(e: TouchEvent) {
    startX = e.touches[0].clientX;
    isDragging = true;
  }

  function handleTouchMove(e: TouchEvent) {
    if (!isDragging) return;
    const currentX = e.touches[0].clientX;
    const diff = currentX - startX;

    // Only allow left swipe
    if (diff < 0) {
      translateX = diff;
      opacity = Math.max(0, 1 - Math.abs(translateX) / (DISMISS_THRESHOLD * 2));
    }
  }

  function handleTouchEnd() {
    handleDragEnd();
  }

  function handleDragEnd() {
    isDragging = false;
    if (translateX < -DISMISS_THRESHOLD) {
      // Dismiss animation
      gsap.to(element, {
        x: -element.offsetWidth,
        opacity: 0,
        height: 0,
        marginBottom: 0,
        paddingTop: 0,
        paddingBottom: 0,
        borderWidth: 0,
        duration: 0.3,
        ease: "power2.in",
        onComplete: () => {
          onDismiss(notification.id);
        },
      });
    } else {
      // Snap back
      gsap.to(element, {
        x: 0,
        opacity: notification.read ? 0.7 : 1, // Restore transparency based on read status
        duration: 0.3,
        ease: "elastic.out(1, 0.9)",
        onUpdate: () => {
          // Keep svelte state in sync if needed, mostly visual
          translateX = Number(gsap.getProperty(element, "x"));
          opacity = Number(gsap.getProperty(element, "opacity"));
        },
        onComplete: () => {
          translateX = 0;
          // opacity will be handled by class binding usually, but we set style opacity
          // Let's reset style opacity to use class opacity
          element.style.opacity = "";
          opacity = 1;
        },
      });
    }
  }

  function handleClick() {
    if (translateX === 0) {
      onMarkAsRead(notification.id);
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  bind:this={element}
  class={cn(
    "relative p-3 rounded-lg border flex gap-3 transition-colors hover:bg-white/5 cursor-pointer overflow-hidden touch-pan-y",
    notification.read
      ? "bg-transparent border-transparent opacity-70"
      : "bg-card/40 border-white/5",
  )}
  style:transform={`translateX(${translateX}px)`}
  style:opacity={isDragging ? opacity : undefined}
  onwheel={handleWheel}
  ontouchstart={handleTouchStart}
  ontouchmove={handleTouchMove}
  ontouchend={handleTouchEnd}
  onclick={handleClick}
  in:fly={{ y: 20, duration: 300 }}
>
  <div class="mt-0.5 shrink-0">
    {#if notification.severity === "error"}
      <div class="text-red-400 bg-red-400/10 p-1.5 rounded-full">
        <TriangleAlert size={14} />
      </div>
    {:else if notification.severity === "warning"}
      <div class="text-yellow-400 bg-yellow-400/10 p-1.5 rounded-full">
        <TriangleAlert size={14} />
      </div>
    {:else if notification.severity === "success"}
      <div class="text-green-400 bg-green-400/10 p-1.5 rounded-full">
        <CircleCheck size={14} />
      </div>
    {:else}
      <div class="text-blue-400 bg-blue-400/10 p-1.5 rounded-full">
        <Info size={14} />
      </div>
    {/if}
  </div>

  <div class="flex-1 min-w-0">
    <div class="flex justify-between items-start gap-2">
      <h4
        class={cn(
          "text-sm font-medium leading-none mb-1.5 truncate",
          !notification.read && "text-white",
        )}
      >
        {notification.title}
      </h4>
      <span
        class="relative text-[10px] text-muted-foreground whitespace-nowrap shrink-0"
      >
        <!-- TODO: Debate whether this badge is necessary -->
        {#if !notification.read}
          <div
            class="absolute -left-3 size-1.5 top-1 rounded-full bg-blue-500"
          ></div>
        {/if}
        {new Date(notification.timestamp).toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
        })}
      </span>
    </div>
    <p class="text-xs text-muted-foreground leading-snug break-words">
      {notification.message}
    </p>
  </div>
</div>
