import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Notification {
    id: string;
    title: string;
    message: string;
    timestamp: string;
    read: boolean;
    severity: 'info' | 'warning' | 'error' | 'success';
}

/**
 * Get all notifications from the backend
 */
export async function getNotifications(): Promise<Notification[]> {
    return await invoke<Notification[]>('get_notifications');
}

/**
 * Mark a notification as read
 */
export async function markAsRead(id: string): Promise<void> {
    await invoke('mark_as_read', { id });
}

/**
 * Clear all notifications
 */
export async function clearNotifications(): Promise<void> {
    await invoke('clear_notifications');
}

/**
 * Send a notification (triggers backend logic and emits event)
 */
export async function sendNotification(
    title: string, 
    message: string, 
    severity: 'info' | 'warning' | 'error' | 'success'
): Promise<void> {
    await invoke('send_notification', { title, message, severity });
}

/**
 * Listen for new notifications added event from backend
 */
export async function listenForNotifications(callback: (notification: Notification) => void): Promise<UnlistenFn> {
    return await listen<Notification>('notification-added', (event) => {
        callback(event.payload);
    });
}
