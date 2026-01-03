<script lang="ts">
  import { X } from "@lucide/svelte";
  import Button from "./ui/Button.svelte";
  import Account from "./side-panels/Account.svelte";
  import { platformState } from "$lib/state.svelte";
  import { cn } from "$lib/utils";

  let {
    activePanel,
    onClose,
  }: {
    activePanel: string | null;
    onClose: () => void;
  } = $props();

  const panelTitles: Record<string, string> = {
    hosts: "Hosts",
    credentials: "Credentials",
    files: "Files",
    account: "Account",
    settings: "Settings",
  };

  const isLinux = platformState.value === "linux"; // We need to disable some effects on Linux due to performance issues with WebKitGTK

  const panelOrder = ["hosts", "credentials", "files", "account", "settings"];
  
  // Keep track of the last active panel to maintain position during close animation
  let lastActivePanel = $state<string | null>(null);
  
  $effect(() => {
    if (activePanel) {
      lastActivePanel = activePanel;
    }
  });
  
  // Calculate the vertical offset based on active panel
  const getPanelTranslateY = $derived(() => {
    const panelToUse = activePanel || lastActivePanel;
    if (!panelToUse) return 0;
    const index = panelOrder.indexOf(panelToUse);
    return index >= 0 ? -index / panelOrder.length * 100 : 0;
  });
</script>

<!-- the translate here when the sidepanel is incremented by 1.3rem because theres the inset which accounts for 0.5rem on both sides and then some because the sidepanel is blurred -->
  <div
    class="absolute inset-2 rounded-xl w-80 bg-titlebar-background backdrop-blur-sm z-10 transform-gpu {activePanel ? '' : '-translate-x-[calc(100%+1.3rem)] scale-80 ' + (isLinux ? 'opacity-0' : 'blur-xl')} transition-all duration-300 overflow-hidden"
  >
    <div class={cn("flex items-center border-b justify-between p-4", isLinux ? "bg-titlebar-background" : "backdrop-blur-sm")}>
      <h2 class="text-lg font-semibold">{panelTitles[lastActivePanel || "hosts"] || lastActivePanel}</h2>
      <!-- <Button variant="ghost" class="w-8 h-8 p-0 flex items-center justify-center" onclick={onClose}>
        <X size={16} />
      </Button> -->
    </div>
    
    <div class="relative -z-10" style="height: calc(100% - 4rem);">
      <div 
        class="transform-gpu transition-transform duration-300 ease-in-out"
        style="transform: translateY({getPanelTranslateY()}%);"
      >
        <!-- Hosts Panel -->
        <div class="h-full p-4 overflow-y-auto" style="height: calc(100vh - 4rem);">
          <div class="text-zinc-400">
            <p class="mb-2">Manage your SSH hosts</p>
            <div class="space-y-2">
              <div class="p-3 bg-zinc-800 rounded-lg hover:bg-zinc-700 cursor-pointer transition-colors">
                <div class="font-medium">server1.example.com</div>
                <div class="text-sm text-zinc-500">root@192.168.1.100</div>
              </div>
              <div class="p-3 bg-zinc-800 rounded-lg hover:bg-zinc-700 cursor-pointer transition-colors">
                <div class="font-medium">server2.example.com</div>
                <div class="text-sm text-zinc-500">admin@192.168.1.101</div>
              </div>
            </div>
          </div>
        </div>

        <!-- Credentials Panel -->
        <div class="h-full p-4 overflow-y-auto" style="height: calc(100vh - 4rem);">
          <div class="text-zinc-400">
            <p class="mb-2">Saved SSH credentials</p>
            <div class="space-y-2">
              <div class="p-3 bg-zinc-800 rounded-lg hover:bg-zinc-700 cursor-pointer transition-colors">
                <div class="font-medium">root</div>
                <div class="text-sm text-zinc-500">SSH Key Authentication</div>
              </div>
              <div class="p-3 bg-zinc-800 rounded-lg hover:bg-zinc-700 cursor-pointer transition-colors">
                <div class="font-medium">admin</div>
                <div class="text-sm text-zinc-500">Password Authentication</div>
              </div>
            </div>
          </div>
        </div>

        <!-- Files Panel -->
        <div class="h-full p-4 overflow-y-auto" style="height: calc(100vh - 4rem);">
          <div class="text-zinc-400">
            <p class="mb-2">File transfer and management</p>
            <div class="space-y-2">
              <div class="p-3 bg-zinc-800 rounded-lg hover:bg-zinc-700 cursor-pointer transition-colors">
                <div class="font-medium">Recent Transfers</div>
                <div class="text-sm text-zinc-500">View transfer history</div>
              </div>
              <div class="p-3 bg-zinc-800 rounded-lg hover:bg-zinc-700 cursor-pointer transition-colors">
                <div class="font-medium">Bookmarked Paths</div>
                <div class="text-sm text-zinc-500">Quick access locations</div>
              </div>
            </div>
          </div>
        </div>

        <!-- Account Panel -->
        <div class="h-full p-4 overflow-y-auto" style="height: calc(100vh - 4rem);">
          <Account />
        </div>

        <!-- Settings Panel -->
        <div class="h-full p-4 overflow-y-auto" style="height: calc(100vh - 4rem);">
          <div class="text-zinc-400">
            <p class="mb-2">Application settings</p>
            <div class="space-y-3">
              <div>
                <div class="font-medium mb-2">Appearance</div>
                <div class="p-3 bg-zinc-800 rounded-lg">
                  <label class="flex items-center justify-between cursor-pointer">
                    <span class="text-sm">Dark mode</span>
                    <input type="checkbox" checked class="w-4 h-4" />
                  </label>
                </div>
              </div>
              <div>
                <div class="font-medium mb-2">Terminal</div>
                <div class="p-3 bg-zinc-800 rounded-lg">
                  <label class="flex items-center justify-between cursor-pointer">
                    <span class="text-sm">Font size</span>
                    <input type="number" value="14" class="w-16 bg-zinc-700 px-2 py-1 rounded text-sm" />
                  </label>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>