use crate::ssh::types::*;
use russh::client::Msg;
use russh::Channel;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio::task::JoinHandle;

/// Commands that can be sent to a terminal session
enum TerminalCommand {
    Data(Vec<u8>),
    Resize { cols: u16, rows: u16, pixel_width: u16, pixel_height: u16 },
}

pub struct TerminalSessionManager {
    sessions: Arc<RwLock<HashMap<String, TerminalSessionData>>>,
    event_sender: mpsc::Sender<SSHEvent>,
}

struct TerminalSessionData {
    session: TerminalSession,
    command_sender: Option<mpsc::Sender<TerminalCommand>>, // Channel to send commands to the I/O task
    input_task: Option<JoinHandle<()>>,
    output_task: Option<JoinHandle<()>>,
}

impl TerminalSessionManager {
    pub fn new(event_sender: mpsc::Sender<SSHEvent>) -> Self {
        Self {
            sessions: Arc::new(RwLock::new(HashMap::new())),
            event_sender,
        }
    }

    /// Creates a new terminal session for the given SSH connection with an SSH channel
    pub async fn create_session_with_channel(
        &self,
        connection_id: String,
        channel: Channel<Msg>,
    ) -> Result<String, String> {
        let terminal_session = TerminalSession::new(connection_id.clone());
        let terminal_id = terminal_session.id.clone();

        // Create command channel for sending commands to the SSH channel
        let (command_sender, command_receiver) = mpsc::channel::<TerminalCommand>(100);

        // Create terminal session data
        let session_data = TerminalSessionData {
            session: terminal_session,
            command_sender: Some(command_sender),
            input_task: None,
            output_task: None,
        };

        // Store session
        {
            let mut sessions = self.sessions.write().await;
            sessions.insert(terminal_id.clone(), session_data);
        }

        // Start I/O handling tasks with the channel
        self.start_io_tasks_with_channel(&terminal_id, &connection_id, channel, command_receiver)
            .await?;

        // Send terminal created event
        let _ = self
            .event_sender
            .send(SSHEvent::TerminalCreated(
                connection_id,
                terminal_id.clone(),
            ))
            .await;

        Ok(terminal_id)
    }

    /// Creates a new terminal session for the given SSH connection (legacy method)
    #[allow(dead_code)]
    pub async fn create_session(&self, connection_id: String) -> Result<String, String> {
        let terminal_session = TerminalSession::new(connection_id.clone());
        let terminal_id = terminal_session.id.clone();

        // Create terminal session data (without SSH channel - for testing)
        let session_data = TerminalSessionData {
            session: terminal_session,
            command_sender: None,
            input_task: None,
            output_task: None,
        };

        // Store session
        {
            let mut sessions = self.sessions.write().await;
            sessions.insert(terminal_id.clone(), session_data);
        }

        // Send terminal created event
        let _ = self
            .event_sender
            .send(SSHEvent::TerminalCreated(
                connection_id,
                terminal_id.clone(),
            ))
            .await;

        Ok(terminal_id)
    }

