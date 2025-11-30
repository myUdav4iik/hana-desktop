# Hana Vault Sync - Client Integration Guide

## Overview

This guide is for developers implementing vault sync in the Hana Desktop application. The backend API is ready and handles:

- Binary vault storage with PostgreSQL
- Hash-based conflict detection (SHA-256)
- Optimistic locking for concurrent updates
- OAuth 2.0 authentication with PKCE

## Architecture Overview

```
┌─────────────────┐
│  Hana Desktop   │
│                 │
│  1. Local Store │ ──┐
│  2. Sync Engine │   │
│  3. UI Layer    │   │
└─────────────────┘   │
                      │ HTTPS + OAuth 2.0
                      ▼
┌─────────────────────────────────┐
│  Hana Cloud (hanassh.com)       │
│                                 │
│  API: /api/v1/vaults/*          │
│  Storage: PostgreSQL (BYTEA)    │
│  Conflict Detection: SHA-256    │
└─────────────────────────────────┘
```

## Prerequisites

Before implementing vault sync, ensure your desktop app has:

1. **OAuth 2.0 Integration**: The authentication flow with PKCE is already implemented (see `OAUTH_DESKTOP_INTEGRATION.md`)
2. **Encryption System**: Vault data must be encrypted client-side before upload
3. **Local Storage**: SQLite or similar for storing vaults locally
4. **SHA-256 Hashing**: For conflict detection

## Data Structures

### Server-Side Vault Object

```typescript
interface Vault {
  id: string;                    // UUID
  user_id: string;               // User identifier
  name: string;                  // Vault name
  hash: string;                  // SHA-256 hash (hex string, 64 chars)
  size_bytes: number;            // Size in bytes
  metadata: {
    secrets_count?: number;      // Number of SSH keys/secrets
    [key: string]: any;          // Custom metadata
  };
  created_at: string;            // ISO 8601 timestamp
  updated_at: string;            // ISO 8601 timestamp
  last_synced_at: string;        // ISO 8601 timestamp
}
```

### Client-Side Local Vault

```typescript
interface LocalVault {
  id: string;
  name: string;
  encryptedData: ArrayBuffer;    // Encrypted vault binary data
  lastSyncHash: string;          // Hash from last successful sync
  metadata: {
    secrets_count: number;
    lastModified: number;        // Unix timestamp
  };
  isDirty: boolean;              // Has unsaved local changes
}
```

## Step-by-Step Implementation

### Step 1: Authentication

First, ensure you have a valid OAuth access token. See `OAUTH_DESKTOP_INTEGRATION.md` for the complete OAuth flow.

```typescript
// Assuming you already have this from OAuth flow
const accessToken = await getAccessToken();

// All API requests need this header
const headers = {
  'Authorization': `Bearer ${accessToken}`,
};
```

### Step 2: Initial Sync (Download All Vaults)

When the user first logs in or manually triggers a sync:

