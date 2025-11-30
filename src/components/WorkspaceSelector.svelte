<script lang="ts">
	import { ChevronDown, FolderOpen, Cloud, Server, Plus, Check } from "@lucide/svelte";
	import {
		getActiveWorkspace,
		workspaceState,
		switchWorkspace,
		getWorkspaceColor,
		getWorkspaceIcon
	} from "../states/workspace.svelte";
	import { onMount, getContext } from "svelte";

	const openCreateVaultDialog = getContext<() => void>('openCreateVaultDialog');

	let isOpen = $state(false);
	let dropdownRef: HTMLDivElement;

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
		switchWorkspace(workspaceId);
		isOpen = false;
	}

	function handleAddWorkspace() {
		openCreateVaultDialog();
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

	function getSyncStatusLabel(status: string | undefined) {
		switch (status) {
			case "synced":
				return "Synced";
			case "syncing":
				return "Syncing...";
			case "offline":
				return "Offline";
			case "error":
				return "Error";
			default:
				return "";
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
		<div class="w-1.5 h-1.5 rounded-full shrink-0" style="background-color: {getWorkspaceColor(getActiveWorkspace())}">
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

			<div class="p-2 max-h-80 overflow-y-auto">
				{#each workspaceState.workspaces as workspace (workspace.id)}
					{@const IconComponent = getIconComponent(workspace.sourceType)}
					<button
						class="flex items-center justify-between w-full px-3 py-2.5 bg-transparent border-none rounded-lg text-white text-[13px] cursor-pointer transition-all duration-150 mb-1 hover:bg-white/[0.08] {workspace.id === getActiveWorkspace()?.id ? 'bg-white/10' : ''}"
						onclick={() => handleWorkspaceClick(workspace.id)}
					>
						<div class="flex items-center gap-2.5 flex-1 min-w-0">
							<div
								class="w-1.5 h-1.5 rounded-full shrink-0"
								style="background-color: {workspace.color || '#3b82f6'}"
							></div>
							<IconComponent size={16} class="text-white/70 shrink-0" />
							<div class="flex flex-col items-start gap-0.5 flex-1 min-w-0">
								<span class="font-medium overflow-hidden text-ellipsis text-left whitespace-nowrap w-full">{workspace.name}</span>
								<span class="text-[11px] text-white/50">
									{getSyncStatusLabel(workspace.syncStatus)}
								</span>
							</div>
						</div>
						{#if workspace.id === getActiveWorkspace()?.id}
							<Check size={16} class="text-blue-500 shrink-0" />
						{/if}
					</button>
				{/each}
			</div>

			<div class="p-2 border-t border-border">
				<button class="flex items-center justify-center gap-2 w-full px-3 py-2.5 bg-transparent border border-dashed border-border rounded-lg text-white/70 text-[13px] font-medium cursor-pointer transition-all duration-150 hover:bg-white/5 hover:border-border hover:text-white" onclick={handleAddWorkspace}>
					<Plus size={16} />
					<span>Add Vault</span>
				</button>
			</div>
		</div>
	{/if}
</div>
