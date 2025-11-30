<script lang="ts">
  import Logo from "../../components/ui/Logo.svelte";
  import Button from "../../components/ui/Button.svelte";
  import { goto } from "$app/navigation";
  import { onMount, onDestroy } from "svelte";
  import { startOAuthLogin, setupOAuthListeners, debugTriggerOAuthCallback, type UserInfo } from "$lib/auth";
  import { LazyStore } from "@tauri-apps/plugin-store";
  import { syncCloudVaults } from "$lib/vault-service";

  let currentStep = 0;
  let isTransitioning = false;
  let isLoggingIn = false;
  let loginError = "";
  let cleanupListeners: (() => void) | null = null;
  let showDebugInput = false;
  let debugCallbackUrl = "";

  const steps = [
    {
      id: "welcome",
      title: "Welcome to Hana",
      subtitle: "The future of SSH awaits",
      description: "Get started with Hana in just a few steps",
    },
    {
      id: "login",
      title: "Sign in",
      // subtitle: "Sync your settings across devices",
      description: "Use your Hana account to enable cloud features, sync and collaboration",
    },
    {
      id: "sync-settings",
      title: "Configure Sync Settings",
      subtitle: "Customize your synchronization",
      description: "Choose how you want your SSH connections and settings to be synchronized",
    },
  ];

  function nextStep() {
    if (currentStep < steps.length - 1) {
      isTransitioning = true;
      setTimeout(() => {
        currentStep++;
        isTransitioning = false;
      }, 300);
    }
  }

  function prevStep() {
    if (currentStep > 0) {
      isTransitioning = true;
      setTimeout(() => {
        currentStep--;
        isTransitioning = false;
      }, 300);
    }
  }

  function goToApp() {
    onFinishOnboarding();
    goto("/app");
  }

  function skipOnboarding() {
    onFinishOnboarding();
    goto("/app");
  }

  const store = new LazyStore('store.json');

  async function onFinishOnboarding() {
    await store.set("initialized", true);
  }

  async function logIn() {
    try {
      isLoggingIn = true;
      loginError = "";

      // Start OAuth login flow - opens browser
      await startOAuthLogin();

      // The OAuth callback will be handled by the listeners
    } catch (error) {
      console.error("Failed to start login:", error);
      loginError = error instanceof Error ? error.message : String(error);
      isLoggingIn = false;
    }
  }

  async function handleOAuthSuccess(userInfo: UserInfo) {
    console.log("[SUCCESS] OAuth login successful:", userInfo);
    isLoggingIn = false;
    loginError = "";

    // Sync cloud vaults in the background
    try {
      console.log("[VAULTS] Syncing cloud vaults...");
      const syncedIds = await syncCloudVaults();
      console.log(`[VAULTS] Synced ${syncedIds.length} cloud vaults`);
    } catch (error) {
      console.error("[VAULTS] Failed to sync cloud vaults:", error);
      // Don't block onboarding if vault sync fails
    }

    // Move to next step or go to app
    nextStep();
  }

  function handleOAuthError(error: string) {
    console.error("[ERROR] OAuth error:", error);
    loginError = error;
    isLoggingIn = false;
  }

  async function handleDebugCallback() {
    if (!debugCallbackUrl.trim()) {
      loginError = "Please enter a callback URL";
      return;
    }

    try {
      isLoggingIn = true;
      loginError = "";
      console.log("[DEBUG] Triggering debug callback with URL:", debugCallbackUrl);
      await debugTriggerOAuthCallback(debugCallbackUrl);
      console.log("[DEBUG] Debug callback command completed successfully");
      // The OAuth callback will be handled by the listeners
      debugCallbackUrl = "";
    } catch (error) {
      console.error("[ERROR] Failed to trigger debug callback:", error);
      loginError = error instanceof Error ? error.message : String(error);
      isLoggingIn = false;
    }
  }

  function handleKeyDown(event: KeyboardEvent) {
    // Toggle debug input with Cmd+Shift+D (macOS) or Ctrl+Shift+D (Windows/Linux)
    if ((event.metaKey || event.ctrlKey) && event.shiftKey && event.key.toLowerCase() === 'd') { // converting to lowercase for compatibility (WebKit uses lowercase while Chromium uses uppercase)
      event.preventDefault();
      showDebugInput = !showDebugInput;
      if (!showDebugInput) {
        debugCallbackUrl = "";
      }
    }
  }

  onMount(() => {
    // Setup OAuth callback listeners
    cleanupListeners = setupOAuthListeners(handleOAuthSuccess, handleOAuthError);

    // Add keyboard shortcut listener
    window.addEventListener('keydown', handleKeyDown);
  });

  onDestroy(() => {
    // Cleanup listeners when component is destroyed
    if (cleanupListeners) {
      cleanupListeners();
    }

    // Remove keyboard shortcut listener (guard for SSR / environments without window)
    if (typeof window !== 'undefined') {
      window.removeEventListener('keydown', handleKeyDown);
    }
  });
</script>

