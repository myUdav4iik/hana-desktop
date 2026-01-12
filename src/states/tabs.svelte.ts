import type { Tab } from "../types/tab";

/**
 * Global animation state for tab interactions
 * 
 * @property zoomOut - Pressure-based zoom level (0-1)
 *   - 0 = no zoom (normal size)
 *   - 1 = max zoom out (80% scale)
 *   - GSAP handles smooth interpolation, not CSS transitions
 */
export const animation = $state({ zoomOut: 0 });

/**
 * Global tabs state for sharing across components
 * This allows the AI panel to access terminal tabs
 */
class TabsState {
    private _tabs = $state<Tab[]>([]);
    private _activeTabId = $state<string>("home");

    get tabs() {
        return this._tabs;
    }

    set tabs(value: Tab[]) {
        this._tabs = value;
    }

    get activeTabId() {
        return this._activeTabId;
    }

    set activeTabId(value: string) {
        this._activeTabId = value;
    }

    /**
     * Get all terminal tabs that have an active connection
     * Includes both SSH terminals and local terminals
     */
    get connectedTerminals() {
        return this._tabs.filter(
            tab => tab.type === "dynamic" && 
                   tab.internalState?.isConnected && 
                   tab.internalState?.terminalId &&
                   (tab.internalState?.currentView === "terminal" || 
                    tab.internalState?.currentView === "local-terminal")
        );
    }

    /**
     * Get terminal info by tab ID
     * Supports both SSH terminals and local terminals
     */
    getTerminalInfo(tabId: string) {
        const tab = this._tabs.find(t => t.id === tabId);
        if (tab?.internalState?.isConnected && tab.internalState?.terminalId) {
            // For local terminals, use a special connection ID
            const isLocalTerminal = tab.internalState.currentView === "local-terminal";
            return {
                terminalId: tab.internalState.terminalId,
                connectionId: tab.internalState.connectionId || (isLocalTerminal ? "local" : undefined),
                host: tab.internalState.connectedHost || 
                      (isLocalTerminal ? "Local Terminal" : `${tab.internalState.username}@${tab.internalState.hostname}`),
            };
        }
        return null;
    }
}

export const tabsState = new TabsState();

