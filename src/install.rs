//! One-click MCP install: writes Scaena into each AI client's config.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;

pub fn exe_path() -> PathBuf {
    std::env::current_exe().and_then(|p| p.canonicalize()).unwrap_or_else(|_| PathBuf::from("scaena"))
}

fn server_entry() -> Value {
    json!({ "command": exe_path().to_string_lossy(), "args": ["mcp"] })
}

/// JSON snippet users can paste into any MCP client.
pub fn config_snippet() -> String {
    serde_json::to_string_pretty(&json!({ "mcpServers": { "scaena": server_entry() } })).unwrap()
}

pub fn claude_desktop_config() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    { dirs::home_dir().map(|h| h.join("Library/Application Support/Claude/claude_desktop_config.json")) }
    #[cfg(target_os = "windows")]
    { dirs::config_dir().map(|d| d.join("Claude/claude_desktop_config.json")) }
    #[cfg(all(unix, not(target_os = "macos")))]
    { dirs::config_dir().map(|d| d.join("Claude/claude_desktop_config.json")) }
}

pub fn claude_desktop_installed() -> bool {
    let Some(p) = claude_desktop_config() else { return false };
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .map(|v| v["mcpServers"]["scaena"]["command"].as_str() == Some(&*exe_path().to_string_lossy()))
        .unwrap_or(false)
}

pub fn install_claude_desktop() -> Result<String, String> {
    let path = claude_desktop_config().ok_or("could not find the Claude Desktop config folder")?;
    let mut root: Value = match std::fs::read_to_string(&path) {
        Ok(t) if !t.trim().is_empty() => serde_json::from_str(&t)
            .map_err(|e| format!("{} is not valid JSON ({e}); fix it first, nothing was changed", path.display()))?,
        _ => json!({}),
    };
    if !root.is_object() {
        return Err(format!("{} is not a JSON object; nothing was changed", path.display()));
    }
    if !root["mcpServers"].is_object() {
        root["mcpServers"] = json!({});
    }
    root["mcpServers"]["scaena"] = server_entry();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    if path.exists() {
        let _ = std::fs::copy(&path, path.with_extension("json.scaena-backup"));
    }
    std::fs::write(&path, serde_json::to_string_pretty(&root).unwrap()).map_err(|e| e.to_string())?;
    Ok("Added to Claude Desktop. Fully quit and reopen Claude Desktop to load it.".into())
}

pub fn claude_code_available() -> bool {
    Command::new("claude").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

pub fn install_claude_code() -> Result<String, String> {
    let exe = exe_path();
    let _ = Command::new("claude").args(["mcp", "remove", "--scope", "user", "scaena"]).output();
    let out = Command::new("claude")
        .args(["mcp", "add", "--scope", "user", "scaena", "--"])
        .arg(&exe)
        .arg("mcp")
        .output()
        .map_err(|e| format!("could not run `claude`: {e}"))?;
    if out.status.success() {
        Ok("Added to Claude Code (user scope). Start a new session to use it.".into())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}