<style>
  @keyframes fadeIn {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @keyframes fadeOut {
    from {
      opacity: 1;
      transform: translateY(0);
    }
    to {
      opacity: 0;
      transform: translateY(-10px);
    }
  }

  .step-content {
    animation: fadeIn 0.3s ease-in-out forwards;
  }

  .step-content.transitioning {
    animation: fadeOut 0.3s ease-in-out forwards;
  }

  .dot {
    transition: background-color 0.3s ease-in-out;
  }

  .dot.active {
    background-color: var(--primary);
  }

  .dot.inactive {
    background-color: #4a4a4a;
  }
</style>

<div class="absolute inset-0 h-10 z-50" data-tauri-drag-region>
  <!-- Title bar area for dragging the window -->
</div>

<div
  class="flex flex-col items-center justify-center h-screen bg-background relative"
  data-tauri-drag-region
>
  <!-- Step Content -->
  <div
    class="step-content"
    class:transitioning={isTransitioning}
    style="width: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center;"
  >
    <h1 class="text-3xl font-light text-center">{steps[currentStep].title}</h1>
    <p class="mt-4 text-center text-muted-foreground">{steps[currentStep].subtitle}</p>
    <p class="mt-2 text-center text-sm text-muted-foreground max-w-sm">{steps[currentStep].description}</p>

    <!-- Step-specific content -->
    {#if currentStep === 0}
      <div class="mt-8 flex gap-4 items-center">
        <Button variant="primary" onclick={nextStep}>Get Started</Button>
        <Button variant="ghost" onclick={skipOnboarding}>Skip for now</Button>
      </div>
    {:else if currentStep === 1}
      <div class="mt-8 w-full max-w-sm">
        {#if loginError}
          <div class="mb-4 p-3 rounded-lg bg-red-500/10 border border-red-500/30 text-red-400 text-sm">
            {loginError}
          </div>
        {/if}

        {#if isLoggingIn}
          <div class="mb-4 p-3 rounded-lg bg-blue-500/10 border border-blue-500/30 text-blue-400 text-sm">
            Waiting for authorization in browser...
          </div>
        {/if}

        {#if showDebugInput}
          <div class="mb-4 p-4 rounded-lg bg-yellow-500/10 border border-yellow-500/30">
            <div class="text-yellow-400 text-xs font-semibold mb-2">DEBUG MODE (Cmd+Shift+D to hide)</div>
            <div class="text-xs text-yellow-400/80 mb-3">
              Paste the callback URL from your browser (starts with hanassh:// or hanassh-dev://)
            </div>
            <input
              type="text"
              bind:value={debugCallbackUrl}
              placeholder="hanassh-dev://callback?code=...&state=..."
              class="w-full px-3 py-2 rounded bg-background border border-border text-sm mb-2"
              onkeydown={(e) => {
                if (e.key === 'Enter') {
                  handleDebugCallback();
                }
              }}
            />
            <Button
              variant="primary"
              onclick={handleDebugCallback}
              class="w-full text-sm"
              disabled={isLoggingIn || !debugCallbackUrl.trim()}
            >
              Trigger Callback
            </Button>
          </div>
        {:else}
          <div class="mb-4 text-xs text-muted-foreground text-center">
            Tip: Press Cmd+Shift+D to enable debug mode for manual callback
          </div>
        {/if}

        <div class="flex gap-4 items-center">
          <Button
            variant="primary"
            onclick={logIn}
            class="flex-1"
            disabled={isLoggingIn}
          >
            {isLoggingIn ? "Waiting for browser..." : "Continue in browser"}
          </Button>
          <Button variant="ghost" onclick={prevStep} disabled={isLoggingIn}>Back</Button>
        </div>
      </div>
    {:else if currentStep === 2}
      <div class="mt-8 w-full max-w-sm">
        <div class="space-y-4">
          <label class="flex items-center gap-3 cursor-pointer">
            <input type="checkbox" checked class="w-4 h-4" />
            <span class="text-sm">Enable cloud synchronization</span>
          </label>
          <label class="flex items-center gap-3 cursor-pointer">
            <input type="checkbox" checked class="w-4 h-4" />
            <span class="text-sm">Auto-sync SSH keys</span>
          </label>
          <label class="flex items-center gap-3 cursor-pointer">
            <input type="checkbox" class="w-4 h-4" />
            <span class="text-sm">Sync connection history</span>
          </label>
          <label class="flex items-center gap-3 cursor-pointer">
            <input type="checkbox" checked class="w-4 h-4" />
            <span class="text-sm">Enable automatic backups</span>
          </label>
        </div>
        <div class="mt-6 flex gap-4 items-center">
          <Button variant="primary" onclick={goToApp} class="flex-1">Complete Setup</Button>
          <Button variant="ghost" onclick={prevStep}>Back</Button>
        </div>
      </div>
    {/if}
  </div>

  <!-- Step Indicators -->
  <div class="absolute bottom-8 left-1/2 transform -translate-x-1/2 flex gap-2">
    {#each steps as _, index}
      <button
        class="dot w-2 h-2 rounded-full transition-all duration-300"
        class:active={index === currentStep}
        class:inactive={index !== currentStep}
        onclick={() => {
          if (index !== currentStep) {
            isTransitioning = true;
            setTimeout(() => {
              currentStep = index;
              isTransitioning = false;
            }, 300);
          }
        }}
        aria-label={`Go to step ${index + 1}`}
      />
    {/each}
  </div>
</div>