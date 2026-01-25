<script lang="ts">
  import Logo from "../../components/ui/Logo.svelte";
  import Button from "../../components/ui/Button.svelte";
  import { goto } from "$app/navigation";
  import { onMount, onDestroy } from "svelte";
  import {
    startOAuthLogin,
    setupOAuthListeners,
    debugTriggerOAuthCallback,
    type UserInfo,
  } from "$lib/auth";
  import { LazyStore } from "@tauri-apps/plugin-store";
  import { cn } from "$lib/utils";
  import Checkbox from "../../components/ui/Checkbox.svelte";

  let currentStep = $state(0);
  let isTransitioning = $state(false);
  let isLoggingIn = $state(false);
  let loginError = $state("");
  let cleanupListeners: (() => void) | null = null;
  let showDebugInput = $state(false);
  let debugCallbackUrl = $state("");
  let isFinished = $state(false);
  let analyticsOptIn = $state(false);

  const steps = [
    {
      id: "welcome",
      title: "Welcome to Hana",
      description: "Do you want to proceed to onboarding or start right away with the default settings, no fuss?",
    },
    {
      id: "login",
      title: "Sign in",
      description:
        "Use your Hana account to enable cloud features",
    },
    {
      id: "analytics",
      title: "Help us improve Hana",
      description:
        "Opt-in to anonymous usage analytics to help us make Hana better",
    }
  ];

  function nextStep() {
    if (currentStep < steps.length - 1) {
      isTransitioning = true;
      setTimeout(() => {
        currentStep++;
        isTransitioning = false;
      }, 300);
    } else {{
      isFinished = true;
      setTimeout(() => {
        onFinishOnboarding();
      }, 500);
    }}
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

  const store = new LazyStore("preferences.json");

  async function onFinishOnboarding() {
    if (analyticsOptIn) {
      await store.set("analyticsOptIn", true);
    } else {
      await store.set("analyticsOptIn", false);
    }

    await store.set("initialized", true);
    goto("/app");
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

    // Move to next step
    nextStep();
  }

  function handleOAuthError(error: string) {
    console.error("[ERROR] OAuth login failed:", error);
    loginError = error;
    isLoggingIn = false;
  }

  async function handleDebugCallback() {
    if (!debugCallbackUrl) return;

    try {
      await debugTriggerOAuthCallback(debugCallbackUrl);
      debugCallbackUrl = "";
    } catch (error) {
      console.error("Failed to trigger debug callback:", error);
    }
  }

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
</script>

<div class={cn("fixed inset-0 z-50 bg-titlebar-background transition-opacity duration-500", isFinished ? "opacity-100 pointer-events-auto" : "opacity-0 pointer-events-none")}>

</div>
<div
  class="min-h-screen bg-background flex flex-col items-center justify-center p-4"
  data-tauri-drag-region
>
  <div class="w-full max-w-md">
    <!-- Logo -->
    <!-- <div class="flex justify-center mb-8">
      <Logo class="size-14" />
    </div> -->

    <div
      class="absolute bottom-16 left-1/2 w-xs -translate-1/2 h-1 bg-secondary"
    >
      <div
        class="h-full bg-primary transition-all duration-300 ease-out"
        style="width: {(currentStep / (steps.length - 1)) * 100}%"
      ></div>
    </div>

    {#if currentStep === 0}
      <!-- Step 1: Welcome -->
      <div class="text-center space-y-4">
        <h1 class="text-3xl font-semibold text-primary">{steps[0].title}</h1>
        <p class="text-muted-foreground">{steps[0].description}</p>
        <Button onclick={nextStep}>Get Started</Button>
        <Button variant="ghost" onclick={onFinishOnboarding}>Skip Onboarding</Button>
      </div>
    {:else if currentStep === 1}
      <!-- Step 2: Login -->
      <div class="text-center space-y-4">
        <h1 class="text-3xl font-semibold text-primary">{steps[1].title}</h1>
        <p class="text-muted-foreground">{steps[1].description}</p>
        {#if loginError}
          <p class="text-red-500">{loginError}</p>
        {/if}
        <Button variant="primary" onclick={logIn} disabled={isLoggingIn}>
          {#if isLoggingIn}
            Signing in...
          {:else}
            Sign in with Hana Account
          {/if}
        </Button>
        <br>
        <Button variant="ghost" onclick={nextStep}>Skip sign in</Button>

        <!-- Debug OAuth Callback Input -->
        <div class="mt-4">
          <button
            class="text-sm text-muted-foreground underline"
            onclick={() => (showDebugInput = !showDebugInput)}
          >
            {#if showDebugInput}Hide Debug Input{:else}Show Debug Input{/if}
          </button>
          {#if showDebugInput}
            <div class="mt-2 space-y-2">
              <input
                type="text"
                placeholder="Enter OAuth Callback URL"
                bind:value={debugCallbackUrl}
                class="w-full p-2 border border-secondary rounded bg-background text-primary"
              />
              <Button
                onclick={handleDebugCallback}
                disabled={!debugCallbackUrl}
              >
                Trigger Debug Callback
              </Button>
            </div>
          {/if}
        </div>
      </div>
      {:else if currentStep === 2}
      <!-- Step 3: Analytics -->
      <div class="text-center space-y-4">
        <h1 class="text-3xl font-semibold text-primary">{steps[currentStep].title}</h1>
        <p class="text-muted-foreground">{steps[currentStep].description}</p>
        <div class="flex items-center gap-2">
          <Checkbox bind:checked={analyticsOptIn} id="analyticsOptIn" /> <label for="analyticsOptIn">I agree to share anonymous usage analytics with Hana</label>
        </div>
        <Button onclick={nextStep}>Done</Button>
      </div>
    {/if}
  </div>
</div>
