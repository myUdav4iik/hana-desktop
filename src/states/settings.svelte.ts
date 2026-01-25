// App settings state management
// Stores user preferences in Tauri store (settings.json) with reactive access and subscription support

import { LazyStore } from '@tauri-apps/plugin-store';

// ============================================
// Types & Configuration
// ============================================

export interface SettingDefinition {
  key: keyof AppSettings;
  label: string;
  description: string;
  category: string;
  type: 'toggle' | 'select' | 'text' | 'number';
  options?: { value: string | number; label: string }[];
}

export interface AppSettings {
  autocompleteEnabled: boolean;
  // Add more settings here as needed
}

// Define all settings with their metadata for UI rendering
export const SETTINGS_DEFINITIONS: SettingDefinition[] = [
  {
    key: 'autocompleteEnabled',
    label: 'Command Autocomplete',
    description: 'Show Fig-style autocomplete suggestions as you type commands. Supports common Unix/Linux commands, Windows commands, git, docker, npm, and more. Type @hana to ask the AI assistant.',
    category: 'Terminal',
    type: 'toggle',
  },
  // Add more settings definitions here
];

const STORE_NAME = 'settings.json';

const DEFAULT_SETTINGS: AppSettings = {
  autocompleteEnabled: true,
};

// ============================================
// Tauri Store Instance
// ============================================

let store: LazyStore | null = null;

function getStore(): LazyStore {
  if (!store) {
    store = new LazyStore(STORE_NAME);
  }
  return store;
}

// ============================================
// Storage Functions
// ============================================

async function loadFromStorage(): Promise<AppSettings> {
  try {
    const s = getStore();
    const stored = await s.get<AppSettings>('settings');
    if (stored) {
      return { ...DEFAULT_SETTINGS, ...stored };
    }
  } catch (e) {
    console.error('Failed to load settings from Tauri store:', e);
  }
  return { ...DEFAULT_SETTINGS };
}

async function saveToStorage(settingsToSave: AppSettings): Promise<void> {
  try {
    const s = getStore();
    await s.set('settings', settingsToSave);
    await s.save();
  } catch (e) {
    console.error('Failed to save settings to Tauri store:', e);
  }
}

// ============================================
// Subscription System (for non-Svelte consumers)
// ============================================

type SettingsSubscriber = (settings: AppSettings) => void;
const subscribers = new Set<SettingsSubscriber>();

function notifySubscribers(currentSettings: AppSettings): void {
  subscribers.forEach(fn => fn(currentSettings));
}

// ============================================
// Reactive State
// ============================================

let settings = $state<AppSettings>({ ...DEFAULT_SETTINGS });
let initialized = $state(false);

// Initialize settings from Tauri store
async function initializeSettings(): Promise<void> {
  if (initialized) return;
  const loaded = await loadFromStorage();
  settings = loaded;
  initialized = true;
  notifySubscribers(settings);
}

// Auto-initialize when module loads
initializeSettings();

export const appSettingsState = {
  // Getters for reactive access in Svelte components
  get settings() {
    return settings;
  },

  get autocompleteEnabled() {
    return settings.autocompleteEnabled;
  },

  get initialized() {
    return initialized;
  },

  // Initialize settings (call this early in app lifecycle if needed)
  async init(): Promise<void> {
    await initializeSettings();
  },

  // Unified setter for any setting
  set<K extends keyof AppSettings>(key: K, value: AppSettings[K]): void {
    settings = { ...settings, [key]: value };
    saveToStorage(settings);
    notifySubscribers(settings);
  },

  // Toggle a boolean setting
  toggle(key: keyof AppSettings): void {
    const current = settings[key];
    if (typeof current === 'boolean') {
      this.set(key, !current as AppSettings[typeof key]);
    }
  },

  // Reset all settings to defaults
  resetToDefaults(): void {
    settings = { ...DEFAULT_SETTINGS };
    saveToStorage(settings);
    notifySubscribers(settings);
  },

  // Subscribe to settings changes (for non-Svelte code like terminal-state.ts)
  subscribe(callback: SettingsSubscriber): () => void {
    subscribers.add(callback);
    // Call immediately with current value
    callback(settings);
    // Return unsubscribe function
    return () => subscribers.delete(callback);
  },

  // Get all settings definitions for UI
  getDefinitions(): SettingDefinition[] {
    return SETTINGS_DEFINITIONS;
  },

  // Get categories for grouping
  getCategories(): string[] {
    return [...new Set(SETTINGS_DEFINITIONS.map(s => s.category))];
  },
};
