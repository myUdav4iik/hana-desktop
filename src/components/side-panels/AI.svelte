<script lang="ts">
	import { Send, User, Terminal, Loader2, ChevronDown, Check, Lock } from "@lucide/svelte";
	import Button from "../ui/Button.svelte";
	import Input from "../ui/Input.svelte";
	import Logo from "../ui/Logo.svelte";
	import Dialog from "../ui/Dialog.svelte";
	import { tick, onDestroy } from "svelte";
	import { tabsState } from "../../states/tabs.svelte";
	import { invoke } from "@tauri-apps/api/core";
	import { listen, type UnlistenFn } from "@tauri-apps/api/event";
	import { marked } from "marked";

	// Configure marked for safe rendering
	marked.setOptions({
		gfm: true,
		breaks: true,
	});

	function renderMarkdown(content: string): string {
		return marked.parse(content) as string;
	}

	// Terminal selection state
	let selectedTerminalTabId = $state<string | null>(null);
	let showTerminalDropdown = $state(false);

	// Track currently active session to prevent re-initialization
	let activeSessionTerminalId = $state<string | null>(null);

	// Derived: get connected terminals from global tabs state
	let connectedTerminals = $derived(tabsState.connectedTerminals);

	// Get terminal info for the selected tab
	function getSelectedTerminalInfo() {
		if (!selectedTerminalTabId) return null;
		return tabsState.getTerminalInfo(selectedTerminalTabId);
	}

	type Message = {
		id: string;
		role: "user" | "assistant" | "tool";
		content: string;
		toolName?: string;
		toolCallId?: string;
		isError?: boolean;
		isStreaming?: boolean;
	};

	// Per-terminal chat histories
	let chatHistories = $state<Map<string, Message[]>>(new Map());
	
	// Default welcome message
	const welcomeMessage: Message = {
		id: "welcome",
		role: "assistant",
		content: "Hello! I'm Hana, your AI terminal assistant. Select a terminal to get started, then ask me to help with commands, file operations, or server management.",
	};

	// Get messages for current terminal
	function getMessages(): Message[] {
		if (!selectedTerminalTabId) return [welcomeMessage];
		const terminalInfo = tabsState.getTerminalInfo(selectedTerminalTabId);
		if (!terminalInfo?.terminalId) return [welcomeMessage];
		
		if (!chatHistories.has(terminalInfo.terminalId)) {
			return [welcomeMessage];
		}
		return chatHistories.get(terminalInfo.terminalId) || [welcomeMessage];
	}

	// Set messages for current terminal
	function setMessages(msgs: Message[]) {
		const terminalInfo = getSelectedTerminalInfo();
		if (!terminalInfo?.terminalId) return;
		
		const newMap = new Map(chatHistories);
		newMap.set(terminalInfo.terminalId, msgs);
		chatHistories = newMap;
	}

	// Add message to current terminal's history
	function addMessage(msg: Message) {
		const terminalInfo = getSelectedTerminalInfo();
		if (!terminalInfo?.terminalId) return;
		
		const current = chatHistories.get(terminalInfo.terminalId) || [];
		const newMap = new Map(chatHistories);
		newMap.set(terminalInfo.terminalId, [...current, msg]);
		chatHistories = newMap;
	}

	// Update messages for current terminal with a transform function
	function updateMessages(transform: (msgs: Message[]) => Message[]) {
		const terminalInfo = getSelectedTerminalInfo();
		if (!terminalInfo?.terminalId) return;
		
		const current = chatHistories.get(terminalInfo.terminalId) || [];
		const newMap = new Map(chatHistories);
		newMap.set(terminalInfo.terminalId, transform(current));
		chatHistories = newMap;
	}

	// Derived messages for current view
	let messages = $derived(getMessages());

	let inputValue = $state("");
	let chatContainer: HTMLDivElement;
	let isTyping = $state(false);
	let isConnected = $state(false);
	let sessionActive = $state(false);
	let currentStreamingContent = $state("");
	let agentStatus = $state<"thinking" | "executing" | "reading" | "waiting" | "input" | null>(null);
	let eventUnlisten: UnlistenFn | null = null;

	// User input modal state
	let showInputModal = $state(false);
	let inputModalPrompt = $state("");
	let inputModalValue = $state("");
	let inputModalIsPassword = $state(false);
	let inputModalRequestId = $state<string | null>(null);

	function scrollToBottom() {
		if (chatContainer) {
			chatContainer.scrollTop = chatContainer.scrollHeight;
		}
	}

	function generateId(): string {
		return Math.random().toString(36).substring(2, 15);
	}

	// Watch for terminal selection changes - only reinitialize if terminal actually changed
	$effect(() => {
		const tabId = selectedTerminalTabId;
		
		// Only proceed if selection actually changed
		if (tabId === activeSessionTerminalId) return;
		
		const terminal = tabId ? tabsState.getTerminalInfo(tabId) : null;
		
		if (terminal?.terminalId && terminal?.connectionId && tabId) {
			initAgentSession(terminal.terminalId, terminal.connectionId, tabId);
		} else if (!tabId || !terminal) {
			cleanupSession();
		}
	});

	// Auto-select first terminal if none selected
	$effect(() => {
		if (!selectedTerminalTabId && connectedTerminals.length > 0) {
			selectedTerminalTabId = connectedTerminals[0].id;
		}
		// Clear selection if terminal was disconnected
		if (selectedTerminalTabId && !connectedTerminals.find(t => t.id === selectedTerminalTabId)) {
			selectedTerminalTabId = connectedTerminals.length > 0 ? connectedTerminals[0].id : null;
		}
	});

	async function initAgentSession(terminalId: string, connectionId: string, tabId: string) {
		// Prevent re-initialization for the same terminal
		if (activeSessionTerminalId === tabId && sessionActive) {
			return;
		}

		// Clean up existing session
		await cleanupSession();

		try {
			console.log("[AI] Setting up event listener for terminal:", terminalId);
			
			// Start listening for agent events
			eventUnlisten = await listen<any>("agent-event", (event) => {
				console.log("[AI] Raw event received:", event);
				console.log("[AI] Checking terminal:", event.payload?.terminalId, "vs", terminalId);
				
				// Only handle events for this terminal
				if (event.payload?.terminalId === terminalId) {
					console.log("[AI] Terminal matched, handling event");
					handleAgentEvent(event.payload.event);
				} else {
					console.log("[AI] Terminal mismatch, ignoring");
				}
			});
			
			console.log("[AI] Event listener set up, starting session");

			// Start the agent session
			await invoke("start_agent_session", { 
				terminalId, 
				connectionId 
			});
			
			console.log("[AI] Session started successfully");
			
			activeSessionTerminalId = tabId;
			sessionActive = true;
			isConnected = true;

			// Initialize chat history for this terminal if needed
			const terminalInfo = getSelectedTerminalInfo();
			if (terminalInfo?.terminalId && !chatHistories.has(terminalInfo.terminalId)) {
				const newMap = new Map(chatHistories);
				newMap.set(terminalInfo.terminalId, [{
					id: generateId(),
					role: "assistant",
					content: `Connected to ${terminalInfo?.host || 'terminal'}. I can now help you execute commands and manage this session. What would you like to do?`,
				}]);
				chatHistories = newMap;
			}
			await tick();
			scrollToBottom();
		} catch (error) {
			console.error("Failed to initialize agent session:", error);
			addMessage({
				id: generateId(),
				role: "assistant",
				content: `Failed to connect to terminal: ${error}`,
				isError: true,
			});
			await tick();
			scrollToBottom();
		}
	}

	async function cleanupSession() {
		if (eventUnlisten) {
			eventUnlisten();
			eventUnlisten = null;
		}
		
		if (sessionActive) {
			const terminalInfo = getSelectedTerminalInfo();
			if (terminalInfo?.terminalId) {
				try {
					await invoke("stop_agent_session", { terminalId: terminalInfo.terminalId });
				} catch (e) {
					console.error("Error stopping agent session:", e);
				}
			}
		}
		
		activeSessionTerminalId = null;
		sessionActive = false;
		isConnected = false;
	}

	function handleAgentEvent(event: any) {
		console.log("[AI] handleAgentEvent called with:", event);
		const eventType = event.event || Object.keys(event)[0];
		console.log("[AI] Event type:", eventType);
		
		switch (eventType) {
			case "run_start":
				console.log("[AI] Run started");
				agentStatus = "thinking";
				break;
			
			case "text_delta":
				// Don't show intermediate streaming - wait for final output
				console.log("[AI] Text delta (not displayed)");
				agentStatus = "thinking";
				break;
			
			case "tool_call_start":
				// Update status based on tool being called
				const toolName = event.tool_name || "";
				if (toolName.includes("execute") || toolName.includes("send_key")) {
					agentStatus = "executing";
				} else if (toolName.includes("read") || toolName.includes("list")) {
					agentStatus = "reading";
				} else if (toolName.includes("wait")) {
					agentStatus = "waiting";
				} else {
					agentStatus = "executing";
				}
				console.log("[AI] Tool call start:", toolName, "status:", agentStatus);
				break;
			
			case "tool_call_complete":
			case "tool_result":
				// After tool completes, go back to thinking
				agentStatus = "thinking";
				console.log("[AI] Tool event (hidden from chat):", eventType);
				break;
			
			case "run_complete":
				console.log("[AI] Run complete, output:", event.output);
				// Remove the streaming placeholder and show final output
				updateMessages(msgs => {
					const filtered = msgs.filter(m => !m.isStreaming);
					if (event.output) {
						filtered.push({
							id: generateId(),
							role: "assistant",
							content: event.output,
							isStreaming: false
						});
					}
					return filtered;
				});
				isTyping = false;
				agentStatus = null;
				tick().then(scrollToBottom);
				break;
			
			case "run_error":
				console.log("[AI] Run error:", event.error);
				// Remove any streaming message and add error
				const errorStr = String(event.error || "").toLowerCase();
				let errorMessage = event.error;
				if (errorStr.includes("connection refused") || errorStr.includes("failed to connect") || errorStr.includes("network")) {
					errorMessage = "AI service is currently unavailable. Please try again later.";
				} else if (errorStr.includes("api error") || errorStr.includes("500") || errorStr.includes("502") || errorStr.includes("503")) {
					errorMessage = "AI service is experiencing issues. Please try again in a moment.";
				} else if (errorStr.includes("rate limit") || errorStr.includes("429")) {
					errorMessage = "Rate limit exceeded. Please wait a moment before trying again.";
				}
				
				updateMessages(msgs => {
					const filtered = msgs.filter(m => !m.isStreaming);
					filtered.push({
						id: generateId(),
						role: "assistant",
						content: `Error: ${errorMessage}`,
						isError: true,
					});
					return filtered;
				});
				isTyping = false;
				agentStatus = null;
				tick().then(scrollToBottom);
				break;
			
			case "input_request":
				// Agent is requesting user input (e.g., password)
				console.log("[AI] Input request:", event);
				inputModalPrompt = event.prompt || "Please enter input:";
				inputModalIsPassword = event.is_password || false;
				inputModalRequestId = event.request_id || null;
				inputModalValue = "";
				showInputModal = true;
				agentStatus = "input";
				break;
				
			default:
				console.log("[AI] Unknown event type:", eventType, event);
		}
	}

	// Handle user input modal submission
	async function handleInputModalSubmit() {
		if (!inputModalRequestId) return;
		
		const terminalInfo = getSelectedTerminalInfo();
		if (!terminalInfo?.terminalId) return;

		try {
			await invoke("submit_agent_user_input", {
				terminalId: terminalInfo.terminalId,
				requestId: inputModalRequestId,
				value: inputModalValue,
			});
		} catch (error) {
			console.error("Failed to submit user input:", error);
		}

		showInputModal = false;
		inputModalValue = "";
		inputModalRequestId = null;
		agentStatus = "executing";
	}

	// Handle user input modal cancel
	function handleInputModalCancel() {
		showInputModal = false;
		inputModalValue = "";
		inputModalRequestId = null;
		// Agent will timeout waiting for input
	}

	async function handleSubmit() {
		if (!inputValue.trim() || isTyping) return;

		const terminalInfo = getSelectedTerminalInfo();
		if (!isConnected || !sessionActive || !terminalInfo?.terminalId) {
			addMessage({
				id: generateId(),
				role: "assistant",
				content: "Please select a connected terminal first to enable AI assistance.",
				isError: true,
			});
			await tick();
			scrollToBottom();
			return;
		}

		const userMsg = inputValue;
		inputValue = "";

		// Add user message
		addMessage({ id: generateId(), role: "user", content: userMsg });
		await tick();
		scrollToBottom();
		
		isTyping = true;
		agentStatus = "thinking";
		currentStreamingContent = "";

		// Add placeholder for assistant response (will be updated via streaming)
		addMessage({
			id: generateId(),
			role: "assistant",
			content: "",
			isStreaming: true,
		});

		try {
			const response = await invoke<{ success: boolean; output?: string; error?: string }>("send_agent_message", {
				request: {
					terminalId: terminalInfo.terminalId,
					message: userMsg,
				}
			});
			
			if (!response.success && response.error) {
				// Update the streaming message with error
				const errorStr = String(response.error || "").toLowerCase();
				let errorMessage = response.error;
				if (errorStr.includes("connection refused") || errorStr.includes("failed to connect")) {
					errorMessage = "AI service is currently unavailable. Please try again later.";
				}
				updateMessages(msgs => {
					const last = msgs[msgs.length - 1];
					if (last?.isStreaming) {
						return [...msgs.slice(0, -1), { ...last, content: `Error: ${errorMessage}`, isError: true, isStreaming: false }];
					}
					return msgs;
				});
				isTyping = false;
				agentStatus = null;
			}
			// Note: Success case is handled via events (run_complete)
		} catch (error) {
			const errorStr = String(error || "").toLowerCase();
			let errorMessage = String(error);
			if (errorStr.includes("connection refused") || errorStr.includes("failed to connect")) {
				errorMessage = "AI service is currently unavailable. Please try again later.";
			}
			updateMessages(msgs => {
				const last = msgs[msgs.length - 1];
				if (last?.isStreaming) {
					return [...msgs.slice(0, -1), { ...last, content: `Error: ${errorMessage}`, isError: true, isStreaming: false }];
				}
				return msgs;
			});
			isTyping = false;
			agentStatus = null;
		}
		
		await tick();
		scrollToBottom();
	}

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === "Enter" && !e.shiftKey) {
			e.preventDefault();
			handleSubmit();
		}
	}

	function selectTerminal(tabId: string) {
		selectedTerminalTabId = tabId;
		showTerminalDropdown = false;
	}

	onDestroy(() => {
		cleanupSession();
	});
