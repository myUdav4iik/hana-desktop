<script lang="ts">
  import { Info, AlertTriangle, XCircle, CheckCircle } from '@lucide/svelte';
  import type { AlertData } from './index';
  
  interface Props {
    data: AlertData;
  }
  
  let { data }: Props = $props();
  
  const config = {
    info: {
      icon: Info,
      bg: 'bg-blue-500/10',
      border: 'border-blue-500/30',
      iconColor: 'text-blue-400',
      titleColor: 'text-blue-300',
    },
    warning: {
      icon: AlertTriangle,
      bg: 'bg-amber-500/10',
      border: 'border-amber-500/30',
      iconColor: 'text-amber-400',
      titleColor: 'text-amber-300',
    },
    error: {
      icon: XCircle,
      bg: 'bg-red-500/10',
      border: 'border-red-500/30',
      iconColor: 'text-red-400',
      titleColor: 'text-red-300',
    },
    success: {
      icon: CheckCircle,
      bg: 'bg-green-500/10',
      border: 'border-green-500/30',
      iconColor: 'text-green-400',
      titleColor: 'text-green-300',
    },
  };
  
  const alertConfig = $derived(config[data.type] || config.info);
  const IconComponent = $derived(alertConfig.icon);
</script>

<div class="w-full p-3 rounded-xl border {alertConfig.bg} {alertConfig.border}">
  <div class="flex items-start gap-3">
    <div class="shrink-0 mt-0.5">
      <IconComponent class="size-4 {alertConfig.iconColor}" />
    </div>
    <div class="flex-1 min-w-0">
      {#if data.title}
        <p class="text-sm font-medium {alertConfig.titleColor}" class:mb-0.5={data.message}>{data.title}</p>
      {/if}
      {#if data.message}
        <p class="text-xs text-muted-foreground">{data.message}</p>
      {/if}
    </div>
  </div>
</div>
