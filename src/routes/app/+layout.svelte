<script lang="ts">
  let { children } = $props();

  import { invoke } from "@tauri-apps/api/core";
  import { onDestroy, onMount, setContext } from "svelte";
  import {
    Maximize,
    Minus,
    X,
    Home,
    Terminal as TerminalIcon,
  } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";

  // Import modular components
  import TabBar from "../../components/TabBar.svelte";
  import TabContent from "../../components/TabContent.svelte";
  import Sidebar from "../../components/Sidebar.svelte";
  import SideMenu from "../../components/SideMenu.svelte";
  import WorkspaceSelector from "../../components/VaultSelector.svelte";
  import CreateVaultDialog from "../../components/CreateVaultDialog.svelte";
  import VaultUnlockDialog from "../../components/VaultUnlockDialog.svelte";
  import type { Tab } from "../../types/tab";
  import { closeTerminalSession, disconnectSSH } from "../../lib/ssh-service";
  import { getPreference, setPreference } from "../../lib/misc";
  import VaultWatcher from "../../components/watchers/VaultWatcher.svelte";
  import {
    platformState,
    createVaultDialogState,
    sideMenuPinnedState,
    isResizingState,
  } from "../../states/misc.svelte";
  import { vaultUnlockDialogState, vaultsState, activeVaultIdState } from "../../states/vaults.svelte";
  import { listVaults, getHosts, getCredentials } from "$lib/vaults";
  import { hostsState, credentialsState } from "../../states/vaults.svelte";
  import { tabsState } from "../../states/tabs.svelte";
  import { sendNotification } from "$lib/notifications";

  const isMac = platformState.value === "macos";
  const isLinux = platformState.value === "linux";
  const appWindow = getCurrentWindow();

  // ============================================
  // Sidebar Panel State Management
  // ============================================

  let activePanel = $state<string | null>(null);
  let sideMenuWidth = $state(320);

  onMount(async () => {
    const savedActivePanel = await getPreference("activePanel");
    if (typeof savedActivePanel === "string" && savedActivePanel !== "") {
      activePanel = savedActivePanel;
    }

    const savedPinned = await getPreference("sideMenuPinned");
    if (typeof savedPinned === "boolean") {
      sideMenuPinnedState.value = savedPinned;
    }
    
    // Listen for panel navigation requests from child components
    const handleNavigateToPanel = (e: CustomEvent<string>) => {
      activePanel = e.detail;
      setPreference("activePanel", e.detail);
    };
    window.addEventListener('navigate-to-panel', handleNavigateToPanel as EventListener);
    
    // Listen for @hana mentions from terminal
    const handleHanaMention = (e: CustomEvent<{ message: string; terminalId: string; tabId?: string }>) => {
      // Open AI panel
      activePanel = "ai";
      setPreference("activePanel", "ai");
      // The AI panel will listen for this event to receive the message
    };
    window.addEventListener('hana-mention', handleHanaMention as EventListener);
  });

  $effect(() => {
    setTimeout(() => {
      sendNotification("This is a test", "This is the detailed message of the test notification.", "info");
    }, 3000);
  });

  let resizing = false;
	let resizeEndTimer: number | undefined;

	function onResizeStart() {
		isResizingState.set(true);
	}

	function onResizeEnd() {
		isResizingState.set(false);
	}

	function handleResize() {
		// first resize event = start
		if (!resizing) {
			resizing = true;
			onResizeStart();
		}

		// reset end timer
		clearTimeout(resizeEndTimer);
		resizeEndTimer = window.setTimeout(() => {
			resizing = false;
			onResizeEnd();
		}, 150); // tweak this
	}

	onMount(() => {
		window.addEventListener('resize', handleResize);
	});

	onDestroy(() => {
		window.removeEventListener('resize', handleResize);
		clearTimeout(resizeEndTimer);
	});

  /**
   * Toggles the sidebar panel on/off
   * Clicking the same icon closes the panel
   */
  function togglePanel(panelId: string) {
    if (activePanel === panelId) {
      activePanel = null;
    } else {
      activePanel = panelId;
    }
    setPreference("activePanel", activePanel ?? "");
  }

  function closePanel() {
    activePanel = null;
    setPreference("activePanel", "");
  }

  // ============================================
  // Tab State Management
  // ============================================

  let activeTabId = $state("home");
  let isTransitioning = $state(false);

  /**
   * Initial tabs configuration
   * Each tab maintains its own internal state and navigation
   */
  let tabs = $state<Tab[]>([
    {
      id: "home",
      title: "Home",
      icon: Home,
      type: "static",
      closable: false,
      condensed: true,
    },
  ]);

  // Sync local tabs state with global state for AI panel access
  $effect(() => {
    tabsState.tabs = tabs;
    tabsState.activeTabId = activeTabId;
  });

  /**
   * Switches to a different tab with smooth transition animation
   * Prevents switching if already transitioning or clicking the active tab
   */
  function switchTab(tabId: string) {
    if (tabId === activeTabId || isTransitioning) return;

    isTransitioning = true;

    activeTabId = tabId;
    setTimeout(() => {
      isTransitioning = false;
    }, 150);
  }

  /**
   * Closes a tab and switches to another if the closed tab was active
   * Also disconnects SSH connection if the tab has one
   */
  async function closeTab(tabId: string) {
    const tabIndex = tabs.findIndex((tab) => tab.id === tabId);
    if (tabIndex === -1) return;

    console.log("close tab", tabId);

    const tab = tabs[tabIndex];

    // Disconnect SSH connection if exists
    if (tab.internalState?.connectionId) {
      try {
        // Close terminal session if exists
        if (tab.internalState.terminalId) {
          await closeTerminalSession(
            tab.internalState.connectionId,
            tab.internalState.terminalId
          );
        }

        // Disconnect SSH
        await disconnectSSH(tab.internalState.connectionId);
      } catch (error) {
        console.error("Error closing SSH connection:", error);
      }
    }

    tabs = tabs.filter((tab) => tab.id !== tabId);

    // If we closed the active tab, switch to another
    if (activeTabId === tabId && tabs.length > 0) {
      const newActiveIndex = Math.max(0, tabIndex - 1);
      activeTabId = tabs[newActiveIndex].id;
    }
  }

  /**
   * Creates and opens a new terminal tab
   * Can optionally accept connection info to immediately connect or await password
   */
  function addNewTerminalTab(connectionInfo?: {
    connectionId?: string;
    terminalId?: string;
    username?: string;
    hostname?: string;
    port?: number;
    awaitingPassword?: boolean;
  }) {
    const newTabId = `terminal-${Date.now()}`;

    let internalState;
    let title = "New Terminal";

    if (connectionInfo?.awaitingPassword) {
      // Tab awaiting password input
      title = `${connectionInfo.username}@${connectionInfo.hostname}`;
      internalState = {
        currentView: "awaiting-password" as const,
        connectedHost: null,
        isConnected: false,
        username: connectionInfo.username,
        hostname: connectionInfo.hostname,
        port: connectionInfo.port,
      };
    } else if (connectionInfo?.connectionId && connectionInfo?.terminalId) {
      // Already connected tab
      title = `${connectionInfo.username}@${connectionInfo.hostname}`;
      internalState = {
        currentView: "terminal" as const,
        connectedHost: `${connectionInfo.username}@${connectionInfo.hostname}`,
        isConnected: true,
        connectionId: connectionInfo.connectionId,
        terminalId: connectionInfo.terminalId,
        username: connectionInfo.username,
        hostname: connectionInfo.hostname,
        port: connectionInfo.port,
      };
    } else {
      // Default empty tab
      internalState = {
        currentView: "host-list" as const,
        connectedHost: null,
        isConnected: false,
      };
    }

    const newTab: Tab = {
      id: newTabId,
      title,
      icon: TerminalIcon,
      type: "dynamic",
      closable: true,
      internalState,
    };

    tabs = [...tabs, newTab];
    setTimeout(() => {
      switchTab(newTabId);
    }, 30);
  }

  /**
   * Creates a new local terminal tab (xterm without SSH)
   */
  function addLocalTerminalTab() {
    const newTabId = `local-terminal-${Date.now()}`;

    const newTab: Tab = {
      id: newTabId,
      title: "Local Terminal",
      icon: TerminalIcon,
      type: "dynamic",
      closable: true,
      internalState: {
        currentView: "local-terminal" as const,
        connectedHost: null,
        isConnected: true,
      },
    };

    tabs = [...tabs, newTab];
    setTimeout(() => {
      switchTab(newTabId);
    }, 30);
  }

  /**
   * Creates a new serial connection tab
   */
  function addSerialTab() {
    const newTabId = `serial-${Date.now()}`;

    const newTab: Tab = {
      id: newTabId,
      title: "Serial",
      icon: TerminalIcon,
      type: "dynamic",
      closable: true,
      internalState: {
        currentView: "serial" as const,
        connectedHost: null,
        isConnected: false,
      },
    };

    tabs = [...tabs, newTab];
    setTimeout(() => {
      switchTab(newTabId);
    }, 30);
  }

  // Provide the function to child components via context
  setContext("createNewTerminalTab", addNewTerminalTab);
  setContext("createLocalTerminalTab", addLocalTerminalTab);
  setContext("createSerialTab", addSerialTab);

  /**
   * Updates a tab's internal state (e.g., when connecting to a host)
   * Also updates the tab title based on the new state
   */
  function updateTabState(tabId: string, newState: any) {
    const tab = tabs.find((t) => t.id === tabId);
    if (tab && tab.internalState) {
      tab.internalState = { ...tab.internalState, ...newState };

      // Update tab title based on state
      if (newState.connectedHost) {
        tab.title = `${newState.connectedHost}`;
      } else if (newState.currentView === "host-list") {
        tab.title = "Host List";
      }
    }
  }

  /**
   * Refreshes vault data (hosts, credentials) after unlock
   */
  async function refreshVaultData() {
    try {
      // Refresh vault list to get updated unlock status
      const vaults = await listVaults();
      vaultsState.set(vaults);
      
      // Find and set the unlocked vault as active
      const unlockedVault = vaults.find(v => v.isUnlocked);
      if (unlockedVault) {
        activeVaultIdState.set(unlockedVault.id);
        
        // Load hosts and credentials
        hostsState.setLoading(true);
        credentialsState.setLoading(true);
        
        const [hosts, credentials] = await Promise.all([
          getHosts(),
          getCredentials(),
        ]);
        
        hostsState.set(hosts);
        credentialsState.set(credentials);
      }
    } catch (err) {
      console.error("Failed to refresh vault data:", err);
      hostsState.setError(String(err));
    } finally {
      hostsState.setLoading(false);
      credentialsState.setLoading(false);
    }
  }

  function handleVaultUnlockSuccess() {
    vaultUnlockDialogState.close();
    refreshVaultData();
  }

  function handleVaultUnlockCancel() {
    vaultUnlockDialogState.close();
  }
