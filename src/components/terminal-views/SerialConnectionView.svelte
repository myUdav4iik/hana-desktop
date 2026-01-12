<script lang="ts">
  import { fade, slide } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import Select from "../ui/Select.svelte";

  interface SerialPort {
    portName: string;
    portType: string;
    manufacturer?: string;
    product?: string;
  }

  interface Props {
    availableSerialPorts: SerialPort[];
    selectedSerialPort: string;
    selectedBaudRate: number;
    customBaudRate: string;
    useCustomBaudRate: boolean;
    commonBaudRates: number[];
    selectedDataBits: number;
    dataBitsOptions: number[];
    selectedStopBits: string;
    stopBitsOptions: string[];
    selectedParity: string;
    parityOptions: string[];
    selectedFlowControl: string;
    flowControlOptions: string[];
    selectedCharset: string;
    charsetOptions: string[];
    showAdvancedOptions: boolean;
    isRefreshing: boolean;
    isConnecting: boolean;
    connectionError: string | null;
    onPortChange: (port: string) => void;
    onBaudRateChange: (rate: number) => void;
    onCustomBaudRateChange: (rate: string) => void;
    onUseCustomBaudRateChange: (use: boolean) => void;
    onDataBitsChange: (bits: number) => void;
    onStopBitsChange: (bits: string) => void;
    onParityChange: (parity: string) => void;
    onFlowControlChange: (flow: string) => void;
    onCharsetChange: (charset: string) => void;
    onAdvancedToggle: () => void;
    onRefresh: () => void;
    onConnect: () => void;
  }

  let {
    availableSerialPorts,
    selectedSerialPort,
    selectedBaudRate,
    customBaudRate,
    useCustomBaudRate,
    commonBaudRates,
    selectedDataBits,
    dataBitsOptions,
    selectedStopBits,
    stopBitsOptions,
    selectedParity,
    parityOptions,
    selectedFlowControl,
    flowControlOptions,
    selectedCharset,
    charsetOptions,
    showAdvancedOptions,
    isRefreshing,
    isConnecting,
    connectionError,
    onPortChange,
    onBaudRateChange,
    onCustomBaudRateChange,
    onUseCustomBaudRateChange,
    onDataBitsChange,
    onStopBitsChange,
    onParityChange,
    onFlowControlChange,
    onCharsetChange,
    onAdvancedToggle,
    onRefresh,
    onConnect,
  }: Props = $props();

  // Derived: serial port options and labels for Select component
  let serialPortOptions = $derived(availableSerialPorts.map(p => p.portName));
  let serialPortLabels = $derived(
    Object.fromEntries(
      availableSerialPorts.map(p => [
        p.portName,
        p.manufacturer ? `${p.portName} · ${p.manufacturer}` : p.portName
      ])
    )
  );

  // Get the effective baud rate (custom or selected)
  function getEffectiveBaudRate(): number {
    if (useCustomBaudRate && customBaudRate) {
      const parsed = parseInt(customBaudRate, 10);
      return isNaN(parsed) ? selectedBaudRate : parsed;
    }
    return selectedBaudRate;
  }

  const effectiveBaudRate = $derived(getEffectiveBaudRate());
  const configSummary = $derived(
    `${effectiveBaudRate} · ${selectedDataBits}-${selectedParity.charAt(0)}-${selectedStopBits}${selectedFlowControl !== "None" ? ` · ${selectedFlowControl.includes("Hardware") ? "HW" : "SW"}` : ""}`
  );
</script>

