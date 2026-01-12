// Custom models state management
// Stores user-added AI models in localStorage and provides reactive access

export interface CustomModel {
  id: string;
  name: string;
  endpoint: string;
  apiKey: string;
  model: string; // The actual model identifier (e.g., "gpt-4o", "claude-3-opus")
}

const STORAGE_KEY = 'hana-custom-models';

function generateId(): string {
  return Math.random().toString(36).substring(2, 15);
}

function loadFromStorage(): CustomModel[] {
  if (typeof localStorage === 'undefined') return [];
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      return JSON.parse(stored);
    }
  } catch (e) {
    console.error('Failed to load custom models from storage:', e);
  }
  return [];
}

function saveToStorage(models: CustomModel[]): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(models));
  } catch (e) {
    console.error('Failed to save custom models to storage:', e);
  }
}

// Create reactive state
let customModels = $state<CustomModel[]>(loadFromStorage());

export const customModelsState = {
  get models() {
    return customModels;
  },
  
  addModel(model: Omit<CustomModel, 'id'>): CustomModel {
    const newModel: CustomModel = {
      ...model,
      id: generateId(),
    };
    customModels = [...customModels, newModel];
    saveToStorage(customModels);
    // Dispatch event to notify other components
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('custom-models-changed', { detail: customModels }));
    }
    return newModel;
  },
  
  removeModel(id: string): void {
    customModels = customModels.filter(m => m.id !== id);
    saveToStorage(customModels);
    // Dispatch event to notify other components
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('custom-models-changed', { detail: customModels }));
    }
  },
  
  updateModel(id: string, updates: Partial<Omit<CustomModel, 'id'>>): void {
    customModels = customModels.map(m => 
      m.id === id ? { ...m, ...updates } : m
    );
    saveToStorage(customModels);
    if (typeof window !== 'undefined') {
      window.dispatchEvent(new CustomEvent('custom-models-changed', { detail: customModels }));
    }
  },
  
  getModel(id: string): CustomModel | undefined {
    return customModels.find(m => m.id === id);
  },
  
  reload(): void {
    customModels = loadFromStorage();
  }
};
