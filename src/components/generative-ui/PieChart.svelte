<script lang="ts">
  import type { ChartDataPoint } from './index';
  
  interface Props {
    data: ChartDataPoint[];
    title?: string;
  }
  
  let { data, title }: Props = $props();
  
  const total = $derived(data.reduce((sum, d) => sum + d.value, 0));
  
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
  
  // Calculate pie segments
  const segments = $derived(() => {
    let currentAngle = 0;
    return data.map((item, i) => {
      const percentage = total > 0 ? (item.value / total) * 100 : 0;
      const angle = (percentage / 100) * 360;
      const startAngle = currentAngle;
      currentAngle += angle;
      return {
        ...item,
        percentage,
        startAngle,
        endAngle: currentAngle,
        color: item.color || defaultColors[i % defaultColors.length],
      };
    });
  });
  
  function describeArc(cx: number, cy: number, r: number, startAngle: number, endAngle: number): string {
    const start = polarToCartesian(cx, cy, r, endAngle);
    const end = polarToCartesian(cx, cy, r, startAngle);
    const largeArcFlag = endAngle - startAngle <= 180 ? 0 : 1;
    
    return [
      'M', cx, cy,
      'L', start.x, start.y,
      'A', r, r, 0, largeArcFlag, 0, end.x, end.y,
      'Z'
    ].join(' ');
  }
  
  function polarToCartesian(cx: number, cy: number, r: number, angleInDegrees: number) {
    const angleInRadians = ((angleInDegrees - 90) * Math.PI) / 180;
    return {
      x: cx + r * Math.cos(angleInRadians),
      y: cy + r * Math.sin(angleInRadians),
    };
  }
</script>

<div class="w-full p-4 bg-secondary/30 rounded-xl border border-border/50">
  {#if title}
    <h4 class="text-sm font-medium text-foreground mb-3">{title}</h4>
  {/if}
  
  <div class="flex items-center gap-6">
    <!-- Pie Chart SVG -->
    <svg viewBox="0 0 100 100" class="w-32 h-32 shrink-0">
      {#each segments() as segment}
        {#if segment.percentage > 0}
          <path
            d={describeArc(50, 50, 45, segment.startAngle, segment.endAngle)}
            fill={segment.color}
            class="transition-all duration-300 hover:opacity-80"
          />
        {/if}
      {/each}
      <!-- Center circle for donut effect -->
      <circle cx="50" cy="50" r="25" fill="hsl(var(--background))" />
    </svg>
    
    <!-- Legend -->
    <div class="flex-1 space-y-1.5">
      {#each segments() as segment}
        <div class="flex items-center gap-2 text-xs">
          <div 
            class="size-2.5 rounded-full shrink-0"
            style="background-color: {segment.color};"
          ></div>
          <span class="text-muted-foreground truncate flex-1" title={segment.label}>
            {segment.label}
          </span>
          <span class="font-medium text-foreground">
            {segment.percentage.toFixed(1)}%
          </span>
        </div>
      {/each}
    </div>
  </div>
</div>
