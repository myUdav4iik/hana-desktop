import type { VaultMetadata } from "$lib/vaults";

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
