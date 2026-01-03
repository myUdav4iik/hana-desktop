import type { VaultMetadata } from "./vaults";

export const platformState = $state({
  value: "" as string,
  set(platform: string) {
    this.value = platform;
  },
});

export const vaultsState = $state({
  value: [] as VaultMetadata[],
  set(vaults: VaultMetadata[]) {
    this.value = vaults;
  },
});

export const activeVaultIdState = $state({
  value: 0,
  set(vaultId: number) {
    this.value = vaultId;
  },
});