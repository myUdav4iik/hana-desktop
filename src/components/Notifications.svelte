<script lang="ts">
  import { Bell, X, Trash2 } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import { cn } from "$lib/utils";
  import gsap from "gsap";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import NotificationItem from "./NotificationItem.svelte";
  import type { Notification } from "$lib/notifications";

  let notificationsOpen = $state(false);
  let notificationPanel: HTMLDivElement;
  let notificationsContent: HTMLDivElement;
  let toggleButton: HTMLDivElement;
  let notifications = $state<Notification[]>([]);

  async function loadNotifications() {
      notifications = await invoke("get_notifications");
  }

  async function clearNotifications() {
      await invoke("clear_notifications");
      notifications = [];
  }
  
  async function markAsRead(id: string) {
      // Optimistic update
      const n = notifications.find(n => n.id === id);
      if (n && !n.read) {
          n.read = true;
          await invoke("mark_as_read", { id });
      }
  }

  function handleDismiss(id: string) {
      notifications = notifications.filter(n => n.id !== id);
  }

  onMount(() => {
    loadNotifications();
    
    // Listen for new notifications
    const unlistenPromise = listen<Notification>("notification-added", (event) => {
      // Add to start of list
      notifications = [event.payload, ...notifications];
    });

    return async () => {
      const unlisten = await unlistenPromise;
      unlisten();
    }
  });

  $effect(() => {
    if (notificationPanel && toggleButton) {
      if (notificationsOpen) {
        gsap.to(notificationPanel, {
          width: "24rem",
          height: "28rem",
          duration: 0.7,
          ease: "elastic.out(0.4, 0.6)",
        });
        gsap.to(notificationsContent, {
          opacity: 1,
          delay: 0.2,
          duration: 0.3,
          ease: "elastic.out(0.4, 0.6)",
        });
        gsap.to(toggleButton, {
          top: "0.5rem",
          right: "0.5rem",
          duration: 0.4,
          ease: "power2.out",
        });
      } else {
        gsap.to(notificationPanel, {
          width: "2.5rem",
          height: "2.5rem",
          duration: 0.7,
          ease: "elastic.out(0.4, 0.6)",
        });
        gsap.to(notificationsContent, {
          opacity: 0,
          duration: 0.3,
          ease: "elastic.out(0.4, 0.6)",
        });
        gsap.to(toggleButton, {
          top: "0rem",
          right: "0rem",
          duration: 0.2,
          ease: "power2.in",
        });
      }
    }
  });
  
  let unreadCount = $derived(notifications.filter(n => !n.read).length);
</script>

<div
  bind:this={notificationPanel}
  class={cn(
    "fixed z-20 bottom-2 left-2 rounded-lg transition-[background-color,box-shadow,backdrop-filter] duration-400 flex flex-col",
    notificationsOpen
      ? "bg-dialog/80 backdrop-blur-lg shadow-2xl border border-white/10"
      : "bg-titlebar-background",
  )}
  style="width: 2.5rem; height: 2.5rem;"
>
  <!-- Main content container -->
  <div
    bind:this={notificationsContent}
    class={cn("flex flex-col h-full w-full", notificationsOpen ? "" : "pointer-events-none")}
  >
    <!-- Header -->
    <div class="h-14 px-2 box-border flex-none flex items-center justify-between">
      <div class="flex items-baseline gap-2">
          <span class="font-semibold ml-1 text-lg">Notifications</span>
          {#if unreadCount > 0}
            <span class="text-xs font-bold text-blue-400">{unreadCount} new</span>
          {/if}
      </div>
    </div>
    
    <!-- List -->
    <div class="flex-1 overflow-y-auto scrollbar-hide min-h-0 p-2 box-border flex flex-col gap-2">
        {#if notifications.length === 0}
            <div class="flex flex-col items-center justify-center h-full text-muted-foreground/50 py-10">
                <Bell size={32} class="mb-2 opacity-20" />
                <p class="text-sm">No notifications</p>
            </div>
        {/if}
        
        {#each notifications as notification (notification.id)}
            <NotificationItem 
                {notification} 
                onMarkAsRead={markAsRead}
                onDismiss={handleDismiss}
            />
        {/each}
    </div>
    
    <!-- Footer -->
    {#if notifications.length > 0}
        <div class="flex-none p-2 mt-2 border-t border-white/5 flex justify-end">
            <Button variant="ghost" size="sm" class="h-8 text-xs text-muted-foreground hover:text-white gap-2" onclick={clearNotifications}>
                <Trash2 size={12} />
                Clear all
            </Button>
        </div>
    {/if}
  </div>
  
  <!-- The toggle button overlay -->
  <div class="absolute top-0 right-0 p-0 m-0 w-10 h-10" bind:this={toggleButton}>
      <Button
        variant="ghost"
        class="w-10 h-10 p-0! flex items-center justify-center rounded-lg relative"
        onclick={() => (notificationsOpen = !notificationsOpen)}
      >
        <div
          class="absolute flex items-center justify-center transition-all duration-300 ease-in-out"
          style="opacity: {notificationsOpen
            ? 0
            : 1}; transform: scale({notificationsOpen
            ? 0
            : 1}) rotate({notificationsOpen ? 90 : 0}deg);"
        >
          <!-- Badge -->
          {#if unreadCount > 0}
              <div class="absolute -top-1 -right-1 z-10">
                <span class="relative flex size-2">
                  <span class="animate-ping absolute inline-flex h-full w-full rounded-full bg-blue-500 opacity-75"></span>
                  <span class="relative inline-flex rounded-full size-2 bg-blue-500"></span>
                </span>
              </div>
          {/if}
          <Bell size={18} />
        </div>
        <div
          class="absolute flex items-center justify-center transition-all duration-300 ease-in-out"
          style="opacity: {notificationsOpen
            ? 1
            : 0}; transform: scale({notificationsOpen
            ? 1
            : 0}) rotate({notificationsOpen ? 0 : -90}deg);"
        >
          <X size={18} />
        </div>
      </Button>
  </div>
</div>
