<script lang="ts">
	import { Send, Bot, User, Sparkles } from "@lucide/svelte";
	import Button from "../ui/Button.svelte";
	import Input from "../ui/Input.svelte";
	import { tick } from "svelte";

	type Message = {
		role: "user" | "assistant";
		content: string;
	};

	let messages = $state<Message[]>([
		{
			role: "assistant",
			content: "Hello! I'm your AI assistant. How can I help you manage your vaults today?",
		},
	]);

	let inputValue = $state("");
	let chatContainer: HTMLDivElement;
	let isTyping = $state(false);

	function scrollToBottom() {
		if (chatContainer) {
			chatContainer.scrollTop = chatContainer.scrollHeight;
		}
	}

	async function handleSubmit() {
		if (!inputValue.trim() || isTyping) return;

		const userMsg = inputValue;
		inputValue = ""; // clear input

		messages.push({ role: "user", content: userMsg });
		await tick();
		scrollToBottom();
		
		isTyping = true;

		// Simulate AI thinking and response
		setTimeout(async () => {
			messages.push({
				role: "assistant",
				content: "I'm a demo agent for now. I can't actually do anything yet! Connect me to a backend to make me useful.",
			});
			isTyping = false;
			await tick();
			scrollToBottom();
		}, 1000);
	}

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === "Enter" && !e.shiftKey) {
			e.preventDefault();
			handleSubmit();
		}
	}
</script>

<div class="flex flex-col h-full w-full bg-background/30">
	<div class="border-b border-border/40 p-3 flex items-center gap-2 select-none">
		<div class="p-1.5 rounded-md bg-primary/10 text-primary">
			<Sparkles class="size-3.5" />
		</div>
		<span class="text-xs font-semibold tracking-wide text-muted-foreground uppercase">Hana Assistant</span>
	</div>

	<div class="flex-1 overflow-y-auto p-4 space-y-5" bind:this={chatContainer}>
		{#each messages as msg}
			<div class="flex gap-3 {msg.role === 'user' ? 'flex-row-reverse' : ''} group">
				<div
					class="size-8 rounded-xl flex items-center justify-center shrink-0 border border-border/50 shadow-sm
                    {msg.role === 'assistant'
						? 'bg-background text-foreground'
						: 'bg-primary text-primary-foreground border-transparent'}"
				>
					{#if msg.role === "assistant"}
						<Bot class="size-4" />
					{:else}
						<User class="size-4" />
					{/if}
				</div>

				<div class="flex flex-col max-w-[85%] gap-1">
					<div class="flex items-center gap-2 {msg.role === 'user' ? 'justify-end' : ''}">
						<span class="text-[10px] text-muted-foreground font-medium opacity-0 group-hover:opacity-100 transition-opacity">
							{msg.role === 'assistant' ? 'AI Agent' : 'You'}
						</span>
					</div>
					<div
						class="px-4 py-2.5 text-sm leading-relaxed shadow-sm
                        {msg.role === 'assistant'
							? 'bg-secondary/50 text-foreground rounded-2xl rounded-tl-sm border border-border/50'
							: 'bg-primary text-primary-foreground rounded-2xl rounded-tr-sm'}"
					>
						{msg.content}
					</div>
				</div>
			</div>
		{/each}

		{#if isTyping}
			<div class="flex gap-3">
				<div class="size-8 rounded-xl flex items-center justify-center shrink-0 bg-background border border-border/50 shadow-sm">
					<Bot class="size-4 animate-pulse text-muted-foreground" />
				</div>
				<div class="flex items-center gap-1 h-8 px-2">
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce [animation-delay:-0.3s]"></div>
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce [animation-delay:-0.15s]"></div>
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce"></div>
				</div>
			</div>
		{/if}
	</div>

	<div class="p-3 border-t border-border/40 bg-background/30 backdrop-blur-sm">
		<div class="flex gap-2 items-center">
			<Input
				placeholder="Ask Hana anything..."
				bind:value={inputValue}
				onkeydown={handleKeydown}
				class="bg-secondary/50 border-transparent focus:bg-background h-10"
                disabled={isTyping}
			/>
			<Button 
                variant="primary" 
                onclick={handleSubmit} 
                class="size-10 p-0 rounded-xl shrink-0" 
                disabled={!inputValue.trim() || isTyping}
            >
				<Send class="size-4" />
			</Button>
		</div>
	</div>
</div>
