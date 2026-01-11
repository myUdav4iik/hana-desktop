<script lang="ts">
  import { parseGenerativeUIBlocks, type GenerativeUIData } from './index';
  import BarChart from './BarChart.svelte';
  import PieChart from './PieChart.svelte';
  import Progress from './Progress.svelte';
  import Table from './Table.svelte';
  import Metric from './Metric.svelte';
  import Alert from './Alert.svelte';
  import CodeBlock from './CodeBlock.svelte';
  
  interface Props {
    content: string;
    renderMarkdown: (text: string) => string;
  }
  
  let { content, renderMarkdown }: Props = $props();
  
  const parts = $derived(parseGenerativeUIBlocks(content));
</script>

{#each parts as part}
  {#if part.text}
    {@html renderMarkdown(part.text)}
  {/if}
  
  {#each part.components as component}
    <div class="my-3">
      {#if component.type === 'bar-chart'}
        <BarChart data={component.data} title={component.title} />
      {:else if component.type === 'pie-chart'}
        <PieChart data={component.data} title={component.title} />
      {:else if component.type === 'progress'}
        <Progress data={component.data} />
      {:else if component.type === 'table'}
        <Table data={component.data} title={component.title} />
      {:else if component.type === 'metric'}
        <Metric data={component.data} />
      {:else if component.type === 'alert'}
        <Alert data={component.data} />
      {:else if component.type === 'code'}
        <CodeBlock data={component.data} />
      {/if}
    </div>
  {/each}
{/each}
