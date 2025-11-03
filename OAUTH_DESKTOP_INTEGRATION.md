# OAuth 2.0 PKCE Desktop Integration Guide

This guide explains how to integrate Hana Desktop with the OAuth 2.0 PKCE authentication flow.

## Overview

Hana Core implements **OAuth 2.0 Authorization Code Flow with PKCE** (Proof Key for Code Exchange), which is the recommended standard for native applications like desktop apps.

**Flow Summary:**
1. Desktop app generates PKCE challenge
2. Opens browser to authorization URL
3. User logs in and approves
4. Browser redirects to `hanassh://callback?code=...&state=...`
5. Desktop app exchanges code for tokens
6. Desktop app uses access token to fetch user data

## Prerequisites

- Register a custom URL scheme handler for `hanassh://` in your desktop app
- Implement PKCE challenge generation (SHA-256)
- Store tokens securely (keychain/credential manager)

## Step 1: Generate PKCE Parameters

```typescript
// Generate random code verifier (43-128 characters)
function generateCodeVerifier(): string {
  const randomBytes = crypto.randomBytes(32);
  return base64URLEncode(randomBytes);
}

// Generate code challenge (SHA256 hash of verifier)
function generateCodeChallenge(verifier: string): string {
  const hash = crypto.createHash('sha256').update(verifier).digest();
  return base64URLEncode(hash);
}

// Generate random state for CSRF protection
function generateState(): string {
  return crypto.randomBytes(16).toString('hex');
}

// Base64 URL encoding (without padding)
function base64URLEncode(buffer: Buffer): string {
  return buffer
    .toString('base64')
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=/g, '');
}
```

## Step 2: Open Authorization URL

```typescript
const CLIENT_ID = 'hana-desktop';
const REDIRECT_URI = 'hanassh://callback';
const AUTHORIZATION_ENDPOINT = 'https://hanassh.com/api/oauth/authorize'; // Or your server URL

// Generate PKCE parameters
const codeVerifier = generateCodeVerifier();
const codeChallenge = generateCodeChallenge(codeVerifier);
const state = generateState();

// Store these securely for later use
storeInMemory({ codeVerifier, state });

// Build authorization URL
const authUrl = new URL(AUTHORIZATION_ENDPOINT);
authUrl.searchParams.set('response_type', 'code');
authUrl.searchParams.set('client_id', CLIENT_ID);
authUrl.searchParams.set('redirect_uri', REDIRECT_URI);
authUrl.searchParams.set('code_challenge', codeChallenge);
authUrl.searchParams.set('code_challenge_method', 'S256');
authUrl.searchParams.set('state', state);
authUrl.searchParams.set('scope', 'profile');

// Open user's default browser
openBrowser(authUrl.toString());
```

## Step 3: Handle Deep Link Callback

Register a handler for `hanassh://callback`:

```typescript
// This is called when the browser redirects to hanassh://callback
function handleDeepLink(url: string) {
  const parsedUrl = new URL(url);

  // Extract parameters
  const code = parsedUrl.searchParams.get('code');
  const state = parsedUrl.searchParams.get('state');
  const error = parsedUrl.searchParams.get('error');

  // Check for errors
  if (error) {
    const errorDescription = parsedUrl.searchParams.get('error_description');
    console.error(`OAuth error: ${error} - ${errorDescription}`);
    showErrorToUser(errorDescription || 'Authorization failed');
    return;
  }

  // Validate state (CSRF protection)
  const storedState = getStoredState();
  if (state !== storedState) {
    console.error('State mismatch - possible CSRF attack');
    showErrorToUser('Security validation failed');
    return;
  }

  // Exchange code for tokens
  if (code) {
    exchangeCodeForTokens(code);
  }
}
```

## Step 4: Exchange Code for Tokens

```typescript
const TOKEN_ENDPOINT = 'https://hanassh.com/api/oauth/token';

async function exchangeCodeForTokens(code: string) {
  const codeVerifier = getStoredCodeVerifier();

  const response = await fetch(TOKEN_ENDPOINT, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({
      grant_type: 'authorization_code',
      code: code,
      code_verifier: codeVerifier,
      client_id: CLIENT_ID,
      redirect_uri: REDIRECT_URI,
    }),
  });

  if (!response.ok) {
    const error = await response.json();
    console.error('Token exchange failed:', error);
    throw new Error(error.error_description || 'Token exchange failed');
  }

  const tokens = await response.json();
  // {
  //   access_token: "...",
  //   token_type: "Bearer",
  //   expires_in: 3600,
  //   refresh_token: "...",
  //   scope: "profile"
  // }

  // Store tokens securely (keychain/credential manager)
  await storeTokensSecurely(tokens);

  // Fetch user info
  await fetchUserInfo(tokens.access_token);
}
```

## Step 5: Fetch User Information

```typescript
const USERINFO_ENDPOINT = 'https://hanassh.com/api/oauth/userinfo';

async function fetchUserInfo(accessToken: string) {
  const response = await fetch(USERINFO_ENDPOINT, {
    headers: {
      'Authorization': `Bearer ${accessToken}`,
    },
  });

  if (!response.ok) {
    throw new Error('Failed to fetch user info');
  }

  const userInfo = await response.json();
  // {
  //   sub: "user-id",
  //   name: "John Doe",
  //   email: "john@example.com",
  //   email_verified: true,
  //   picture: "https://..."
  // }

  // Store user info and complete authentication
  await saveUserProfile(userInfo);
  console.log('Authentication successful!');
}
```

## Step 6: Refresh Access Tokens

