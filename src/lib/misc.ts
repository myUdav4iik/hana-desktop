import { invoke } from "@tauri-apps/api/core";
import {
  User,
  Settings,
  Vault,
  Key,
  Server,
  FolderOpen,
  Sparkles,
} from "@lucide/svelte";
import Account from "../components/side-panels/Account.svelte";
import { load } from "@tauri-apps/plugin-store";
import AI from "../components/side-panels/AI.svelte";
import Hosts from "../components/side-panels/Hosts.svelte";
import SettingsPanel from "../components/side-panels/Settings.svelte";

export const sidebarViews = [
  { id: "hosts", icon: Server, title: "Hosts", component: Hosts },
  { id: "credentials", icon: Key, title: "Credentials" },
  { id: "files", icon: FolderOpen, title: "Files" },
  { id: "ai", icon: Sparkles, title: "Assistant", component: AI },
  { id: "account", icon: User, title: "Account", component: Account },
  { id: "settings", icon: Settings, title: "Settings", component: SettingsPanel },
];

/**
 * Opens a URL in the default browser
 */
export async function openURL(url: string) {
  return await invoke("open_url", {
    url,
  });
}

export async function setPreference(
  key: string,
  value: string | boolean | number
) {
  const store = await load("preferences.json");
  await store.set(key, value);
  await store.save();
}

export async function getPreference(key: string) {
  const store = await load("preferences.json");
  return await store.get(key);
}