export type VaultStorageType = 'local' | 'cloud' | 'self-hosted';

export type SyncStatus = 'idle' | 'syncing' | 'conflict' | 'error';

export type ConflictStrategy = 'keep-local' | 'keep-remote' | 'auto-merge';

export interface VaultState {
	id: string;
	name: string;
	storageType: VaultStorageType;
	syncStatus: SyncStatus;
	lastSyncedAt?: string;
	secretsCount?: number;
	isDirty: boolean;
}

export interface VaultMetadata {
	id: string;
	name: string;
	hash: string;
	sizeBytes: number;
	metadata: {
		secretsCount?: number;
		[key: string]: any;
	};
	createdAt?: string;
	updatedAt?: string;
	lastSyncedAt?: string;
}

export interface CreateVaultOptions {
	name: string;
	password: string;
	storageType: VaultStorageType;
	filePath?: string;
}

export interface Credential {
	id: string;
	name: string;
	credentialType: string;
	username?: string;
	password?: string;
	privateKey?: string;
	publicKey?: string;
	passphrase?: string;
	certificateData?: string;
	createdAt: number;
	updatedAt: number;
}

export interface Host {
	id: string;
	name: string;
	hostname: string;
	port: number;
	username?: string;
	startupCommand?: string;
	encoding?: string;
	envVars: Record<string, string>;
	createdAt: number;
	updatedAt: number;
}
