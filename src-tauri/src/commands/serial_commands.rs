//! Serial port commands for connecting to serial devices (COM ports, /dev/tty*, etc.)

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;
use uuid::Uuid;
use serde::{Deserialize, Serialize};

/// Information about an available serial port
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialPortInfo {
    pub port_name: String,
    pub port_type: String,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
}

/// Serial port configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SerialConfig {
    pub port_name: String,
    pub baud_rate: u32,
    pub data_bits: u8,       // 5, 6, 7, 8
    pub stop_bits: String,   // "1", "1.5", "2"
    pub parity: String,      // "none", "odd", "even", "mark", "space"
    pub flow_control: String, // "none", "software", "hardware"
}

/// Serial session state
struct SerialSession {
    port: Box<dyn serialport::SerialPort>,
    stop_flag: Arc<std::sync::atomic::AtomicBool>,
    config: SerialConfig,
}

/// State to track active serial sessions
pub struct SerialManager {
    sessions: HashMap<String, SerialSession>,
}

impl SerialManager {
    pub fn new() -> Self {
        Self {
            sessions: HashMap::new(),
        }
    }

    pub fn write_to_session(&mut self, session_id: &str, data: &[u8]) -> Result<(), String> {
        let session = self
            .sessions
            .get_mut(session_id)
            .ok_or_else(|| format!("Serial session {} not found", session_id))?;

        session
            .port
            .write_all(data)
            .map_err(|e| format!("Failed to write to serial port: {}", e))?;

        session
            .port
            .flush()
            .map_err(|e| format!("Failed to flush serial port: {}", e))?;

        Ok(())
    }
}

pub type SerialManagerState = Arc<Mutex<SerialManager>>;

/// List available serial ports on the system
#[tauri::command]
pub async fn list_serial_ports() -> Result<Vec<SerialPortInfo>, String> {
    let ports = serialport::available_ports()
        .map_err(|e| format!("Failed to list serial ports: {}", e))?;

    let port_infos: Vec<SerialPortInfo> = ports
        .into_iter()
        .map(|port| {
            let (port_type, manufacturer, product) = match port.port_type {
                serialport::SerialPortType::UsbPort(info) => (
                    "USB".to_string(),
                    info.manufacturer,
                    info.product,
                ),
                serialport::SerialPortType::PciPort => ("PCI".to_string(), None, None),
                serialport::SerialPortType::BluetoothPort => ("Bluetooth".to_string(), None, None),
                serialport::SerialPortType::Unknown => ("Unknown".to_string(), None, None),
            };

            SerialPortInfo {
                port_name: port.port_name,
                port_type,
                manufacturer,
                product,
            }
        })
        .collect();

    Ok(port_infos)
}

/// Parse data bits from config
fn parse_data_bits(bits: u8) -> serialport::DataBits {
    match bits {
        5 => serialport::DataBits::Five,
        6 => serialport::DataBits::Six,
        7 => serialport::DataBits::Seven,
        _ => serialport::DataBits::Eight,
    }
}

/// Parse stop bits from config
fn parse_stop_bits(bits: &str) -> serialport::StopBits {
    match bits {
        "1.5" => serialport::StopBits::Two, // Note: 1.5 not widely supported, use 2
        "2" => serialport::StopBits::Two,
        _ => serialport::StopBits::One,
    }
}

/// Parse parity from config
fn parse_parity(parity: &str) -> serialport::Parity {
    match parity.to_lowercase().as_str() {
        "odd" => serialport::Parity::Odd,
        "even" => serialport::Parity::Even,
        _ => serialport::Parity::None,
    }
}

/// Parse flow control from config
fn parse_flow_control(flow: &str) -> serialport::FlowControl {
    match flow.to_lowercase().as_str() {
        "software" | "xon/xoff" => serialport::FlowControl::Software,
        "hardware" | "rts/cts" => serialport::FlowControl::Hardware,
        _ => serialport::FlowControl::None,
    }
}

