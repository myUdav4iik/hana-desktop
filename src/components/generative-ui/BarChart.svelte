<script lang="ts">
  import type { ChartDataPoint } from './index';
  
  interface Props {
    data: ChartDataPoint[];
    title?: string;
  }
  
  let { data, title }: Props = $props();
  
  const maxValue = $derived(Math.max(...data.map(d => d.value)));
  
  // Vibrant colors that contrast well with dark backgrounds - no greys!
  const defaultColors = [
    'hsl(217 91% 60%)',   // Bright blue
    'hsl(142 71% 45%)',   // Green
    'hsl(38 92% 50%)',    // Orange
    'hsl(0 84% 60%)',     // Red
    'hsl(280 87% 65%)',   // Purple
    'hsl(174 84% 42%)',   // Teal
    'hsl(330 81% 60%)',   // Pink
    'hsl(48 96% 53%)',    // Yellow
  ];
</script>

<div class="w-full p-4 bg-secondary/30 rounded-xl border border-border/50">
  {#if title}
    <h4 class="text-sm font-medium text-foreground mb-3">{title}</h4>
  {/if}
  
  <div class="space-y-2">
    {#each data as item, i}
      {@const percentage = maxValue > 0 ? (item.value / maxValue) * 100 : 0}
      {@const color = item.color || defaultColors[i % defaultColors.length]}
      
      <div class="flex items-center gap-3">
        <span class="text-xs text-muted-foreground w-24 truncate" title={item.label}>
          {item.label}
        </span>
        <div class="flex-1 h-6 bg-secondary/50 rounded-md overflow-hidden">
          <div 
            class="h-full rounded-md transition-all duration-500 ease-out flex items-center justify-end pr-2"
            style="width: {percentage}%; background-color: {color};"
          >
            {#if percentage > 15}
              <span class="text-[10px] font-medium text-white/90">{item.value}</span>
            {/if}
          </div>
        </div>
        {#if percentage <= 15}
          <span class="text-xs text-muted-foreground min-w-[40px]">{item.value}</span>
        {/if}
      </div>
    {/each}
  </div>
</div>
