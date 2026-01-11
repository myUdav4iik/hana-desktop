// Generative UI Component Registry
// This module provides a registry for dynamic UI components that the AI agent can render

import type { Component, SvelteComponent } from 'svelte';

export interface ChartDataPoint {
  label: string;
  value: number;
  color?: string;
}

export interface ProgressData {
  label: string;
  value: number;
  max: number;
  color?: string;
}

export interface TableData {
  headers: string[];
  rows: string[][];
}

export interface MetricData {
  label: string;
  value: string | number;
  unit?: string;
  trend?: 'up' | 'down' | 'neutral';
  change?: string;
}

export interface AlertData {
  type: 'info' | 'warning' | 'error' | 'success';
  title: string;
  message: string;
}

export interface CodeBlockData {
  language: string;
  code: string;
  filename?: string;
}

// Union type for all possible component data
export type GenerativeUIData = 
  | { type: 'bar-chart'; data: ChartDataPoint[]; title?: string }
  | { type: 'pie-chart'; data: ChartDataPoint[]; title?: string }
  | { type: 'progress'; data: ProgressData[] }
  | { type: 'table'; data: TableData; title?: string }
  | { type: 'metric'; data: MetricData[] }
  | { type: 'alert'; data: AlertData }
  | { type: 'code'; data: CodeBlockData };

// Validate component data structure
export function validateComponentData(data: unknown): GenerativeUIData | null {
  if (!data || typeof data !== 'object') return null;
  
  const obj = data as Record<string, unknown>;
  if (!obj.type || typeof obj.type !== 'string') return null;
  if (!obj.data) return null;

  try {
    switch (obj.type) {
      case 'bar-chart':
      case 'pie-chart':
        if (!Array.isArray(obj.data)) return null;
        return { 
          type: obj.type, 
          data: obj.data as ChartDataPoint[],
          title: obj.title as string | undefined
        };
      
      case 'progress':
        if (!Array.isArray(obj.data)) return null;
        return { type: 'progress', data: obj.data as ProgressData[] };
      
      case 'table':
        const tableData = obj.data as TableData;
        if (!tableData.headers || !tableData.rows) return null;
        return { type: 'table', data: tableData, title: obj.title as string | undefined };
      
      case 'metric':
        if (!Array.isArray(obj.data)) return null;
        return { type: 'metric', data: obj.data as MetricData[] };
      
      case 'alert':
        const alertData = obj.data as AlertData;
        if (!alertData.type || !alertData.message) return null;
        return { type: 'alert', data: alertData };
      
      case 'code':
        const codeData = obj.data as CodeBlockData;
        if (!codeData.code) return null;
        return { type: 'code', data: codeData };
      
      default:
        return null;
    }
  } catch {
    return null;
  }
}

// Parse generative UI blocks from message content
// Format: ```hana-ui\n{json}\n```
export function parseGenerativeUIBlocks(content: string): { text: string; components: GenerativeUIData[] }[] {
  const parts: { text: string; components: GenerativeUIData[] }[] = [];
  const regex = /```hana-ui\n([\s\S]*?)```/g;
  
  let lastIndex = 0;
  let match;

  while ((match = regex.exec(content)) !== null) {
    // Add text before this block
    if (match.index > lastIndex) {
      parts.push({ 
        text: content.slice(lastIndex, match.index), 
        components: [] 
      });
    }

    // Parse the JSON
    try {
      const json = JSON.parse(match[1]);
      const validated = validateComponentData(json);
      if (validated) {
        parts.push({ text: '', components: [validated] });
      } else {
        // Invalid JSON, keep as text
        parts.push({ text: match[0], components: [] });
      }
    } catch {
      // Invalid JSON, keep as text
      parts.push({ text: match[0], components: [] });
    }

    lastIndex = match.index + match[0].length;
  }

  // Add remaining text
  if (lastIndex < content.length) {
    parts.push({ 
      text: content.slice(lastIndex), 
      components: [] 
    });
  }

  // If no matches found, return original content
  if (parts.length === 0) {
    parts.push({ text: content, components: [] });
  }

  return parts;
}
