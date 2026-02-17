<script lang="ts">
  import { Server } from "@lucide/svelte";

  // Props
  let { isPinned = false }: { isPinned?: boolean } = $props();

  const hosts = [
    {
      id: "host1",
      name: "Development Server",
      hostname: "dev.example.com",
      username: "devuser",
      port: 22,
    },
  ];
</script>

<div class="p-2">
  {#each hosts as host}
    <div
      class="p-4 mb-2 border rounded-2xl hover:bg-accent transition-colors cursor-pointer flex items-center gap-2"
    >
      <div class="aspect-square bg-primary/10 p-2 rounded-lg">
        <Server size={20} class="text-primary" />
      </div>
      <div class="flex flex-col gap-0.5">
        <h3 class="font-medium text-sm text-foreground">{host.name}</h3>
        <p class="text-xs text-muted-foreground">
          {host.username ? `${host.username}@` : ""}{host.hostname}:{host.port}
        </p>
      </div>
    </div>
  {/each}
</div>
