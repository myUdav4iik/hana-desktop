<script lang="ts">
  import Input from "../ui/Input.svelte";
  import Button from "../ui/Button.svelte";

  interface Props {
    username: string;
    hostname: string;
    port: number;
    password: string;
    connectionError: string | null;
    onPasswordChange: (value: string) => void;
    onConnect: () => void;
  }

  let { username, hostname, port, password, connectionError, onPasswordChange, onConnect }: Props = $props();

  function handleKeyDown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      onConnect();
    }
  }
</script>

<div class="h-full flex flex-col items-center justify-center p-8 bg-background">
  <div class="w-full max-w-md space-y-6">
    <div class="text-center space-y-2">
      <h2 class="text-xl font-semibold text-foreground">
        SSH Authentication
      </h2>
      <p class="text-sm text-muted-foreground">
        {username}@{hostname}{port !== 22 ? `:${port}` : ""}
      </p>
    </div>

    <div class="space-y-4">
      <div class="space-y-2">
        <label for="password" class="text-sm font-medium text-foreground">
          Password
        </label>
        <Input
          id="password"
          type="password"
          value={password}
          oninput={(e: Event) => onPasswordChange((e.currentTarget as HTMLInputElement).value)}
          placeholder="Enter your password"
          onkeydown={handleKeyDown}
          autofocus
        />
      </div>

      {#if connectionError}
        <div class="p-3 bg-red-500/10 border border-red-500/30 rounded-lg">
          <p class="text-sm text-red-400">
            {connectionError}
          </p>
        </div>
      {/if}

      <p class="text-xs text-muted-foreground">
        Your password is securely transmitted and not stored.
      </p>

      <Button
        variant="primary"
        onclick={onConnect}
        disabled={!password.trim()}
        class="w-full"
      >
        Connect
      </Button>
    </div>
  </div>
</div>
