<script lang="ts">
  import { platformState } from "../states/misc.svelte";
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