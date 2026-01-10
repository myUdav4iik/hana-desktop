<script lang="ts">
  let { children } = $props();

  import { invoke } from "@tauri-apps/api/core";
  import { onMount, setContext } from "svelte";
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
  import type { Tab } from "../../types/tab";
  import { closeTerminalSession, disconnectSSH } from "../../lib/ssh-service";
  import VaultWatcher from "../../components/watchers/VaultWatcher.svelte";
  import { platformState, createVaultDialogState, sideMenuPinnedState } from "../../states/misc.svelte";
  import { tabsState } from "../../states/tabs.svelte";

  const isMac = platformState.value === "macos";
  const isLinux = platformState.value === "linux";
  const appWindow = getCurrentWindow();

  // ============================================
  // Sidebar Panel State Management
  // ============================================

  let activePanel = $state<string | null>(null);
  let sideMenuWidth = $state(320);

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
  }

  function closePanel() {
    activePanel = null;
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
    }, 1);
  }

  // Provide the function to child components via context
  setContext("createNewTerminalTab", addNewTerminalTab);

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
        class="main-content h-full ml-auto {activePanel && !sideMenuPinnedState.value
          ? (isLinux ? 'opacity-20' : 'blur-sm')
          : ''} transition-all duration-300"
          onclick={() => {
            if (activePanel && !sideMenuPinnedState.value) {
              closePanel();
            }
          }}
        style="width: calc(100% - ({activePanel && sideMenuPinnedState.value ? sideMenuWidth : 0}px));"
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
