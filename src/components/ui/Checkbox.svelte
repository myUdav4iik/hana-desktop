<script lang="ts">
  import { Checkbox } from "bits-ui";
  import { Check, Minus } from "@lucide/svelte";
  import { cn } from "$lib/utils";

  let {
    ref = $bindable(null),
    checked = $bindable(false),
    indeterminate = $bindable(false),
    disabled = false,
    required = false,
    name = undefined,
    value = undefined,
    id = undefined,
    class: className,
    ...rest
  }: {
    ref?: HTMLElement | null;
    checked?: boolean;
    indeterminate?: boolean;
    disabled?: boolean;
    required?: boolean;
    name?: string;
    value?: string;
    id?: string;
    class?: string;
    [key: string]: any;
  } = $props();
</script>

<Checkbox.Root
  bind:ref
  bind:checked
  bind:indeterminate
  {disabled}
  {required}
  {name}
  {value}
  {id}
  class={cn(
    "peer h-5 w-5 shrink-0 rounded-md border border-border shadow-sm transition-all duration-150 ease-in-out active:scale-[0.98] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/20 disabled:cursor-not-allowed disabled:opacity-50 data-[state=checked]:border-primary data-[state=checked]:bg-primary data-[state=checked]:text-primary-foreground data-[state=indeterminate]:border-primary data-[state=indeterminate]:bg-primary data-[state=indeterminate]:text-primary-foreground",
    className
  )}
  {...rest}
>
  {#snippet children({ checked, indeterminate })}
    <div class="flex items-center justify-center text-current">
      {#if indeterminate}
        <Minus class="size-3.5" stroke-width={3} />
      {:else if checked}
        <Check class="size-3.5" stroke-width={3} />
      {/if}
    </div>
  {/snippet}
</Checkbox.Root>
