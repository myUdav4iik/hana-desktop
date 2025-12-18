<script lang="ts">
  import { cn } from '$lib/utils';

  const variants = {
    primary: "bg-primary text-primary-foreground hover:bg-primary/80 border border-primary",
    secondary: "bg-secondary text-secondary-foreground hover:bg-secondary/80 border border-secondary",
    ghost: "bg-transparent hover:bg-white/10 border border-border/50",
  };

  let {
    children,
    onclick = (event: MouseEvent ) => {},
    variant = "primary",
    disabled = false,
    class: className = "",
  }: {
    children: any;
    onclick?: (event: MouseEvent) => void;
    variant?: keyof typeof variants;
    disabled?: boolean;
    class?: string;
  } = $props();
</script>

<button class={cn("py-1 px-4 rounded-xl transition-colors cursor-pointer text-sm", variants[variant], className)} onclick={onclick} disabled={disabled}>
  {@render children()}
</button>