//! Terminal output optimizer for reducing token usage
//!
//! This module provides functions to clean and compress terminal output
//! before sending it to the AI, reducing token costs while preserving
//! meaningful information.

use regex::Regex;
use std::sync::OnceLock;

/// Maximum characters per line before truncation
const MAX_LINE_LENGTH: usize = 500;

/// Maximum total output characters
const MAX_TOTAL_LENGTH: usize = 8000;

/// Maximum consecutive blank lines to keep
const MAX_CONSECUTIVE_BLANKS: usize = 1;

// Regex patterns stored in OnceLock for thread-safe lazy initialization
static ANSI_REGEX: OnceLock<Regex> = OnceLock::new();
static PROGRESS_BAR_REGEX: OnceLock<Regex> = OnceLock::new();

fn get_ansi_regex() -> &'static Regex {
    ANSI_REGEX.get_or_init(|| {
        // Match ANSI escape sequences: CSI sequences, OSC sequences, and other escape sequences
        Regex::new(r"\x1b\[[0-9;]*[a-zA-Z]|\x1b\][^\x07]*\x07|\x1b[PX^_][^\x1b]*\x1b\\|\x1b.")
            .unwrap()
    })
}

fn get_progress_bar_regex() -> &'static Regex {
    PROGRESS_BAR_REGEX.get_or_init(|| {
        // Match sequences of progress bar characters
        Regex::new(r"[█▓▒░■□#=\-]{5,}").unwrap()
    })
}

/// Collapse repeated characters (e.g., "========" -> "===")
/// This doesn't use regex backreferences since they're not supported
fn collapse_repeated_chars(s: &str) -> String {
    if s.len() < 20 {
        return s.to_string();
    }

    let mut result = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let current = chars[i];
        let mut count = 1;

        // Count consecutive identical characters
        while i + count < chars.len() && chars[i + count] == current {
            count += 1;
        }

        // If more than 20 repeated chars, collapse to 3
        if count > 20 {
            result.push(current);
            result.push(current);
            result.push(current);
        } else {
            for _ in 0..count {
                result.push(current);
            }
        }

        i += count;
    }

    result
}

/// Optimize terminal output to reduce token usage
///
/// This function:
/// - Strips ANSI escape codes
/// - Removes progress bars and spinners
/// - Collapses repeated blank lines
/// - Truncates long lines
/// - Limits total output size
/// - Handles carriage returns (overwrites)
pub fn optimize_output(output: &str) -> String {
    let mut result = String::with_capacity(output.len().min(MAX_TOTAL_LENGTH + 100));
    let mut consecutive_blanks = 0;
    let mut total_chars = 0;
    let mut truncated = false;

    for line in output.lines() {
        // Check total length limit
        if total_chars >= MAX_TOTAL_LENGTH {
            truncated = true;
            break;
        }

        // Process the line
        let processed = process_line(line);

        // Handle blank lines
        if processed.trim().is_empty() {
            consecutive_blanks += 1;
            if consecutive_blanks <= MAX_CONSECUTIVE_BLANKS {
                result.push('\n');
                total_chars += 1;
            }
            continue;
        }

        consecutive_blanks = 0;

        // Skip lines that are just progress indicators
        if is_progress_line(&processed) {
            continue;
        }

        // Truncate long lines
        let final_line = if processed.len() > MAX_LINE_LENGTH {
            // Find a safe truncation point (don't break in middle of UTF-8)
            let truncate_at = processed
                .char_indices()
                .take_while(|(i, _)| *i < MAX_LINE_LENGTH)
                .last()
                .map(|(i, c)| i + c.len_utf8())
                .unwrap_or(MAX_LINE_LENGTH);
            format!("{}... [truncated]", &processed[..truncate_at])
        } else {
            processed
        };

        // Add to result
        if !result.is_empty() && !result.ends_with('\n') {
            result.push('\n');
            total_chars += 1;
        }

        let line_len = final_line.len();
        result.push_str(&final_line);
        total_chars += line_len;
    }

    // Add truncation notice if needed
    if truncated {
        result.push_str("\n... [output truncated]");
    }

    result.trim().to_string()
}

/// Process a single line of output
fn process_line(line: &str) -> String {
    let mut result = line.to_string();

    // Strip ANSI escape codes
    result = get_ansi_regex().replace_all(&result, "").to_string();

    // Handle carriage returns (keep only content after last \r)
    if let Some(pos) = result.rfind('\r') {
        result = result[pos + 1..].to_string();
    }

    // Remove progress bars
    result = get_progress_bar_regex()
        .replace_all(&result, "[progress]")
        .to_string();

    // Collapse repeated characters (like ====== or ------)
    result = collapse_repeated_chars(&result);

    // Trim trailing whitespace
    result.trim_end().to_string()
}

