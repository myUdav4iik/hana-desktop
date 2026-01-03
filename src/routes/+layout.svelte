<script lang="ts">
  import { platformState } from "$lib/state.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import "../App.css";
  let { children } = $props();

  $effect(() => {
    invoke("platform").then((platform) => {
      if (typeof platform === "string") {
        platformState.set(platform);
      }
    });
  });
</script>

{@render children()}