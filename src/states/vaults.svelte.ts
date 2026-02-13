import type { VaultMetadata, Host, Credential } from "$lib/vaults";

export const vaultsState = $state({
  value: [] as VaultMetadata[],
  set(vaults: VaultMetadata[]) {
    this.value = vaults;
  },
  getActiveVault(): VaultMetadata | null {
    if (activeVaultIdState.value === null) return null;
    return this.value.find(v => v.id === activeVaultIdState.value) ?? null;
  },
  isVaultUnlocked(): boolean {
    const vault = this.getActiveVault();
    return vault?.isUnlocked ?? false;
  },
});

export const activeVaultIdState = $state({
  value: null as string | null,
  set(vaultId: string | null) {
    this.value = vaultId;
  },
});

// Track if we're initializing (checking for last vault to restore)
export const vaultInitializingState = $state({
  value: true,
  set(initializing: boolean) {
    this.value = initializing;
  },
});

// Vault unlock dialog state
export const vaultUnlockDialogState = $state({
  vault: null as VaultMetadata | null,
  open(vault: VaultMetadata) {
    this.vault = vault;
  },
  close() {
    this.vault = null;
  },
});

// Hosts from current vault
export const hostsState = $state({
  value: [] as Host[],
  isLoading: false,
  error: null as string | null,
  set(hosts: Host[]) {
    this.value = hosts;
    this.error = null;
  },
  setLoading(loading: boolean) {
    this.isLoading = loading;
  },
  setError(error: string | null) {
    this.error = error;
  },
  clear() {
    this.value = [];
    this.error = null;
    this.isLoading = false;
  },
});

// Credentials from current vault
export const credentialsState = $state({
  value: [] as Credential[],
  isLoading: false,
  error: null as string | null,
  set(credentials: Credential[]) {
    this.value = credentials;
    this.error = null;
  },
  setLoading(loading: boolean) {
    this.isLoading = loading;
  },
  setError(error: string | null) {
    this.error = error;
  },
  clear() {
    this.value = [];
    this.error = null;
    this.isLoading = false;
  },
});
