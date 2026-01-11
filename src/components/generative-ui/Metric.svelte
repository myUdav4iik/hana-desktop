<script lang="ts">
  import { TrendingUp, TrendingDown, Minus } from '@lucide/svelte';
  import type { MetricData } from './index';
  
  interface Props {
    data: MetricData[];
  }
  
  let { data }: Props = $props();
</script>

<div class="w-full grid grid-cols-2 gap-3">
  {#each data as metric}
    <div class="p-3 bg-secondary/30 rounded-xl border border-border/50">
      <div class="flex items-start justify-between">
        <div>
          <p class="text-[10px] text-muted-foreground uppercase tracking-wide mb-1">
            {metric.label}
          </p>
          <p class="text-lg font-semibold text-foreground">
            {metric.value}{metric.unit || ''}
          </p>
        </div>
        
        {#if metric.trend}
          <div class="flex items-center gap-1 text-xs {
            metric.trend === 'up' ? 'text-green-500' : 
            metric.trend === 'down' ? 'text-red-500' : 
            'text-muted-foreground'
          }">
            {#if metric.trend === 'up'}
              <TrendingUp class="size-3" />
            {:else if metric.trend === 'down'}
              <TrendingDown class="size-3" />
            {:else}
              <Minus class="size-3" />
            {/if}
            {#if metric.change}
              <span>{metric.change}</span>
            {/if}
          </div>
        {/if}
      </div>
    </div>
  {/each}
</div>
