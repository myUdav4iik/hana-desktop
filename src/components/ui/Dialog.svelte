<script lang="ts">
  import { fade, scale } from 'svelte/transition';
  import { quintOut } from 'svelte/easing';
  import { X } from '@lucide/svelte';
  import { cn } from '$lib/utils';

  let {
    open = $bindable(false),
    title = '',
    size = 'md',
    closeOnOutsideClick = true,
    class: className = '',
    onclose,
    children,
    footer
  } = $props<{
    open?: boolean;
    title?: string;
    size?: 'sm' | 'md' | 'lg' | 'xl';
    closeOnOutsideClick?: boolean;
    class?: string;
    onclose?: () => void;
    children?: import('svelte').Snippet;
    footer?: import('svelte').Snippet;
  }>();

  function close() {
    open = false;
    if (onclose) onclose();
  }

  function handleKeydown(event: KeyboardEvent) {
    if (open && event.key === 'Escape') {
      close();
    }
  }

  function handleBackdropClick() {
    if (closeOnOutsideClick) {
      close();
    }
  }

  const sizeClasses: Record<string, string> = {
    sm: 'max-w-sm',
    md: 'max-w-md',
    lg: 'max-w-lg',
    xl: 'max-w-xl'
  };
</script>

<svelte:window onkeydown={handleKeydown} />

{#if open}
  <!-- Backdrop -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/60 backdrop-blur-sm p-4"
    transition:fade={{ duration: 200 }}
    onclick={handleBackdropClick}
    role="presentation"
  >
    <!-- Dialog Panel -->
    <div
      class={cn(
        "w-full bg-[#1e1e1e] border border-[#333] rounded-xl shadow-2xl overflow-hidden flex flex-col max-h-[90vh]",
        sizeClasses[size],
        className
      )}
      transition:scale={{ duration: 250, start: 0.96, easing: quintOut }}
      onclick={(e) => e.stopPropagation()}
      role="dialog"
      tabindex="-1"
      aria-modal="true"
      aria-labelledby="dialog-title"
    >
      <!-- Header -->
      <div class="flex items-center justify-between px-6 py-4 border-b border-[#333]">
        <h2 id="dialog-title" class="text-lg font-semibold text-white tracking-tight">
          {title}
        </h2>
        <button
          class="text-gray-400 hover:text-white hover:bg-[#333] transition-all p-1.5 rounded-md cursor-pointer"
          onclick={close}
          aria-label="Close dialog"
        >
          <X size={18} />
        </button>
      </div>

      <!-- Content -->
      <div class="p-6 overflow-y-auto text-gray-300">
        {@render children?.()}
      </div>

      <!-- Footer -->
      {#if footer}
        <div class="px-6 py-4 bg-[#252525] border-t border-[#333] flex justify-end gap-3">
          {@render footer()}
        </div>
      {/if}
    </div>
  </div>
{/if}
