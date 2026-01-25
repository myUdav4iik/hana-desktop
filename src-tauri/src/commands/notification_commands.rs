use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub message: String,
    pub timestamp: DateTime<Utc>,
    pub read: bool,
    pub severity: String, // "info", "warning", "error", "success"
}

pub struct NotificationManager {
    pub notifications: Arc<Mutex<Vec<Notification>>>,
}

impl NotificationManager {
    pub fn new() -> Self {
        Self {
            notifications: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn add_notification(&self, app: &AppHandle, title: String, message: String, severity: String) {
        let mut notifications = self.notifications.lock().unwrap();
        let notification = Notification {
            id: Uuid::new_v4().to_string(),
            title,
            message,
            timestamp: Utc::now(),
            read: false,
            severity,
        };
        
        // Keep only last 50 notifications
        if notifications.len() >= 50 {
            notifications.pop();
        }

        notifications.insert(0, notification.clone());
        let _ = app.emit("notification-added", notification);
    }
    
    pub fn clear(&self) {
        let mut notifications = self.notifications.lock().unwrap();
        notifications.clear();
    }
}

// Wrapper for Tauri state
pub struct NotificationState(pub Arc<NotificationManager>);

#[tauri::command]
pub fn get_notifications(state: State<NotificationState>) -> Vec<Notification> {
    let notifications = state.0.notifications.lock().unwrap();
    notifications.clone()
}

#[tauri::command]
pub fn mark_as_read(state: State<NotificationState>, id: String) {
    let mut notifications = state.0.notifications.lock().unwrap();
    if let Some(notification) = notifications.iter_mut().find(|n| n.id == id) {
        notification.read = true;
    }
}

#[tauri::command]
pub fn clear_notifications(state: State<NotificationState>) {
    state.0.clear();
}

#[tauri::command]
pub fn send_notification(
    state: State<NotificationState>,
    app: AppHandle,
    title: String,
    message: String,
    severity: String,
) {
    state.0.add_notification(&app, title, message, severity);
}
