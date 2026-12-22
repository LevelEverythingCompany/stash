use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chrono::Utc;
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{Result, StashError, MSG_AI_START_FAILED, MSG_CLAUDE_NOT_INSTALLED};

/// The name this app's helper is listed under in Claude's settings today.
/// Runtime callers use `current_ai_helper_key()` (sourced from root `brand.json`), which
/// matches `CLAUDE_SERVER_KEY` today and updates automatically on a future rename.
pub const CLAUDE_SERVER_KEY: &str = "stash-notebook";

/// Returns the active AI helper key from `brand.json`.
pub fn current_ai_helper_key() -> &'static str {
    &crate::brand::brand().ai_helper_key
}

/// True when a helper entry launches this app's own memory server binary (`stash-mcp`).
pub fn is_our_entry(entry: &Value) -> bool {
    let expected_stem = crate::brand::brand().mcp_binary_stem.to_ascii_lowercase();
    entry
        .get("command")
        .and_then(|c| c.as_str())
        .and_then(|c| Path::new(c).file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()))
        .map(|stem| stem == "stash-mcp" || stem == expected_stem)
        .unwrap_or(false)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiAppId {
    ClaudeDesktop,
    LmStudio,
    Cursor,
}

impl AiAppId {
    pub const ALL_ONE_CLICK: [AiAppId; 3] = [
        AiAppId::ClaudeDesktop,
        AiAppId::LmStudio,
        AiAppId::Cursor,
    ];

