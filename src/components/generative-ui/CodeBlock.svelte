<script lang="ts">
  import type { CodeBlockData } from './index';
  
  interface Props {
    data: CodeBlockData;
  }
  
  let { data }: Props = $props();
</script>

<div class="w-full bg-secondary/30 rounded-xl border border-border/50 overflow-hidden">
  {#if data.filename}
    <div class="px-3 py-1.5 bg-secondary/50 border-b border-border/30 flex items-center justify-between">
      <span class="text-[10px] text-muted-foreground font-mono">{data.filename}</span>
      <span class="text-[10px] text-muted-foreground/60">{data.language}</span>
    </div>
  {/if}
  <pre class="p-3 overflow-x-auto text-xs custom-scrollbar"><code class="font-mono text-foreground/90">{data.code}</code></pre>
</div>

<style>
  .custom-scrollbar::-webkit-scrollbar {
    width: 6px;
    height: 6px;
  }
  .custom-scrollbar::-webkit-scrollbar-track {
    background: transparent;
  }
  .custom-scrollbar::-webkit-scrollbar-thumb {
    background: hsl(0 0% 50% / 0.4);
    border-radius: 3px;
  }
  .custom-scrollbar::-webkit-scrollbar-thumb:hover {
    background: hsl(0 0% 60% / 0.6);
  }
  .custom-scrollbar::-webkit-scrollbar-corner {
    background: transparent;
  }
</style>