/// Open a serial port connection with full configuration
#[tauri::command]
pub async fn open_serial_port(
    config: SerialConfig,
    app: AppHandle,
    serial_manager: State<'_, SerialManagerState>,
) -> Result<String, String> {
    let session_id = Uuid::new_v4().to_string();

    // Configure and open the serial port
    let mut port = serialport::new(&config.port_name, config.baud_rate)
        .timeout(Duration::from_millis(100))
        .data_bits(parse_data_bits(config.data_bits))
        .parity(parse_parity(&config.parity))
        .stop_bits(parse_stop_bits(&config.stop_bits))
        .flow_control(parse_flow_control(&config.flow_control))
        .open()
        .map_err(|e| format!("Failed to open serial port '{}': {}", config.port_name, e))?;

    // Try a test read to verify we actually have access to the port
    // Some systems allow open() but fail on read/write
    let mut test_buf = [0u8; 1];
    match port.read(&mut test_buf) {
        Ok(_) => {} // Data received, port works
        Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {} // Timeout is OK, no data available
        Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {} // Would block is OK
        Err(e) => {
            return Err(format!("Cannot access serial port '{}': {}", config.port_name, e));
        }
    }

    // Reset timeout for normal operation
    port.set_timeout(Duration::from_millis(10))
        .map_err(|e| format!("Failed to set timeout: {}", e))?;

    // Clone for the reader thread
    let mut reader = port
        .try_clone()
        .map_err(|e| format!("Failed to clone serial port: {}", e))?;

    let stop_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stop_flag_clone = stop_flag.clone();

    // Spawn thread to read from serial port and emit events
    let session_id_clone = session_id.clone();
    let app_clone = app.clone();
    std::thread::spawn(move || {
        let mut buf = [0u8; 1024];
        loop {
            if stop_flag_clone.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }

            match reader.read(&mut buf) {
                Ok(0) => {
                    // No data, continue polling
                    std::thread::sleep(Duration::from_millis(10));
                }
                Ok(n) => {
                    let data = buf[..n].to_vec();
                    let _ = app_clone.emit(
                        "serial-output",
                        serde_json::json!({
                            "sessionId": session_id_clone,
                            "data": data,
                        }),
                    );
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::TimedOut => {
                    // Timeout is expected, continue polling
                    continue;
                }
                Err(e) => {
                    eprintln!("Serial read error: {}", e);
                    let _ = app_clone.emit(
                        "serial-error",
                        serde_json::json!({
                            "sessionId": session_id_clone,
                            "error": e.to_string(),
                        }),
                    );
                    break;
                }
            }
        }
    });

    let session = SerialSession {
        port,
        stop_flag,
        config,
    };

    let mut manager = serial_manager.lock().await;
    manager.sessions.insert(session_id.clone(), session);

    Ok(session_id)
}

/// Write data to a serial port session
#[tauri::command]
pub async fn write_to_serial(
    session_id: String,
    data: String,
    serial_manager: State<'_, SerialManagerState>,
) -> Result<(), String> {
    let mut manager = serial_manager.lock().await;
    manager.write_to_session(&session_id, data.as_bytes())
}

/// Close a serial port session
#[tauri::command]
pub async fn close_serial_port(
    session_id: String,
    serial_manager: State<'_, SerialManagerState>,
) -> Result<(), String> {
    let mut manager = serial_manager.lock().await;
    
    if let Some(session) = manager.sessions.remove(&session_id) {
        // Signal the reader thread to stop
        session.stop_flag.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    
    Ok(())
}

/// Get common baud rates
#[tauri::command]
pub fn get_common_baud_rates() -> Vec<u32> {
    vec![
        300, 1200, 2400, 4800, 9600, 19200, 38400, 57600, 115200, 230400, 460800, 921600,
    ]
}

/// Get available data bits options
#[tauri::command]
pub fn get_data_bits_options() -> Vec<u8> {
    vec![5, 6, 7, 8]
}

/// Get available stop bits options
#[tauri::command]
pub fn get_stop_bits_options() -> Vec<String> {
    vec!["1".to_string(), "1.5".to_string(), "2".to_string()]
}

/// Get available parity options
#[tauri::command]
pub fn get_parity_options() -> Vec<String> {
    vec![
        "None".to_string(),
        "Odd".to_string(),
        "Even".to_string(),
    ]
}

/// Get available flow control options
#[tauri::command]
pub fn get_flow_control_options() -> Vec<String> {
    vec![
        "None".to_string(),
        "Hardware (RTS/CTS)".to_string(),
        "Software (XON/XOFF)".to_string(),
    ]
}

/// Get available character set options
#[tauri::command]
pub fn get_charset_options() -> Vec<String> {
    vec![
        "UTF-8".to_string(),
        "ASCII".to_string(),
        "ISO-8859-1 (Latin-1)".to_string(),
        "Windows-1252".to_string(),
    ]
}
