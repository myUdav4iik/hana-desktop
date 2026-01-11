<script lang="ts">
  import type { TableData } from './index';
  
  interface Props {
    data: TableData;
    title?: string;
  }
  
  let { data, title }: Props = $props();
</script>

<div class="w-full p-4 bg-secondary/30 rounded-xl border border-border/50">
    {#if title}
      <h4 class="text-sm font-medium text-foreground mb-3">{title}</h4>
    {/if}
    
    <div class="overflow-x-auto custom-scrollbar">
      <table class="w-full text-xs">
        <thead>
          <tr class="border-b border-border/50">
            {#each data.headers as header}
              <th class="text-left py-2 px-3 font-medium text-foreground bg-secondary/30 first:rounded-tl-lg last:rounded-tr-lg">
                {header}
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each data.rows as row, i}
            <tr class="border-b border-border/30 last:border-0 hover:bg-secondary/20 transition-colors">
              {#each row as cell}
                <td class="py-2 px-3 text-muted-foreground">
                  {cell}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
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
