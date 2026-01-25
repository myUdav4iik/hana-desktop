<script lang="ts">
  import { Plus, Trash2, Globe, Pencil, Check } from "@lucide/svelte";
  import { fade, slide } from "svelte/transition";
  import Button from "../../ui/Button.svelte";
  import Input from "../../ui/Input.svelte";
  import { customModelsState } from "../../../states/models.svelte";

  // Form state
  let isAddingModel = $state(false);
  let newModelName = $state("");
  let newModelEndpoint = $state("");
  let newModelApiKey = $state("");
  let newModelId = $state("");
  let formError = $state<string | null>(null);

  // Edit state
  let editingModelId = $state<string | null>(null);
  let editModelName = $state("");
  let editModelEndpoint = $state("");
  let editModelApiKey = $state("");
  let editModelId = $state("");
  let editFormError = $state<string | null>(null);

  let models = $derived(customModelsState.models);

  function resetForm() {
    newModelName = "";
    newModelEndpoint = "";
    newModelApiKey = "";
    newModelId = "";
    formError = null;
  }

  function validateForm(name: string, endpoint: string, apiKey: string, modelId: string): string | null {
    if (!name.trim()) return "Name is required";
    if (!endpoint.trim()) return "Endpoint is required";
    if (!apiKey.trim()) return "API key is required";
    if (!modelId.trim()) return "Model ID is required";
    return null;
  }

  function addModel() {
    const error = validateForm(newModelName, newModelEndpoint, newModelApiKey, newModelId);
    if (error) {
      formError = error;
      return;
    }

    customModelsState.addModel({
      name: newModelName.trim(),
      endpoint: newModelEndpoint.trim(),
      apiKey: newModelApiKey.trim(),
      model: newModelId.trim(),
    });

    resetForm();
    isAddingModel = false;
  }

  function startEdit(id: string) {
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

  function saveEdit() {
    if (!editingModelId) return;
    
    const error = validateForm(editModelName, editModelEndpoint, editModelApiKey, editModelId);
    if (error) {
      editFormError = error;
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

<div class="space-y-3">
  <div class="flex items-center gap-2">
    <Globe class="size-3.5 text-muted-foreground" />
    <span class="text-[10px] uppercase tracking-wider text-muted-foreground font-medium">Assistant Models</span>
  </div>

  <!-- Built-in models info -->
  <div class="p-3 rounded-lg bg-primary/5 border border-primary/20">
    <p class="text-xs text-foreground font-medium mb-1">Built-in Models</p>
    <p class="text-[10px] text-muted-foreground leading-relaxed">
      Hana AI includes <span class="text-foreground">conductor</span> and <span class="text-foreground">conductor-max</span> models. 
      Add your own API keys below to use additional models from different providers using any OpenAI-compatible API.
    </p>
  </div>

  <!-- Models list -->
  <div class="space-y-2">
    <div class="flex items-center justify-between">
      <span class="text-[10px] text-muted-foreground font-medium">Your Models</span>
      {#if models.length > 0}
        <span class="text-[10px] text-muted-foreground">{models.length} added</span>
      {/if}
    </div>
    
    <!-- Empty state -->
    {#if models.length === 0 && !isAddingModel}
      <div class="py-6 text-center border border-dashed border-border rounded-lg">
        <Globe class="size-6 text-muted-foreground/30 mx-auto mb-2" />
        <p class="text-xs text-muted-foreground">No custom models added</p>
        <p class="text-[10px] text-muted-foreground/70 mt-1">Add your own API keys to use external models</p>
      </div>
    {/if}

    <!-- Model cards -->
    {#each models as model (model.id)}
      {#if editingModelId === model.id}
        <!-- Edit form -->
        <div class="p-3 border border-blue-500/30 rounded-lg bg-blue-500/5 space-y-3" transition:slide={{ duration: 150 }}>
          <div class="flex items-center justify-between">
            <span class="text-xs font-medium text-foreground">Edit Model</span>
            <button onclick={cancelEdit} class="text-[10px] text-muted-foreground hover:text-foreground transition-colors">Cancel</button>
          </div>

          <div class="space-y-2.5">
            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">Display Name</span>
              <Input type="text" bind:value={editModelName} placeholder="e.g., GPT-5, Claude 4.5 Sonnet" class="text-xs h-8" />
            </div>
            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">API Endpoint</span>
              <Input type="text" bind:value={editModelEndpoint} placeholder="https://api.openai.com/v1" class="text-xs h-8" />
            </div>
            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">API Key</span>
              <Input type="password" bind:value={editModelApiKey} placeholder="sk-..." class="text-xs h-8" />
            </div>
            <div class="space-y-1">
              <span class="text-[10px] text-muted-foreground">Model ID</span>
              <Input type="text" bind:value={editModelId} placeholder="gpt-5.2, claude-4.5-opus" class="text-xs h-8" />
            </div>
          </div>

          {#if editFormError}
            <p class="text-[10px] text-red-400" transition:fade={{ duration: 100 }}>{editFormError}</p>
          {/if}

          <Button variant="primary" onclick={saveEdit} class="w-full h-8 text-xs">
            <Check class="size-3" />
            Save Changes
          </Button>
        </div>
      {:else}
        <!-- Model card -->
        <div class="p-2.5 border border-border rounded-lg group hover:border-border/80 transition-colors" transition:slide={{ duration: 150 }}>
          <div class="flex items-start justify-between gap-2">
            <div class="flex-1 min-w-0">
              <div class="flex items-center gap-2">
                <Globe class="size-3.5 text-blue-400 shrink-0" />
                <span class="text-xs font-medium text-foreground truncate">{model.name}</span>
              </div>
              <p class="text-[10px] text-muted-foreground mt-1 truncate ml-5.5">{model.model}</p>
            </div>
            <div class="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity">
              <button onclick={() => startEdit(model.id)} class="size-6 rounded flex items-center justify-center text-muted-foreground hover:text-foreground hover:bg-secondary/50 transition-colors" title="Edit model">
                <Pencil class="size-3" />
              </button>
              <button onclick={() => customModelsState.removeModel(model.id)} class="size-6 rounded flex items-center justify-center text-muted-foreground hover:text-red-400 hover:bg-red-500/10 transition-colors" title="Delete model">
                <Trash2 class="size-3.5" />
              </button>
            </div>
          </div>
        </div>
      {/if}
    {/each}

    <!-- Add form -->
    {#if isAddingModel}
      <div class="p-3 border border-primary/30 rounded-lg bg-primary/5 space-y-3" transition:slide={{ duration: 150 }}>
        <div class="flex items-center justify-between">
          <span class="text-xs font-medium text-foreground">Add Model</span>
          <button onclick={() => { resetForm(); isAddingModel = false; }} class="text-[10px] text-muted-foreground hover:text-foreground transition-colors">Cancel</button>
        </div>

        <div class="space-y-2.5">
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground">Display Name</span>
            <Input type="text" bind:value={newModelName} placeholder="e.g., GPT-5.2, Claude 4.5 Sonnet" class="text-xs h-8" />
          </div>
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground">API Endpoint</span>
            <Input type="text" bind:value={newModelEndpoint} placeholder="https://api.openai.com/v1" class="text-xs h-8" />
            <p class="text-[10px] text-muted-foreground/60">Base URL for the OpenAI-compatible API</p>
          </div>
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground">API Key</span>
            <Input type="password" bind:value={newModelApiKey} placeholder="sk-..." class="text-xs h-8" />
          </div>
          <div class="space-y-1">
            <span class="text-[10px] text-muted-foreground">Model ID</span>
            <Input type="text" bind:value={newModelId} placeholder="gpt-4-turbo, claude-3-opus-20240229" class="text-xs h-8" />
            <p class="text-[10px] text-muted-foreground/60">Exact model identifier from your provider</p>
          </div>
        </div>

        {#if formError}
          <p class="text-[10px] text-red-400" transition:fade={{ duration: 100 }}>{formError}</p>
        {/if}

        <Button variant="primary" onclick={addModel} class="w-full h-8 text-xs">
          <Plus class="size-3" />
          Add Model
        </Button>
      </div>
    {:else}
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
