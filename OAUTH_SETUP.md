# OAuth Authentication Setup

This guide explains how to configure OAuth authentication in Hana Desktop.

## Quick Start

The OAuth authentication is now fully integrated into the desktop app. By default, it uses the production server at `https://hanassh.com`.

### Configuration

You can configure the OAuth server URL by setting the `HANA_BASE_URI` environment variable:

#### Development Mode

```bash
export HANA_BASE_URI=http://localhost:3000
pnpm tauri dev
```

Or create a `.env` file in the project root:

```env
HANA_BASE_URI=http://localhost:3000
```

#### Production Mode

The default configuration uses `https://hanassh.com`. No configuration needed.

## Features Implemented

### Backend (Rust)

1. **OAuth Configuration** ([src-tauri/src/oauth/config.rs](src-tauri/src/oauth/config.rs))
   - Configurable base URI
   - Automatic endpoint generation
   - Development and production presets

2. **PKCE Implementation** ([src-tauri/src/oauth/pkce.rs](src-tauri/src/oauth/pkce.rs))
   - Code verifier generation (32 bytes, base64url encoded)
   - SHA-256 code challenge generation
   - State generation for CSRF protection

3. **Secure Token Storage** ([src-tauri/src/oauth/storage.rs](src-tauri/src/oauth/storage.rs))
   - macOS: Keychain Services
   - Windows: Credential Manager
   - Linux: Secret Service API
   - Stores access tokens, refresh tokens, and user info securely

4. **OAuth Client** ([src-tauri/src/oauth/client.rs](src-tauri/src/oauth/client.rs))
   - Authorization URL generation
   - Token exchange
   - Token refresh
   - User info fetching
   - Token revocation

5. **Tauri Commands** ([src-tauri/src/commands/auth_commands.rs](src-tauri/src/commands/auth_commands.rs))
   - `start_oauth_login` - Start OAuth flow
   - `handle_oauth_callback` - Process OAuth callback
   - `is_authenticated` - Check auth status
   - `get_user_info` - Get current user
   - `refresh_token` - Refresh access token
   - `logout` - Logout and revoke tokens

6. **Deep Link Handler** ([src-tauri/src/lib.rs](src-tauri/src/lib.rs))
   - Handles `hanassh://callback` and `hanassh-dev://callback`
   - Parses OAuth parameters
   - Emits events to frontend

### Frontend (TypeScript/Svelte)

1. **Auth Library** ([src/lib/auth.ts](src/lib/auth.ts))
   - TypeScript wrapper for Tauri commands
   - Event listeners for OAuth callbacks
   - Type-safe interfaces

2. **Onboarding Integration** ([src/routes/onboarding/+page.svelte](src/routes/onboarding/+page.svelte))
   - OAuth login button
   - Loading states
   - Error handling
   - Success flow

## Usage Flow

1. User clicks "Continue in browser" on onboarding page
2. App generates PKCE parameters and opens browser to authorization URL
3. User logs in on the web and approves the app
4. Browser redirects to `hanassh://callback?code=...&state=...`
5. Deep link handler captures the callback
6. App exchanges code for tokens using PKCE verifier
7. Tokens are stored securely in system keychain
8. User info is fetched and stored
9. User is redirected to the app

## Security Features

- **PKCE (Proof Key for Code Exchange)**: Protects against authorization code interception
- **State Parameter**: CSRF protection
- **Secure Storage**: Platform-native credential storage
- **Token Refresh**: Automatic token refresh before expiration
- **Token Revocation**: Proper cleanup on logout

## API Endpoints

The OAuth client communicates with the following endpoints:

- `GET /api/oauth/authorize` - Authorization endpoint
- `POST /api/oauth/token` - Token endpoint (exchange & refresh)
- `GET /api/oauth/userinfo` - User info endpoint
- `POST /api/oauth/revoke` - Token revocation endpoint

## Development Testing

To test the OAuth flow locally:

1. Start your Hana Core server:
   ```bash
   cd hana-core
   npm run dev
   ```

2. Set the development environment variable:
   ```bash
   export HANA_BASE_URI=http://localhost:3000
   ```

3. Run the desktop app:
   ```bash
   pnpm tauri dev
   ```

4. Click "Continue in browser" on the login screen
5. Authorize the app in your browser
6. The app should receive the callback and complete the login

## Troubleshooting

### Deep link not working

Make sure the deep link scheme is registered in [tauri.conf.json](src-tauri/tauri.conf.json):

```json
{
  "plugins": {
    "deep-link": {
      "desktop": {
        "schemes": ["hanassh", "hanassh-dev"]
      }
    }
  }
}
```

### Token storage errors

On Linux, make sure you have `libsecret` installed:

```bash
# Ubuntu/Debian
sudo apt-get install libsecret-1-dev

# Fedora
sudo dnf install libsecret-devel
```

### OAuth errors

Check the browser console and Tauri console for detailed error messages. Common issues:

- **Invalid redirect_uri**: Make sure your OAuth server allows `hanassh://callback`
- **State mismatch**: Could indicate CSRF attack or session issue
- **Invalid code_verifier**: PKCE validation failed

## Environment Variables

| Variable | Description | Default |
|----------|-------------|---------|
| `HANA_BASE_URI` | OAuth server base URI | `https://hanassh.com` |

## Client IDs

The app uses different client IDs based on the environment:

- Production: `hana-desktop` (redirect: `hanassh://callback`)
- Development: `hana-desktop-dev` (redirect: `hanassh-dev://callback`)

Make sure these clients are configured in your Hana Core server.
