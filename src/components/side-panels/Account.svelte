<script lang="ts">
  import { goto } from "$app/navigation";
  import { getUserInfo, fetchFreshUserInfo, type UserInfo } from "$lib/auth";
  import { openURL } from "$lib/misc";
  import Button from "../ui/Button.svelte";

  let userInfo = $state<UserInfo | null>(null);
  let isRefreshing = $state(false);

  $effect(() => {
    loadUserInfo();
  });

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
      if (typeof error === "string" && error.includes("invalid_token")) {
        goto("/onboarding");
        // Handle invalid token case, e.g., prompt re-authentication
      }
      // Keep the cached data if refresh fails
    } finally {
      isRefreshing = false;
    }
  }
</script>

<div class="text-zinc-400">
  <div class="space-y-4">
    {#if userInfo}
    <div class="text-center mb-4 flex flex-col items-center gap-2">
      <span class="font-bold text-lg">You're signed in as</span>
      <img src={userInfo.picture} alt="User" class="w-16 h-16 rounded-full object-cover" />
      <span class="text-sm">{userInfo.email}</span>
      <Button class="mt-4 text-sm" onclick={() => openURL("https://hanassh.com/account")}>Manage Account</Button>
    </div>
      <!-- <div class="p-3 bg-zinc-800 rounded-lg">
        <div class="text-sm text-zinc-500 mb-1">E-mail</div>
        <div class="font-medium">{userInfo.email}</div>
      </div>
      <div class="p-3 bg-zinc-800 rounded-lg">
        <div class="font-medium">Username: {userInfo.name}</div>
        <div class="text-sm text-zinc-500">Email: {userInfo.email}</div>
      </div> -->
    {:else}
      <div>Loading account information...</div>
    {/if}
  </div>
</div>
