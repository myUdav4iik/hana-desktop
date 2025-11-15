# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Hana is a modern cross-platform SSH client with OAuth authentication and workspace management, built as a Tauri desktop application. The architecture consists of a Rust backend (Tauri) for system operations and SSH functionality, with a SvelteKit + Svelte 5 frontend for the UI.

## Development Commands

### Running the Application

```bash
# Run full Tauri app with hot reload
pnpm tauri dev

# Frontend only (Vite dev server on :1420)
pnpm dev
```

### Building

```bash
# Production build (default: https://hanassh.com)
pnpm tauri build

# Development build (localhost OAuth server)
HANA_BASE_URI=http://localhost:3000 pnpm tauri build

# Check TypeScript/Svelte types
pnpm check

# Watch mode for type checking
pnpm check:watch
```

### Build Output Locations

- macOS: `src-tauri/target/release/bundle/macos/Hana.app`
- Windows: `src-tauri/target/release/bundle/msi/Hana.msi`
- Linux: `src-tauri/target/release/bundle/appimage/Hana.AppImage`

## Architecture

### Tauri IPC Communication Pattern

The app uses Tauri's command/event system for frontend-backend communication:

**Commands** (Frontend → Rust): RPC-style async function calls
```typescript
// Frontend
import { invoke } from '@tauri-apps/api/core';
const result = await invoke<string>('create_ssh_connection', { config });
```

```rust
// Backend (registered in lib.rs)
#[tauri::command]
pub async fn create_ssh_connection(
    config: SSHConnectionConfig,
    ssh_manager: State<'_, SSHManagerState>,
) -> Result<String, String> { ... }
```

**Events** (Rust → Frontend): One-way push notifications
```rust
// Backend emits
app.emit("ssh-event", payload)?;
```

```typescript
// Frontend listens
import { listen } from '@tauri-apps/api/event';
await listen('ssh-event', (event) => { ... });
```

### Global State Management

