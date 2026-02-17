<script lang="ts">
  import type { Terminal } from "@xterm/xterm";
  import { onMount } from "svelte";
  import Logo from "../ui/Logo.svelte";

  interface Props {
    terminalElement?: HTMLDivElement;
    isAIExecuting?: boolean;
    showAIIndicator?: boolean;
  }

  let { terminalElement = $bindable(), isAIExecuting = false, showAIIndicator = true }: Props = $props();
</script>

<div class="h-full relative flex flex-col bg-background overflow-hidden">
  <!-- AI control indicator popup -->
  {#if showAIIndicator}
    <div
      class="blur-lg absolute inset-0 z-40 transition-opacity duration-300 pointer-events-none"
      class:opacity-100={isAIExecuting}
      class:opacity-0={!isAIExecuting}
    >
      <div class="absolute inset-0 glow"></div>
    </div>
    <div
      class="absolute top-3 left-1/2 -translate-x-1/2 z-50 transition-all duration-300"
      class:opacity-100={isAIExecuting}
      class:opacity-0={!isAIExecuting}
      class:translate-y-0={isAIExecuting}
      class:-translate-y-4={!isAIExecuting}
      class:pointer-events-none={!isAIExecuting}
    >
      <div
        class="flex items-center gap-2 px-3 py-1.5 bg-primary/20 backdrop-blur-sm border border-primary/30 rounded-full"
      >
        <Logo class="size-4" foreground="hsl(217 91% 70%)" />
        <span class="text-xs text-primary font-medium"
          >Hana is controlling the terminal</span
        >
      </div>
    </div>
  {/if}

  <!-- Terminal content wrapper with padding, inner div for xterm -->
  <div class="flex-1 min-h-0 p-3 flex flex-col overflow-hidden">
    <div
      bind:this={terminalElement}
      class="flex-1 min-h-0 terminal-container"
    ></div>
  </div>
</div>

<style>
  .glow {
    --gradient-color-1: rgb(85, 102, 255);
    --gradient-color-2: rgb(70, 218, 255);
    --gradient-color-3: rgb(41, 27, 197);
    --edge-glow-gradient: conic-gradient(
      from 0deg,
      var(--gradient-color-1),
      var(--gradient-color-2),
      var(--gradient-color-3),
      var(--gradient-color-1),
      var(--gradient-color-2),
      var(--gradient-color-3),
      var(--gradient-color-1),
      var(--gradient-color-2),
      var(--gradient-color-3),
      var(--gradient-color-1)
    );

    mask:
      linear-gradient(#fff 0 0) content-box,
      linear-gradient(#fff 0 0);
    mask-composite: exclude;
    padding: 10px;
    animation: pulseGlow 2s ease-in-out infinite;
  }

  .glow::before {
    content: "";
    position: absolute;
    inset: -50%;
    background: var(--edge-glow-gradient);
    animation: animateGradient 15s linear infinite;
  }

  @keyframes animateGradient {
    0% {
      transform: rotate(0deg);
    }
    100% {
      transform: rotate(360deg);
    }
  }

  @keyframes pulseGlow {
    0%, 100% {
      padding: 10px;
    }

    50% {
      padding: 20px;
    }
  }

  .terminal-container {
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--background);
  }
  .terminal-container :global(.xterm) {
    height: 100%;
    width: 100%;
    background: var(--background);
  }
  .terminal-container :global(.xterm-viewport) {
    overflow-y: auto !important;
    background: var(--background) !important;
  }
  .terminal-container :global(.xterm-screen) {
    background: var(--background);
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar) {
    width: 8px;
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar-track) {
    background: transparent;
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar-thumb) {
    background: hsl(0 0% 40% / 0.5);
    border-radius: 4px;
  }
  .terminal-container :global(.xterm-viewport::-webkit-scrollbar-thumb:hover) {
    background: hsl(0 0% 50% / 0.6);
  }
</style>
