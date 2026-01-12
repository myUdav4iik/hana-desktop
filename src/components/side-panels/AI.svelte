<script lang="ts">
	import { Terminal, Loader2, ChevronDown, Check, Lock, LogIn, Square, ExternalLink, Globe, ArrowUp } from "@lucide/svelte";
	import { fade, fly } from "svelte/transition";
	import Button from "../ui/Button.svelte";
	import Input from "../ui/Input.svelte";
	import Logo from "../ui/Logo.svelte";
	import Dialog from "../ui/Dialog.svelte";
	import GenerativeUIRenderer from "../generative-ui/GenerativeUIRenderer.svelte";
	import { tick, onDestroy, onMount } from "svelte";
	import { tabsState } from "../../states/tabs.svelte";
	import { customModelsState, type CustomModel } from "../../states/models.svelte";
	import { invoke } from "@tauri-apps/api/core";
	import { listen, type UnlistenFn } from "@tauri-apps/api/event";
	import { marked } from "marked";
	import katex from "katex";
	import { checkAIAvailable, getAIConfig, setAIConfig, type AIAvailability, type AIConfig } from "../../lib/agent-service";
	import { openURL } from "../../lib/misc";
	import { validateSession } from "../../lib/auth";

	// Props
	let { isPinned = false }: { isPinned?: boolean } = $props();

	// Configure marked for safe rendering with KaTeX math support
	marked.setOptions({
		gfm: true,
		breaks: true,
	});

	// Render KaTeX math expressions
	function renderMath(content: string): string {
		// Handle display math: $$...$$ 
		content = content.replace(/\$\$([\s\S]*?)\$\$/g, (_, math) => {
			try {
				return `<div class="katex-display-wrapper">${katex.renderToString(math.trim(), { displayMode: true, throwOnError: false })}</div>`;
			} catch {
				return `$$${math}$$`;
			}
		});
		
		// Handle display math: \[...\] (need to match the actual backslash-bracket)
		content = content.replace(/\\\[([\s\S]*?)\\\]/g, (_, math) => {
			try {
				return `<div class="katex-display-wrapper">${katex.renderToString(math.trim(), { displayMode: true, throwOnError: false })}</div>`;
			} catch {
				return `\\[${math}\\]`;
			}
		});
		
		// Handle inline math: \(...\)
		content = content.replace(/\\\(([\s\S]*?)\\\)/g, (_, math) => {
			try {
				return katex.renderToString(math.trim(), { displayMode: false, throwOnError: false });
			} catch {
				return `\\(${math}\\)`;
			}
		});
		
		// Handle inline math: $...$ (but not $$, and be careful with currency)
		// Only match $ that looks like math (has letters, numbers, operators inside)
		content = content.replace(/(?<!\$|\\)\$(?!\$)([^$\n]+?)\$(?!\$)/g, (match, math) => {
			// Skip if it looks like currency (just a number)
			if (/^\s*[\d,.]+\s*$/.test(math)) {
				return match;
			}
			try {
				return katex.renderToString(math.trim(), { displayMode: false, throwOnError: false });
			} catch {
				return match;
			}
		});
		
		return content;
	}

	function renderMarkdown(content: string): string {
		// First render math, then markdown
		const withMath = renderMath(content);
		
		// Remove any brackets around URLs before markdown parsing (AI sometimes uses【】or other brackets)
		const cleanedContent = withMath
			.replace(/【(https?:\/\/[^】]+)】/g, ' $1 ')  // Japanese brackets
			.replace(/\[(https?:\/\/[^\]]+)\]/g, ' $1 ');  // Square brackets (not markdown links)
		
		let html = marked.parse(cleanedContent) as string;
		
		// Convert anchor tags that contain http URLs to citation buttons
		// This handles URLs that marked auto-linked
		html = html.replace(
			/<a\s+href="(https?:\/\/[^"]+)"[^>]*>([^<]*)<\/a>/gi,
			(match, url, text) => {
				// Skip if this is inside an already-converted button (safety check)
				if (match.includes('citation-link')) return match;
				const cleanUrl = url.replace(/[.,;:!?)]+$/, '');
				const domain = getDomainFromUrl(cleanUrl);
				return createCitationButton(cleanUrl, domain);
			}
		);
		
		// Convert standalone URLs that aren't already in HTML tags
		// Use negative lookbehind to avoid URLs in attributes (after = or ")
		html = html.replace(
			/(?<![="'])\b(https?:\/\/[^\s<>"'\)\]]+)/g,
			(match, url) => {
				// Skip if already processed (contains citation-link)
				if (html.includes(`data-url="${url}"`)) return match;
				const cleanUrl = url.replace(/[.,;:!?)]+$/, '');
				const trailingPunct = url.slice(cleanUrl.length);
				const domain = getDomainFromUrl(cleanUrl);
				return createCitationButton(cleanUrl, domain) + trailingPunct;
			}
		);
		
		return html;
	}
	
	// Helper to create citation button HTML
	function createCitationButton(url: string, domain: string): string {
		const safeUrl = url.replace(/'/g, '%27').replace(/"/g, '%22');
		return `<button class="citation-link" data-url="${safeUrl}" onclick="event.preventDefault();window.dispatchEvent(new CustomEvent('open-external-link', {detail: '${safeUrl}'}))"><span class="citation-domain">${domain}</span><svg xmlns="http://www.w3.org/2000/svg" width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="citation-icon"><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"></path><polyline points="15 3 21 3 21 9"></polyline><line x1="10" y1="14" x2="21" y2="3"></line></svg></button>`;
	}

	// Listen for external link clicks from rendered markdown
	onMount(() => {
		const handleExternalLink = (e: CustomEvent<string>) => {
			handleExternalLinkClick(e.detail);
		};
		window.addEventListener('open-external-link', handleExternalLink as EventListener);
		return () => {
			window.removeEventListener('open-external-link', handleExternalLink as EventListener);
		};
	});

	// Extract domain from URL for display
	function getDomainFromUrl(url: string): string {
		try {
			const parsed = new URL(url);
			return parsed.hostname.replace(/^www\./, '');
		} catch {
			return url;
		}
	}

	// Handle external link clicks - show confirmation before opening
	function handleExternalLinkClick(url: string) {
		pendingExternalUrl = url;
		pendingExternalDomain = getDomainFromUrl(url);
		showExternalLinkDialog = true;
	}

	// Confirm and open external link
	async function confirmOpenExternalLink() {
		if (pendingExternalUrl) {
			await openURL(pendingExternalUrl);
		}
		showExternalLinkDialog = false;
		pendingExternalUrl = null;
		pendingExternalDomain = null;
	}

	// Cancel external link opening
	function cancelExternalLink() {
		showExternalLinkDialog = false;
		pendingExternalUrl = null;
		pendingExternalDomain = null;
	}

	// AI availability state
	let aiAvailability = $state<AIAvailability | null>(null);
	let checkingAvailability = $state(true);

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

	type MessageUsage = {
		inputTokens: number;
		outputTokens: number;
		requests: number;
		toolCalls: number;
	};

	type Message = {
		id: string;
		role: "user" | "assistant" | "tool";
		content: string;
		toolName?: string;
		toolCallId?: string;
		isError?: boolean;
		isStreaming?: boolean;
		modelId?: ModelSelection; // Track which model was used for this message
		modelName?: string; // Display name of the model
		isCustomModel?: boolean; // Whether this was a custom model
		isSystemMessage?: boolean; // Whether this is a system/greeting message from Hana itself
		usage?: MessageUsage; // Token usage stats for BYOK models
	};

	// Per-terminal chat histories
	let chatHistories = $state<Map<string, Message[]>>(new Map());
	
	// Default welcome message
	const welcomeMessage: Message = {
		id: "welcome",
		role: "assistant",
		content: "Hello! I'm Hana, your terminal assistant. Select a terminal to get started, then ask me to help with commands, file operations, or server management.",
	};

	// Get messages for current terminal
	function getMessages(): Message[] {
		if (!selectedTerminalTabId) return [];
		const terminalInfo = tabsState.getTerminalInfo(selectedTerminalTabId);
		if (!terminalInfo?.terminalId) return [];
		
		if (!chatHistories.has(terminalInfo.terminalId)) {
			return [];
		}
		return chatHistories.get(terminalInfo.terminalId) || [];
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
	let agentStatus = $state<"thinking" | "executing" | "reading" | "waiting" | "input" | "searching" | null>(null);
	
	// Debounced status - only updates after status is stable for a short time
	// This prevents animation flickering on quick status changes (e.g., executing → thinking → executing)
	let stableStatus = $state<string>("Thinking");
	let statusAnimationKey = $state(0);
	let statusDebounceTimer: ReturnType<typeof setTimeout> | null = null;
	
	// Get the raw status text
	function getStatusText(status: typeof agentStatus): string {
		if (status === "executing" || status === "reading") return "Executing commands";
		if (status === "waiting") return "Waiting";
		if (status === "input") return "Waiting for input";
		if (status === "searching") return "Searching the web";
		return "Thinking";
	}
	
	// Debounce status changes to avoid animation flicker
	$effect(() => {
		const newStatus = getStatusText(agentStatus);
		
		if (statusDebounceTimer) {
			clearTimeout(statusDebounceTimer);
		}
		
		if (newStatus === stableStatus) {
			// Same status, no change needed
			return;
		}
		
		// Delay status change slightly to filter out quick flickers
		statusDebounceTimer = setTimeout(() => {
			if (getStatusText(agentStatus) === newStatus && newStatus !== stableStatus) {
				stableStatus = newStatus;
				statusAnimationKey++;
			}
		}, 80); // 80ms debounce
		
		return () => {
			if (statusDebounceTimer) {
				clearTimeout(statusDebounceTimer);
			}
		};
	});
	let eventUnlisten: UnlistenFn | null = null;

	// User input modal state
	let showInputModal = $state(false);
	let inputModalPrompt = $state("");
	let inputModalValue = $state("");
	let inputModalIsPassword = $state(false);
	let inputModalRequestId = $state<string | null>(null);

	// External link confirmation dialog
	let showExternalLinkDialog = $state(false);
	let pendingExternalUrl = $state<string | null>(null);
	let pendingExternalDomain = $state<string | null>(null);

	// Model types: 'conductor' and 'conductor-max' are Hana built-in, custom models use 'custom:<id>'
	type HanaModelId = 'conductor' | 'conductor-max';
	type ModelSelection = HanaModelId | `custom:${string}`;

	const hanaModelInfo: Record<HanaModelId, { name: string; usage: string; description: string }> = {
		'conductor': { name: 'conductor', usage: '1x', description: 'Fast assistant for terminal commands and visual data' },
		'conductor-max': { name: 'conductor-max', usage: '3x', description: 'Advanced model with file operations and deep reasoning' },
	};

	let selectedModel = $state<ModelSelection | null>('conductor');
	let showModelDropdown = $state(false);
	let aiConfig = $state<AIConfig | null>(null);
	let isLoggedIn = $state<boolean>(true); // Assume logged in until verified
	
	// Get custom models reactively
	let customModels = $derived(customModelsState.models);
	
	function isHanaModel(model: ModelSelection): model is HanaModelId {
		return model === 'conductor' || model === 'conductor-max';
	}
	
	function getCustomModelId(model: ModelSelection): string | null {
		if (model.startsWith('custom:')) {
			return model.slice(7);
		}
		return null;
	}
	
	function getSelectedModelInfo(): { name: string; usage: string; description: string; isCustom: boolean } | null {
		if (!selectedModel) return null;
		if (isHanaModel(selectedModel)) {
			return { ...hanaModelInfo[selectedModel], isCustom: false };
		}
		const customId = getCustomModelId(selectedModel);
		const customModel = customId ? customModelsState.getModel(customId) : null;
		if (customModel) {
			return { 
				name: customModel.name, 
				usage: 'BYOK', 
				description: customModel.model,
				isCustom: true,
			};
		}
		return { name: 'Unknown', usage: '', description: '', isCustom: false };
	}
	
	async function selectModel(model: ModelSelection) {
		// Block Hana model selection if not logged in
		if (!isLoggedIn && isHanaModel(model)) {
			return;
		}
		
		const previousModel = selectedModel;
		selectedModel = model;
		showModelDropdown = false;
		
		// Update backend config based on model selection
		const isCustom = !isHanaModel(model);
		const customId = getCustomModelId(model);
		const customModel = customId ? customModelsState.getModel(customId) : null;
		
		const newConfig: AIConfig = {
			useHanaProxy: !isCustom,
			customApiUrl: customModel?.endpoint || null,
			customApiKey: customModel?.apiKey || null,
			// For Hana proxy: send 'conductor' or 'conductor-max', for BYOK: send actual model name
			model: isCustom ? (customModel?.model || 'gpt-4o') : model,
			temperature: 0.7,
			maxTokens: 4096,
		};
		
		try {
			await setAIConfig(newConfig);
			aiConfig = newConfig;
			
			// If we have an active session, restart it to use the new model
			if (sessionActive && selectedTerminalTabId) {
				const terminalInfo = getSelectedTerminalInfo();
				if (terminalInfo?.terminalId && terminalInfo?.connectionId) {
					await restartAgentSession(terminalInfo.terminalId, terminalInfo.connectionId, selectedTerminalTabId);
				}
			}
		} catch (error) {
			console.error("Failed to update AI config:", error);
			// Revert selection on error
			selectedModel = previousModel;
		}
	}
	
	async function restartAgentSession(terminalId: string, connectionId: string, tabId: string) {
		// Stop existing session
		try {
			await invoke("stop_agent_session", { terminalId });
		} catch (e) {
			console.error("Error stopping agent session:", e);
		}
		
		// Clear session state but keep messages
		activeSessionTerminalId = null;
		sessionActive = false;
		
		// Restart session
		const tab = tabsState.tabs.find(t => t.id === tabId);
		const termType = connectionId === "local" ? "local" : "ssh";
		const osInfo = termType === "local" 
			? (navigator.platform || "Unknown") 
			: (tab?.internalState?.connectedHost || "Remote server");
		
		try {
			await invoke("start_agent_session", { 
				terminalId, 
				connectionId,
				terminalType: termType,
				osInfo
			});
			activeSessionTerminalId = tabId;
			sessionActive = true;
		} catch (e) {
			console.error("Error restarting agent session:", e);
		}
	}

	// Stop/cancel state - when true, ignore incoming events
	let isStopping = $state(false);
	let currentRunId = $state<string | null>(null);
	
	// Track processed run IDs to prevent duplicate messages
	let processedRunIds = $state<Set<string>>(new Set());
	
	// Accumulate render_ui results during a run
	let pendingUIComponents = $state<string[]>([]);

	// Check AI availability on mount and set up config refresh
	onMount(() => {
		// Initial load
		checkLoginAndSetupModels().then(() => {
			loadAIConfig().then(() => refreshAIAvailability());
		});
		
		// Reload config when window regains focus (user may have changed settings)
		const handleFocus = async () => {
			await checkLoginAndSetupModels();
			loadAIConfig();
		};
		window.addEventListener('focus', handleFocus);
		
		// Listen for login state changes from Account panel
		const handleLoginStateChanged = (e: CustomEvent<{ isLoggedIn: boolean }>) => {
			isLoggedIn = e.detail.isLoggedIn;
			if (isLoggedIn) {
				// User just logged in - select conductor if no model selected
				if (!selectedModel) {
					selectModel('conductor');
				}
			} else {
				// User just logged out - switch to BYOK or null
				if (selectedModel && isHanaModel(selectedModel)) {
					const firstCustom = customModelsState.models[0];
					if (firstCustom) {
						selectModel(`custom:${firstCustom.id}`);
					} else {
						selectedModel = null;
					}
				}
			}
		};
		window.addEventListener('login-state-changed', handleLoginStateChanged as EventListener);
		
		// Listen for custom models changes (instant update from settings)
		const handleModelsChanged = () => {
			// If currently selected model was deleted, handle appropriately
			if (selectedModel?.startsWith('custom:')) {
				const customId = getCustomModelId(selectedModel);
				if (customId && !customModelsState.getModel(customId)) {
					// Model was deleted - select first available BYOK model or conductor if logged in
					const firstCustom = customModelsState.models[0];
					if (firstCustom) {
						selectModel(`custom:${firstCustom.id}`);
					} else if (isLoggedIn) {
						selectModel('conductor');
					} else {
						selectedModel = null;
					}
				}
			}
		};
		window.addEventListener('custom-models-changed', handleModelsChanged);
		
		// Listen for @hana mentions from terminal
		const handleHanaMention = (e: CustomEvent<{ message: string; terminalId: string; tabId?: string }>) => {
			const { message, tabId } = e.detail;
			
			// Auto-select the terminal that mentioned @hana
			if (tabId && connectedTerminals.find(t => t.id === tabId)) {
				selectedTerminalTabId = tabId;
			}
			
			// If there's a message, set it in the input and optionally auto-send
			if (message) {
				inputValue = message;
				// Auto-send after a short delay to let the session initialize
				setTimeout(() => {
					if (isConnected && sessionActive && selectedModel) {
						handleSubmit();
					}
				}, 300);
			}
		};
		window.addEventListener('hana-mention', handleHanaMention as EventListener);
		
		return () => {
			window.removeEventListener('focus', handleFocus);
			window.removeEventListener('login-state-changed', handleLoginStateChanged as EventListener);
			window.removeEventListener('custom-models-changed', handleModelsChanged);
			window.removeEventListener('hana-mention', handleHanaMention as EventListener);
		};
	});
	
	// Navigate to account panel for login
	function goToAccountPanel() {
		showModelDropdown = false;
		window.dispatchEvent(new CustomEvent('navigate-to-panel', { detail: 'account' }));
	}
	
	// Check login status and update model selection if needed
	async function checkLoginAndSetupModels() {
		try {
			isLoggedIn = await validateSession();
			
			if (!isLoggedIn) {
				// Not logged in - can only use BYOK models
				if (selectedModel && isHanaModel(selectedModel)) {
					// Currently have a Hana model selected - switch to first BYOK or null
					const firstCustom = customModelsState.models[0];
					if (firstCustom) {
						await selectModel(`custom:${firstCustom.id}`);
					} else {
						selectedModel = null;
					}
				}
			} else {
				// Logged in - ensure we have a model selected
				if (!selectedModel) {
					selectedModel = 'conductor';
				}
			}
		} catch (error) {
			console.error("Failed to check login status:", error);
			isLoggedIn = false;
		}
	}

	async function loadAIConfig() {
		try {
			const newConfig = await getAIConfig();
			aiConfig = newConfig;
			// Don't auto-switch model - let user freely choose between Hana and custom models
		} catch (error) {
			console.error("Failed to load AI config:", error);
		}
	}

	async function refreshAIAvailability() {
		checkingAvailability = true;
		// Always reload config when checking availability (in case settings changed)
		await loadAIConfig();
		try {
			aiAvailability = await checkAIAvailable();
		} catch (error) {
			console.error("Failed to check AI availability:", error);
			aiAvailability = {
				available: false,
				reason: "Failed to check AI availability",
				usingHanaApi: true,
			};
		}
		checkingAvailability = false;
	}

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
		
		// Check AI availability first
		if (!aiAvailability?.available) return;
		
		const terminal = tabId ? tabsState.getTerminalInfo(tabId) : null;
		
		if (terminal?.terminalId && terminal?.connectionId && tabId) {
			initAgentSession(terminal.terminalId, terminal.connectionId, tabId);
		} else if (!tabId || !terminal) {
			cleanupSession();
		}
	});

	// Clear selection if terminal was disconnected
	$effect(() => {
		if (selectedTerminalTabId && !connectedTerminals.find(t => t.id === selectedTerminalTabId)) {
			selectedTerminalTabId = null;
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

			// Determine terminal type and OS info
			const tab = tabsState.tabs.find(t => t.id === tabId);
			const terminalType = connectionId === "local" ? "local" : "ssh";
			const osInfo = terminalType === "local" 
				? (navigator.platform || "Unknown") 
				: (tab?.internalState?.connectedHost || "Remote server");

			// Start the agent session
			await invoke("start_agent_session", { 
				terminalId, 
				connectionId,
				terminalType,
				osInfo
			});
			
			console.log("[AI] Session started successfully");
			
			activeSessionTerminalId = tabId;
			sessionActive = true;
			isConnected = true;

			// Initialize chat history for this terminal if needed
			const terminalInfo = getSelectedTerminalInfo();
			if (terminalInfo?.terminalId && !chatHistories.has(terminalInfo.terminalId)) {
				const tab = tabsState.tabs.find(t => t.id === tabId);
				const isLocal = connectionId === "local";
				const hostName = isLocal ? osInfo : (terminalInfo?.host || 'remote server');
				const greeting = `Connected to **${hostName}**\n\nI can help you run commands, manage files, and troubleshoot issues. Just ask!`;
				const newMap = new Map(chatHistories);
				newMap.set(terminalInfo.terminalId, [{
					id: generateId(),
					role: "assistant",
					content: greeting,
					isSystemMessage: true,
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

	// Track the run ID that was stopped, so we can ignore all its events
	let stoppedRunId: string | null = $state(null);
	
	function handleAgentEvent(event: any) {
		console.log("[AI] handleAgentEvent called with:", event);
		
		const eventType = event.event || Object.keys(event)[0];
		const eventRunId = event.run_id;
		
		// If this event is from a stopped run, ignore it completely
		if (stoppedRunId && eventRunId === stoppedRunId) {
			console.log("[AI] Ignoring event from stopped run:", stoppedRunId);
			return;
		}
		
		// If we're stopping, ignore all events except run_complete/run_error
		if (isStopping && eventType !== "run_complete" && eventType !== "run_error") {
			console.log("[AI] Ignoring event due to stop request");
			return;
		}
		
		console.log("[AI] Event type:", eventType);
		
		switch (eventType) {
			case "run_start":
				console.log("[AI] Run started");
				currentRunId = event.run_id || null;
				agentStatus = "thinking";
				pendingUIComponents = []; // Reset UI components for new run
				break;
			
			case "text_delta":
				// Text is being generated - switch back to thinking (composing response)
				console.log("[AI] Text delta (not displayed)");
				agentStatus = "thinking";
				break;
			
			case "tool_call_start":
				// Update status based on tool being called
				const toolName = event.tool_name || "";
				if (toolName === "render_ui") {
					// render_ui doesn't change status - it's quick
				} else if (toolName.includes("web_search")) {
					agentStatus = "searching";
				} else if (toolName.includes("execute") || toolName.includes("send_key")) {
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
				// Don't change status here - stay in current state until text_delta
				console.log("[AI] Tool call complete (hidden from chat):", eventType);
				break;
				
			case "tool_result":
				// Check if this is a render_ui result (contains hana-ui block)
				const resultStr = event.result || "";
				if (resultStr.includes("```hana-ui")) {
					console.log("[AI] Captured render_ui result");
					pendingUIComponents = [...pendingUIComponents, resultStr];
				}
				// Don't change status - stay in current state until text_delta
				console.log("[AI] Tool result:", eventType);
				break;
			
			case "run_complete":
				// Use run_id from the event itself (more reliable than tracking currentRunId)
				const runId = event.run_id || currentRunId || 'unknown';
				console.log("[AI] Run complete, runId:", runId, "output length:", event.output?.length);
				
				// Prevent duplicate processing of the same run
				if (processedRunIds.has(runId)) {
					console.log("[AI] Skipping duplicate run_complete for:", runId);
					return;
				}
				processedRunIds = new Set([...processedRunIds, runId]);
				
				// Keep only last 10 run IDs to prevent memory leak
				if (processedRunIds.size > 10) {
					const arr = [...processedRunIds];
					processedRunIds = new Set(arr.slice(-10));
				}
				
				console.log("[AI] Pending UI components:", pendingUIComponents.length);
				
				// Combine UI components with output
				let finalOutput = event.output || "";
				
				// If we have UI components, strip markdown tables from the text output
				// (the model sometimes duplicates data as markdown even when it used render_ui)
				if (pendingUIComponents.length > 0 && finalOutput) {
					// Remove markdown tables (lines starting with | and header separators)
					finalOutput = finalOutput.replace(/^\|.*\|$/gm, '').replace(/^\s*[-|:]+\s*$/gm, '');
					// Clean up multiple empty lines
					finalOutput = finalOutput.replace(/\n{3,}/g, '\n\n').trim();
				}
				
				if (pendingUIComponents.length > 0) {
					// Prepend UI components to the output
					const uiContent = pendingUIComponents.join("\n\n");
					finalOutput = uiContent + (finalOutput ? "\n\n" + finalOutput : "");
				}
				
				// Extract usage stats from the event
				const eventUsage = event.usage;
				
				// Remove the streaming placeholder and show final output
				updateMessages(msgs => {
					// Get model info from the streaming message before removing it
					const streamingMsg = msgs.find(m => m.isStreaming);
					const modelInfo = getSelectedModelInfo();
					const msgModelId = streamingMsg?.modelId || selectedModel || undefined;
					const msgModelName = streamingMsg?.modelName || modelInfo?.name || 'AI';
					const msgIsCustom = streamingMsg?.isCustomModel ?? modelInfo?.isCustom ?? false;
					const filtered = msgs.filter(m => !m.isStreaming);
					// Only add output if we weren't stopping
					if (finalOutput && !isStopping) {
						filtered.push({
							id: generateId(),
							role: "assistant",
							content: finalOutput,
							isStreaming: false,
							modelId: msgModelId,
							modelName: msgModelName,
							isCustomModel: msgIsCustom,
							// Include usage stats for custom models
							usage: msgIsCustom && eventUsage ? {
								inputTokens: eventUsage.inputTokens ?? eventUsage.input_tokens ?? 0,
								outputTokens: eventUsage.outputTokens ?? eventUsage.output_tokens ?? 0,
								requests: eventUsage.requests ?? 0,
								toolCalls: eventUsage.toolCalls ?? eventUsage.tool_calls ?? 0,
							} : undefined,
						});
					}
					return filtered;
				});
				isTyping = false;
				agentStatus = null;
				isStopping = false;
				currentRunId = null;
				pendingUIComponents = []; // Clear for next run
				tick().then(scrollToBottom);
				break;
			
			case "run_error":
				// Use run_id from the event for deduplication
				const errorRunId = event.run_id || currentRunId || 'unknown';
				
				// Prevent duplicate processing of the same run error
				if (processedRunIds.has(errorRunId)) {
					console.log("[AI] Skipping duplicate run_error for:", errorRunId);
					return;
				}
				processedRunIds = new Set([...processedRunIds, errorRunId]);
				
				// Remove any streaming message and add error (unless we stopped it)
				if (!isStopping) {
					const errorStr = String(event.error || "").toLowerCase();
					let errorMessage: string;
					let isQuotaError = false;
					
					// Map structured error codes to user-friendly messages
					if (errorStr.includes("quota_exceeded")) {
						// Extract reset time if available
						const match = String(event.error).match(/(\d+\/\d+)\s*tokens/i);
						const usage = match ? match[1] : null;
						errorMessage = `Daily token quota exceeded${usage ? ` (${usage})` : ''}. Your quota resets at midnight UTC.`;
						isQuotaError = true;
					} else if (errorStr.includes("connection_failed")) {
						errorMessage = "Unable to reach the Assistant service. Please check your connection and try again.";
					} else if (errorStr.includes("rate_limit")) {
						errorMessage = "Rate limit exceeded. Please wait a moment before trying again.";
					} else if (errorStr.includes("api_not_found") || errorStr.includes("404")) {
						errorMessage = "Assistant service endpoint not found. Please check your settings.";
					} else if (errorStr.includes("unauthorized") || errorStr.includes("401") || errorStr.includes("403")) {
						errorMessage = "Authentication failed. Please check your API key or log in again.";
					} else if (errorStr.includes("server_error") || errorStr.includes("500") || errorStr.includes("502") || errorStr.includes("503")) {
						errorMessage = "Assistant service is experiencing issues. Please try again in a moment.";
					} else {
						// For any other errors, show a generic message
						errorMessage = "Something went wrong. Please try again.";
					}
					
					updateMessages(msgs => {
						const filtered = msgs.filter(m => !m.isStreaming);
						filtered.push({
							id: generateId(),
							role: "assistant",
							content: isQuotaError 
								? `${errorMessage}\n\nTip: You can configure your own API key and API base URL in settings to avoid quota limits.`
								: `${errorMessage}`,
							isError: true,
						});
						return filtered;
					});
				} else {
					// Just remove the streaming message when stopped
					updateMessages(msgs => msgs.filter(m => !m.isStreaming));
				}
				isTyping = false;
				agentStatus = null;
				isStopping = false;
				currentRunId = null;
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
		if (!inputValue.trim() || isTyping || !selectedModel) return;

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
		const modelInfo = getSelectedModelInfo();
		addMessage({
			id: generateId(),
			role: "assistant",
			content: "",
			isStreaming: true,
			modelId: selectedModel || undefined,
			modelName: modelInfo?.name || 'AI',
			isCustomModel: modelInfo?.isCustom || false,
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

	async function handleStop() {
		if (!isTyping) return;
		
		// Reset UI state IMMEDIATELY - before any async operations
		isTyping = false;
		agentStatus = null;
		isStopping = true;
		stoppedRunId = currentRunId; // Mark this run as stopped so we ignore its events
		currentRunId = null;
		
		// Update the streaming message to show it was stopped
		updateMessages(msgs => {
			const filtered = msgs.filter(m => !m.isStreaming);
			filtered.push({
				id: generateId(),
				role: "assistant",
				content: "Response stopped by user.",
				isError: false,
			});
			return filtered;
		});
		
		await tick();
		scrollToBottom();
		
		// Now handle backend cleanup in background
		const terminalInfo = getSelectedTerminalInfo();
		if (terminalInfo?.terminalId) {
			window.dispatchEvent(new CustomEvent('agent-stopped', { 
				detail: { terminalId: terminalInfo.terminalId } 
			}));
			
			// Actually stop the agent session on the backend
			try {
				await invoke("stop_agent_session", { terminalId: terminalInfo.terminalId });
			} catch (e) {
				console.error("Error stopping agent session:", e);
			}
			
			// Wait a bit longer to ensure backend has fully stopped
			await new Promise(resolve => setTimeout(resolve, 200));
			
			// Clear the agent history to reset the conversation state
			try {
				await invoke("clear_agent_history", { terminalId: terminalInfo.terminalId });
			} catch (e) {
				console.error("Error clearing agent history:", e);
			}
			
			// Now it's safe to reset isStopping and clear the stopped run ID
			isStopping = false;
			stoppedRunId = null;
			
			// Restart the session for future messages
			const currentTab = tabsState.tabs.find(t => t.id === selectedTerminalTabId);
			const connectionId = currentTab?.internalState?.connectionId || (currentTab?.internalState?.currentView === "local-terminal" ? "local" : undefined);
			if (connectionId) {
				const termType = connectionId === "local" ? "local" : "ssh";
				const osInfo = termType === "local" 
					? (navigator.platform || "Unknown") 
					: (currentTab?.internalState?.connectedHost || "Remote server");
				try {
					await invoke("start_agent_session", { 
						terminalId: terminalInfo.terminalId, 
						connectionId,
						terminalType: termType,
						osInfo
					});
				} catch (e) {
					console.error("Error restarting agent session:", e);
				}
			}
		} else {
			isStopping = false;
			stoppedRunId = null;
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

<div class="flex flex-col h-full w-full {isPinned ? 'bg-background' : ''}">
	<!-- AI Not Available Banner -->
	{#if !checkingAvailability && !aiAvailability?.available}
		<div class="p-4 bg-amber-500/10 border-b border-amber-500/20">
			<div class="flex items-center gap-3">
				<div class="size-10 rounded-full bg-amber-500/20 flex items-center justify-center shrink-0">
					<LogIn class="size-5 text-amber-500" />
				</div>
				<div class="flex-1">
					<p class="text-sm font-medium text-amber-200">Sign in required</p>
					<p class="text-xs text-amber-300/70">{aiAvailability?.reason || "Please log in to use Hana AI"}</p>
				</div>
				<Button 
					variant="secondary" 
					class="text-xs"
					onclick={() => {
						// Navigate to account settings
						// This would need to be connected to your navigation system
					}}
				>
					Sign In
				</Button>
			</div>
		</div>
	{/if}

	<!-- Messages -->
	<div class="flex-1 overflow-y-auto p-4 space-y-3 chat-scrollbar relative" bind:this={chatContainer}>
		<!-- Connect overlay - shown when not connected -->
		{#if !isConnected && aiAvailability?.available}
			<div 
				class="absolute inset-0 backdrop-blur-sm flex items-center justify-center z-10 {isPinned ? 'bg-background/80' : 'bg-background/40'}"
				in:fly={{ y: 0, duration: 200 }}
				out:fly={{ y: -20, duration: 250 }}
			>
				<div class="text-center" out:fade={{ duration: 150 }}>
					<Terminal class="size-8 text-muted-foreground/40 mx-auto mb-3" />
					<p class="text-sm text-muted-foreground">Open a terminal to use the assistant</p>
					<p class="text-xs text-muted-foreground/60 mt-1">Select a terminal from the dropdown below</p>
				</div>
			</div>
		{/if}
		
		{#each messages as msg (msg.id)}
			<div class="flex flex-col {msg.role === 'user' ? 'items-end' : 'items-start'} w-full overflow-hidden">
				<!-- Role label -->
				<div class="flex items-center gap-1.5 mb-1">
					{#if msg.role === 'assistant'}
						{#if msg.isCustomModel && !msg.isSystemMessage}
							<Globe class="size-3 text-blue-400" />
						{:else}
							<Logo class="size-3" />
						{/if}
					{/if}
					<span class="text-[10px] text-muted-foreground font-medium">
						{msg.role === 'assistant' ? (msg.isSystemMessage ? 'Hana' : (msg.modelName || getSelectedModelInfo()?.name || 'AI')) : msg.role === 'tool' ? msg.toolName || 'Tool' : 'You'}
					</span>
				</div>
				
				<!-- Message content -->
				<div
					class="text-sm leading-relaxed w-full overflow-hidden
                    {msg.role === 'assistant'
						? msg.isError 
							? 'text-red-400'
							: 'text-foreground prose prose-sm prose-invert [&>*]:max-w-full'
						: msg.role === 'tool'
						? 'text-amber-200 font-mono text-xs px-2 py-1 bg-amber-500/5 rounded-md border border-amber-500/10 max-w-full'
						: 'text-foreground/80 px-3 py-1.5 bg-secondary/30 rounded-xl max-w-[85%]'}"
				>
					{#if msg.isStreaming && !msg.content}
						<div class="flex items-center gap-2 overflow-hidden py-1">
							<div class="relative h-5 flex items-center overflow-hidden">
								{#key statusAnimationKey}
									<span 
										class="opacity-50 inline-flex items-center gap-2 animate-in slide-in-from-bottom-2 fade-in duration-200"
									>
										{stableStatus}
									</span>
								{/key}
							</div>
							<span class="inline-flex gap-0.5 opacity-50">
								<span class="size-1 bg-current rounded-full animate-bounce [animation-delay:-0.3s]"></span>
								<span class="size-1 bg-current rounded-full animate-bounce [animation-delay:-0.15s]"></span>
								<span class="size-1 bg-current rounded-full animate-bounce"></span>
							</span>
						</div>
					{:else if msg.role === 'assistant'}
						<GenerativeUIRenderer content={msg.content} {renderMarkdown} />
					{:else}
						{msg.content}
					{/if}
				</div>
				
				<!-- Token usage stats for BYOK models -->
				{#if msg.role === 'assistant' && msg.isCustomModel && msg.usage && !msg.isStreaming && !msg.isError}
					<div class="flex items-center gap-3 mt-1.5 text-[10px] text-muted-foreground/50 font-mono">
						<span title="Input tokens">{msg.usage.inputTokens.toLocaleString()} in</span>
						<span title="Output tokens">{msg.usage.outputTokens.toLocaleString()} out</span>
						{#if msg.usage.toolCalls > 0}
							<span title="Tool calls">{msg.usage.toolCalls} tools</span>
						{/if}
						{#if msg.usage.requests > 1}
							<span title="API requests">{msg.usage.requests} reqs</span>
						{/if}
					</div>
				{/if}
			</div>
		{/each}

		{#if isTyping && !messages.some(m => m.isStreaming)}
			<div class="flex flex-col items-start">
				<div class="flex items-center gap-1.5 mb-1 opacity-50">
					<Logo class="size-3" />
					<span class="text-[10px] text-muted-foreground font-medium">{getSelectedModelInfo()?.name || 'AI'}</span>
				</div>
				<div class="flex items-center gap-1 py-1">
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce [animation-delay:-0.3s]"></div>
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce [animation-delay:-0.15s]"></div>
					<div class="size-1.5 bg-muted-foreground/40 rounded-full animate-bounce"></div>
				</div>
			</div>
		{/if}
	</div>

	<!-- Input -->
	<div class="p-3 border-t border-border/40 overflow-visible {isPinned ? 'bg-background/80' : ''}">
		<div class="relative">
			<!-- Text input (full background for controls) -->
			<textarea
				placeholder={!aiAvailability?.available ? "Sign in to use AI..." : !selectedModel ? "Select a model to chat..." : isConnected ? `Ask ${getSelectedModelInfo()?.name || 'AI'} anything...` : "Select a terminal to chat..."}
				bind:value={inputValue}
				onkeydown={handleKeydown}
				class="w-full border border-border/50 rounded-xl px-3 pt-2.5 pb-12 pr-12 text-sm text-foreground placeholder:text-muted-foreground focus:outline-none focus:border-border resize-none min-h-[100px] max-h-[160px] {isPinned ? 'bg-secondary/50' : 'bg-secondary/30'}"
				rows="2"
				disabled={!isConnected || !aiAvailability?.available || !selectedModel}
			></textarea>
			
			<!-- Send/Stop button (top right) -->
			<div class="absolute top-2 right-2">
				{#if isTyping}
					<button
						onclick={handleStop}
						class="size-7 rounded-lg bg-red-500/20 hover:bg-red-500/30 border border-red-500/30 flex items-center justify-center transition-colors"
						title="Stop generation"
					>
						<Square class="size-3.5 text-red-400" />
					</button>
				{:else}
					<button
						onclick={handleSubmit}
						class="size-7 rounded-lg flex items-center justify-center transition-all {inputValue.trim() && isConnected && aiAvailability?.available && selectedModel ? 'bg-primary hover:bg-primary/90 text-primary-foreground' : 'bg-secondary/80 text-muted-foreground cursor-not-allowed'}"
						disabled={!inputValue.trim() || !isConnected || !aiAvailability?.available || !selectedModel}
						title="Send message"
					>
						<ArrowUp class="size-4" />
					</button>
				{/if}
			</div>
			
			<!-- Bottom row inside textarea: Model selector (right) -->
			<div class="absolute bottom-3 left-2.5 right-2.5 flex items-center justify-end">
				<!-- Model selector (right) -->
				<div class="relative">
					{#if true}
						{@const modelInfo = getSelectedModelInfo()}
						<button
							class="flex items-center gap-1.5 px-2 h-6 rounded-md text-[11px] text-muted-foreground hover:text-foreground hover:bg-white/5 transition-colors {isTyping ? 'opacity-50 cursor-not-allowed' : ''}"
							onclick={() => !isTyping && (showModelDropdown = !showModelDropdown)}
							disabled={isTyping}
						>
							{#if modelInfo}
								{#if modelInfo.isCustom}
									<Globe class="size-3" />
								{:else}
									<Logo class="size-3" />
								{/if}
								<span>{modelInfo.name}</span>
								{#if modelInfo.usage}
									<span class="text-[9px] text-muted-foreground/60">{modelInfo.usage}</span>
								{/if}
							{:else}
								<Logo class="size-3 opacity-50" />
								<span class="text-muted-foreground/60">Select model</span>
							{/if}
							<ChevronDown class="size-3 transition-transform {showModelDropdown ? 'rotate-180' : ''}" />
						</button>
					{/if}
					
					{#if showModelDropdown}
						<!-- svelte-ignore a11y_no_static_element_interactions -->
						<div 
							class="fixed inset-0 z-40"
							onclick={() => showModelDropdown = false}
							onkeydown={(e) => e.key === 'Escape' && (showModelDropdown = false)}
						></div>
						<div 
							class="absolute bottom-full right-0 mb-2 w-64 bg-background border border-border rounded-lg shadow-lg overflow-hidden z-50 max-h-[400px] overflow-y-auto model-dropdown-scrollbar"
							transition:fade={{ duration: 100 }}
						>
							<!-- Custom Models from user settings -->
							{#if customModels.length > 0}
								<div class="border-b border-border">
									<div class="px-2.5 py-1.5 text-[9px] uppercase tracking-wider text-muted-foreground/60 font-medium">Your Models</div>
									{#each customModels as model (model.id)}
										{@const modelSelection = `custom:${model.id}` as ModelSelection}
										<button
											class="w-full flex items-start justify-between gap-2 px-2.5 py-2 hover:bg-secondary/50 transition-colors text-left {selectedModel === modelSelection ? 'bg-secondary/30' : ''}"
											onclick={() => selectModel(modelSelection)}
										>
											<div class="flex-1">
												<div class="flex items-center gap-2">
													<Globe class="size-3.5 text-blue-400" />
													<span class="text-xs font-medium">{model.name}</span>
													<span class="text-[9px] px-1.5 py-0.5 rounded-full bg-blue-500/20 text-blue-400">BYOK</span>
												</div>
												<p class="text-[10px] text-muted-foreground mt-1 leading-relaxed truncate">{model.model}</p>
											</div>
											{#if selectedModel === modelSelection}
												<Check class="size-3.5 text-primary mt-0.5" />
											{/if}
										</button>
									{/each}
								</div>
							{/if}
							
							<!-- Hana Models -->
							<div class="relative">
								<div class="px-2.5 py-1.5 text-[9px] uppercase tracking-wider text-muted-foreground/60 font-medium">Hana AI</div>
								
								{#if !isLoggedIn}
									<!-- Blur overlay with login message -->
									<div class="absolute inset-0 top-6 z-10 flex items-center justify-center bg-background/60 backdrop-blur-[2px]">
										<button 
											class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-secondary/80 border border-border/50 hover:bg-secondary hover:border-border transition-colors cursor-pointer"
											onclick={goToAccountPanel}
										>
											<LogIn class="size-3 text-muted-foreground" />
											<span class="text-[10px] text-muted-foreground">Log in to use Hana models</span>
										</button>
									</div>
								{/if}
								
								<button
									class="w-full flex items-start justify-between gap-2 px-2.5 py-2 transition-colors text-left {selectedModel === 'conductor' ? 'bg-secondary/30' : ''} {!isLoggedIn ? 'opacity-40 cursor-not-allowed' : 'hover:bg-secondary/50'}"
									onclick={() => selectModel('conductor')}
									disabled={!isLoggedIn}
								>
									<div class="flex-1">
										<div class="flex items-center gap-0.5">
											<Logo class="size-3.5" />
											<span class="text-xs font-medium">conductor</span>
											<span class="text-[9px] px-1.5 py-0.5 text-muted-foreground">1x</span>
										</div>
										<p class="text-[10px] text-muted-foreground mt-1 leading-relaxed">Fast assistant for terminal commands and visual data</p>
									</div>
									{#if selectedModel === 'conductor'}
										<Check class="size-3.5 text-primary mt-0.5" />
									{/if}
								</button>
								<button
									class="w-full flex items-start justify-between gap-2 px-2.5 py-2 transition-colors text-left {selectedModel === 'conductor-max' ? 'bg-secondary/30' : ''} {!isLoggedIn ? 'opacity-40 cursor-not-allowed' : 'hover:bg-secondary/50'}"
									onclick={() => selectModel('conductor-max')}
									disabled={!isLoggedIn}
								>
									<div class="flex-1">
										<div class="flex items-center gap-0.5">
											<Logo class="size-3.5" />
											<span class="text-xs font-medium">conductor-max</span>
											<span class="text-[9px] px-1.5 py-0.5 text-muted-foreground">3x</span>
										</div>
										<p class="text-[10px] text-muted-foreground mt-1 leading-relaxed">Advanced model with file operations and deep reasoning</p>
									</div>
									{#if selectedModel === 'conductor-max'}
										<Check class="size-3.5 text-primary mt-0.5" />
									{/if}
								</button>
							</div>
						</div>
					{/if}
				</div>
			</div>
		</div>
		
		<!-- Bottom row with terminal selector and premium usage -->
		{#if aiAvailability?.available}
			<div class="flex items-center justify-between mt-2 px-1" transition:fade={{ duration: 150 }}>
				<!-- Terminal selector -->
				<div class="relative">
					<button
						class="flex items-center gap-1.5 px-1.5 h-5 rounded text-[10px] text-muted-foreground/60 hover:text-muted-foreground hover:bg-white/5 transition-colors {connectedTerminals.length === 0 ? 'opacity-40' : ''}"
						onclick={() => connectedTerminals.length > 0 && (showTerminalDropdown = !showTerminalDropdown)}
						disabled={connectedTerminals.length === 0}
					>
						<Terminal class="size-3 {isConnected ? 'text-primary' : ''}" />
						<span>{isConnected ? '1 terminal' : '0 terminals'}</span>
						<ChevronDown class="size-2.5 transition-transform {showTerminalDropdown ? 'rotate-180' : ''}" />
					</button>
					
					{#if showTerminalDropdown && connectedTerminals.length > 0}
						<!-- svelte-ignore a11y_no_static_element_interactions -->
						<div 
							class="fixed inset-0 z-40"
							onclick={() => showTerminalDropdown = false}
							onkeydown={(e) => e.key === 'Escape' && (showTerminalDropdown = false)}
						></div>
						<div 
							class="absolute bottom-full left-0 mb-2 w-64 bg-background border border-border rounded-lg shadow-xl overflow-hidden z-50"
							transition:fade={{ duration: 100 }}
						>
							<div class="p-1.5 max-h-48 overflow-y-auto">
								{#each connectedTerminals as terminal}
									{@const info = tabsState.getTerminalInfo(terminal.id)}
									<button
										class="w-full flex items-center justify-between gap-2 px-2.5 py-2 rounded-md hover:bg-secondary/50 transition-colors text-left {selectedTerminalTabId === terminal.id ? 'bg-secondary/30' : ''}"
										onclick={() => selectTerminal(terminal.id)}
									>
										<div class="flex items-center gap-2.5 min-w-0">
											<div class="size-7 rounded-md bg-secondary/50 flex items-center justify-center shrink-0">
												<Terminal class="size-3.5 text-muted-foreground" />
											</div>
											<div class="min-w-0">
												<p class="text-xs font-medium truncate">{info?.host || terminal.title}</p>
												<p class="text-[10px] text-muted-foreground truncate">SSH Connection</p>
											</div>
										</div>
										{#if selectedTerminalTabId === terminal.id}
											<div class="size-5 rounded-full bg-primary/10 flex items-center justify-center shrink-0">
												<Check class="size-3 text-primary" />
											</div>
										{/if}
									</button>
								{/each}
							</div>
						</div>
					{/if}
				</div>
				<span class="text-[10px] text-muted-foreground/60">Premium: 12% used</span>
			</div>
		{:else}
			<p class="text-[10px] text-amber-400 mt-2 text-center" transition:fade={{ duration: 150 }}>
				Sign in to your Hana account to use AI features
			</p>
		{/if}
	</div>
</div>

<!-- User Input Modal -->
{#if showInputModal}
	<Dialog open={showInputModal} onclose={handleInputModalCancel}>
		<div class="p-5 max-w-sm w-full">
			<!-- Header with icon -->
			<div class="flex items-center gap-3 mb-4">
				<div class="size-10 rounded-lg {inputModalIsPassword ? 'bg-amber-500/10' : 'bg-primary/10'} flex items-center justify-center">
					{#if inputModalIsPassword}
						<Lock class="size-5 text-amber-500" />
					{:else}
						<Terminal class="size-5 text-primary" />
					{/if}
				</div>
				<div class="flex-1 min-w-0">
					<p class="text-sm font-medium text-foreground truncate">{inputModalPrompt}</p>
					<p class="text-xs text-muted-foreground">
						{inputModalIsPassword ? "Password required" : "Input required"}
					</p>
				</div>
			</div>
			
			<!-- Input field -->
			<Input
				type={inputModalIsPassword ? "password" : "text"}
				bind:value={inputModalValue}
				placeholder={inputModalIsPassword ? "Enter password..." : "Enter value..."}
				class="mb-4"
				onkeydown={(e: KeyboardEvent) => e.key === "Enter" && inputModalValue && handleInputModalSubmit()}
				autofocus
			/>
			
			<!-- Buttons -->
			<div class="flex gap-2 justify-end">
				<Button variant="secondary" size="sm" onclick={handleInputModalCancel}>
					Cancel
				</Button>
				<Button 
					variant="primary" 
					size="sm"
					onclick={handleInputModalSubmit} 
					disabled={!inputModalValue}
				>
					Submit
				</Button>
			</div>
		</div>
	</Dialog>
{/if}

<!-- External Link Confirmation Dialog -->
{#if showExternalLinkDialog}
	<Dialog open={showExternalLinkDialog} onclose={cancelExternalLink}>
		<div class="p-5 max-w-sm w-full">
			<!-- Header with icon -->
			<div class="flex items-center gap-3 mb-4">
				<div class="size-10 rounded-lg bg-blue-500/10 flex items-center justify-center">
					<Globe class="size-5 text-blue-400" />
				</div>
				<div class="flex-1 min-w-0">
					<p class="text-sm font-medium text-foreground">Open External Link</p>
					<p class="text-xs text-muted-foreground">
						This will open in your browser
					</p>
				</div>
			</div>
			
			<!-- URL preview -->
			<div class="bg-secondary/50 rounded-lg p-3 mb-4 border border-border/50">
				<p class="text-xs text-muted-foreground mb-1">You are about to visit:</p>
				<p class="text-sm text-foreground font-medium break-all">{pendingExternalDomain}</p>
				<p class="text-xs text-muted-foreground mt-1 break-all opacity-60">{pendingExternalUrl}</p>
			</div>
			
			<!-- Warning -->
			<p class="text-xs text-amber-400 mb-4 flex items-center gap-2">
				<ExternalLink class="size-3 shrink-0" />
				This link will open in your default web browser
			</p>
			
			<!-- Buttons -->
			<div class="flex gap-2 justify-end">
				<Button variant="secondary" size="sm" onclick={cancelExternalLink}>
					Cancel
				</Button>
				<Button 
					variant="primary" 
					size="sm"
					onclick={confirmOpenExternalLink}
				>
					Open Link
				</Button>
			</div>
		</div>
	</Dialog>
{/if}

<style>
	/* Custom scrollbar for main chat container */
	.chat-scrollbar::-webkit-scrollbar {
		width: 6px;
		height: 6px;
	}
	.chat-scrollbar::-webkit-scrollbar-track {
		background: transparent;
	}
	.chat-scrollbar::-webkit-scrollbar-thumb {
		background: hsl(0 0% 50% / 0.4);
		border-radius: 3px;
	}
	.chat-scrollbar::-webkit-scrollbar-thumb:hover {
		background: hsl(0 0% 60% / 0.6);
	}

	/* Custom scrollbar for model dropdown */
	.model-dropdown-scrollbar::-webkit-scrollbar {
		width: 5px;
	}
	.model-dropdown-scrollbar::-webkit-scrollbar-track {
		background: transparent;
	}
	.model-dropdown-scrollbar::-webkit-scrollbar-thumb {
		background: hsl(0 0% 50% / 0.3);
		border-radius: 3px;
	}
	.model-dropdown-scrollbar::-webkit-scrollbar-thumb:hover {
		background: hsl(0 0% 60% / 0.5);
	}

	/* Custom scrollbar for all scrollable elements within prose/messages */
	:global(.prose *::-webkit-scrollbar),
	:global(.prose pre::-webkit-scrollbar),
	:global(.prose code::-webkit-scrollbar),
	:global(.prose table::-webkit-scrollbar) {
		width: 6px;
		height: 6px;
	}
	:global(.prose *::-webkit-scrollbar-track),
	:global(.prose pre::-webkit-scrollbar-track),
	:global(.prose code::-webkit-scrollbar-track),
	:global(.prose table::-webkit-scrollbar-track) {
		background: transparent;
	}
	:global(.prose *::-webkit-scrollbar-thumb),
	:global(.prose pre::-webkit-scrollbar-thumb),
	:global(.prose code::-webkit-scrollbar-thumb),
	:global(.prose table::-webkit-scrollbar-thumb) {
		background: hsl(0 0% 50% / 0.4);
		border-radius: 3px;
	}
	:global(.prose *::-webkit-scrollbar-thumb:hover),
	:global(.prose pre::-webkit-scrollbar-thumb:hover),
	:global(.prose code::-webkit-scrollbar-thumb:hover),
	:global(.prose table::-webkit-scrollbar-thumb:hover) {
		background: hsl(0 0% 60% / 0.6);
	}
	:global(.prose *::-webkit-scrollbar-corner) {
		background: transparent;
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

	/* KaTeX math styling */
	:global(.katex) {
		font-size: 1em;
	}
	:global(.katex-display-wrapper) {
		margin: 0.75em 0;
		overflow-x: auto;
		overflow-y: hidden;
		padding: 0.75em 1em;
		background: hsl(var(--secondary) / 0.3);
		border-radius: 0.5rem;
		border: 1px solid hsl(var(--border) / 0.3);
	}
	:global(.katex-display-wrapper .katex-display) {
		margin: 0;
		padding: 0;
	}
	:global(.katex-display) {
		margin: 0.75em 0;
		overflow-x: auto;
		overflow-y: hidden;
		padding: 0.5em 0;
	}
	:global(.katex-display > .katex) {
		text-align: center;
	}
	:global(.prose .katex) {
		color: hsl(var(--foreground));
	}

	/* Citation link styles - dark badge inline with text */
	:global(.citation-link) {
		display: inline-flex;
		align-items: center;
		gap: 3px;
		padding: 1px 6px;
		background: hsl(var(--secondary));
		border: 1px solid hsl(var(--border) / 0.5);
		border-radius: 4px;
		font-size: 0.7rem;
		color: hsl(var(--muted-foreground));
		cursor: pointer;
		transition: all 0.15s ease;
		text-decoration: none;
		font-family: inherit;
		line-height: 1.3;
		vertical-align: baseline;
		margin: 0 1px;
	}
	:global(.citation-link:hover) {
		background: hsl(var(--secondary) / 0.8);
		border-color: hsl(var(--border));
		color: hsl(var(--foreground));
	}
	:global(.citation-domain) {
		max-width: 120px;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	:global(.citation-icon) {
		opacity: 0.5;
		flex-shrink: 0;
		width: 10px;
		height: 10px;
	}
	:global(.citation-link:hover .citation-icon) {
		opacity: 0.8;
	}
</style>
