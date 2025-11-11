<script lang="ts">
  import Button from "../../components/ui/Button.svelte";
  import Input from "../../components/ui/Input.svelte";

  let isLoading = $state(true);

  /**
   * Simulates initial loading with a smooth zoom-out effect
   * Creates a polished entrance animation for the welcome page
   */
  $effect(() => {
    setTimeout(() => {
      isLoading = false;
    }, 1200);
  });
</script>

<div class="relative h-full p-4">
  <Input placeholder="Search or enter host to quick connect" class="mb-4" />
  <h1 class="text-2xl font-semibold">Recent connections</h1>
  <div class="flex"></div>
</div>

<style>
  @keyframes pulse-slow {
    0%,
    100% {
      opacity: 0.3;
      transform: scale(1);
    }
    50% {
      opacity: 0.6;
      transform: scale(1.05);
    }
  }

  @keyframes pulse-slow-delayed {
    0%,
    100% {
      opacity: 0.2;
      transform: scale(1);
    }
    50% {
      opacity: 0.5;
      transform: scale(1.08);
    }
  }

  .animate-pulse-slow {
    animation: pulse-slow 8s ease-in-out infinite;
  }

  .animate-pulse-slow-delayed {
    animation: pulse-slow-delayed 10s ease-in-out infinite 2s;
  }
</style>
