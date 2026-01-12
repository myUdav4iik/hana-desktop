<script lang="ts">
  import { Settings as SettingsIcon, Plus, Trash2, Globe, Pencil, Check, Terminal, Sparkles } from "@lucide/svelte";
  import { fade, slide } from "svelte/transition";
  import Button from "../ui/Button.svelte";
  import Input from "../ui/Input.svelte";
  import { customModelsState } from "../../states/models.svelte";
  import { appSettingsState } from "../../states/settings.svelte";

  // Props
  let { isPinned = false }: { isPinned?: boolean } = $props();

  // ============================================
  // Tab Configuration - Add new tabs here
  // ============================================
  
  type TabId = "general" | "models";
  
  interface Tab {
    id: TabId;
    label: string;
  }
  
  const tabs: Tab[] = [
    { id: "general", label: "General" },
    { id: "models", label: "Assistant Models" },
  ];

  let activeTab = $state<TabId>("general");

  // ============================================
  // General Settings State
  // ============================================
  
  let autocompleteEnabled = $derived(appSettingsState.autocompleteEnabled);

  function toggleAutocomplete() {
    appSettingsState.setAutocompleteEnabled(!autocompleteEnabled);
  }

  // ============================================
  // Custom Models State (for Models tab)
  // ============================================

  // New model form state
  let isAddingModel = $state(false);
  let newModelName = $state("");
  let newModelEndpoint = $state("");
  let newModelApiKey = $state("");
  let newModelId = $state("");
  let formError = $state<string | null>(null);

  // Edit model state
  let editingModelId = $state<string | null>(null);
  let editModelName = $state("");
  let editModelEndpoint = $state("");
  let editModelApiKey = $state("");
  let editModelId = $state("");
  let editFormError = $state<string | null>(null);

  // Get models reactively
  let models = $derived(customModelsState.models);

  function resetForm() {
    newModelName = "";
    newModelEndpoint = "";
    newModelApiKey = "";
    newModelId = "";
    formError = null;
  }

  function addModel() {
    // Validation
    if (!newModelName.trim()) {
      formError = "Name is required";
      return;
    }
    if (!newModelEndpoint.trim()) {
      formError = "Endpoint is required";
      return;
    }
    if (!newModelApiKey.trim()) {
      formError = "API key is required";
      return;
    }
    if (!newModelId.trim()) {
      formError = "Model ID is required";
      return;
    }

    // Add model
    customModelsState.addModel({
      name: newModelName.trim(),
      endpoint: newModelEndpoint.trim(),
      apiKey: newModelApiKey.trim(),
      model: newModelId.trim(),
    });

    // Reset form and close
    resetForm();
    isAddingModel = false;
  }

  function deleteModel(id: string) {
    customModelsState.removeModel(id);
  }

  function cancelAdd() {
    resetForm();
    isAddingModel = false;
  }

  function startEditModel(id: string) {
    const model = customModelsState.getModel(id);
    if (!model) return;
    
    editingModelId = id;
    editModelName = model.name;
    editModelEndpoint = model.endpoint;
    editModelApiKey = model.apiKey;
    editModelId = model.model;
    editFormError = null;
  }

  function cancelEdit() {
    editingModelId = null;
    editModelName = "";
    editModelEndpoint = "";
    editModelApiKey = "";
    editModelId = "";
    editFormError = null;
  }

  function saveEditModel() {
    if (!editingModelId) return;
    
    // Validation
    if (!editModelName.trim()) {
      editFormError = "Name is required";
      return;
    }
    if (!editModelEndpoint.trim()) {
      editFormError = "Endpoint is required";
      return;
    }
    if (!editModelApiKey.trim()) {
      editFormError = "API key is required";
      return;
    }
    if (!editModelId.trim()) {
      editFormError = "Model ID is required";
      return;
    }

    customModelsState.updateModel(editingModelId, {
      name: editModelName.trim(),
      endpoint: editModelEndpoint.trim(),
      apiKey: editModelApiKey.trim(),
      model: editModelId.trim(),
    });

    cancelEdit();
  }
</script>