/// Check if a line is primarily a progress indicator
fn is_progress_line(line: &str) -> bool {
    let trimmed = line.trim();

    // Empty or very short lines aren't progress
    if trimmed.len() < 3 {
        return false;
    }

    // Common progress patterns from package managers (apt, dpkg, etc.)
    // Matches: "Reading package lists... 50%", "Building dependency tree... Done", 
    // "Fetched 126 kB in 1s", "0% [Working]", "Hit:1 https://...", "Get:6 http://..."
    let package_progress_patterns = [
        "Reading package lists",
        "Building dependency tree",
        "Reading state information",
        "Calculating upgrade",
        "Fetched ",
        "0% [",
        "Hit:",
        "Get:",
        "[Working]",
        "[Waiting for headers]",
        "[Connecting to",
        "[Connected to",
        "% [",
    ];
    
    if package_progress_patterns.iter().any(|p| trimmed.contains(p)) {
        return true;
    }

    // Lines with percentage progress (e.g., "50%", "Reading... 30%")
    // Check for pattern: digits followed by %
    let has_percentage = {
        let bytes = trimmed.as_bytes();
        bytes.windows(2).any(|w| {
            w[0].is_ascii_digit() && w[1] == b'%'
        })
    };
    
    if has_percentage {
        // Check if line is dominated by progress bar characters or percentage
        let progress_chars: usize = trimmed
            .chars()
            .filter(|c| matches!(c, '█' | '▓' | '▒' | '░' | '■' | '□' | '=' | '-' | '#' | '>' | '<' | '[' | ']'))
            .count();
        
        // Either has progress bar chars or is a simple percentage line
        if progress_chars > 0 || trimmed.ends_with('%') {
            return true;
        }
    }

    // Lines that are mostly percentage or progress with bar characters
    let progress_indicators = ["ETA", "eta", "remaining", "elapsed"];
    let has_progress_indicator = progress_indicators.iter().any(|p| trimmed.contains(p));

    // Check if line is dominated by progress bar characters
    let progress_chars: usize = trimmed
        .chars()
        .filter(|c| matches!(c, '█' | '▓' | '▒' | '░' | '■' | '□' | '=' | '-' | '#' | '>' | '<'))
        .count();

    let is_mostly_progress = progress_chars > trimmed.len() / 2;

    // Lines like "50% [=====>    ]" or "Downloading: 50%"
    has_progress_indicator && is_mostly_progress
}

/// Maximum characters to keep in old tool results
const MAX_OLD_TOOL_RESULT_LENGTH: usize = 300;

/// Maximum characters to keep in old assistant messages
const MAX_OLD_ASSISTANT_LENGTH: usize = 400;

/// Regex to match hana-ui code blocks
static HANA_UI_REGEX: OnceLock<Regex> = OnceLock::new();

fn get_hana_ui_regex() -> &'static Regex {
    HANA_UI_REGEX.get_or_init(|| {
        Regex::new(r"```hana-ui[\s\S]*?```").unwrap()
    })
}

/// Strip hana-ui blocks from content (they're rendered separately in the UI)
fn strip_ui_blocks(content: &str) -> String {
    get_hana_ui_regex().replace_all(content, "[UI component]").to_string()
}

/// Optimize message history by truncating old tool results and assistant messages
/// 
/// This keeps recent messages (last N) intact but truncates older messages
/// to reduce token usage. UI components are stripped from old assistant messages.
pub fn optimize_message_history(
    messages: &mut Vec<crate::agent::types::Message>,
    keep_recent: usize,
) {
    use crate::agent::types::Message;
    
    let total = messages.len();
    if total <= keep_recent {
        return;
    }
    
    // Don't truncate recent messages
    let truncate_before = total.saturating_sub(keep_recent);
    
    for (i, msg) in messages.iter_mut().enumerate() {
        if i >= truncate_before {
            break;
        }
        
        match msg {
            // Truncate old tool results aggressively
            Message::ToolResult(tool_result) => {
                if tool_result.content.len() > MAX_OLD_TOOL_RESULT_LENGTH {
                    let truncate_at = tool_result.content
                        .char_indices()
                        .take_while(|(i, _)| *i < MAX_OLD_TOOL_RESULT_LENGTH)
                        .last()
                        .map(|(i, c)| i + c.len_utf8())
                        .unwrap_or(MAX_OLD_TOOL_RESULT_LENGTH);
                    
                    tool_result.content = format!(
                        "{}... [truncated]",
                        &tool_result.content[..truncate_at]
                    );
                }
            }
            // Truncate old assistant messages and strip UI components
            Message::Assistant(assistant) => {
                if let Some(ref mut content) = assistant.content {
                    // First, strip UI blocks (they're rendered in the UI, not needed in history)
                    *content = strip_ui_blocks(content);
                    
                    // Then truncate if still too long
                    if content.len() > MAX_OLD_ASSISTANT_LENGTH {
                        let truncate_at = content
                            .char_indices()
                            .take_while(|(i, _)| *i < MAX_OLD_ASSISTANT_LENGTH)
                            .last()
                            .map(|(i, c)| i + c.len_utf8())
                            .unwrap_or(MAX_OLD_ASSISTANT_LENGTH);
                        
                        *content = format!(
                            "{}... [response truncated]",
                            &content[..truncate_at]
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_strip_ansi() {
        let input = "\x1b[32mgreen text\x1b[0m normal";
        let output = optimize_output(input);
        assert_eq!(output, "green text normal");
    }

    #[test]
    fn test_collapse_blank_lines() {
        let input = "line1\n\n\n\n\nline2";
        let output = optimize_output(input);
        assert_eq!(output, "line1\n\nline2");
    }

    #[test]
    fn test_truncate_long_line() {
        let input = "x".repeat(600);
        let output = optimize_output(&input);
        assert!(output.contains("[truncated]"));
        assert!(output.len() < 600);
    }

    #[test]
    fn test_progress_bar_removal() {
        let input = "Downloading [████████████████████] 100%";
        let output = optimize_output(input);
        assert!(output.contains("[progress]"));
    }

    #[test]
    fn test_carriage_return() {
        let input = "old text\rnew text";
        let output = optimize_output(input);
        assert_eq!(output, "new text");
    }
    
    #[test]
    fn test_apt_progress_filtering() {
        let input = "Reading package lists... 0%\nReading package lists... 50%\nReading package lists... Done\nActual content here";
        let output = optimize_output(input);
        // Progress lines should be filtered
        assert!(!output.contains("0%"));
        assert!(!output.contains("50%"));
        // But "Done" is kept (or the actual content)
        assert!(output.contains("Actual content here") || output.contains("Done"));
    }
}
