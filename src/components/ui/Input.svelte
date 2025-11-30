<script lang="ts">
  import { cn } from '$lib/utils';

  const variants = {
    primary: "bg-background text-foreground border-border focus:border-primary",
    secondary: "bg-secondary text-secondary-foreground border-border focus:border-secondary",
    ghost: "bg-transparent text-foreground border-border/50 focus:border-border",
  };

  let {
    value = $bindable(""),
    type = "text",
    placeholder = "",
    variant = "primary",
    disabled = false,
    class: className = "",
    ...restProps
  }: {
    value?: string;
    type?: string;
    placeholder?: string;
    variant?: keyof typeof variants;
    disabled?: boolean;
    class?: string;
    [key: string]: any;
  } = $props();
</script>

<input
  autocomplete="off"
  bind:value
  {type}
  {placeholder}
  {disabled}
  class={cn(
    "w-full text-sm py-2 px-4 rounded-xl transition-colors border outline-none",
    "focus:ring-2 focus:ring-primary/20",
    "disabled:opacity-50 disabled:cursor-not-allowed",
    variants[variant],
    className
  )}
  {...restProps}
/>
