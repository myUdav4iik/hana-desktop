<script lang="ts">
  import { Button } from "bits-ui";
  import { cn } from "$lib/utils";

  type Variant = "primary" | "secondary" | "ghost";

  const variants = {
    primary: "bg-primary text-primary-foreground hover:bg-primary/80 border border-primary/20 shadow-[0_0_15px_-4px_var(--primary)]",
    secondary: "bg-secondary text-secondary-foreground hover:bg-secondary/80 border border-secondary",
    ghost: "bg-transparent hover:bg-accent border border-border/50",
  };

  let {
    ref = $bindable(null),
    class: className,
    variant = "primary",
    href = undefined,
    disabled = false,
    children,
    ...rest
  }: {
    ref?: HTMLButtonElement | HTMLAnchorElement | null;
    class?: string;
    variant?: Variant;
    href?: string;
    disabled?: boolean;
    children?: import("svelte").Snippet;
    [key: string]: any;
  } = $props();
</script>

<Button.Root
  bind:ref
  {href}
  {disabled}
  class={cn(
    "py-1 px-4 rounded-xl transition-colors cursor-pointer text-sm inline-flex items-center justify-center font-medium outline-none focus:outline-none",
    variants[variant],
    className
  )}
  {...rest}
>
  {@render children?.()}
</Button.Root>
