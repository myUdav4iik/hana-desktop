import { invoke } from "@tauri-apps/api/core";

/**
 * Opens a URL in the default browser
 */
export async function openURL(
  url: string
) {
  return await invoke("open_url", {
    url
  });
}