</script>

<VaultWatcher />

<!-- <div class="fixed inset-0 z-50 bg-titlebar-background"></div> -->
<div
  class="antialiased absolute inset-0 flex flex-col h-screen bg-titlebar-background"
>
  <!-- Titlebar -->
  <div
    class="select-none min-h-10 box-border text-sm flex items-center gap-2 mt-1 titlebar"
  >
    <!-- Traffic lights space (macOS) or minimal padding (Other platforms) -->
    <div class={isMac ? "w-[80px]" : "w-[2px]"} data-tauri-drag-region></div>

    <!-- Workspace Selector -->
    <WorkspaceSelector />

    <!-- Tab bar with modular TabBar component -->
    <TabBar
      {tabs}
      {activeTabId}
      onTabSwitch={switchTab}
      onTabClose={closeTab}
      onAddTab={addNewTerminalTab}
    />

    <!-- Window controls (Not on Mac, as it uses traffic lights on the left-hand side) -->
    {#if !isMac}
      <div class="ml-auto h-full mr-2 flex items-center">
        <button
          onclick={() => appWindow.minimize()}
          class="h-8 w-8 rounded-lg hover:bg-zinc-600/60 transition-colors flex justify-center items-center"
        >
          <Minus size={16} />
        </button>
        <button
          onclick={() => appWindow.toggleMaximize()}
          class="h-8 w-8 rounded-lg hover:bg-zinc-600/60 transition-colors flex justify-center items-center"
        >
          <Maximize size={16} />
        </button>
        <button
          onclick={() => appWindow.close()}
          class="h-8 w-8 rounded-lg hover:bg-red-600/60 transition-colors flex justify-center items-center"
        >
          <X size={16} />
        </button>
      </div>
    {/if}
  </div>

  <!-- Main content area with spacing and rounded corners -->
  <div class="flex overflow-hidden flex-1">
    <div class="w-14 flex flex-col justify-start sidebar">
      <!-- Sidebar Navigation -->
      <Sidebar {activePanel} onPanelToggle={togglePanel} />
    </div>
    <div class="relative flex-1 overflow-hidden m-1 ml-0 rounded-xl">
      <!-- Side Panel -->
      <SideMenu bind:width={sideMenuWidth} {activePanel} onClose={closePanel} />

      <!-- Main content with blur effect when panel is open -->
      <div
        class="main-content h-full ml-auto {activePanel &&
        !sideMenuPinnedState.value
          ? isLinux
            ? 'opacity-20'
            : 'blur-sm'
          : ''} {isResizingState.value ? '' : 'transition-all duration-300'}"
        onclick={() => {
          if (activePanel && !sideMenuPinnedState.value) {
            closePanel();
          }
        }}
        style="width: calc(100% - ({activePanel && sideMenuPinnedState.value
          ? sideMenuWidth
          : 0}px + {activePanel ? 0.5 : 0}rem));"
      >
        <!-- Tab content with modular TabContent component -->
        <TabContent
          {tabs}
          {activeTabId}
          {isTransitioning}
          onUpdateTabState={updateTabState}
        >
          {@render children()}
        </TabContent>
      </div>
    </div>
  </div>
</div>

<!-- Global Dialogs -->
<CreateVaultDialog />
<VaultUnlockDialog 
  vault={vaultUnlockDialogState.vault}
  onSuccess={handleVaultUnlockSuccess}
  onCancel={handleVaultUnlockCancel}
/>

<style>
  @keyframes contentIn {
    0% {
      opacity: 0;
      transform: scale(0.95);
    }
    100% {
      opacity: 1;
      transform: scale(1);
    }
  }
  .main-content {
    animation: contentIn 0.2s ease-out;
  }
  @keyframes sidebarIn {
    0% {
      opacity: 0;
      transform: translateX(-100%);
    }
    100% {
      opacity: 1;
      transform: translateX(0);
    }
  }
  .sidebar {
    animation: sidebarIn 0.2s ease-out;
  }
  @keyframes titlebarIn {
    0% {
      opacity: 0;
      transform: translateY(-100%);
    }
    100% {
      opacity: 1;
      transform: translateY(0);
    }
  }
  .titlebar {
    animation: titlebarIn 0.2s ease-out;
  }
</style>
