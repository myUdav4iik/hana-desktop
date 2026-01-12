// App settings state management
// Stores user preferences in localStorage with reactive access

export interface AppSettings {
  autocompleteEnabled: boolean;
  // Add more settings here as needed
}

const STORAGE_KEY = 'hana-app-settings';

const DEFAULT_SETTINGS: AppSettings = {
  autocompleteEnabled: true,
};

function loadFromStorage(): AppSettings {
  if (typeof localStorage === 'undefined') return { ...DEFAULT_SETTINGS };
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      const parsed = JSON.parse(stored);
      // Merge with defaults to handle new settings
      return { ...DEFAULT_SETTINGS, ...parsed };
    }
  } catch (e) {
    console.error('Failed to load settings from storage:', e);
  }
  return { ...DEFAULT_SETTINGS };
}

function saveToStorage(settings: AppSettings): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch (e) {
    console.error('Failed to save settings to storage:', e);
  }
}

// Create reactive state
let settings = $state<AppSettings>(loadFromStorage());

export const appSettingsState = {
  get settings() {
    return settings;
  },

  get autocompleteEnabled() {
    return settings.autocompleteEnabled;
  },

  setAutocompleteEnabled(enabled: boolean): void {
    settings = { ...settings, autocompleteEnabled: enabled };
    saveToStorage(settings);
    // Dispatch event to notify terminals
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('settings-changed', { detail: settings }));
    }
  },

  updateSetting<K extends keyof AppSettings>(key: K, value: AppSettings[K]): void {
    settings = { ...settings, [key]: value };
    saveToStorage(settings);
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('settings-changed', { detail: settings }));
    }
  },

  resetToDefaults(): void {
    settings = { ...DEFAULT_SETTINGS };
    saveToStorage(settings);
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('settings-changed', { detail: settings }));
    }
  },
};
