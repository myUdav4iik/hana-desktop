<script lang="ts">
	import { ChevronDown, FolderOpen, Cloud, Server, Plus, Check } from "@lucide/svelte";
	import { onMount, getContext } from "svelte";

	const openCreateVaultDialog = getContext<() => void>('openCreateVaultDialog');

	let isOpen = $state(false);
	let dropdownRef: HTMLDivElement;

    // Mock data
    const workspaces = [
        { id: "1", name: "Personal Vault", sourceType: "cloud", color: "#10b981" },
        { id: "2", name: "Work Vault", sourceType: "local", color: "#3b82f6" }
    ];
    let activeWorkspaceId = $state("1");

    function getActiveWorkspace() {
        return workspaces.find(w => w.id === activeWorkspaceId);
    }

	// Close dropdown when clicking outside
	onMount(() => {
		function handleClickOutside(event: MouseEvent) {
			if (dropdownRef && !dropdownRef.contains(event.target as Node)) {
				isOpen = false;
			}
		}

		document.addEventListener("click", handleClickOutside);
		return () => document.removeEventListener("click", handleClickOutside);
	});

	// Close dropdown on escape key
	function handleKeydown(event: KeyboardEvent) {
		if (event.key === "Escape") {
			isOpen = false;
		}
	}

	function toggleDropdown() {
		isOpen = !isOpen;
	}

	function handleWorkspaceClick(workspaceId: string) {
		activeWorkspaceId = workspaceId;
		isOpen = false;
	}

	function handleAddWorkspace() {
		if (openCreateVaultDialog) openCreateVaultDialog();
		isOpen = false;
	}

	function getIconComponent(sourceType: string) {
		switch (sourceType) {
			case "local":
				return FolderOpen;
			case "cloud":
				return Cloud;
			case "self-hosted":
				return Server;
			default:
				return FolderOpen;
		}
	}
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="relative flex items-center" bind:this={dropdownRef}>
	<button
		class="flex items-center gap-1.5 px-2 py-1 h-7 bg-transparent border border-border rounded-md text-white text-[11px] font-medium cursor-pointer transition-all duration-200 min-w-[90px] max-w-[130px] hover:bg-white/5 hover:border-border"
		onclick={toggleDropdown}
		aria-label="Select workspace"
		aria-expanded={isOpen}
	>
		<div class="w-1.5 h-1.5 rounded-full shrink-0" style="background-color: {getActiveWorkspace()?.color || '#666'}">
		</div>
		<span class="flex-1 text-left overflow-hidden text-ellipsis whitespace-nowrap leading-none">
			{getActiveWorkspace()?.name || "No Workspace"}
		</span>
		<ChevronDown size={12} class="shrink-0 transition-transform duration-200 text-white/60 -ml-0.5 {isOpen ? 'rotate-180' : ''}" />
	</button>

	{#if isOpen}
		<div class="absolute top-[calc(100%+8px)] left-0 min-w-[280px] bg-[#1f1f1f] border border-border rounded-xl shadow-[0_20px_25px_-5px_rgba(0,0,0,0.3),0_10px_10px_-5px_rgba(0,0,0,0.2)] z-[1000] animate-in fade-in slide-in-from-top-2 duration-150">
			<div class="px-4 py-3 border-b border-border">
				<span class="text-xs font-semibold text-white/60 uppercase tracking-wide">Vaults</span>
			</div>
            
            <div class="p-2 space-y-1">
                {#each workspaces as workspace}
                    <button
                        class="w-full flex items-center gap-3 px-3 py-2 rounded-lg hover:bg-white/5 transition-colors text-left group"
                        onclick={() => handleWorkspaceClick(workspace.id)}
                    >
                        <div class="p-1.5 rounded-md bg-white/5 text-white/80 group-hover:text-white transition-colors">
                            <svelte:component this={getIconComponent(workspace.sourceType)} size={14} />
                        </div>
                        <div class="flex-1 min-w-0">
                            <div class="text-sm font-medium text-white truncate">{workspace.name}</div>
                            <div class="text-[10px] text-white/40 truncate capitalize">{workspace.sourceType}</div>
                        </div>
                        {#if activeWorkspaceId === workspace.id}
                            <Check size={14} class="text-primary" />
                        {/if}
                    </button>
                {/each}
            </div>

            <div class="p-2 border-t border-border">
                <button
                    class="w-full flex items-center gap-2 px-3 py-2 rounded-lg hover:bg-white/5 transition-colors text-left text-sm text-white/60 hover:text-white"
                    onclick={handleAddWorkspace}
                >
                    <Plus size={14} />
                    <span>Add New Vault</span>
                </button>
            </div>
        </div>
    {/if}
</div>
