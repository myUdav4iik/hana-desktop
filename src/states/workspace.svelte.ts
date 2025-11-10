import type { Workspace } from "../types/workspace";
import { invoke } from "@tauri-apps/api/core";

// Global workspace state using Svelte 5 runes with object wrapper pattern
export const workspaceState = $state({
	activeWorkspaceId: null as string | null,
	workspaces: [] as Workspace[],
	isLoadingWorkspaces: false
});

/**
 * Get the currently active workspace
 */
export function getActiveWorkspace(): Workspace | null {
	return workspaceState.workspaces.find((w) => w.id === workspaceState.activeWorkspaceId) || null;
}

/**
 * Switch to a different workspace
 */
export async function switchWorkspace(workspaceId: string) {
	if (workspaceId === workspaceState.activeWorkspaceId) return;

	const workspace = workspaceState.workspaces.find((w) => w.id === workspaceId);
	if (!workspace) {
		console.error(`Workspace ${workspaceId} not found`);
		return;
	}

	try {
		// Update active workspace in backend
		await invoke("set_active_workspace", { workspaceId });

		// Load workspace data
		await invoke("load_workspace", { workspaceId });

		workspaceState.activeWorkspaceId = workspaceId;

		// Update last accessed timestamp
		workspace.lastAccessed = Date.now();

		// Save updated workspace list
		await saveWorkspaces();

		console.log(`Switched to workspace: ${workspace.name}`);
	} catch (error) {
		console.error("Failed to switch workspace:", error);
	}
}

/**
 * Add a new workspace
 */
export async function addWorkspace(workspace: Workspace) {
	try {
		// Add workspace to backend
		await invoke("add_workspace", { workspace });

		workspaceState.workspaces = [...workspaceState.workspaces, workspace];

		// If this is the first workspace, make it active
		if (workspaceState.workspaces.length === 1) {
			await switchWorkspace(workspace.id);
		}

		// Save workspace list
		await saveWorkspaces();
	} catch (error) {
		console.error("Failed to add workspace:", error);
	}
}

/**
 * Update an existing workspace
 */
export function updateWorkspace(workspaceId: string, updates: Partial<Workspace>) {
	const workspace = workspaceState.workspaces.find((w) => w.id === workspaceId);
	if (!workspace) return;

	Object.assign(workspace, updates);
}

/**
 * Remove a workspace
 */
export async function removeWorkspace(workspaceId: string) {
	try {
		// Remove workspace from backend
		await invoke("remove_workspace", { workspaceId });

		workspaceState.workspaces = workspaceState.workspaces.filter((w) => w.id !== workspaceId);

		// If we deleted the active workspace, switch to another
		if (workspaceState.activeWorkspaceId === workspaceId && workspaceState.workspaces.length > 0) {
			await switchWorkspace(workspaceState.workspaces[0].id);
		} else if (workspaceState.workspaces.length === 0) {
			workspaceState.activeWorkspaceId = null;
		}

		// Save workspace list
		await saveWorkspaces();
	} catch (error) {
		console.error("Failed to remove workspace:", error);
	}
}

/**
 * Load workspaces from backend
 */
export async function loadWorkspaces() {
	workspaceState.isLoadingWorkspaces = true;
	try {
		// Try to load from persistent storage first
		const storedWorkspaces = await invoke<Workspace[]>("load_workspaces_from_storage");

		if (storedWorkspaces.length > 0) {
			workspaceState.workspaces = storedWorkspaces;

			// Get active workspace from backend
			const activeId = await invoke<string | null>("get_active_workspace");
			if (activeId) {
				workspaceState.activeWorkspaceId = activeId;
			}
		} else {
			// Create a default local workspace if none exist
			const defaultWorkspace: Workspace = {
				id: "default",
				name: "Local Workspace",
				sourceType: "local",
				color: "#3b82f6", // Blue
				lastAccessed: Date.now(),
				syncStatus: "synced",
				config: {
					type: "local",
					path: "~/.hana/default.db"
				}
			};
			await addWorkspace(defaultWorkspace);
		}
	} catch (error) {
		console.error("Failed to load workspaces:", error);
	} finally {
		workspaceState.isLoadingWorkspaces = false;
	}
}

/**
 * Save workspaces to persistent storage
 */
export async function saveWorkspaces() {
	try {
		await invoke("save_workspaces");
	} catch (error) {
		console.error("Failed to save workspaces:", error);
	}
}

/**
 * Get workspace color with fallback
 */
export function getWorkspaceColor(workspace: Workspace | null): string {
	if (!workspace) return "#6b7280"; // Gray fallback
	return workspace.color || "#3b82f6";
}

/**
 * Get workspace icon based on source type
 */
export function getWorkspaceIcon(sourceType: Workspace["sourceType"]): string {
	switch (sourceType) {
		case "local":
			return "folder";
		case "cloud":
			return "cloud";
		case "self-hosted":
			return "server";
		default:
			return "folder";
	}
}