**Rust State** (managed via Tauri's `.manage()` in [lib.rs](src-tauri/src/lib.rs)):
- `SSHManagerState`: Arc<Mutex<SSHManager>> - manages all SSH connections and terminal sessions
- `AuthState`: OAuth client and in-memory state for PKCE flow
- `WorkspaceManagerState`: Arc<Mutex<WorkspaceManager>> - manages workspace configurations

All Tauri commands access state via `State<'_>` parameters.

**Frontend State**: Svelte 5 runes in `src/states/` for reactive UI state:
- [tabs.svelte.ts](src/states/tabs.svelte.ts): Tab state with animation controls
- [workspace.svelte.ts](src/states/workspace.svelte.ts): Workspace management with functions like `switchWorkspace()`, `addWorkspace()`

**Frontend SSH Service**: [ssh-service.ts](src/lib/ssh-service.ts) provides high-level SSH operations API:
- Connection management: `createSSHConnection()`, `connectSSH()`, `disconnectSSH()`
- Terminal sessions: `createTerminalSession()`, `sendTerminalInput()`, `resizeTerminal()`
- Helper: `quickConnectSSH()` - complete connection flow with password auth
- Event listener: `listenToSSHEvents()` - subscribe to real-time SSH events

### OAuth 2.0 with PKCE

The app implements authorization code flow with PKCE (no client secrets):

1. User clicks login → [start_oauth_login()](src-tauri/src/commands/auth_commands.rs) generates PKCE code + state
2. Browser opens OAuth URL → user authorizes
3. Browser redirects to `hanassh://callback?code=...&state=...`
4. Deep link handler in [lib.rs](src-tauri/src/lib.rs) captures callback and emits `oauth-callback` event
5. Frontend calls [handle_oauth_callback()](src-tauri/src/commands/auth_commands.rs) to exchange code for tokens
6. Tokens stored in platform keychain (macOS Keychain, Windows Credential Manager, Linux Secret Service)

**Key modules**:
- [oauth/client.rs](src-tauri/src/oauth/client.rs): Token exchange, refresh, revocation
- [oauth/pkce.rs](src-tauri/src/oauth/pkce.rs): SHA-256 code challenge generation
- [oauth/storage.rs](src-tauri/src/oauth/storage.rs): Secure keychain storage
- [oauth/config.rs](src-tauri/src/oauth/config.rs): Environment-based endpoint configuration

**Configuration**: Set `HANA_BASE_URI` environment variable to change OAuth server (build-time or runtime).

Deep link schemes registered in [tauri.conf.json](src-tauri/tauri.conf.json):
- Production: `hanassh://callback` with client ID `hana-desktop`
- Development: `hanassh-dev://callback` with client ID `hana-desktop-dev`

### SSH Connection Architecture

**Three-tier structure**:

```
SSHManager (singleton in lib.rs)
  ├─ connections: HashMap<String, Arc<SSHConnection>>
  └─ connection_states: HashMap<String, SSHConnectionState>

SSHConnection (per server)
  ├─ config: SSHConnectionConfig (host, port, auth method)
  ├─ session: russh::client::Handle (SSH session)
  └─ terminal_sessions: HashMap<String, TerminalSession>

TerminalSession (per terminal tab)
  ├─ channel: russh Channel (for I/O)
  ├─ size: PTY dimensions
  └─ async I/O tasks (stdin/stdout forwarding via ssh-event)
```

**Connection lifecycle**:
1. `create_ssh_connection(config)` → creates connection with UUID
2. `connect_ssh(id)` → establishes SSH session (async)
3. `create_terminal_session(id)` → opens new terminal session with PTY
4. Terminal I/O flows via `ssh-event` events to frontend (xterm.js)
5. `send_terminal_input_to_session(data)` → forwards input to SSH
6. `close_terminal_session()` → gracefully closes terminal
7. `disconnect_ssh()` → closes SSH connection

**Authentication methods** ([ssh/types.rs](src-tauri/src/ssh/types.rs)):
- `AuthMethod::Password`: username + password
- `AuthMethod::PublicKey`: private key file path
- `AuthMethod::Agent`: SSH agent authentication

**Key libraries**:
- `russh`: Async SSH client implementation
- `portable-pty`: Cross-platform PTY handling
- `@xterm/xterm`: Terminal emulator in frontend

### Workspace Management

Workspaces allow users to organize SSH connections across different storage backends:

**Workspace Types** ([workspace_commands.rs](src-tauri/src/commands/workspace_commands.rs)):
- `Local`: SQLite database stored locally (~/.hana/default.db)
- `Cloud`: Remote storage via Hana API
- `SelfHosted`: User's own sync server

**Storage**: Workspace configurations persisted to `{app_data_dir}/workspaces.json`

**Frontend API** ([workspace.svelte.ts](src/states/workspace.svelte.ts)):
```typescript
await loadWorkspaces()              // Load from storage
await switchWorkspace(workspaceId)  // Switch active workspace
await addWorkspace(workspace)       // Add new workspace
await removeWorkspace(workspaceId)  // Remove workspace
```

**Workspace State**:
- `workspaceState.activeWorkspaceId`: Currently active workspace
- `workspaceState.workspaces`: Array of all configured workspaces

### Frontend Routing & Tab System

SvelteKit routes in `src/routes/`:
- `/` - Welcome screen
- `/onboarding` - OAuth login flow
- `/app` - Main application (post-auth)

**Tab System** ([types/tab.ts](src/types/tab.ts)):
- Each tab has `TabInternalState` tracking connection status, view mode, and SSH session IDs
- Tabs can be static (pinned) or dynamic (closable)
- Tab views: "host-list", "terminal", "sftp"
- Pressure-based zoom animations via GSAP and Pressure.js

## Important Implementation Details

### Adding New Tauri Commands

1. Define command in `src-tauri/src/commands/*.rs`:
```rust
#[tauri::command]
pub async fn my_command(param: String) -> Result<String, String> { ... }
```

2. Register in [lib.rs](src-tauri/src/lib.rs):
```rust
.invoke_handler(tauri::generate_handler![
    // ... existing commands
    commands::module::my_command
])
```

3. Add to state if needed:
```rust
.manage(Arc::new(Mutex::new(MyState::new())))
```

4. Call from frontend:
```typescript
import { invoke } from '@tauri-apps/api/core';
await invoke('my_command', { param: 'value' });
```

### Environment Configuration

OAuth server endpoints are configured via `HANA_BASE_URI`:

```bash
# At build time (compiled into binary)
HANA_BASE_URI=http://localhost:3000 pnpm tauri build

# At runtime (overrides build-time value)
HANA_BASE_URI=http://localhost:3000 ./src-tauri/target/release/hana
```

Config loading order ([oauth/config.rs](src-tauri/src/oauth/config.rs)):
1. Build-time env var (via `option_env!`)
2. Runtime env var (via `std::env::var`)
3. Default: `https://hanassh.com`

### Platform-Specific Window Styling

Window configuration differs by platform ([lib.rs](src-tauri/src/lib.rs)):
- macOS: Uses overlay title bar with traffic lights at (10, 24)
- Windows: Custom decorations disabled for custom chrome
- Minimum macOS version: 26.0 (specified in tauri.conf.json)

### SSH Connection String Parsing

Use [parseSSHConnectionString()](src/lib/ssh-service.ts) to parse user input:
```typescript
const parsed = parseSSHConnectionString("user@host:2222");
// Returns: { username: "user", hostname: "host", port: 2222 }
```

## Security Considerations

- OAuth tokens NEVER stored in plain text - always in platform keychain via `keyring` crate
- PKCE prevents authorization code interception attacks
- State parameter prevents CSRF in OAuth flow
- All SSH operations are async to prevent UI blocking
- Process isolation via Tauri's security model
- SSH password authentication uses secure in-memory handling

## Package Manager

This project uses **pnpm** with version pinned in package.json (`pnpm@10.22.0`). Always use `pnpm` commands, not npm or yarn.