</script>

<div class="flex flex-col h-full w-full bg-background/30">
	<!-- Terminal Selector -->
	<div class="border-b border-border/40 p-2">
		<div class="relative">
			<button
				class="w-full flex items-center justify-between gap-2 px-3 py-2 rounded-lg bg-secondary/50 hover:bg-secondary/80 transition-colors text-sm"
				onclick={() => showTerminalDropdown = !showTerminalDropdown}
			>
				<div class="flex items-center gap-2">
					<Terminal class="size-4 text-muted-foreground" />
					{#if selectedTerminalTabId && isConnected}
						<span class="text-foreground">{getSelectedTerminalInfo()?.host}</span>
					{:else if connectedTerminals.length === 0}
						<span class="text-muted-foreground">No terminals connected</span>
					{:else}
						<span class="text-muted-foreground">Select a terminal</span>
					{/if}
				</div>
				<ChevronDown class="size-4 text-muted-foreground transition-transform {showTerminalDropdown ? 'rotate-180' : ''}" />
			</button>

			{#if showTerminalDropdown && connectedTerminals.length > 0}
				<div class="absolute top-full left-0 right-0 mt-1 z-50 bg-background border border-border rounded-lg shadow-lg overflow-hidden">
					{#each connectedTerminals as terminal}
						{@const info = tabsState.getTerminalInfo(terminal.id)}
						<button
							class="w-full flex items-center justify-between gap-2 px-3 py-2 hover:bg-secondary/50 transition-colors text-sm text-left"
							onclick={() => selectTerminal(terminal.id)}
						>
							<div class="flex items-center gap-2">
								<Terminal class="size-4 text-muted-foreground" />
								<span>{info?.host || terminal.title}</span>
							</div>
							{#if selectedTerminalTabId === terminal.id}
								<Check class="size-4 text-primary" />
							{/if}
						</button>
					{/each}
				</div>
			{/if}
		</div>
	</div>

	<!-- Messages -->
	<div class="flex-1 overflow-y-auto p-4 space-y-4 chat-scrollbar" bind:this={chatContainer}>
		{#each messages as msg (msg.id)}
			<div class="flex gap-3 {msg.role === 'user' ? 'flex-row-reverse' : ''} group">
				<!-- Avatar -->
				<div
					class="size-8 rounded-xl flex items-center justify-center shrink-0 border border-border/50 shadow-sm
                    {msg.role === 'assistant'
						? 'bg-background text-foreground'
						: msg.role === 'tool'
						? 'bg-amber-500/10 text-amber-500 border-amber-500/20'
						: 'bg-primary text-primary-foreground border-transparent'}"
				>
					{#if msg.role === "assistant"}
						<Logo class="size-4" />
					{:else if msg.role === "tool"}
						<Terminal class="size-4" />
					{:else}
						<User class="size-4" />
					{/if}
				</div>

				<!-- Message content -->
				<div class="flex flex-col max-w-[85%] gap-1">
					<div class="flex items-center gap-2 {msg.role === 'user' ? 'justify-end' : ''}">
						<span class="text-[10px] text-muted-foreground font-medium opacity-0 group-hover:opacity-100 transition-opacity">
							{msg.role === 'assistant' ? 'Hana' : msg.role === 'tool' ? msg.toolName || 'Tool' : 'You'}
						</span>
					</div>
					<div
						class="px-4 py-2.5 text-sm leading-relaxed shadow-sm
                        {msg.role === 'assistant'
							? msg.isError 
								? 'bg-red-500/10 text-red-400 rounded-2xl rounded-tl-sm border border-red-500/20'
								: 'bg-secondary/50 text-foreground rounded-2xl rounded-tl-sm border border-border/50 prose prose-sm prose-invert max-w-none'
							: msg.role === 'tool'
							? 'bg-amber-500/5 text-amber-200 rounded-xl border border-amber-500/10 font-mono text-xs'
							: 'bg-primary text-primary-foreground rounded-2xl rounded-tr-sm'}"
					>
						{#if msg.isStreaming && !msg.content}
							<span class="opacity-50 flex items-center gap-2">
								{#if agentStatus === "executing"}
									Executing command
								{:else if agentStatus === "reading"}
									Reading output
								{:else if agentStatus === "waiting"}
									Waiting
								{:else if agentStatus === "input"}
									Waiting for input
								{:else}
									Thinking
								{/if}
								<span class="inline-flex gap-0.5">
									<span class="size-1 bg-current rounded-full animate-bounce [animation-delay:-0.3s]"></span>
									<span class="size-1 bg-current rounded-full animate-bounce [animation-delay:-0.15s]"></span>
									<span class="size-1 bg-current rounded-full animate-bounce"></span>
								</span>
							</span>
						{:else if msg.role === 'assistant'}
							{@html renderMarkdown(msg.content)}
						{:else}
							{msg.content}
						{/if}
					</div>
				</div>
			</div>
		{/each}

		{#if isTyping && !messages.some(m => m.isStreaming)}
			<div class="flex gap-3">
				<div class="size-8 rounded-xl flex items-center justify-center shrink-0 bg-background border border-border/50 shadow-sm">
					<Loader2 class="size-4 animate-spin text-muted-foreground" />
				</div>
				<div class="flex items-center gap-1 h-8 px-2">
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce [animation-delay:-0.3s]"></div>
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce [animation-delay:-0.15s]"></div>
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce"></div>
				</div>
			</div>
		{/if}
	</div>

	<!-- Input -->
	<div class="p-3 border-t border-border/40 bg-background/30 backdrop-blur-sm">
		<div class="flex gap-2 items-center">
			<Input
				placeholder={isConnected ? "Ask Hana anything..." : "Select a terminal to chat..."}
				bind:value={inputValue}
				onkeydown={handleKeydown}
				class="bg-secondary/50 border-transparent focus:bg-background h-10"
				disabled={isTyping || !isConnected}
			/>
			<Button 
				variant="primary" 
				onclick={handleSubmit} 
				class="size-10 p-0 rounded-xl shrink-0" 
				disabled={!inputValue.trim() || isTyping || !isConnected}
			>
				<Send class="size-4" />
			</Button>
		</div>
		{#if connectedTerminals.length === 0}
			<p class="text-[10px] text-muted-foreground mt-2 text-center">
				Connect to a server to enable AI assistance
			</p>
		{:else if !isConnected}
			<p class="text-[10px] text-muted-foreground mt-2 text-center">
				Select a terminal from the dropdown above
			</p>
		{/if}
	</div>
</div>

<!-- User Input Modal -->
{#if showInputModal}
	<Dialog open={showInputModal} onclose={handleInputModalCancel}>
		<div class="p-6 max-w-md w-full">
			<div class="flex items-center gap-3 mb-4">
				{#if inputModalIsPassword}
					<div class="size-10 rounded-full bg-amber-500/10 flex items-center justify-center">
						<Lock class="size-5 text-amber-500" />
					</div>
				{:else}
					<div class="size-10 rounded-full bg-primary/10 flex items-center justify-center">
						<Terminal class="size-5 text-primary" />
					</div>
				{/if}
				<div>
					<h3 class="font-semibold text-foreground">Input Required</h3>
					<p class="text-sm text-muted-foreground">The AI agent needs your input</p>
				</div>
			</div>
			
			<p class="text-sm text-foreground mb-4">{inputModalPrompt}</p>
			
			<Input
				type={inputModalIsPassword ? "password" : "text"}
				bind:value={inputModalValue}
				placeholder={inputModalIsPassword ? "Enter password..." : "Enter value..."}
				class="mb-4"
				onkeydown={(e: KeyboardEvent) => e.key === "Enter" && handleInputModalSubmit()}
				autofocus
			/>
			
			<div class="flex gap-2 justify-end">
				<Button variant="secondary" onclick={handleInputModalCancel}>
					Cancel
				</Button>
				<Button variant="primary" onclick={handleInputModalSubmit} disabled={!inputModalValue}>
					Submit
				</Button>
			</div>
		</div>
	</Dialog>
{/if}

<style>
	/* Custom scrollbar */
	.chat-scrollbar::-webkit-scrollbar {
		width: 6px;
	}
	.chat-scrollbar::-webkit-scrollbar-track {
		background: transparent;
	}
	.chat-scrollbar::-webkit-scrollbar-thumb {
		background: hsl(var(--muted-foreground) / 0.2);
		border-radius: 3px;
	}
	.chat-scrollbar::-webkit-scrollbar-thumb:hover {
		background: hsl(var(--muted-foreground) / 0.4);
	}

	/* Prose styles for markdown */
	:global(.prose) {
		--tw-prose-body: hsl(var(--foreground));
		--tw-prose-headings: hsl(var(--foreground));
		--tw-prose-code: hsl(var(--foreground));
		--tw-prose-pre-bg: hsl(var(--secondary));
	}
	:global(.prose p) {
		margin: 0.5em 0;
	}
	:global(.prose p:first-child) {
		margin-top: 0;
	}
	:global(.prose p:last-child) {
		margin-bottom: 0;
	}
	:global(.prose pre) {
		background: hsl(var(--secondary));
		border: 1px solid hsl(var(--border) / 0.5);
		border-radius: 0.5rem;
		padding: 0.75rem 1rem;
		margin: 0.5em 0;
		overflow-x: auto;
	}
	:global(.prose code) {
		background: hsl(var(--secondary));
		padding: 0.15em 0.4em;
		border-radius: 0.25rem;
		font-size: 0.85em;
		font-family: ui-monospace, monospace;
	}
	:global(.prose pre code) {
		background: transparent;
		padding: 0;
		border-radius: 0;
		font-size: 0.8em;
	}
	:global(.prose table) {
		width: 100%;
		border-collapse: collapse;
		margin: 0.5em 0;
		font-size: 0.85em;
	}
	:global(.prose th),
	:global(.prose td) {
		border: 1px solid hsl(var(--border) / 0.5);
		padding: 0.5em 0.75em;
		text-align: left;
	}
	:global(.prose th) {
		background: hsl(var(--secondary) / 0.5);
		font-weight: 600;
	}
	:global(.prose ul),
	:global(.prose ol) {
		margin: 0.5em 0;
		padding-left: 1.5em;
	}
	:global(.prose li) {
		margin: 0.25em 0;
	}
	:global(.prose blockquote) {
		border-left: 3px solid hsl(var(--primary) / 0.5);
		padding-left: 1em;
		margin: 0.5em 0;
		color: hsl(var(--muted-foreground));
	}
</style>
