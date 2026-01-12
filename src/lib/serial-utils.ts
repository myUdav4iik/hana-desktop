/**
 * Format serial port errors into user-friendly messages
 */
export function formatSerialError(error: unknown): string {
  const errorStr = String(error).replace(/^(Error:\s*)+/i, '').toLowerCase();
  
  // Access denied / permission errors
  if (errorStr.includes('access') && errorStr.includes('denied') ||
      errorStr.includes('permission denied') ||
      errorStr.includes('permissiondenied')) {
    return 'Access denied. The port may be in use by another application.';
  }
  
  // Port busy / in use
  if (errorStr.includes('busy') || errorStr.includes('in use') || errorStr.includes('resource busy')) {
    return 'Port is busy. Close other applications using this port.';
  }
  
  // Port not found
  if (errorStr.includes('not found') || errorStr.includes('no such file') || errorStr.includes('nosuchfile')) {
    return 'Port not found. The device may have been disconnected.';
  }
  
  // Timeout
  if (errorStr.includes('timeout') || errorStr.includes('timed out')) {
    return 'Connection timed out. Check if the device is powered on.';
  }
  
  // Invalid baud rate
  if (errorStr.includes('baud') || errorStr.includes('invalid argument')) {
    return 'Invalid configuration. Try a different baud rate.';
  }
  
  // Generic fallback - clean up the original message
  let cleanMsg = String(error).replace(/^(Error:\s*)+/i, '');
  // Remove the "Failed to open serial port 'X':" prefix if present
  cleanMsg = cleanMsg.replace(/Failed to open serial port '[^']+': /i, '');
  return cleanMsg || 'Failed to connect to serial port.';
}
