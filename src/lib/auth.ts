import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export interface UserInfo {
  sub: string;
  name?: string;
  email?: string;
  email_verified?: boolean;
  picture?: string;
}

export interface OAuthCallbackPayload {
  code: string;
  state: string;
}

export interface OAuthErrorPayload {
  error: string;
  error_description: string;
}

/**
 * Start the OAuth login flow
 * Opens the browser to the authorization URL
 */
export async function startOAuthLogin(): Promise<string> {
  return await invoke<string>("start_oauth_login");
}

/**
 * Handle OAuth callback after redirect from browser
 * Exchanges authorization code for tokens
 */
export async function handleOAuthCallback(
  code: string,
  state: string
): Promise<UserInfo> {
  return await invoke<UserInfo>("handle_oauth_callback", { code, stateParam: state });
}

/**
 * Check if user is currently authenticated
 */
export async function isAuthenticated(): Promise<boolean> {
  try {
    return await invoke<boolean>("is_authenticated");
  } catch (error) {
    console.error("Failed to check authentication status:", error);
    return false;
  }
}

/**
 * Get current user info from storage
 */
export async function getUserInfo(): Promise<UserInfo> {
  return await invoke<UserInfo>("get_user_info");
}

/**
 * Fetch fresh user info from the server and update storage
 * Use this when you need the most up-to-date profile data
 */
export async function fetchFreshUserInfo(): Promise<UserInfo> {
  return await invoke<UserInfo>("fetch_fresh_user_info");
}

/**
 * Refresh the access token
 */
export async function refreshToken(): Promise<void> {
  await invoke("refresh_token");
}

/**
 * Validate the current session and refresh tokens if needed
 * Returns true if the session is valid, false if the user needs to re-login
 */
export async function validateSession(): Promise<boolean> {
  try {
    return await invoke<boolean>("validate_session");
  } catch (error) {
    console.error("Failed to validate session:", error);
    return false;
  }
}

/**
 * Logout - revoke tokens and clear stored data
 */
export async function logout(): Promise<void> {
  await invoke("logout");
}

/**
 * Setup OAuth callback listeners
 * Returns cleanup function to remove listeners
 */
export function setupOAuthListeners(
  onSuccess: (userInfo: UserInfo) => void,
  onError: (error: string) => void
): () => void {
  console.log("[DEBUG] Setting up OAuth event listeners");

  const unlistenCallbackPromise = listen<OAuthCallbackPayload>(
    "oauth-callback",
    async (event) => {
      console.log("[DEBUG] Received oauth-callback event:", event.payload);
      try {
        const { code, state } = event.payload;
        console.log("[DEBUG] Calling handleOAuthCallback with code and state");
        const userInfo = await handleOAuthCallback(code, state);
        console.log("[DEBUG] handleOAuthCallback succeeded, calling onSuccess");
        onSuccess(userInfo);
      } catch (error) {
        console.error("[ERROR] handleOAuthCallback failed:", error);
        onError(error instanceof Error ? error.message : String(error));
      }
    }
  );

  const unlistenErrorPromise = listen<OAuthErrorPayload>(
    "oauth-error",
    (event) => {
      console.log("[DEBUG] Received oauth-error event:", event.payload);
      const { error, error_description } = event.payload;
      onError(`${error}: ${error_description}`);
    }
  );

  // Return cleanup function
  return () => {
    unlistenCallbackPromise.then((unlisten) => unlisten());
    unlistenErrorPromise.then((unlisten) => unlisten());
  };
}

/**
 * DEBUG ONLY: Manually trigger OAuth callback
 * This is useful for dev mode on macOS where deep links don't work
 * Paste the full callback URL from your browser (e.g., "hanassh-dev://callback?code=xxx&state=yyy")
 */
export async function debugTriggerOAuthCallback(callbackUrl: string): Promise<void> {
  console.log(callbackUrl)
  await invoke("debug_trigger_oauth_callback", { callbackUrl });
}
