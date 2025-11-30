export type WorkspaceSourceType = "local" | "cloud" | "self-hosted";

export interface Workspace {
	id: string;
	name: string;
	sourceType: WorkspaceSourceType;
	vaultId?: string; // Associated vault ID
	color?: string; // Hex color for visual differentiation
	lastAccessed?: number; // Unix timestamp
	syncStatus?: "synced" | "syncing" | "offline" | "error";
	// Source-specific configuration
	config: WorkspaceConfig;
}

export type WorkspaceConfig =
	| LocalWorkspaceConfig
	| CloudWorkspaceConfig
	| SelfHostedWorkspaceConfig;

export interface LocalWorkspaceConfig {
	type: "local";
	path: string; // Path to local encrypted SQLite file
}

export interface CloudWorkspaceConfig {
	type: "cloud";
	endpoint: string; // Cloud API endpoint
	token?: string; // API token (stored in keychain)
}

export interface SelfHostedWorkspaceConfig {
	type: "self-hosted";
	endpoint: string;
	port?: number;
	authMethod?: "token" | "oauth" | "basic";
}