    /// Starts the I/O handling task for a terminal session with an SSH channel
    async fn start_io_tasks_with_channel(
        &self,
        terminal_id: &str,
        connection_id: &str,
        mut channel: Channel<Msg>,
        mut command_receiver: mpsc::Receiver<TerminalCommand>,
    ) -> Result<(), String> {
        let sessions = self.sessions.clone();
        let event_sender = self.event_sender.clone();
        let terminal_id = terminal_id.to_string();
        let terminal_id_for_task = terminal_id.clone();
        let connection_id = connection_id.to_string();

        // Start combined I/O task that handles both reading from SSH and writing to it
        let io_task = tokio::spawn(async move {
            let terminal_id = terminal_id_for_task;
            loop {
                tokio::select! {
                    // Handle SSH channel messages (output from server)
                    msg = channel.wait() => {
                        match msg {
                            Some(msg) => {
                                use russh::ChannelMsg;
                                match msg {
                                    ChannelMsg::Data { ref data } => {
                                        // Send data event to frontend
                                        let _ = event_sender
                                            .send(SSHEvent::Data(
                                                connection_id.clone(),
                                                terminal_id.clone(),
                                                data.to_vec(),
                                            ))
                                            .await;
                                    }
                                    ChannelMsg::ExtendedData { ref data, .. } => {
                                        // Send stderr data to frontend
                                        let _ = event_sender
                                            .send(SSHEvent::Data(
                                                connection_id.clone(),
                                                terminal_id.clone(),
                                                data.to_vec(),
                                            ))
                                            .await;
                                    }
                                    ChannelMsg::Eof => {
                                        // Channel EOF
                                        break;
                                    }
                                    ChannelMsg::Close => {
                                        // Channel closed
                                        break;
                                    }
                                    _ => {
                                        // Other messages we don't need to handle
                                    }
                                }
                            }
                            None => {
                                // Channel closed
                                break;
                            }
                        }
                    }
                    // Handle commands from frontend
                    Some(command) = command_receiver.recv() => {
                        match command {
                            TerminalCommand::Data(data) => {
                                // Send data to SSH channel
                                if let Err(e) = channel.data(&data[..]).await {
                                    eprintln!("Failed to send data to SSH channel: {}", e);
                                    break;
                                }
                            }
                            TerminalCommand::Resize { cols, rows, pixel_width, pixel_height } => {
                                // Send window resize to SSH channel
                                if let Err(e) = channel.window_change(
                                    cols as u32,
                                    rows as u32,
                                    pixel_width as u32,
                                    pixel_height as u32,
                                ).await {
                                    eprintln!("Failed to resize SSH channel: {}", e);
                                }
                            }
                        }
                    }
                }
            }
        });

        // Store task handle
        {
            let mut sessions = self.sessions.write().await;
            if let Some(session_data) = sessions.get_mut(&terminal_id) {
                session_data.output_task = Some(io_task);
            }
        }

        Ok(())
    }

    /// Sends input to a terminal session
    pub async fn send_input(&self, terminal_id: &str, data: &[u8]) -> Result<(), String> {
        let sessions = self.sessions.read().await;
        if let Some(session_data) = sessions.get(terminal_id) {
            // Send data command via the command channel to the I/O task
            if let Some(ref command_sender) = session_data.command_sender {
                command_sender
                    .send(TerminalCommand::Data(data.to_vec()))
                    .await
                    .map_err(|e| format!("Failed to send input to terminal session: {}", e))?;
                Ok(())
            } else {
                Err("Command channel not available".to_string())
            }
        } else {
            Err(format!("Terminal session {} not found", terminal_id))
        }
    }

    /// Resizes a terminal session
    pub async fn resize_terminal(
        &self,
        terminal_id: &str,
        cols: u16,
        rows: u16,
        pixel_width: u16,
        pixel_height: u16,
    ) -> Result<(), String> {
        let mut sessions = self.sessions.write().await;
        if let Some(session_data) = sessions.get_mut(terminal_id) {
            // Update session size
            session_data
                .session
                .resize(cols, rows, pixel_width, pixel_height);

            // Send resize command to the I/O task
            if let Some(ref command_sender) = session_data.command_sender {
                let _ = command_sender
                    .send(TerminalCommand::Resize {
                        cols,
                        rows,
                        pixel_width,
                        pixel_height,
                    })
                    .await;
            }

            // Send resize event
            let _ = self
                .event_sender
                .send(SSHEvent::TerminalResized(
                    session_data.session.connection_id.clone(),
                    terminal_id.to_string(),
                    cols,
                    rows,
                ))
                .await;

            Ok(())
        } else {
            Err(format!("Terminal session {} not found", terminal_id))
        }
    }

    /// Closes a terminal session
    pub async fn close_session(&self, terminal_id: &str) -> Result<(), String> {
        let mut sessions = self.sessions.write().await;
        if let Some(mut session_data) = sessions.remove(terminal_id) {
            // Deactivate session
            session_data.session.deactivate();

            // Drop the command sender to signal the I/O task to stop
            session_data.command_sender = None;

            // Cancel I/O tasks
            if let Some(task) = session_data.input_task.take() {
                task.abort();
            }
            if let Some(task) = session_data.output_task.take() {
                task.abort();
            }

            // Send terminal closed event
            let _ = self
                .event_sender
                .send(SSHEvent::TerminalClosed(
                    session_data.session.connection_id.clone(),
                    terminal_id.to_string(),
                ))
                .await;

            Ok(())
        } else {
            Err(format!("Terminal session {} not found", terminal_id))
        }
    }

    /// Gets information about a terminal session
    pub async fn get_session(&self, terminal_id: &str) -> Option<TerminalSession> {
        let sessions = self.sessions.read().await;
        sessions.get(terminal_id).map(|data| data.session.clone())
    }

