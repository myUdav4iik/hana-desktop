<script lang="ts">
  import type { ProgressData } from './index';
  
  interface Props {
    data: ProgressData[];
  }
  
  let { data }: Props = $props();
  
  // Vibrant colors that contrast well with dark backgrounds - no greys!
  const defaultColors = [
    'hsl(217 91% 60%)',   // Bright blue
    'hsl(142 71% 45%)',   // Green
    'hsl(38 92% 50%)',    // Orange
    'hsl(0 84% 60%)',     // Red
    'hsl(280 87% 65%)',   // Purple
    'hsl(174 84% 42%)',   // Teal
  ];
</script>

<div class="w-full p-4 bg-secondary/30 rounded-xl border border-border/50 space-y-3">
  {#each data as item, i}
    {@const percentage = item.max > 0 ? Math.min((item.value / item.max) * 100, 100) : 0}
    {@const color = item.color || defaultColors[i % defaultColors.length]}
    
    <div>
      <div class="flex items-center justify-between mb-1.5">
        <span class="text-xs font-medium text-foreground">{item.label}</span>
        <span class="text-xs text-muted-foreground">
          {item.value} / {item.max}
        </span>
      </div>
      <div class="h-2 bg-secondary/50 rounded-full overflow-hidden">
        <div 
          class="h-full rounded-full transition-all duration-500 ease-out"
          style="width: {percentage}%; background-color: {color};"
        ></div>
      </div>
    </div>
  {/each}
</div>