<div class="h-full flex flex-col items-center justify-center p-6">
  <div class="w-full max-w-sm space-y-4">
    {#if availableSerialPorts.length === 0}
      <!-- No ports state -->
      <div class="text-center py-8" in:fade={{ duration: 150 }}>
        <div class="size-12 rounded-full bg-muted/30 flex items-center justify-center mx-auto mb-3">
          <svg class="size-6 text-muted-foreground/50" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 3v2m6-2v2M9 19v2m6-2v2M5 9H3m2 6H3m18-6h-2m2 6h-2M7 19h10a2 2 0 002-2V7a2 2 0 00-2-2H7a2 2 0 00-2 2v10a2 2 0 002 2zM9 9h6v6H9V9z" />
          </svg>
        </div>
        <p class="text-sm text-muted-foreground mb-1">No serial ports detected</p>
        <p class="text-xs text-muted-foreground/60 mb-4">Connect a device to get started</p>
        <button
          onclick={onRefresh}
          class="text-xs text-primary hover:text-primary/80 transition-colors"
        >
          Refresh ports
        </button>
      </div>
    {:else}
      <!-- Port selector -->
      <div class="space-y-2" in:fade={{ duration: 150, delay: 0 }}>
        <div class="flex items-center justify-between">
          <span class="text-xs text-muted-foreground">Port</span>
          <button
            onclick={onRefresh}
            class="flex items-center gap-1 text-[10px] text-muted-foreground/60 hover:text-muted-foreground transition-colors duration-150 cursor-pointer"
          >
            <svg 
              class="size-3 transition-transform duration-500 {isRefreshing ? 'animate-spin' : ''}"
              fill="none" stroke="currentColor" viewBox="0 0 24 24"
            >
              <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M4 4v5h.582m15.356 2A8.001 8.001 0 004.582 9m0 0H9m11 11v-5h-.581m0 0a8.003 8.003 0 01-15.357-2m15.357 2H15" />
            </svg>
            Refresh
          </button>
        </div>
        <Select 
          value={selectedSerialPort}
          onchange={(value) => onPortChange(String(value))}
          options={serialPortOptions} 
          labels={serialPortLabels}
          size="md"
        />
      </div>

      <!-- Baud rate -->
      <div class="space-y-2" in:fade={{ duration: 150, delay: 50 }}>
        <div class="flex items-center justify-between">
          <span class="text-xs text-muted-foreground">Baud Rate</span>
          <label class="flex items-center gap-1.5 text-[10px] text-muted-foreground/60 cursor-pointer select-none group">
            <div class="relative">
              <input
                type="checkbox"
                checked={useCustomBaudRate}
                onchange={(e) => onUseCustomBaudRateChange(e.currentTarget.checked)}
                class="peer sr-only"
              />
              <div class="size-3.5 rounded border border-border/50 bg-transparent peer-checked:bg-primary peer-checked:border-primary transition-all duration-150 flex items-center justify-center">
                <svg class="size-2.5 text-primary-foreground opacity-0 peer-checked:opacity-100 transition-opacity duration-150" fill="none" stroke="currentColor" viewBox="0 0 24 24" stroke-width="3">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7" />
                </svg>
              </div>
            </div>
            <span class="group-hover:text-muted-foreground transition-colors duration-150">Custom</span>
          </label>
        </div>
        
        <div class="relative overflow-hidden">
          {#if useCustomBaudRate}
            <div in:slide={{ duration: 200, easing: cubicOut }} out:slide={{ duration: 150, easing: cubicOut }}>
              <input
                type="number"
                value={customBaudRate}
                oninput={(e) => onCustomBaudRateChange(e.currentTarget.value)}
                placeholder="Custom baud rate"
                class="w-full h-9 px-3 text-sm bg-secondary/30 hover:bg-secondary/40 border-0 rounded-lg text-foreground focus:outline-none transition-all duration-150 [appearance:textfield] [&::-webkit-outer-spin-button]:appearance-none [&::-webkit-inner-spin-button]:appearance-none"
              />
            </div>
          {:else}
            <div in:slide={{ duration: 200, easing: cubicOut }} out:slide={{ duration: 150, easing: cubicOut }}>
              <div class="flex flex-wrap gap-1.5">
                {#each commonBaudRates as rate}
                  <button
                    onclick={() => onBaudRateChange(rate)}
                    class="px-2.5 py-1.5 text-xs rounded-md transition-all duration-150 {selectedBaudRate === rate 
                      ? 'bg-primary text-primary-foreground shadow-sm' 
                      : 'bg-secondary/30 text-muted-foreground hover:text-foreground hover:bg-secondary/50'}"
                  >
                    {rate >= 1000 ? `${rate / 1000}k` : rate}
                  </button>
                {/each}
              </div>
            </div>
          {/if}
        </div>
      </div>

      <!-- Advanced toggle -->
      <button
        onclick={onAdvancedToggle}
        class="flex items-center gap-1.5 text-xs text-muted-foreground/60 hover:text-muted-foreground transition-colors duration-150 cursor-pointer"
        in:fade={{ duration: 150, delay: 100 }}
      >
        <svg 
          class="size-3 transition-transform duration-200 ease-out {showAdvancedOptions ? 'rotate-90' : ''}" 
          fill="none" stroke="currentColor" viewBox="0 0 24 24"
        >
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M9 5l7 7-7 7" />
        </svg>
        Advanced settings
      </button>

      <!-- Advanced options -->
      {#if showAdvancedOptions}
        <div 
          class="grid grid-cols-2 gap-2.5 -mt-1 origin-top"
          in:slide={{ duration: 200, easing: cubicOut }}
          out:slide={{ duration: 150, easing: cubicOut }}
        >
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Data Bits</span>
            <Select value={selectedDataBits} onchange={(v) => onDataBitsChange(Number(v))} options={dataBitsOptions} />
          </div>
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Stop Bits</span>
            <Select value={selectedStopBits} onchange={(v) => onStopBitsChange(String(v))} options={stopBitsOptions} />
          </div>
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Parity</span>
            <Select value={selectedParity} onchange={(v) => onParityChange(String(v))} options={parityOptions} />
          </div>
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Flow Control</span>
            <Select value={selectedFlowControl} onchange={(v) => onFlowControlChange(String(v))} options={flowControlOptions} />
          </div>
          <div class="col-span-2 space-y-1">
            <span class="text-[10px] text-muted-foreground/50 uppercase tracking-wider">Encoding</span>
            <Select value={selectedCharset} onchange={(v) => onCharsetChange(String(v))} options={charsetOptions} />
          </div>
        </div>
      {/if}

      <!-- Connection error -->
      {#if connectionError}
        <div 
          class="flex items-start gap-2 px-3 py-2.5 text-xs text-red-400 bg-red-500/10 rounded-lg"
          in:slide={{ duration: 150, easing: cubicOut }}
          out:fade={{ duration: 100 }}
        >
          <svg class="size-3.5 shrink-0 mt-0.5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path stroke-linecap="round" stroke-linejoin="round" stroke-width="2" d="M12 8v4m0 4h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z" />
          </svg>
          <span class="break-words">{connectionError}</span>
        </div>
      {/if}

      <!-- Connect button -->
      <button
        onclick={onConnect}
        disabled={!selectedSerialPort || isConnecting}
        class="w-full h-9 flex items-center justify-center gap-2 bg-primary hover:bg-primary/90 active:scale-[0.98] disabled:bg-primary/30 disabled:cursor-not-allowed disabled:active:scale-100 rounded-lg text-sm text-primary-foreground font-medium transition-all duration-150"
        in:fade={{ duration: 150, delay: 150 }}
      >
        {#if isConnecting}
          <svg class="size-4 animate-spin" fill="none" viewBox="0 0 24 24">
            <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="3"></circle>
            <path class="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"></path>
          </svg>
          Connecting...
        {:else}
          Connect
        {/if}
      </button>

      <!-- Config summary -->
      <p 
        class="text-center text-[10px] text-muted-foreground/50 transition-opacity duration-150"
        in:fade={{ duration: 150, delay: 200 }}
      >
        {configSummary}
      </p>
    {/if}
  </div>
</div>
