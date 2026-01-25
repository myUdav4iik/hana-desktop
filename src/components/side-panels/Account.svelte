<script lang="ts">
  import { goto } from "$app/navigation";
  import {
    getUserInfo,
    fetchFreshUserInfo,
    type UserInfo,
    validateSession,
    startOAuthLogin,
    setupOAuthListeners,
    logout,
  } from "$lib/auth";
  import { openURL } from "$lib/misc";
  import { onDestroy, onMount } from "svelte";
  import { fade } from "svelte/transition";
  import Button from "../ui/Button.svelte";

  // Props
  let { isPinned = false }: { isPinned?: boolean } = $props();

  let userInfo = $state<UserInfo | null>(null);
  let isLoggedIn = $state<boolean>(false);
  let isRefreshing = $state(false);
  let cleanupListeners: (() => void) | null = null;

  $effect(() => {
    loadUserInfo();
    validateSession().then((loggedIn) => {
      isLoggedIn = loggedIn;
    });
  });

  onMount(async () => {
    // Setup OAuth listeners
    cleanupListeners = await setupOAuthListeners(
      handleOAuthSuccess,
      handleOAuthError
    );
  });

  onDestroy(() => {
    if (cleanupListeners) {
      cleanupListeners();
    }
  });

  async function handleOAuthSuccess(info: UserInfo) {
    console.log("[SUCCESS] OAuth login successful:", info);
    userInfo = info;
    isLoggedIn = true;
    // Notify other components of login state change
    window.dispatchEvent(new CustomEvent('login-state-changed', { detail: { isLoggedIn: true } }));
  }

  function handleOAuthError(error: string) {
    console.error("[ERROR] OAuth login failed:", error);
  }

  async function loadUserInfo() {
    try {
      // First load from cache for instant display
      const cachedInfo = await getUserInfo();
      userInfo = cachedInfo;

      // Then fetch fresh data in background to update cache
      refreshUserInfo();
    } catch (error) {
      console.error("Failed to load user info:", error);
    }
  }

  async function refreshUserInfo() {
    try {
      isRefreshing = true;
      const freshInfo = await fetchFreshUserInfo();
      userInfo = freshInfo;
    } catch (error) {
      console.error("Failed to refresh user info:", error);
      logout();
      // if (typeof error === "string" && error.includes("invalid_token")) {
      //   goto("/onboarding");
      // }
      // Keep the cached data if refresh fails
    } finally {
      isRefreshing = false;
    }
  }

  async function handleLogout() {
    try {
      await logout();
      userInfo = null;
      isLoggedIn = false;
      // Notify other components of login state change
      window.dispatchEvent(new CustomEvent('login-state-changed', { detail: { isLoggedIn: false } }));
    } catch (error) {
      console.error("Failed to logout:", error);
    }
  }
</script>

<div class="text-muted-foreground h-[calc(100%-4rem)] pt-2 overflow-hidden">
  <div class="space-y-4 h-full relative">
    {#if userInfo && isLoggedIn}
      <div class="text-center mb-4 flex flex-col items-center gap-2 absolute inset-0" in:fade={{ duration: 200, delay: 150 }} out:fade={{ duration: 150 }}>
        <span class="font-bold text-lg">You're signed in as</span>
        <img
          src={userInfo.picture}
          alt="User"
          class="w-16 h-16 rounded-full object-cover"
        />
        <span class="text-sm">{userInfo.email}</span>
        <div class="flex items-center gap-2 mt-4">
          <Button
            class="text-sm"
            onclick={() => openURL("https://hanassh.com/account")}
            >Manage Account</Button
          >
          <Button
            variant="ghost"
            class="text-sm text-muted-foreground"
            onclick={handleLogout}
            >Sign Out</Button
          >
        </div>
      </div>
      <!-- <div class="p-3 bg-zinc-800 rounded-lg">
        <div class="text-sm text-zinc-500 mb-1">E-mail</div>
        <div class="font-medium">{userInfo.email}</div>
      </div>
      <div class="p-3 bg-zinc-800 rounded-lg">
        <div class="font-medium">Username: {userInfo.name}</div>
        <div class="text-sm text-zinc-500">Email: {userInfo.email}</div>
      </div> -->
    {:else if isLoggedIn}
      <div class="absolute inset-0 flex items-center justify-center" in:fade={{ duration: 150 }} out:fade={{ duration: 150 }}>Loading account information...</div>
    {:else}
      <div class="h-full flex items-center justify-center flex-col gap-4 absolute inset-0" in:fade={{ duration: 200, delay: 150 }} out:fade={{ duration: 150 }}>
        <p>You are not logged in to Hana Cloud</p>
        <Button onclick={() => startOAuthLogin()}
          >Authenticate in browser</Button
        >
      </div>
    {/if}
  </div>
</div>