```typescript
async function performInitialSync(accessToken: string): Promise<void> {
  // 1. Fetch vault list (metadata only, no binary data)
  const response = await fetch('https://hanassh.com/api/v1/vaults', {
    headers: { 'Authorization': `Bearer ${accessToken}` }
  });

  if (!response.ok) {
    throw new Error(`Failed to fetch vaults: ${response.statusText}`);
  }

  const { vaults } = await response.json();

  // 2. For each vault, download the full data
  for (const vault of vaults) {
    await downloadVault(vault.id, accessToken);
  }
}

async function downloadVault(vaultId: string, accessToken: string): Promise<void> {
  // Fetch binary data
  const response = await fetch(`https://hanassh.com/api/v1/vaults/${vaultId}`, {
    headers: {
      'Authorization': `Bearer ${accessToken}`,
      'Accept': 'application/octet-stream'  // Get binary response
    }
  });

  if (!response.ok) {
    throw new Error(`Failed to download vault ${vaultId}`);
  }

  // Extract metadata from headers
  const vaultName = response.headers.get('X-Vault-Name') || 'Unnamed Vault';
  const vaultHash = response.headers.get('X-Vault-Hash') || '';
  const vaultSize = parseInt(response.headers.get('X-Vault-Size') || '0');

  // Get binary data
  const encryptedData = await response.arrayBuffer();

  // Verify hash
  const computedHash = await computeSHA256(encryptedData);
  if (computedHash !== vaultHash) {
    throw new Error('Hash mismatch: data corruption detected');
  }

  // Save to local database
  await saveLocalVault({
    id: vaultId,
    name: vaultName,
    encryptedData,
    lastSyncHash: vaultHash,
    metadata: { secrets_count: 0, lastModified: Date.now() },
    isDirty: false
  });
}
```

### Step 3: Create New Vault

When user creates a new vault:

```typescript
async function createVault(
  name: string,
  encryptedData: ArrayBuffer,
  metadata: { secrets_count: number },
  accessToken: string
): Promise<Vault> {
  // 1. Compute hash of encrypted data
  const hash = await computeSHA256(encryptedData);

  // 2. Generate UUID (or let server generate)
  const vaultId = crypto.randomUUID();

  // 3. Upload to server
  const response = await fetch('https://hanassh.com/api/v1/vaults', {
    method: 'POST',
    headers: {
      'Authorization': `Bearer ${accessToken}`,
      'Content-Type': 'application/json'
    },
    body: JSON.stringify({
      id: vaultId,
      name,
      data: arrayBufferToBase64(encryptedData),
      hash,
      metadata
    })
  });

  if (!response.ok) {
    const error = await response.json();
    throw new Error(error.message || 'Failed to create vault');
  }

  const vault = await response.json();

  // 4. Save locally with sync hash
  await saveLocalVault({
    id: vault.id,
    name: vault.name,
    encryptedData,
    lastSyncHash: vault.hash,
    metadata,
    isDirty: false
  });

  return vault;
}
```

### Step 4: Update Vault (with Conflict Detection)

When user modifies a vault locally and syncs:

```typescript
async function syncVault(
  localVault: LocalVault,
  accessToken: string
): Promise<'success' | 'conflict'> {
  // 1. Compute new hash
  const newHash = await computeSHA256(localVault.encryptedData);

  // 2. Attempt update with optimistic locking
  const response = await fetch(`https://hanassh.com/api/v1/vaults/${localVault.id}`, {
    method: 'PUT',
    headers: {
      'Authorization': `Bearer ${accessToken}`,
      'Content-Type': 'application/json'
    },
    body: JSON.stringify({
      name: localVault.name,
      data: arrayBufferToBase64(localVault.encryptedData),
      hash: newHash,
      current_hash: localVault.lastSyncHash,  // Critical: hash from last sync
      metadata: localVault.metadata
    })
  });

  if (response.status === 409) {
    // Conflict detected!
    return 'conflict';
  }

  if (!response.ok) {
    throw new Error('Failed to sync vault');
  }

  const updatedVault = await response.json();

  // 3. Update local vault with new sync hash
  await updateLocalVault(localVault.id, {
    lastSyncHash: updatedVault.hash,
    isDirty: false
  });

  return 'success';
}
```

### Step 5: Conflict Resolution

When a conflict is detected (409 response):

```typescript
async function resolveConflict(
  localVault: LocalVault,
  accessToken: string
): Promise<void> {
  // 1. Download latest version from server
  const response = await fetch(`https://hanassh.com/api/v1/vaults/${localVault.id}`, {
    headers: {
      'Authorization': `Bearer ${accessToken}`,
      'Accept': 'application/octet-stream'
    }
  });

  const serverEncryptedData = await response.arrayBuffer();
  const serverHash = response.headers.get('X-Vault-Hash') || '';

  // 2. Decrypt both versions
  const localDecrypted = await decryptVault(localVault.encryptedData);
  const serverDecrypted = await decryptVault(serverEncryptedData);

  // 3. Merge logic (YOUR IMPLEMENTATION)
  // This is application-specific. Example strategies:
  // - Three-way merge using common ancestor
  // - Union of all secrets (no duplicates)
  // - Show user a conflict resolution UI
  const merged = await mergeVaults(localDecrypted, serverDecrypted);

  // 4. Re-encrypt merged data
  const mergedEncrypted = await encryptVault(merged);

  // 5. Compute new hash
  const newHash = await computeSHA256(mergedEncrypted);

  // 6. Retry sync with server's current hash
  const retryResponse = await fetch(`https://hanassh.com/api/v1/vaults/${localVault.id}`, {
    method: 'PUT',
    headers: {
      'Authorization': `Bearer ${accessToken}`,
      'Content-Type': 'application/json'
    },
    body: JSON.stringify({
      name: localVault.name,
      data: arrayBufferToBase64(mergedEncrypted),
      hash: newHash,
      current_hash: serverHash,  // Use server's hash now
      metadata: {
        secrets_count: merged.secrets.length
      }
    })
  });

  if (!retryResponse.ok) {
    // Still conflicted? Very rare, but possible if another client synced
    // You may want to retry or show error to user
    throw new Error('Conflict resolution failed');
  }

  // 7. Update local vault
  const updated = await retryResponse.json();
  await updateLocalVault(localVault.id, {
    encryptedData: mergedEncrypted,
    lastSyncHash: updated.hash,
    isDirty: false,
    metadata: updated.metadata
  });
}
```

### Step 6: Merge Strategy Example

Here's a simple union-based merge strategy:

```typescript
interface DecryptedVault {
  version: number;
  secrets: Array<{
    id: string;
    name: string;
    host: string;
    privateKey: string;
    publicKey: string;
    lastModified: number;
  }>;
}