Access tokens expire after 1 hour. Use the refresh token to get a new one:

```typescript
async function refreshAccessToken(refreshToken: string) {
  const response = await fetch(TOKEN_ENDPOINT, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
    },
    body: JSON.stringify({
      grant_type: 'refresh_token',
      refresh_token: refreshToken,
      client_id: CLIENT_ID,
    }),
  });

  if (!response.ok) {
    // Refresh token expired or revoked - user needs to re-authenticate
    const error = await response.json();
    console.error('Token refresh failed:', error);
    throw new Error('Session expired - please log in again');
  }

  const tokens = await response.json();
  // {
  //   access_token: "...",
  //   token_type: "Bearer",
  //   expires_in: 3600,
  //   scope: "profile"
  // }

  // Update stored access token
  await updateAccessToken(tokens.access_token);

  return tokens.access_token;
}
```

## Step 7: Token Revocation (Logout)

```typescript
const REVOKE_ENDPOINT = 'https://hanassh.com/api/oauth/revoke';

async function logout() {
  const tokens = await getStoredTokens();

  // Revoke refresh token
  if (tokens.refresh_token) {
    await fetch(REVOKE_ENDPOINT, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        token: tokens.refresh_token,
        token_type_hint: 'refresh_token',
        client_id: CLIENT_ID,
      }),
    });
  }

  // Revoke access token
  if (tokens.access_token) {
    await fetch(REVOKE_ENDPOINT, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        token: tokens.access_token,
        token_type_hint: 'access_token',
        client_id: CLIENT_ID,
      }),
    });
  }

  // Clear stored tokens and user data
  await clearStoredTokens();
  await clearUserProfile();

  console.log('Logged out successfully');
}
```

## Security Best Practices

### 1. Store Tokens Securely
- **macOS**: Use Keychain Services
- **Windows**: Use Credential Manager (DPAPI)
- **Linux**: Use Secret Service API (libsecret)
- **Never** store tokens in plain text files or localStorage

### 2. Token Lifecycle Management
- Access tokens expire after **1 hour**
- Refresh tokens expire after **30 days**
- Automatically refresh access tokens before they expire
- Handle token refresh failures gracefully (re-authenticate)

### 3. State Parameter Validation
- Always generate a unique `state` parameter for each authorization request
- Verify the returned `state` matches the stored value
- This prevents CSRF attacks

### 4. PKCE Validation
- Use `S256` (SHA-256) for code challenge method
- Generate cryptographically secure random code verifier (32+ bytes)
- Never reuse code verifiers

### 5. Error Handling
- Handle network errors gracefully
- Show user-friendly error messages
- Log detailed errors for debugging
- Implement retry logic for transient failures

## Configuration

### Development Environment
```typescript
const CONFIG = {
  authorizationEndpoint: 'http://localhost:3000/api/oauth/authorize',
  tokenEndpoint: 'http://localhost:3000/api/oauth/token',
  userinfoEndpoint: 'http://localhost:3000/api/oauth/userinfo',
  revokeEndpoint: 'http://localhost:3000/api/oauth/revoke',
  clientId: 'hana-desktop-dev',
  redirectUri: 'hanassh-dev://callback',
};
```

### Production Environment
```typescript
const CONFIG = {
  authorizationEndpoint: 'https://hanassh.com/api/oauth/authorize',
  tokenEndpoint: 'https://hanassh.com/api/oauth/token',
  userinfoEndpoint: 'https://hanassh.com/api/oauth/userinfo',
  revokeEndpoint: 'https://hanassh.com/api/oauth/revoke',
  clientId: 'hana-desktop',
  redirectUri: 'hanassh://callback',
};
```

## Testing

### Manual Testing Flow
1. Start the desktop app
2. Click "Sign in with Hana"
3. Browser opens to authorization page
4. Log in with your Hana account
5. Browser redirects to `hanassh://callback?code=...`
6. Desktop app catches the deep link
7. Desktop app exchanges code for tokens
8. Desktop app fetches user info
9. User is authenticated

### Error Scenarios to Test
- User denies authorization
- Network timeout during token exchange
- Invalid code verifier (PKCE validation fails)
- State mismatch (CSRF protection)
- Expired authorization code (>5 minutes)
- Expired access token (>1 hour)
- Expired refresh token (>30 days)
- Revoked refresh token

## API Endpoints Summary

| Endpoint | Method | Purpose |
|----------|--------|---------|
| `/api/oauth/authorize` | GET | Start authorization flow |
| `/api/oauth/token` | POST | Exchange code for tokens / Refresh token |
| `/api/oauth/userinfo` | GET | Get user profile |
| `/api/oauth/revoke` | POST | Revoke tokens |

## Token Expiration Times

- **Authorization Code**: 5 minutes
- **Access Token**: 1 hour (stored in Redis)
- **Refresh Token**: 30 days (stored in PostgreSQL)

## Troubleshooting

### "Invalid redirect_uri"
- Check that your redirect URI matches exactly (including scheme)
- Verify the client configuration in `src/config/oauth-clients.ts`

### "Invalid code_verifier"
- Ensure you're using the same code verifier that generated the challenge
- Check base64url encoding (no padding, use `-` and `_`)

### "Authorization code expired"
- Code must be exchanged within 5 minutes
- Check system clock synchronization

### "Refresh token expired"
- User needs to re-authenticate
- Refresh tokens last 30 days from last use

## Support

For issues or questions about OAuth integration:
- Check server logs for detailed error messages
- Verify environment variables are configured correctly
- Test with development endpoints first
