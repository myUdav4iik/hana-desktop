<script lang="ts">
  import { vaultsState } from "../../states/vaults.svelte";
  import { listVaults, type VaultMetadata } from "$lib/vaults";

  $effect(() => {
    listVaults().then((fetchedVaults) => {
      vaultsState.set(fetchedVaults);
    });
  });
</script>