async function mergeVaults(
  local: DecryptedVault,
  server: DecryptedVault
): Promise<DecryptedVault> {
  // Create a map for efficient lookup
  const secretsMap = new Map<string, typeof local.secrets[0]>();

  // Add all server secrets
  for (const secret of server.secrets) {
    secretsMap.set(secret.id, secret);
  }

  // Merge local secrets (keep newer version on conflict)
  for (const localSecret of local.secrets) {
    const serverSecret = secretsMap.get(localSecret.id);

    if (!serverSecret) {
      // Local-only secret, add it
      secretsMap.set(localSecret.id, localSecret);
    } else {
      // Both have it, keep newer version
      if (localSecret.lastModified > serverSecret.lastModified) {
        secretsMap.set(localSecret.id, localSecret);
      }
      // Else keep server version (already in map)
    }
  }

  // Convert back to array
  const mergedSecrets = Array.from(secretsMap.values());

  return {
    version: Math.max(local.version, server.version) + 1,
    secrets: mergedSecrets
  };
}
```

### Step 7: Delete Vault

```typescript
async function deleteVault(vaultId: string, accessToken: string): Promise<void> {
  const response = await fetch(`https://hanassh.com/api/v1/vaults/${vaultId}`, {
    method: 'DELETE',
    headers: {
      'Authorization': `Bearer ${accessToken}`,
    }
  });

  if (!response.ok) {
    throw new Error('Failed to delete vault');
  }

  // Delete from local storage
  await deleteLocalVault(vaultId);
}
```

## Utility Functions

### SHA-256 Hash Computation

```typescript
async function computeSHA256(data: ArrayBuffer): Promise<string> {
  const hashBuffer = await crypto.subtle.digest('SHA-256', data);
  const hashArray = Array.from(new Uint8Array(hashBuffer));
  return hashArray.map(b => b.toString(16).padStart(2, '0')).join('');
}
```

### Base64 Encoding/Decoding

```typescript
function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = '';
  for (let i = 0; i < bytes.byteLength; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary);
}

function base64ToArrayBuffer(base64: string): ArrayBuffer {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes.buffer;
}
```

## Sync State Machine

Implement a state machine to manage sync operations:

```typescript
type SyncState =
  | { type: 'idle' }
  | { type: 'syncing', progress: number }
  | { type: 'conflict', vaultId: string }
  | { type: 'error', message: string };

class SyncEngine {
  private state: SyncState = { type: 'idle' };
  private accessToken: string;

  async sync(): Promise<void> {
    this.setState({ type: 'syncing', progress: 0 });

    try {
      // 1. Get list of local vaults that need sync
      const dirtyVaults = await getLocalVaultsWhere({ isDirty: true });

      // 2. Sync each dirty vault
      for (let i = 0; i < dirtyVaults.length; i++) {
        const vault = dirtyVaults[i];

        const result = await syncVault(vault, this.accessToken);

        if (result === 'conflict') {
          // Pause and let user resolve
          this.setState({ type: 'conflict', vaultId: vault.id });
          return;
        }

        this.setState({
          type: 'syncing',
          progress: (i + 1) / dirtyVaults.length
        });
      }

      // 3. Check for new vaults on server
      await this.fetchNewVaults();

      this.setState({ type: 'idle' });

    } catch (error) {
      this.setState({
        type: 'error',
        message: error instanceof Error ? error.message : 'Unknown error'
      });
    }
  }

  private async fetchNewVaults(): Promise<void> {
    const response = await fetch('https://hanassh.com/api/v1/vaults', {
      headers: { 'Authorization': `Bearer ${this.accessToken}` }
    });

    const { vaults } = await response.json();
    const localVaultIds = await getLocalVaultIds();

    // Download any vaults that don't exist locally
    for (const vault of vaults) {
      if (!localVaultIds.includes(vault.id)) {
        await downloadVault(vault.id, this.accessToken);
      }
    }
  }

  private setState(state: SyncState): void {
    this.state = state;
    // Emit event or update UI
    this.onStateChange?.(state);
  }

