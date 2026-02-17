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

export type ColorTheme = 'midnight' | 'ocean' | 'forest' | 'rose' | 'amber' | 'violet' | 'arctic';
export type AccentColor = 'white' | 'blue' | 'green' | 'rose' | 'amber' | 'violet' | 'cyan';

export interface AppSettings {
  autocompleteEnabled: boolean;
  colorTheme: ColorTheme;
  accentColor: AccentColor;
}

// Theme CSS variable definitions — applied directly to :root via JS
export const THEME_VARS: Record<ColorTheme, Record<string, string>> = {
  midnight: {
    '--background': '#161616',
    '--accent': '#202020',
    '--titlebar-background': '#000000',
    '--dialog': '#0f0f0f',
    '--secondary': '#4a4a4a',
    '--secondary-foreground': '#ffffff',
    '--muted': '#313131',
    '--muted-foreground': '#b0b0b0',
    '--tab-accent': '#424242',
    '--tab-accent-foreground': 'white',
    '--border': 'oklch(1 0 0 / 0.25)',
  },
  ocean: {
    '--background': '#0f1923',
    '--accent': '#162030',
    '--titlebar-background': '#0a1018',
    '--dialog': '#0c1520',
    '--secondary': '#2a4060',
    '--secondary-foreground': '#ffffff',
    '--muted': '#1a3050',
    '--muted-foreground': '#8ab4d4',
    '--tab-accent': '#2a4565',
    '--tab-accent-foreground': 'white',
    '--border': 'oklch(0.6 0.05 240 / 0.3)',
  },
  forest: {
    '--background': '#121a14',
    '--accent': '#1a2a1c',
    '--titlebar-background': '#0a120c',
    '--dialog': '#0e160f',
    '--secondary': '#2a4a30',
    '--secondary-foreground': '#ffffff',
    '--muted': '#1a3520',
    '--muted-foreground': '#8ab490',
    '--tab-accent': '#2a4530',
    '--tab-accent-foreground': 'white',
    '--border': 'oklch(0.6 0.05 150 / 0.3)',
  },
  rose: {
    '--background': '#1a1215',
    '--accent': '#251a1e',
    '--titlebar-background': '#120a0d',
    '--dialog': '#160e11',
    '--secondary': '#4a2a35',
    '--secondary-foreground': '#ffffff',
    '--muted': '#352030',
    '--muted-foreground': '#c49ead',
    '--tab-accent': '#452a38',
    '--tab-accent-foreground': 'white',
    '--border': 'oklch(0.6 0.05 350 / 0.3)',
  },
  amber: {
    '--background': '#1a1510',
    '--accent': '#252015',
    '--titlebar-background': '#120e0a',
    '--dialog': '#16120d',
    '--secondary': '#4a3a20',
    '--secondary-foreground': '#ffffff',
    '--muted': '#35301a',
    '--muted-foreground': '#c4a87a',
    '--tab-accent': '#453a25',
    '--tab-accent-foreground': 'white',
    '--border': 'oklch(0.6 0.05 70 / 0.3)',
  },
  violet: {
    '--background': '#151218',
    '--accent': '#1e1a25',
    '--titlebar-background': '#0d0a12',
    '--dialog': '#110e16',
    '--secondary': '#352a4a',
    '--secondary-foreground': '#ffffff',
    '--muted': '#2a2035',
    '--muted-foreground': '#a89ec4',
    '--tab-accent': '#382a45',
    '--tab-accent-foreground': 'white',
    '--border': 'oklch(0.6 0.05 290 / 0.3)',
  },
  arctic: {
    '--background': '#141618',
    '--accent': '#1c2025',
    '--titlebar-background': '#0c0e12',
    '--dialog': '#0f1216',
    '--secondary': '#3a4050',
    '--secondary-foreground': '#ffffff',
    '--muted': '#2a3040',
    '--muted-foreground': '#9ab0c8',
    '--tab-accent': '#3a4555',
    '--tab-accent-foreground': 'white',
    '--border': 'oklch(0.7 0.03 220 / 0.3)',
  },
};

export const ACCENT_VARS: Record<AccentColor, Record<string, string>> = {
  white: {
    '--primary': '#ffffff',
    '--primary-foreground': '#000000',
  },
  blue: {
    '--primary': '#3b82f6',
    '--primary-foreground': '#ffffff',
  },
  green: {
    '--primary': '#1ca04c',
    '--primary-foreground': '#ffffff',
  },
  rose: {
    '--primary': '#f43f5e',
    '--primary-foreground': '#ffffff',
  },
  amber: {
    '--primary': '#f59e0b',
    '--primary-foreground': '#ffffff',
  },
  violet: {
    '--primary': '#8b5cf6',
    '--primary-foreground': '#ffffff',
  },
  cyan: {
    '--primary': '#06b6d4',
    '--primary-foreground': '#ffffff',
  },
};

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
  colorTheme: 'midnight',
  accentColor: 'white',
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

  get colorTheme() {
    return settings.colorTheme;
  },

  get accentColor() {
    return settings.accentColor;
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
