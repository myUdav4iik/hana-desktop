// AI Agent service for communicating with the backend agent
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

// ============================================================================
// Types
// ============================================================================

export interface AIConfig {
    useHanaProxy: boolean;
    customApiUrl: string | null;
    customApiKey: string | null;
    model: string;
    temperature: number;
    maxTokens: number;
}

export interface AIAvailability {
    available: boolean;
    reason: string | null;
    usingHanaApi: boolean;
}

export interface SendMessageRequest {
    terminalId: string;
    message: string;
}

export interface SendMessageResponse {
    success: boolean;
    output: string | null;
    error: string | null;
}

export interface RunUsage {
    inputTokens: number;
    outputTokens: number;
    requests: number;
    toolCalls: number;
}

// Agent stream events (matches Rust AgentStreamEvent)
export type AgentStreamEvent = 
    | { event: 'run_start'; run_id: string }
    | { event: 'text_delta'; delta: string }
    | { event: 'tool_call_start'; tool_call_id: string; tool_name: string }
    | { event: 'tool_call_complete'; tool_call_id: string; tool_name: string; arguments: unknown }
    | { event: 'tool_result'; tool_call_id: string; result: string; is_error: boolean }
    | { event: 'run_complete'; run_id: string; output: string; usage: RunUsage }
    | { event: 'run_error'; run_id: string; error: string };

export interface AgentEventPayload {
    terminalId: string;
    event: AgentStreamEvent;
}

// ============================================================================
// API Functions
// ============================================================================

/**
 * Get the current AI configuration
 */
export async function getAIConfig(): Promise<AIConfig> {
    return await invoke<AIConfig>('get_ai_config');
}

/**
 * Update the AI configuration
 */
export async function setAIConfig(config: AIConfig): Promise<void> {
    await invoke('set_ai_config', { config });
}

/**
 * Check if AI is available (user authenticated for Hana API, or has API key for BYOK)
 */
export async function checkAIAvailable(): Promise<AIAvailability> {
    return await invoke<AIAvailability>('check_ai_available');
}

/**
 * Start an agent session for a terminal
 */
export async function startAgentSession(terminalId: string, connectionId: string): Promise<void> {
    await invoke('start_agent_session', { terminalId, connectionId });
}

/**
 * Send a message to the agent
 */
export async function sendAgentMessage(terminalId: string, message: string): Promise<SendMessageResponse> {
    return await invoke<SendMessageResponse>('send_agent_message', {
        request: { terminalId, message }
    });
}

/**
 * Clear the agent's message history for a terminal
 */
export async function clearAgentHistory(terminalId: string): Promise<void> {
    await invoke('clear_agent_history', { terminalId });
}

/**
 * Stop an agent session
 */
export async function stopAgentSession(terminalId: string): Promise<void> {
    await invoke('stop_agent_session', { terminalId });
}

/**
 * Listen for agent events
 */
export async function onAgentEvent(
    callback: (event: AgentEventPayload) => void
): Promise<UnlistenFn> {
    return await listen<AgentEventPayload>('agent-event', (event) => {
        callback(event.payload);
    });
}

// ============================================================================
// Helper class for managing agent interactions
// ============================================================================

export class AgentSession {
    private terminalId: string;
    private connectionId: string;
    private unlistenFn: UnlistenFn | null = null;
    private eventHandlers: ((event: AgentStreamEvent) => void)[] = [];

    constructor(terminalId: string, connectionId: string) {
        this.terminalId = terminalId;
        this.connectionId = connectionId;
    }

    /**
     * Initialize the agent session
     */
    async start(): Promise<void> {
        await startAgentSession(this.terminalId, this.connectionId);
        
        // Set up event listener
        this.unlistenFn = await onAgentEvent((payload) => {
            if (payload.terminalId === this.terminalId) {
                this.eventHandlers.forEach(handler => handler(payload.event));
            }
        });
    }

    /**
     * Send a message and return the response
     */
    async sendMessage(message: string): Promise<SendMessageResponse> {
        return await sendAgentMessage(this.terminalId, message);
    }

    /**
     * Add an event handler for streaming events
     */
    onEvent(handler: (event: AgentStreamEvent) => void): void {
        this.eventHandlers.push(handler);
    }

    /**
     * Remove an event handler
     */
    offEvent(handler: (event: AgentStreamEvent) => void): void {
        const index = this.eventHandlers.indexOf(handler);
        if (index > -1) {
            this.eventHandlers.splice(index, 1);
        }
    }

    /**
     * Clear message history
     */
    async clearHistory(): Promise<void> {
        await clearAgentHistory(this.terminalId);
    }

    /**
     * Stop the session and clean up
     */
    async stop(): Promise<void> {
        if (this.unlistenFn) {
            this.unlistenFn();
            this.unlistenFn = null;
        }
        this.eventHandlers = [];
        await stopAgentSession(this.terminalId);
    }
}
