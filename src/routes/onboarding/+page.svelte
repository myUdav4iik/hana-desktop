<script lang="ts">
  import Logo from "../../components/ui/Logo.svelte";
  import Button from "../../components/ui/Button.svelte";
  import { goto } from "$app/navigation";

  let currentStep = 0;
  let isTransitioning = false;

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
    goto("/app");
  }

  function skipOnboarding() {
    goto("/app");
  }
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
        <Button variant="primary" onClick={nextStep}>Get Started</Button>
        <Button variant="ghost" onClick={skipOnboarding}>Skip for now</Button>
      </div>
    {:else if currentStep === 1}
      <div class="mt-8 w-full max-w-sm">
        <!-- <div class="space-y-4">
          <div class="flex flex-col gap-2">
            <label for="email" class="text-sm font-medium">Email</label>
            <input
              id="email"
              type="email"
              placeholder="your@email.com"
              class="px-4 py-2 rounded-lg bg-muted border border-border text-foreground placeholder-muted-foreground focus:outline-none focus:ring-2 focus:ring-primary"
            />
          </div>
          <div class="flex flex-col gap-2">
            <label for="password" class="text-sm font-medium">Password</label>
            <input
              id="password"
              type="password"
              placeholder="••••••••"
              class="px-4 py-2 rounded-lg bg-muted border border-border text-foreground placeholder-muted-foreground focus:outline-none focus:ring-2 focus:ring-primary"
            />
          </div>
        </div> -->
        <div class="flex gap-4 items-center">
          <Button variant="primary" onClick={nextStep} class="flex-1">Continue in browser</Button>
          <Button variant="ghost" onClick={prevStep}>Back</Button>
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
          <Button variant="primary" onClick={goToApp} class="flex-1">Complete Setup</Button>
          <Button variant="ghost" onClick={prevStep}>Back</Button>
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