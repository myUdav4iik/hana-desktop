<script lang="ts">
  interface Props {
    username: string;
    hostname: string;
    port: number;
  }

  let { username, hostname, port }: Props = $props();
</script>

<div class="h-full flex flex-col items-center justify-center p-8 bg-background">
  <div class="text-center space-y-4">
    <div
      class="animate-spin rounded-full h-12 w-12 border-b-2 border-primary mx-auto"
    ></div>
    <div class="space-y-2">
      <h2 class="text-xl font-semibold text-foreground">Connecting...</h2>
      <p class="text-sm text-muted-foreground">
        {username}@{hostname}{port !== 22 ? `:${port}` : ""}
      </p>
    </div>
  </div>
</div>