  onStateChange?: (state: SyncState) => void;
}
```

## Error Handling

```typescript
async function syncWithErrorHandling(vault: LocalVault, accessToken: string) {
  try {
    const result = await syncVault(vault, accessToken);

    if (result === 'conflict') {
      // Ask user how to resolve
      const userChoice = await showConflictDialog(vault);

      if (userChoice === 'auto-merge') {
        await resolveConflict(vault, accessToken);
      } else if (userChoice === 'keep-local') {
        // Force push (use server's hash but our data - dangerous!)
        // Not recommended for production
      } else if (userChoice === 'keep-server') {
        await downloadVault(vault.id, accessToken);
      }
    }
  } catch (error) {
    if (error instanceof TypeError && error.message.includes('network')) {
      // Network error - queue for retry
      await queueForRetry(vault);
    } else if (error.message.includes('401') || error.message.includes('unauthorized')) {
      // Token expired - refresh and retry
      const newToken = await refreshAccessToken();
      return syncWithErrorHandling(vault, newToken);
    } else {
      // Unknown error
      console.error('Sync failed:', error);
      throw error;
    }
  }
}
```

## Background Sync

Implement periodic background sync:

```typescript
class BackgroundSync {
  private intervalId?: NodeJS.Timeout;
  private syncEngine: SyncEngine;

  start(intervalMs: number = 5 * 60 * 1000): void {
    this.intervalId = setInterval(async () => {
      try {
        await this.syncEngine.sync();
      } catch (error) {
        console.error('Background sync failed:', error);
      }
    }, intervalMs);
  }

  stop(): void {
    if (this.intervalId) {
      clearInterval(this.intervalId);
    }
  }
}
```

## Testing Strategy

### Unit Tests

```typescript
describe('Vault Sync', () => {
  test('should compute correct SHA-256 hash', async () => {
    const data = new TextEncoder().encode('test data');
    const hash = await computeSHA256(data);
    expect(hash).toHaveLength(64);
    expect(hash).toMatch(/^[0-9a-f]+$/);
  });

  test('should handle conflict by merging', async () => {
    const local = {
      version: 1,
      secrets: [{ id: '1', name: 'secret1', lastModified: 100 }]
    };
    const server = {
      version: 1,
      secrets: [{ id: '2', name: 'secret2', lastModified: 200 }]
    };

    const merged = await mergeVaults(local, server);
    expect(merged.secrets).toHaveLength(2);
  });
});
```

### Integration Tests

1. **Create → Sync → Download**: Create vault, sync to server, download on another device
2. **Modify → Conflict → Merge**: Modify same vault on two devices, trigger conflict, verify merge
3. **Delete → Sync**: Delete vault, verify it's removed from server
4. **Network Failure → Retry**: Simulate network failure, verify retry logic

### Manual Testing Checklist

- [ ] Create new vault and verify it appears in web dashboard
- [ ] Modify vault and sync, check updated timestamp
- [ ] Create conflict (modify on two devices), verify conflict detection
- [ ] Resolve conflict, verify merge result
- [ ] Delete vault, verify it's removed everywhere
- [ ] Test with large vaults (>10MB)
- [ ] Test with no internet connection (offline mode)
- [ ] Test token expiration and refresh

## Performance Considerations

1. **Incremental Sync**: Only sync vaults marked as dirty
2. **Lazy Loading**: Download vault data only when needed (list is cheap)
3. **Compression**: Consider compressing encrypted data before upload
4. **Batching**: For many vaults, batch operations
5. **Caching**: Cache vault list with TTL to reduce API calls

## Security Checklist

- [ ] Vault data is encrypted client-side before upload
- [ ] Encryption keys never leave the client
- [ ] Use HTTPS for all API requests
- [ ] Access tokens stored securely (OS keychain)
- [ ] Implement token refresh before expiration
- [ ] Clear sensitive data from memory after use
- [ ] Validate server responses (hash verification)

## Next Steps

1. **Implement Local Storage**: SQLite database for storing vaults
2. **Build Sync Engine**: Core sync logic with state machine
3. **Add UI Components**: Sync status indicator, conflict resolution dialog
4. **Test Thoroughly**: Unit, integration, and manual testing
5. **Monitor & Log**: Add telemetry for sync operations

## API Reference

See [VAULT_SYNC.md](VAULT_SYNC.md) for complete API documentation including:
- All endpoints with request/response examples
- Error codes and handling
- Authentication details
- curl examples for manual testing

## Questions?

For backend issues or API questions, check:
- `VAULT_SYNC.md` - Complete API documentation
- `OAUTH_DESKTOP_INTEGRATION.md` - OAuth flow details
- `CLAUDE.md` - Project architecture overview

Good luck with the integration! 🚀