    pub fn parse(raw: &str) -> Result<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "claude" | "claude_desktop" | "claudedesktop" => Ok(Self::ClaudeDesktop),
            "lm_studio" | "lmstudio" | "lm-studio" => Ok(Self::LmStudio),
            "cursor" => Ok(Self::Cursor),
            _ => Err(StashError::InvalidInput(
                "Please choose a supported desktop AI app.".into(),
            )),
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            Self::ClaudeDesktop => "Claude Desktop",
            Self::LmStudio => "LM Studio",
            Self::Cursor => "Cursor",
        }
    }

    pub fn short_name(&self) -> &'static str {
        match self {
            Self::ClaudeDesktop => "Claude",
            Self::LmStudio => "LM Studio",
            Self::Cursor => "Cursor",
        }
    }

    pub fn subtitle(&self) -> &'static str {
        match self {
            Self::ClaudeDesktop => {
                "Connect with one click so Claude can read, remember, and check your notebook automatically."
            }
            Self::LmStudio => {
                "Run private local AI models on your computer and let them read your notebook with one click."
            }
            Self::Cursor => {
                "Let Cursor's desktop AI assistant check your notebook notes and honesty labels with one click."
            }
        }
    }

    pub fn not_installed_message(&self) -> String {
        match self {
            Self::ClaudeDesktop => MSG_CLAUDE_NOT_INSTALLED.to_string(),
            Self::LmStudio => {
                "LM Studio does not appear to be installed on this computer yet. Install and open LM Studio once first, then click Connect to LM Studio."
                    .to_string()
            }
            Self::Cursor => {
                "Cursor does not appear to be installed on this computer yet. Install and open Cursor once first, then click Connect to Cursor."
                    .to_string()
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAppConnectionStatus {
    pub app_id: AiAppId,
    pub app_name: String,
    pub short_name: String,
    pub subtitle: String,
    pub connected: bool,
    pub installed: bool,
    pub backup_created: bool,
    pub status_message: String,
    pub ai_helper_ready: bool,
    pub ai_helper_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeConnectionStatus {
    pub connected: bool,
    pub claude_installed: bool,
    pub backup_created: bool,
    pub status_message: String,
    pub ai_helper_ready: bool,
    pub ai_helper_message: Option<String>,
}

impl From<AiAppConnectionStatus> for ClaudeConnectionStatus {
    fn from(s: AiAppConnectionStatus) -> Self {
        Self {
            connected: s.connected,
            claude_installed: s.installed,
            backup_created: s.backup_created,
            status_message: s.status_message,
            ai_helper_ready: s.ai_helper_ready,
            ai_helper_message: s.ai_helper_message,
        }
    }
}

/// Finds the OS-standard configuration path for a supported desktop AI app at runtime.
pub fn default_ai_app_config_path(app: AiAppId) -> Result<PathBuf> {
    match app {
        AiAppId::ClaudeDesktop => default_claude_config_path(),
        AiAppId::LmStudio => {
            #[cfg(debug_assertions)]
            if let Ok(override_path) = std::env::var("STASH_LMSTUDIO_CONFIG") {
                let trimmed = override_path.trim();
                if !trimmed.is_empty() {
                    return Ok(PathBuf::from(trimmed));
                }
            }
            let base = BaseDirs::new().ok_or_else(|| {
                StashError::InvalidInput(
                    "Could not locate your system application settings folder.".into(),
                )
            })?;
            Ok(base.home_dir().join(".lmstudio").join("mcp.json"))
        }
        AiAppId::Cursor => {
            #[cfg(debug_assertions)]
            if let Ok(override_path) = std::env::var("STASH_CURSOR_CONFIG") {
                let trimmed = override_path.trim();
                if !trimmed.is_empty() {
                    return Ok(PathBuf::from(trimmed));
                }
            }
            let base = BaseDirs::new().ok_or_else(|| {
                StashError::InvalidInput(
                    "Could not locate your system application settings folder.".into(),
                )
            })?;
            Ok(base.home_dir().join(".cursor").join("mcp.json"))
        }
    }
}

/// Finds the OS-standard Claude Desktop configuration path at runtime.
pub fn default_claude_config_path() -> Result<PathBuf> {
    // Test-only redirect to a throwaway settings file. Compiled into development and test
    // builds only, so an installed release build always uses Claude's real settings path.
    #[cfg(debug_assertions)]
    if let Ok(override_path) = std::env::var("STASH_CLAUDE_CONFIG") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }

    let base = BaseDirs::new().ok_or_else(|| {
        StashError::InvalidInput("Could not locate your system application settings folder.".into())
    })?;

    #[cfg(target_os = "macos")]
    {
        Ok(base
            .home_dir()
            .join("Library")
            .join("Application Support")
            .join("Claude")
            .join("claude_desktop_config.json"))
    }

    #[cfg(target_os = "windows")]
    {
        Ok(base
            .config_dir()
            .join("Claude")
            .join("claude_desktop_config.json"))
    }

    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    {
        Ok(base
            .config_dir()
            .join("Claude")
            .join("claude_desktop_config.json"))
    }
}

/// Resolves the native `stash-mcp` binary path shipped alongside the desktop app
/// (or built in the local Cargo workspace during development).
pub fn resolve_mcp_binary_path() -> PathBuf {
    let bin_name = if cfg!(windows) {
        "stash-mcp.exe"
    } else {
        "stash-mcp"
    };

    if let Ok(current) = std::env::current_exe() {
        if let Some(dir) = current.parent() {
            let direct = dir.join(bin_name);
            if direct.exists() {
                return direct;
            }
            // During Tauri dev/tests, current_exe may be in target/debug/deps or target/debug
            if let Some(parent) = dir.parent() {
                let sibling = parent.join(bin_name);
                if sibling.exists() {
                    return sibling;
                }
            }
        }
    }

    // Fallback to release or debug build in workspace target dir
    for candidate in [
        PathBuf::from("target").join("release").join(bin_name),
        PathBuf::from("target").join("debug").join(bin_name),
    ] {
        if candidate.exists() {
            return candidate.canonicalize().unwrap_or(candidate);
        }
    }

    PathBuf::from(bin_name)
}

/// Verifies that the built-in AI helper binary (`stash-mcp`) exists and responds cleanly
/// to a local startup check against `sandbox_data_dir`.
pub fn verify_ai_helper_starts(server_binary: &Path, sandbox_data_dir: &Path) -> Result<()> {
    if !server_binary.is_file() {
        return Err(StashError::AiConnectionFailed(
            "Stash's built-in AI helper program could not be found, so the AI connection cannot start. Reinstalling Stash will fix this right away."
                .to_string(),
        ));
    }

    let _ = fs::create_dir_all(sandbox_data_dir);
    let mut child = Command::new(server_binary)
        .env("STASH_DATA_DIR", sandbox_data_dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| StashError::AiConnectionFailed(MSG_AI_START_FAILED.to_string()))?;

    let mut ok = false;
    if let Some(mut stdin) = child.stdin.take() {
        let ping = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\",\"params\":{}}\n";
        if stdin.write_all(ping.as_bytes()).is_ok() && stdin.flush().is_ok() {
            drop(stdin);
            if let Some(stdout) = child.stdout.take() {
                let mut reader = BufReader::new(stdout);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() && line.contains("\"result\"") {
                    ok = true;
                }
            }
        }
    }

    let _ = child.wait();
    if !ok {
        return Err(StashError::AiConnectionFailed(MSG_AI_START_FAILED.to_string()));
    }
    Ok(())
}

pub fn check_claude_status_at(config_path: &Path) -> ClaudeConnectionStatus {
    check_claude_status_at_with_key(config_path, current_ai_helper_key())
}

pub fn check_claude_status_at_with_key(
    config_path: &Path,
    server_key: &str,
) -> ClaudeConnectionStatus {
    let claude_dir_exists = config_path
        .parent()
        .map(|p| p.exists())
        .unwrap_or(false);

    if !config_path.exists() {
        return ClaudeConnectionStatus {
            connected: false,
            claude_installed: claude_dir_exists,
            backup_created: false,
            status_message: if claude_dir_exists {
                "Claude is ready to connect with one click.".to_string()
            } else {
                MSG_CLAUDE_NOT_INSTALLED.to_string()
            },
            ai_helper_ready: true,
            ai_helper_message: None,
        };
    }

    let Ok(raw) = fs::read_to_string(config_path) else {
        return ClaudeConnectionStatus {
            connected: false,
            claude_installed: true,
            backup_created: false,
            status_message: "Could not read Claude settings right now.".to_string(),
            ai_helper_ready: true,
            ai_helper_message: None,
        };
    };

    let parsed = serde_json::from_str::<Value>(&raw).ok();
    let servers_obj = parsed
        .as_ref()
        .and_then(|v| v.get("mcpServers"))
        .and_then(|s| s.as_object());

    let connected = servers_obj
        .and_then(|s| s.get(server_key))
        .map(is_our_entry)
        .unwrap_or(false);

    let has_older_our_key = !connected
        && servers_obj
            .map(|s| s.iter().any(|(k, v)| k != server_key && is_our_entry(v)))
            .unwrap_or(false);

    ClaudeConnectionStatus {
        connected,
        claude_installed: true,
        backup_created: false,
        status_message: if connected {
            "Connected! Close and reopen Claude once if it was already running.".to_string()
        } else if has_older_our_key {
            "Click Connect to refresh your Claude connection.".to_string()
        } else {
            "Claude is ready to connect with one click.".to_string()
        },
        ai_helper_ready: true,
        ai_helper_message: None,
    }
}

pub fn check_claude_and_helper_status(
    config_path: &Path,
    server_binary: &Path,
    sandbox_data_dir: &Path,
) -> ClaudeConnectionStatus {
    let mut status = check_claude_status_at(config_path);
    match verify_ai_helper_starts(server_binary, sandbox_data_dir) {
        Ok(()) => {
            status.ai_helper_ready = true;
            status.ai_helper_message = Some("AI helper is ready on this computer.".to_string());
        }
        Err(err) => {
            status.ai_helper_ready = false;
            status.ai_helper_message = Some(err.friendly_message());
        }
    }
    status
}

fn backup_config_if_exists(config_path: &Path) -> Result<Option<PathBuf>> {
    if !config_path.exists() {
        return Ok(None);
    }
    let stem = config_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("config");
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let backup_name = format!("{stem}.backup-{stamp}.json");
    let backup_path = config_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(backup_name);
    fs::copy(config_path, &backup_path)?;
    Ok(Some(backup_path))
}

pub fn check_ai_app_status_at(app: AiAppId, config_path: &Path) -> AiAppConnectionStatus {
    check_ai_app_status_at_with_key(app, config_path, current_ai_helper_key())
}

pub fn check_ai_app_status_at_with_key(
    app: AiAppId,
    config_path: &Path,
    server_key: &str,
) -> AiAppConnectionStatus {
    let dir_exists = config_path
        .parent()
        .map(|p| p.exists())
        .unwrap_or(false);
    let short = app.short_name();

    if !config_path.exists() {
        return AiAppConnectionStatus {
            app_id: app,
            app_name: app.display_name().to_string(),
            short_name: short.to_string(),
            subtitle: app.subtitle().to_string(),
            connected: false,
            installed: dir_exists,
            backup_created: false,
            status_message: if dir_exists {
                format!("{short} is ready to connect with one click.")
            } else {
                app.not_installed_message()
            },
            ai_helper_ready: true,
            ai_helper_message: None,
        };
    }

    let Ok(raw) = fs::read_to_string(config_path) else {
        return AiAppConnectionStatus {
            app_id: app,
            app_name: app.display_name().to_string(),
            short_name: short.to_string(),
            subtitle: app.subtitle().to_string(),
            connected: false,
            installed: true,
            backup_created: false,
            status_message: format!("Could not read {short} settings right now."),
            ai_helper_ready: true,
            ai_helper_message: None,
        };
    };

    let parsed = serde_json::from_str::<Value>(&raw).ok();
    let servers_obj = parsed
        .as_ref()
        .and_then(|v| v.get("mcpServers"))
        .and_then(|s| s.as_object());

    let connected = servers_obj
        .and_then(|s| s.get(server_key))
        .map(is_our_entry)
        .unwrap_or(false);

    let has_older_our_key = !connected
        && servers_obj
            .map(|s| s.iter().any(|(k, v)| k != server_key && is_our_entry(v)))
            .unwrap_or(false);

    AiAppConnectionStatus {
        app_id: app,
        app_name: app.display_name().to_string(),
        short_name: short.to_string(),
        subtitle: app.subtitle().to_string(),
        connected,
        installed: true,
        backup_created: false,
        status_message: if connected {
            format!("Connected! Close and reopen {short} once if it was already running.")
        } else if has_older_our_key {
            format!("Click Connect to refresh your {short} connection.")
        } else {
            format!("{short} is ready to connect with one click.")
        },
        ai_helper_ready: true,
        ai_helper_message: None,
    }
}

pub fn connect_ai_app_at(
    app: AiAppId,
    config_path: &Path,
    server_binary: &Path,
) -> Result<AiAppConnectionStatus> {
    connect_ai_app_at_with_key(app, config_path, server_binary, current_ai_helper_key())
}

pub fn connect_ai_app_at_with_key(
    app: AiAppId,
    config_path: &Path,
    server_binary: &Path,
    server_key: &str,
) -> Result<AiAppConnectionStatus> {
    let app_name = &crate::brand::brand().app_name;
    let short = app.short_name();
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut root: Map<String, Value> = if config_path.exists() {
        let raw = fs::read_to_string(config_path)?;
        if raw.trim().is_empty() {
            Map::new()
        } else {
            let parsed: Value = serde_json::from_str(&raw).map_err(|_| {
                StashError::InvalidInput(format!(
                    "Your existing {short} settings file could not be read cleanly, so {app_name} left it untouched for safety."
                ))
            })?;
            parsed.as_object().cloned().ok_or_else(|| {
                StashError::InvalidInput(format!(
                    "Your existing {short} settings file has an unexpected format, so {app_name} left it untouched."
                ))
            })?
        }
    } else {
        Map::new()
    };

    let servers_val = root
        .entry("mcpServers".to_string())
        .or_insert_with(|| Value::Object(Map::new()));

    let servers_map = servers_val.as_object_mut().ok_or_else(|| {
        StashError::InvalidInput(format!(
            "Could not safely merge into {short}'s helper list, so {app_name} left your file untouched."
        ))
    })?;

    if let Some(existing) = servers_map.get(server_key) {
        if !is_our_entry(existing) {
            return Err(StashError::InvalidInput(format!(
                "{short} already has a different helper using this app's name, so {app_name} left your settings untouched."
            )));
        }
    }

    let stale_our_keys: Vec<String> = servers_map
        .iter()
        .filter(|(k, v)| k.as_str() != server_key && is_our_entry(v))
        .map(|(k, _)| k.clone())
        .collect();

    let backup = backup_config_if_exists(config_path)?;

    for old_key in stale_our_keys {
        servers_map.remove(&old_key);
    }

    let mut stash_entry = Map::new();
    stash_entry.insert(
        "command".to_string(),
        Value::String(server_binary.to_string_lossy().to_string()),
    );
    stash_entry.insert("args".to_string(), Value::Array(Vec::new()));

    servers_map.insert(server_key.to_string(), Value::Object(stash_entry));

    let serialized = serde_json::to_string_pretty(&Value::Object(root))?;
    fs::write(config_path, format!("{serialized}\n"))?;

    Ok(AiAppConnectionStatus {
        app_id: app,
        app_name: app.display_name().to_string(),
        short_name: short.to_string(),
        subtitle: app.subtitle().to_string(),
        connected: true,
        installed: true,
        backup_created: backup.is_some(),
        status_message: if backup.is_some() {
            format!(
                "Connected! We saved a safety backup of your previous {short} settings first. Restart {short} once to start using your notebook."
            )
        } else {
            format!("Connected! Open (or restart) {short} to start using your notebook.")
        },
        ai_helper_ready: true,
        ai_helper_message: Some("AI helper is ready on this computer.".to_string()),
    })
}

pub fn connect_ai_app_checked_at(
    app: AiAppId,
    config_path: &Path,
    server_binary: &Path,
    sandbox_data_dir: &Path,
) -> Result<AiAppConnectionStatus> {
    let is_installed = config_path.exists()
        || config_path
            .parent()
            .map(|p| p.exists())
            .unwrap_or(false);
    if !is_installed {
        return Err(StashError::ClaudeNotInstalled(app.not_installed_message()));
    }
    verify_ai_helper_starts(server_binary, sandbox_data_dir)?;
    connect_ai_app_at(app, config_path, server_binary)
}

pub fn disconnect_ai_app_at(app: AiAppId, config_path: &Path) -> Result<AiAppConnectionStatus> {
    disconnect_ai_app_at_with_key(app, config_path, current_ai_helper_key())
}

pub fn disconnect_ai_app_at_with_key(
    app: AiAppId,
    config_path: &Path,
    _server_key: &str,
) -> Result<AiAppConnectionStatus> {
    let short = app.short_name();
    let not_connected = |installed: bool| AiAppConnectionStatus {
        app_id: app,
        app_name: app.display_name().to_string(),
        short_name: short.to_string(),
        subtitle: app.subtitle().to_string(),
        connected: false,
        installed,
        backup_created: false,
        status_message: format!("{short} is not connected."),
        ai_helper_ready: true,
        ai_helper_message: None,
    };

    if !config_path.exists() {
        return Ok(not_connected(false));
    }

    let raw = fs::read_to_string(config_path)?;
    let mut root: Value = serde_json::from_str(&raw)?;
    let our_keys: Vec<String> = root
        .get("mcpServers")
        .and_then(|s| s.as_object())
        .map(|servers| {
            servers
                .iter()
                .filter(|(_, v)| is_our_entry(v))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default();

    if our_keys.is_empty() {
        return Ok(not_connected(true));
    }

    let backup = backup_config_if_exists(config_path)?;
    if let Some(servers) = root.get_mut("mcpServers").and_then(|v| v.as_object_mut()) {
        for key in our_keys {
            servers.remove(&key);
        }
    }
    let serialized = serde_json::to_string_pretty(&root)?;
    fs::write(config_path, format!("{serialized}\n"))?;

    Ok(AiAppConnectionStatus {
        app_id: app,
        app_name: app.display_name().to_string(),
        short_name: short.to_string(),
        subtitle: app.subtitle().to_string(),
        connected: false,
        installed: true,
        backup_created: backup.is_some(),
        status_message: format!(
            "Disconnected from {short}. Your notebook memories are still safe here."
        ),
        ai_helper_ready: true,
        ai_helper_message: None,
    })
}

/// Builds a ready-to-copy settings block for apps whose configuration files are
/// deliberately left for the user to paste into (`"vscode"` or `"claude_code"`).
pub fn build_manual_ai_settings_snippet(target: &str, server_binary: &Path) -> Result<String> {
    let key = current_ai_helper_key();
    let cmd = server_binary.to_string_lossy().to_string();
    match target.trim().to_ascii_lowercase().as_str() {
        "vscode" | "vs_code" => {
            let mut server_obj = Map::new();
            server_obj.insert("type".to_string(), Value::String("stdio".to_string()));
            server_obj.insert("command".to_string(), Value::String(cmd));
            server_obj.insert("args".to_string(), Value::Array(Vec::new()));

            let mut servers = Map::new();
            servers.insert(key.to_string(), Value::Object(server_obj));

            let mut root = Map::new();
            root.insert("servers".to_string(), Value::Object(servers));

            Ok(serde_json::to_string_pretty(&Value::Object(root))?)
        }
        "claude_code" | "claudecode" => Ok(format!(
            "claude mcp add --transport stdio --scope user {key} -- \"{cmd}\""
        )),
        _ => Err(StashError::InvalidInput(
            "Please select Visual Studio Code or Claude Code.".into(),
        )),
    }
}

/// Safely backs up the existing Claude Desktop settings file and merges ONLY the active
/// AI helper key into `"mcpServers"`, preserving all other settings and servers.
/// If our helper was previously registered under an older key (identified by `is_our_entry`,
/// i.e. its command runs `stash-mcp`), that old entry is cleanly replaced by the current key.
/// Entries belonging to any other program are NEVER modified or removed.
pub fn connect_claude_at(config_path: &Path, server_binary: &Path) -> Result<ClaudeConnectionStatus> {
    connect_claude_at_with_key(config_path, server_binary, current_ai_helper_key())
}

pub fn connect_claude_at_with_key(
    config_path: &Path,
    server_binary: &Path,
    server_key: &str,
) -> Result<ClaudeConnectionStatus> {
    let app_name = &crate::brand::brand().app_name;
    if let Some(parent) = config_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut root: Map<String, Value> = if config_path.exists() {
        let raw = fs::read_to_string(config_path)?;
        if raw.trim().is_empty() {
            Map::new()
        } else {
            let parsed: Value = serde_json::from_str(&raw).map_err(|_| {
                StashError::InvalidInput(format!(
                    "Your existing Claude settings file could not be read cleanly, so {app_name} left it untouched for safety."
                ))
            })?;
            parsed.as_object().cloned().ok_or_else(|| {
                StashError::InvalidInput(format!(
                    "Your existing Claude settings file has an unexpected format, so {app_name} left it untouched."
                ))
            })?
        }
    } else {
        Map::new()
    };

    let servers_val = root
        .entry("mcpServers".to_string())
        .or_insert_with(|| Value::Object(Map::new()));

    let servers_map = servers_val.as_object_mut().ok_or_else(|| {
        StashError::InvalidInput(format!(
            "Could not safely merge into Claude's helper list, so {app_name} left your file untouched."
        ))
    })?;

    if let Some(existing) = servers_map.get(server_key) {
        if !is_our_entry(existing) {
            return Err(StashError::InvalidInput(format!(
                "Claude already has a different helper using this app's name, so {app_name} left your settings untouched."
            )));
        }
    }

    // Find any older key that points to OUR `stash-mcp` binary so a key rename replaces it cleanly.
    let stale_our_keys: Vec<String> = servers_map
        .iter()
        .filter(|(k, v)| k.as_str() != server_key && is_our_entry(v))
        .map(|(k, _)| k.clone())
        .collect();

    // Back up only once we know we are going to write.
    let backup = backup_config_if_exists(config_path)?;

    for old_key in stale_our_keys {
        servers_map.remove(&old_key);
    }

    let mut stash_entry = Map::new();
    stash_entry.insert(
        "command".to_string(),
        Value::String(server_binary.to_string_lossy().to_string()),
    );
    stash_entry.insert("args".to_string(), Value::Array(Vec::new()));

    servers_map.insert(server_key.to_string(), Value::Object(stash_entry));

    let serialized = serde_json::to_string_pretty(&Value::Object(root))?;
    fs::write(config_path, format!("{serialized}\n"))?;

    Ok(ClaudeConnectionStatus {
        connected: true,
        claude_installed: true,
        backup_created: backup.is_some(),
        status_message: if backup.is_some() {
            "Connected! We saved a safety backup of your previous Claude settings first. Restart Claude once to start using your notebook."
                .to_string()
        } else {
            "Connected! Open (or restart) Claude to start using your notebook.".to_string()
        },
        ai_helper_ready: true,
        ai_helper_message: Some("AI helper is ready on this computer.".to_string()),
    })
}

/// Full desktop Connect flow: checks that Claude Desktop is actually installed,
/// verifies that the `stash-mcp` AI helper starts and responds cleanly, and then
/// safely backs up and merges into Claude's settings.
pub fn connect_claude_checked_at(
    config_path: &Path,
    server_binary: &Path,
    sandbox_data_dir: &Path,
) -> Result<ClaudeConnectionStatus> {
    let claude_installed = config_path.exists()
        || config_path
            .parent()
            .map(|p| p.exists())
            .unwrap_or(false);
    if !claude_installed {
        return Err(StashError::ClaudeNotInstalled(
            MSG_CLAUDE_NOT_INSTALLED.to_string(),
        ));
    }
    verify_ai_helper_starts(server_binary, sandbox_data_dir)?;
    connect_claude_at(config_path, server_binary)
}

/// Safely removes only this app's own entry from Claude Desktop settings after backing up first.
/// An entry under the same name (or any other name) that launches some other program is never removed.
pub fn disconnect_claude_at(config_path: &Path) -> Result<ClaudeConnectionStatus> {
    disconnect_claude_at_with_key(config_path, current_ai_helper_key())
}

pub fn disconnect_claude_at_with_key(
    config_path: &Path,
    _server_key: &str,
) -> Result<ClaudeConnectionStatus> {
    let not_connected = |installed: bool| ClaudeConnectionStatus {
        connected: false,
        claude_installed: installed,
        backup_created: false,
        status_message: "Claude is not connected.".to_string(),
        ai_helper_ready: true,
        ai_helper_message: None,
    };

    if !config_path.exists() {
        return Ok(not_connected(false));
    }

    let raw = fs::read_to_string(config_path)?;
    let mut root: Value = serde_json::from_str(&raw)?;
    let our_keys: Vec<String> = root
        .get("mcpServers")
        .and_then(|s| s.as_object())
        .map(|servers| {
            servers
                .iter()
                .filter(|(_, v)| is_our_entry(v))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default();

    if our_keys.is_empty() {
        return Ok(not_connected(true));
    }

    let backup = backup_config_if_exists(config_path)?;
    if let Some(servers) = root.get_mut("mcpServers").and_then(|v| v.as_object_mut()) {
        for key in our_keys {
            servers.remove(&key);
        }
    }
    let serialized = serde_json::to_string_pretty(&root)?;
    fs::write(config_path, format!("{serialized}\n"))?;

    Ok(ClaudeConnectionStatus {
        connected: false,
        claude_installed: true,
        backup_created: backup.is_some(),
        status_message: "Disconnected from Claude. Your notebook memories are still safe here."
            .to_string(),
        ai_helper_ready: true,
        ai_helper_message: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn connect_claude_backs_up_and_merges_without_overwriting_existing_entries() {
        let tmp = TempDir::new().unwrap();
        let cfg = tmp.path().join("claude_desktop_config.json");
        let existing = serde_json::json!({
            "theme": "warm",
            "mcpServers": {
                "existing-helper": {
                    "command": "helper-bin",
                    "args": ["--flag"]
                }
            }
        });
        fs::write(&cfg, serde_json::to_string_pretty(&existing).unwrap()).unwrap();

        let status = connect_claude_at(&cfg, Path::new("stash-mcp.exe")).unwrap();
        assert!(status.connected);
        assert!(status.backup_created);

        // Verify a backup file was created alongside the config
        let backups: Vec<_> = fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".backup-"))
            .collect();
        assert_eq!(backups.len(), 1);

        // Verify original theme & existing-helper were preserved untouched
        let updated: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(updated["theme"], "warm");
        assert_eq!(updated["mcpServers"]["existing-helper"]["command"], "helper-bin");
        assert_eq!(updated["mcpServers"][CLAUDE_SERVER_KEY]["command"], "stash-mcp.exe");

        // Disconnect removes only our own entry
        let disconnected = disconnect_claude_at(&cfg).unwrap();
        assert!(!disconnected.connected);
        let after_disc: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert!(after_disc["mcpServers"].get(CLAUDE_SERVER_KEY).is_none());
        assert_eq!(after_disc["mcpServers"]["existing-helper"]["command"], "helper-bin");
    }

    #[test]
    fn another_helper_named_stash_is_never_touched() {
        let tmp = TempDir::new().unwrap();
        let cfg = tmp.path().join("claude_desktop_config.json");
        let existing = serde_json::json!({
            "mcpServers": {
                "stash": { "command": "python.exe", "args": ["other_memory_tool.py"] }
            }
        });
        fs::write(&cfg, serde_json::to_string_pretty(&existing).unwrap()).unwrap();

        // An unrelated "stash" helper does not count as connected
        assert!(!check_claude_status_at(&cfg).connected);

        // Connecting adds our own entry beside it, leaving it exactly as it was
        connect_claude_at(&cfg, Path::new("stash-mcp.exe")).unwrap();
        let updated: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(updated["mcpServers"]["stash"], existing["mcpServers"]["stash"]);
        assert!(check_claude_status_at(&cfg).connected);

        // Disconnecting removes only ours
        disconnect_claude_at(&cfg).unwrap();
        let after: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(after["mcpServers"]["stash"], existing["mcpServers"]["stash"]);
        assert!(after["mcpServers"].get(CLAUDE_SERVER_KEY).is_none());
    }

    #[test]
    fn a_foreign_entry_under_our_name_is_left_alone() {
        let tmp = TempDir::new().unwrap();
        let cfg = tmp.path().join("claude_desktop_config.json");
        let original = format!(
            "{{\"mcpServers\":{{\"{CLAUDE_SERVER_KEY}\":{{\"command\":\"someone-else.exe\"}}}}}}"
        );
        fs::write(&cfg, &original).unwrap();

        assert!(!check_claude_status_at(&cfg).connected);
        let err = connect_claude_at(&cfg, Path::new("stash-mcp.exe")).unwrap_err();
        assert!(matches!(err, StashError::InvalidInput(_)));
        disconnect_claude_at(&cfg).unwrap();

        assert_eq!(fs::read_to_string(&cfg).unwrap(), original);
        let backups = fs::read_dir(tmp.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".backup-"))
            .count();
        assert_eq!(backups, 0);
    }

    #[test]
    fn connect_claude_refuses_to_overwrite_corrupt_config() {
        let tmp = TempDir::new().unwrap();
        let cfg = tmp.path().join("claude_desktop_config.json");
        fs::write(&cfg, "{ not valid json").unwrap();

        let err = connect_claude_at(&cfg, Path::new("stash-mcp.exe")).unwrap_err();
        assert!(matches!(err, StashError::InvalidInput(_)));
        assert_eq!(fs::read_to_string(&cfg).unwrap(), "{ not valid json");
    }

    #[test]
    fn renaming_ai_helper_key_replaces_our_old_entry_and_never_touches_foreign_entries() {
        let tmp = TempDir::new().unwrap();
        let cfg = tmp.path().join("claude_desktop_config.json");
        let existing = serde_json::json!({
            "mcpServers": {
                "stash-notebook": {
                    "command": "stash-mcp.exe",
                    "args": []
                },
                "stash": {
                    "command": "python.exe",
                    "args": ["other_personal_helper.py"]
                },
                "weather-tool": {
                    "command": "node.exe",
                    "args": ["weather.js"]
                }
            }
        });
        fs::write(&cfg, serde_json::to_string_pretty(&existing).unwrap()).unwrap();

        // Simulate connecting after a future brand rename changes aiHelperKey to "pocketperch-notebook"
        let status =
            connect_claude_at_with_key(&cfg, Path::new("stash-mcp.exe"), "pocketperch-notebook")
                .unwrap();
        assert!(status.connected);
        assert!(status.backup_created);

        let updated: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert!(
            updated["mcpServers"].get("stash-notebook").is_none(),
            "our old stash-mcp entry must be replaced cleanly"
        );
        assert_eq!(
            updated["mcpServers"]["pocketperch-notebook"]["command"],
            "stash-mcp.exe"
        );
        // Unrelated helpers (including one literally named "stash"!) must never be touched
        assert_eq!(
            updated["mcpServers"]["stash"],
            existing["mcpServers"]["stash"]
        );
        assert_eq!(
            updated["mcpServers"]["weather-tool"],
            existing["mcpServers"]["weather-tool"]
        );
        assert!(check_claude_status_at_with_key(&cfg, "pocketperch-notebook").connected);

        // Disconnecting removes our renamed entry and still leaves every foreign entry untouched
        disconnect_claude_at_with_key(&cfg, "pocketperch-notebook").unwrap();
        let after: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
        assert!(after["mcpServers"].get("pocketperch-notebook").is_none());
        assert_eq!(after["mcpServers"]["stash"], existing["mcpServers"]["stash"]);
        assert_eq!(
            after["mcpServers"]["weather-tool"],
            existing["mcpServers"]["weather-tool"]
        );
    }

    #[test]
    fn lm_studio_and_cursor_follow_identical_backup_merge_and_foreign_entry_safety_rules() {
        let tmp = TempDir::new().unwrap();

        for (app, filename) in [
            (AiAppId::LmStudio, "lmstudio_mcp.json"),
            (AiAppId::Cursor, "cursor_mcp.json"),
        ] {
            let cfg_dir = tmp.path().join(app.short_name());
            fs::create_dir_all(&cfg_dir).unwrap();
            let cfg = cfg_dir.join(filename);

            let existing = serde_json::json!({
                "mcpServers": {
                    "stash": {
                        "command": "python.exe",
                        "args": ["my_other_stash.py"]
                    },
                    "local-search": {
                        "command": "node.exe",
                        "args": ["search.js"]
                    }
                }
            });
            fs::write(&cfg, serde_json::to_string_pretty(&existing).unwrap()).unwrap();

            // 1. Unrelated "stash" entry does not count as connected
            let initial = check_ai_app_status_at(app, &cfg);
            assert!(initial.installed);
            assert!(!initial.connected);

            // 2. Connect backs up first and merges "stash-notebook" beside existing entries
            let connected = connect_ai_app_at(app, &cfg, Path::new("stash-mcp.exe")).unwrap();
            assert!(connected.connected);
            assert!(connected.backup_created);

            let backups = fs::read_dir(&cfg_dir)
                .unwrap()
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().contains(".backup-"))
                .count();
            assert_eq!(backups, 1);

            let merged: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
            assert_eq!(
                merged["mcpServers"][CLAUDE_SERVER_KEY]["command"],
                "stash-mcp.exe"
            );
            assert_eq!(
                merged["mcpServers"]["stash"],
                existing["mcpServers"]["stash"]
            );
            assert_eq!(
                merged["mcpServers"]["local-search"],
                existing["mcpServers"]["local-search"]
            );

            // 3. Disconnect removes ONLY our stash-mcp entry
            let disc = disconnect_ai_app_at(app, &cfg).unwrap();
            assert!(!disc.connected);
            let after: Value = serde_json::from_str(&fs::read_to_string(&cfg).unwrap()).unwrap();
            assert!(after["mcpServers"].get(CLAUDE_SERVER_KEY).is_none());
            assert_eq!(after["mcpServers"]["stash"], existing["mcpServers"]["stash"]);

            // 4. Foreign entry under our own key is refused and never touched
            let foreign = format!(
                "{{\"mcpServers\":{{\"{CLAUDE_SERVER_KEY}\":{{\"command\":\"other-tool.exe\"}}}}}}"
            );
            fs::write(&cfg, &foreign).unwrap();
            assert!(!check_ai_app_status_at(app, &cfg).connected);
            assert!(connect_ai_app_at(app, &cfg, Path::new("stash-mcp.exe")).is_err());
            assert_eq!(fs::read_to_string(&cfg).unwrap(), foreign);

            // 5. Corrupt file is never overwritten
            fs::write(&cfg, "{ malformed").unwrap();
            assert!(connect_ai_app_at(app, &cfg, Path::new("stash-mcp.exe")).is_err());
            assert_eq!(fs::read_to_string(&cfg).unwrap(), "{ malformed");
        }

        // 6. Manual copy snippets for VS Code and Claude Code use our key and binary path cleanly
        let vs = build_manual_ai_settings_snippet("vscode", Path::new("stash-mcp.exe")).unwrap();
        let vs_val: Value = serde_json::from_str(&vs).unwrap();
        assert_eq!(vs_val["servers"][CLAUDE_SERVER_KEY]["command"], "stash-mcp.exe");
        assert_eq!(vs_val["servers"][CLAUDE_SERVER_KEY]["type"], "stdio");

        let cc =
            build_manual_ai_settings_snippet("claude_code", Path::new("stash-mcp.exe")).unwrap();
        assert!(cc.contains(CLAUDE_SERVER_KEY));
        assert!(cc.contains("stash-mcp.exe"));
    }
}