    /// Lists all terminal sessions for a connection
    pub async fn list_sessions_for_connection(&self, connection_id: &str) -> Vec<TerminalSession> {
        let sessions = self.sessions.read().await;
        sessions
            .values()
            .filter(|data| data.session.connection_id == connection_id)
            .map(|data| data.session.clone())
            .collect()
    }

    /// Closes all terminal sessions for a connection
    pub async fn close_all_sessions_for_connection(
        &self,
        connection_id: &str,
    ) -> Result<(), String> {
        let terminal_ids: Vec<String> = {
            let sessions = self.sessions.read().await;
            sessions
                .values()
                .filter(|data| data.session.connection_id == connection_id)
                .map(|data| data.session.id.clone())
                .collect()
        };

        for terminal_id in terminal_ids {
            let _ = self.close_session(&terminal_id).await; // Continue even if some fail
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc;

    #[tokio::test]
    async fn test_terminal_session_creation() {
        let session = TerminalSession::new("test-connection".to_string());

        assert_eq!(session.connection_id, "test-connection");
        assert!(session.is_active);
        assert_eq!(session.size.cols, 80);
        assert_eq!(session.size.rows, 24);
        assert!(!session.id.is_empty());
    }

    #[tokio::test]
    async fn test_terminal_session_resize() {
        let mut session = TerminalSession::new("test-connection".to_string());

        session.resize(120, 30, 960, 600);

        assert_eq!(session.size.cols, 120);
        assert_eq!(session.size.rows, 30);
        assert_eq!(session.size.pixel_width, 960);
        assert_eq!(session.size.pixel_height, 600);
    }

    #[tokio::test]
    async fn test_terminal_session_deactivate() {
        let mut session = TerminalSession::new("test-connection".to_string());

        assert!(session.is_active);

        session.deactivate();

        assert!(!session.is_active);
    }

    #[tokio::test]
    async fn test_terminal_session_manager_creation() {
        let (event_sender, _event_receiver) = mpsc::channel(10);
        let manager = TerminalSessionManager::new(event_sender);

        // Manager should be created successfully
        let sessions = manager.sessions.read().await;
        assert!(sessions.is_empty());
    }

    #[tokio::test]
    async fn test_terminal_size_default() {
        let size = TerminalSize::default();

        assert_eq!(size.cols, 80);
        assert_eq!(size.rows, 24);
        assert_eq!(size.pixel_width, 640);
        assert_eq!(size.pixel_height, 480);
    }

    #[tokio::test]
    async fn test_get_nonexistent_session() {
        let (event_sender, _event_receiver) = mpsc::channel(10);
        let manager = TerminalSessionManager::new(event_sender);

        let session = manager.get_session("nonexistent").await;
        assert!(session.is_none());
    }

    #[tokio::test]
    async fn test_close_nonexistent_session() {
        let (event_sender, _event_receiver) = mpsc::channel(10);
        let manager = TerminalSessionManager::new(event_sender);

        let result = manager.close_session("nonexistent").await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    #[tokio::test]
    async fn test_send_input_to_nonexistent_session() {
        let (event_sender, _event_receiver) = mpsc::channel(10);
        let manager = TerminalSessionManager::new(event_sender);

        let result = manager.send_input("nonexistent", b"test").await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    #[tokio::test]
    async fn test_resize_nonexistent_session() {
        let (event_sender, _event_receiver) = mpsc::channel(10);
        let manager = TerminalSessionManager::new(event_sender);

        let result = manager
            .resize_terminal("nonexistent", 80, 24, 640, 480)
            .await;
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("not found"));
    }

    #[tokio::test]
    async fn test_list_sessions_for_connection() {
        let (event_sender, _event_receiver) = mpsc::channel(10);
        let manager = TerminalSessionManager::new(event_sender);

        // Should return empty list for nonexistent connection
        let sessions = manager.list_sessions_for_connection("nonexistent").await;
        assert!(sessions.is_empty());
    }

    #[tokio::test]
    async fn test_close_all_sessions_for_connection() {
        let (event_sender, _event_receiver) = mpsc::channel(10);
        let manager = TerminalSessionManager::new(event_sender);

        // Should succeed even for nonexistent connection
        let result = manager
            .close_all_sessions_for_connection("nonexistent")
            .await;
        assert!(result.is_ok());
    }
}