<div class="h-full flex flex-col {isPinned ? 'bg-background' : ''}">

  <!-- Tabs -->
  <div class="px-5 border-b border-border/50">
    <div class="flex gap-4">
      {#each tabs as tab (tab.id)}
        <button
          onclick={() => activeTab = tab.id}
          class="py-2 text-xs font-medium transition-colors relative {activeTab === tab.id ? 'text-foreground' : 'text-muted-foreground hover:text-foreground'}"
        >
          {tab.label}
          {#if activeTab === tab.id}
            <div class="absolute bottom-0 left-0 right-0 h-0.5 bg-primary"></div>
          {/if}
        </button>
      {/each}
    </div>
  </div>

  <!-- Content -->
  <div class="flex-1 overflow-y-auto p-5">
    
    <!-- ============================================ -->
    <!-- General Tab -->
    <!-- ============================================ -->
    {#if activeTab === "general"}
      <div class="space-y-4" in:fade={{ duration: 100 }}>
        <!-- Terminal Section -->
        <div class="space-y-3">
          <div class="flex items-center gap-2">
            <Terminal class="size-3.5 text-muted-foreground" />
            <span class="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">Terminal</span>
          </div>
          
          <!-- Autocomplete Toggle -->
          <div class="p-3 rounded-lg border border-border hover:border-border/80 transition-colors">
            <div class="flex items-start justify-between gap-3">
              <div class="flex-1">
                <div class="flex items-center gap-2">
                  <Sparkles class="size-3.5 text-blue-400" />
                  <span class="text-xs font-medium text-foreground">Command Autocomplete</span>
                </div>
                <p class="text-[10px] text-muted-foreground mt-1.5 leading-relaxed">
                  Show Fig-style autocomplete suggestions as you type commands. Supports common Unix/Linux commands, Windows commands, git, docker, npm, and more. Type <span class="text-blue-400 font-medium">@hana</span> to ask the AI assistant.
                </p>
              </div>
              <button
                onclick={toggleAutocomplete}
                aria-label={autocompleteEnabled ? "Disable autocomplete" : "Enable autocomplete"}
                class="relative w-9 h-5 rounded-full transition-colors shrink-0 {autocompleteEnabled ? 'bg-primary/80' : 'bg-muted-foreground/30'}"
              >
                <div 
                  class="absolute top-0.5 size-4 rounded-full shadow-sm transition-transform {autocompleteEnabled ? 'bg-white translate-x-4' : 'bg-foreground/80 translate-x-0.5'}"
                ></div>
              </button>
            </div>
          </div>
        </div>

        <!-- More settings placeholder -->
        <div class="pt-4 border-t border-border/50">
          <div class="flex flex-col items-center justify-center py-6 text-center">
            <SettingsIcon class="size-6 text-muted-foreground/20 mb-2" />
            <p class="text-[10px] text-muted-foreground">More settings coming soon</p>
          </div>
        </div>
      </div>

    <!-- ============================================ -->
    <!-- Models Tab -->
    <!-- ============================================ -->
    {:else if activeTab === "models"}
      <div class="space-y-4" in:fade={{ duration: 100 }}>
        <!-- Info about Hana models -->
        <div class="p-3 rounded-lg bg-primary/5 border border-primary/20">
          <p class="text-xs text-foreground font-medium mb-1">Built-in Models</p>
          <p class="text-[10px] text-muted-foreground leading-relaxed">
            Hana AI includes <span class="text-foreground">conductor</span> and <span class="text-foreground">conductor-max</span> models. 
            Add your own API keys below to use additional models from different providers using any OpenAI-compatible API.
          </p>
        </div>

        <!-- Custom Models List -->
        <div class="space-y-2">
          <div class="flex items-center justify-between">
            <span class="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">Your Models</span>
            {#if models.length > 0}
              <span class="text-[10px] text-muted-foreground">{models.length} added</span>
            {/if}
          </div>
          
          {#if models.length === 0 && !isAddingModel}
            <div class="py-6 text-center border border-dashed border-border rounded-lg">
              <Globe class="size-6 text-muted-foreground/30 mx-auto mb-2" />
              <p class="text-xs text-muted-foreground">No custom models added</p>
              <p class="text-[10px] text-muted-foreground/70 mt-1">Add your own API keys to use external models</p>
            </div>
          {/if}

          <!-- Existing models -->
          {#each models as model (model.id)}
            {#if editingModelId === model.id}
              <!-- Edit form -->
              <div 
                class="p-3 border border-blue-500/30 rounded-lg bg-blue-500/5 space-y-3"
                transition:slide={{ duration: 150 }}
              >
                <div class="flex items-center justify-between">
                  <span class="text-xs font-medium text-foreground">Edit Model</span>
                  <button
                    onclick={cancelEdit}
                    class="text-[10px] text-muted-foreground hover:text-foreground transition-colors"
                  >
                    Cancel
                  </button>
                </div>

                <div class="space-y-2.5">
                  <div class="space-y-1">
                    <span class="text-[10px] text-muted-foreground">Display Name</span>
                    <Input
                      type="text"
                      bind:value={editModelName}
                      placeholder="e.g., GPT-5, Claude 4.5 Sonnet"
                      class="text-xs h-8"
                    />
                  </div>

                  <div class="space-y-1">
                    <span class="text-[10px] text-muted-foreground">API Endpoint</span>
                    <Input
                      type="text"
                      bind:value={editModelEndpoint}
                      placeholder="https://api.openai.com/v1"
                      class="text-xs h-8"
                    />
                  </div>

                  <div class="space-y-1">
                    <span class="text-[10px] text-muted-foreground">API Key</span>
                    <Input
                      type="password"
                      bind:value={editModelApiKey}
                      placeholder="sk-..."
                      class="text-xs h-8"
                    />
                  </div>

                  <div class="space-y-1">
                    <span class="text-[10px] text-muted-foreground">Model ID</span>
                    <Input
                      type="text"
                      bind:value={editModelId}
                      placeholder="gpt-5.2, claude-4.5-opus"
                      class="text-xs h-8"
                    />
                  </div>
                </div>

                {#if editFormError}
                  <p class="text-[10px] text-red-400" transition:fade={{ duration: 100 }}>{editFormError}</p>
                {/if}

                <Button
                  variant="primary"
                  onclick={saveEditModel}
                  class="w-full h-8 text-xs"
                >
                  <Check class="size-3" />
                  Save Changes
                </Button>
              </div>
            {:else}
              <!-- Display model -->
              <div 
                class="p-2.5 border border-border rounded-lg group hover:border-border/80 transition-colors"
                transition:slide={{ duration: 150 }}
              >
                <div class="flex items-start justify-between gap-2">
                  <div class="flex-1 min-w-0">
                    <div class="flex items-center gap-2">
                      <Globe class="size-3.5 text-blue-400 shrink-0" />
                      <span class="text-xs font-medium text-foreground truncate">{model.name}</span>
                    </div>
                    <p class="text-[10px] text-muted-foreground mt-1 truncate ml-5.5">{model.model}</p>
                  </div>
                  <div class="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity">
                    <button
                      onclick={() => startEditModel(model.id)}
                      class="size-6 rounded flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-secondary/50 transition-colors"
                      title="Edit model"
                    >
                      <Pencil class="size-3" />
                    </button>
                    <button
                      onclick={() => deleteModel(model.id)}
                      class="size-6 rounded flex items-center justify-center text-muted-foreground hover:text-red-400 hover:bg-red-500/10 transition-colors"
                      title="Delete model"
                    >
                      <Trash2 class="size-3.5" />
                    </button>
                  </div>
                </div>
              </div>
            {/if}
          {/each}

          <!-- Add model form -->
          {#if isAddingModel}
            <div 
              class="p-3 border border-primary/30 rounded-lg bg-primary/5 space-y-3"
              transition:slide={{ duration: 150 }}
            >
              <div class="flex items-center justify-between">
                <span class="text-xs font-medium text-foreground">Add Model</span>
                <button
                  onclick={cancelAdd}
                  class="text-[10px] text-muted-foreground hover:text-foreground transition-colors"
                >
                  Cancel
                </button>
              </div>

              <div class="space-y-2.5">
                <div class="space-y-1">
                  <span class="text-[10px] text-muted-foreground">Display Name</span>
                  <Input
                    type="text"
                    bind:value={newModelName}
                    placeholder="e.g., GPT-5.2, Claude 4.5 Sonnet"
                    class="text-xs h-8"
                  />
                </div>

                <div class="space-y-1">
                  <span class="text-[10px] text-muted-foreground">API Endpoint</span>
                  <Input
                    type="text"
                    bind:value={newModelEndpoint}
                    placeholder="https://api.openai.com/v1"
                    class="text-xs h-8"
                  />
                  <p class="text-[10px] text-muted-foreground/60">Base URL for the OpenAI-compatible API</p>
                </div>

                <div class="space-y-1">
                  <span class="text-[10px] text-muted-foreground">API Key</span>
                  <Input
                    type="password"
                    bind:value={newModelApiKey}
                    placeholder="sk-..."
                    class="text-xs h-8"
                  />
                </div>

                <div class="space-y-1">
                  <span class="text-[10px] text-muted-foreground">Model ID</span>
                  <Input
                    type="text"
                    bind:value={newModelId}
                    placeholder="gpt-4-turbo, claude-3-opus-20240229"
                    class="text-xs h-8"
                  />
                  <p class="text-[10px] text-muted-foreground/60">Exact model identifier from your provider</p>
                </div>
              </div>

              {#if formError}
                <p class="text-[10px] text-red-400" transition:fade={{ duration: 100 }}>{formError}</p>
              {/if}

              <Button
                variant="primary"
                onclick={addModel}
                class="w-full h-8 text-xs"
              >
                <Plus class="size-3" />
                Add Model
              </Button>
            </div>
          {:else}
            <!-- Add button -->
            <button
              onclick={() => isAddingModel = true}
              class="w-full p-2.5 border border-dashed border-border rounded-lg text-xs text-muted-foreground hover:text-foreground hover:border-border/80 hover:bg-secondary/30 transition-all flex items-center justify-center gap-2"
            >
              <Plus class="size-3.5" />
              Add Custom Model
            </button>
          {/if}
        </div>
      </div>
    {/if}
  </div>
</div>