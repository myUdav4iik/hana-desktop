<script lang="ts">
  import { slide, fade } from 'svelte/transition';
  import { cubicOut } from 'svelte/easing';

  interface Props {
    value: string | number;
    options: (string | number)[];
    labels?: Record<string | number, string>;
    size?: 'sm' | 'md';
    class?: string;
    onchange?: (value: string | number) => void;
  }

  let { value = $bindable(), options, labels, size = 'sm', class: className = '', onchange }: Props = $props();

  let isOpen = $state(false);
  let containerRef: HTMLDivElement | null = $state(null);

  function getLabel(option: string | number): string {
    return labels?.[option] ?? String(option);
  }

  function toggle() {
    isOpen = !isOpen;
  }

  function select(option: string | number) {
    value = option;
    isOpen = false;
    onchange?.(option);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      isOpen = false;
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      toggle();
    } else if (e.key === 'ArrowDown' && isOpen) {
      e.preventDefault();
      const currentIndex = options.indexOf(value);
      const nextIndex = (currentIndex + 1) % options.length;
      value = options[nextIndex];
    } else if (e.key === 'ArrowUp' && isOpen) {
      e.preventDefault();
      const currentIndex = options.indexOf(value);
      const prevIndex = (currentIndex - 1 + options.length) % options.length;
      value = options[prevIndex];
    }
  }

  function handleClickOutside(e: MouseEvent) {
    if (containerRef && !containerRef.contains(e.target as Node)) {
      isOpen = false;
    }
  }

  $effect(() => {
    if (isOpen) {
      document.addEventListener('click', handleClickOutside);
      return () => document.removeEventListener('click', handleClickOutside);
    }
  });

  const sizeClasses = {
    sm: 'h-7 px-2 pr-6 text-xs',
    md: 'h-9 px-3 pr-8 text-sm'
  };

  const chevronClasses = {
    sm: 'right-1.5 size-2.5',
    md: 'right-2.5 size-3.5'
  };
</script>

<div bind:this={containerRef} class="relative {className}">
  <button
    type="button"
    onclick={toggle}
    onkeydown={handleKeydown}
    class="w-full {sizeClasses[size]} text-left bg-secondary/30 hover:bg-secondary/40 border-0 rounded-lg text-foreground focus:outline-none transition-all duration-150 cursor-pointer truncate"
  >
    {getLabel(value)}
  </button>
  <svg 
    class="absolute {chevronClasses[size]} top-1/2 -translate-y-1/2 text-muted-foreground/50 pointer-events-none transition-transform duration-150 {isOpen ? 'rotate-180' : ''}" 
    fill="none" 
    stroke="currentColor" 
    viewBox="0 0 24 24"
  >
    <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2.5" d="M19 9l-7 7-7-7" />
  </svg>

  {#if isOpen}
    <div
      class="absolute z-50 w-full mt-1 bg-[#1a1a1a] border border-white/10 rounded-lg shadow-xl overflow-hidden"
      transition:slide={{ duration: 120, easing: cubicOut }}
    >
      {#each options as option, i}
        <button
          type="button"
          onclick={() => select(option)}
          class="w-full px-2.5 py-1.5 text-xs text-left transition-colors duration-100 truncate
            {option === value 
              ? 'bg-primary/20 text-primary' 
              : 'text-foreground/80 hover:bg-white/10 hover:text-foreground'}"
          in:fade={{ duration: 80, delay: i * 25 }}
        >
          {getLabel(option)}
        </button>
      {/each}
    </div>
  {/if}
</div>
