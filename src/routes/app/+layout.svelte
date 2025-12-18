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
    Settings,
  } from "@lucide/svelte";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { goto } from "$app/navigation";

  // Import modular components
  import TabBar from "../../components/TabBar.svelte";
  import TabContent from "../../components/TabContent.svelte";
  import Sidebar from "../../components/Sidebar.svelte";
  import SidePanel from "../../components/SidePanel.svelte";
  import WorkspaceSelector from "../../components/WorkspaceSelector.svelte";
  import CreateVaultDialog from "../../components/CreateVaultDialog.svelte";
  import type { Tab } from "../../types/tab";
  import Button from "../../components/ui/Button.svelte";
  import { loadWorkspaces } from "../../states/workspace.svelte";
  import { loadVaults, syncCloudVaults } from "../../states/vault.svelte";
  import { closeTerminalSession, disconnectSSH } from "../../lib/ssh-service";
  import { isAuthenticated, validateSession, logout } from "../../lib/auth";

  let isMac: boolean = $state(false);
  let showSessionExpiredDialog = $state(false);
  const appWindow = getCurrentWindow();

  /**
   * Fetch system platform information on component mount
   * Used to determine if we should show macOS traffic lights or Windows controls
   */
  onMount(async () => {
    isMac = (await invoke("platform")) === "macos";

    // Load workspaces from backend
    await loadWorkspaces();

    // Load vaults
    await loadVaults();

    // Validate session and sync cloud vaults if authenticated
    try {
      const authenticated = await isAuthenticated();
      if (authenticated) {
        console.log("[AUTH] User has stored credentials, validating session...");
        const sessionValid = await validateSession();
        
        if (sessionValid) {
          console.log("[AUTH] Session is valid");
          console.log("[VAULTS] Syncing cloud vaults...");
          const syncedIds = await syncCloudVaults();
          console.log(`[VAULTS] Synced ${syncedIds.length} cloud vaults`);
        } else {
          console.log("[AUTH] Session expired, prompting for re-login");
          showSessionExpiredDialog = true;
        }
      }
    } catch (error) {
      console.error("[AUTH] Failed to validate session:", error);
      // Show session expired dialog on validation errors
      showSessionExpiredDialog = true;
    }
  });

  /**
   * Handle re-login action from session expired dialog
   */
  async function handleReLogin() {
    try {
      // Clear any stale auth data
      await logout();
    } catch (error) {
      console.error("Error during logout:", error);
    }
    // Navigate to onboarding for fresh login
    goto("/onboarding");
  }

  /**
   * Handle continue without login
   */
  function handleContinueOffline() {
    showSessionExpiredDialog = false;
  }

  // ============================================
  // Sidebar Panel State Management
  // ============================================

  let activePanel = $state<string | null>(null);
  let showCreateVaultDialog = $state(false);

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

  function openCreateVaultDialog() {
    showCreateVaultDialog = true;
  }

  // ============================================
  // Tab State Management
  // ============================================

  let activeTabId = $state("welcome");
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
    {
      id: "terminal-1",
      title: "root@server1",
      icon: TerminalIcon,
      type: "dynamic",
      closable: true,
      internalState: {
        currentView: "host-list",
        connectedHost: null,
        isConnected: false,
      },
    },
  ]);

  /**
   * Switches to a different tab with smooth transition animation
   * Prevents switching if already transitioning or clicking the active tab
   */
  function switchTab(tabId: string) {
    if (tabId === activeTabId || isTransitioning) return;

    isTransitioning = true;

    // Delay the actual tab switch to allow zoom-out animation to complete
    setTimeout(() => {
      activeTabId = tabId;
      setTimeout(() => {
        isTransitioning = false;
      }, 50);
    }, 150);
  }

  /**
   * Closes a tab and switches to another if the closed tab was active
   * Also disconnects SSH connection if the tab has one
   */
  async function closeTab(tabId: string) {
    const tabIndex = tabs.findIndex((tab) => tab.id === tabId);
    if (tabIndex === -1) return;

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
    switchTab(newTabId);
  }

  // Provide the function to child components via context
  setContext("createNewTerminalTab", addNewTerminalTab);
  setContext("openCreateVaultDialog", openCreateVaultDialog);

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

<div
  class="antialiased absolute inset-0 flex flex-col h-screen bg-titlebar-background"
>
  <!-- Titlebar -->
  <div
    class="select-none min-h-10 box-border text-sm flex items-center gap-2 mt-1"
  >
    <!-- Traffic lights space (macOS) or minimal padding (Windows) -->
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

    <!-- Window controls (Windows only) -->
    {#if !isMac}
      <div class="ml-auto h-full mr-2 flex items-center ">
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
    <div class="w-14 flex flex-col justify-start">
      <!-- Sidebar Navigation -->
      <Sidebar {activePanel} onPanelToggle={togglePanel} />
    </div>
    <div class="relative flex-1 overflow-hidden m-1 ml-0 rounded-xl">
      <!-- Side Panel -->
      <SidePanel {activePanel} onClose={closePanel} />

      <!-- Main content with blur effect when panel is open -->
      <div
        class="h-full {activePanel
          ? 'blur-sm pointer-events-none'
          : ''} transition-all duration-300"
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
<CreateVaultDialog
  isOpen={showCreateVaultDialog}
  onClose={() => showCreateVaultDialog = false}
/>

<!-- Session Expired Dialog -->
{#if showSessionExpiredDialog}
  <div class="fixed inset-0 bg-black/50 flex items-center justify-center z-50">
    <div class="bg-zinc-800 rounded-xl p-6 max-w-md mx-4 shadow-2xl border border-zinc-700">
      <h2 class="text-xl font-semibold text-white mb-2">Session Expired</h2>
      <p class="text-zinc-400 mb-6">
        Your session has expired. Please sign in again to continue using cloud features like vault sync.
      </p>
      <div class="flex gap-3 justify-end">
        <Button 
          variant="secondary" 
          onclick={handleContinueOffline}
        >
          Continue Offline
        </Button>
        <Button 
          variant="primary" 
          onclick={handleReLogin}
        >
          Sign In
        </Button>
      </div>
    </div>
  </div>
{/if}
