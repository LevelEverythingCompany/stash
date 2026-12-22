use serde::{Deserialize, Serialize};

const RAW_UPDATER_CONFIG: &str = include_str!("../updater.config.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterConfig {
    pub enabled: bool,
    pub pubkey: String,
    pub endpoints: Vec<String>,
}

pub fn is_placeholder_or_empty(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return true;
    }
    let upper = trimmed.to_ascii_uppercase();
    upper.contains("REPLACE_WITH")
        || upper.contains("PLACEHOLDER")
        || upper.contains("TODO")
        || upper.contains("YOUR_")
}

pub fn is_valid_updater_pubkey(pubkey: &str) -> bool {
    if is_placeholder_or_empty(pubkey) {
        return false;
    }
    let compact: String = pubkey.chars().filter(|c| !c.is_whitespace()).collect();
    compact.len() >= 32
        && compact
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '='))
}

pub fn is_valid_https_update_endpoint(url: &str) -> bool {
    if is_placeholder_or_empty(url) {
        return false;
    }
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("https://")
        && trimmed.len() > "https://a.bc".len()
        && !lower.contains("example.com")
        && !lower.contains("localhost")
        && !lower.contains("127.0.0.1")
}

impl UpdaterConfig {
    pub fn embedded() -> Self {
        serde_json::from_str(RAW_UPDATER_CONFIG)
            .expect("src-tauri/updater.config.json must be valid UpdaterConfig JSON")
    }

    /// Returns `true` ONLY when `enabled` is explicitly switched on AND both a non-placeholder
    /// public key and at least one real `https://` update URL have been filled in.
    /// Whenever this returns `false`, the app never initializes the updater plugin and never
    /// contacts any server.
    pub fn can_activate(&self) -> bool {
        self.enabled
            && is_valid_updater_pubkey(&self.pubkey)
            && !self.endpoints.is_empty()
            && self
                .endpoints
                .iter()
                .all(|e| is_valid_https_update_endpoint(e))
    }
}

pub fn attach_updater_if_configured<R: tauri::Runtime>(
    builder: tauri::Builder<R>,
) -> tauri::Builder<R> {
    let cfg = UpdaterConfig::embedded();
    if !cfg.can_activate() {
        return builder;
    }

    #[cfg(feature = "updater")]
    {
        let parsed_urls: std::result::Result<Vec<tauri::Url>, _> = cfg
            .endpoints
            .iter()
            .map(|raw| raw.trim().parse::<tauri::Url>())
            .collect();
        if parsed_urls.is_ok() {
            return builder.plugin(
                tauri_plugin_updater::Builder::new()
                    .pubkey(cfg.pubkey.trim())
                    .build(),
            );
        }
        builder
    }

    #[cfg(not(feature = "updater"))]
    {
        builder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_updater_config_is_strictly_off_and_cannot_activate_without_key_and_https_url() {
        let shipped = UpdaterConfig::embedded();
        assert!(!shipped.enabled, "shipped updater must be disabled by default");
        assert!(
            !shipped.can_activate(),
            "shipped updater with placeholder key/URL must never activate"
        );

        let synthetic_b64 = "A".repeat(44);
        let real_looking_https = "https://updates.pocketperch-app.org/latest.json".to_string();

        // Missing enabled flag stays OFF
        assert!(!UpdaterConfig {
            enabled: false,
            pubkey: synthetic_b64.clone(),
            endpoints: vec![real_looking_https.clone()],
        }
        .can_activate());

        // Placeholder or empty key stays OFF even if enabled = true
        for bad_key in ["", "   ", "REPLACE_WITH_TAURI_UPDATER_PUBLIC_KEY", "short"] {
            assert!(!UpdaterConfig {
                enabled: true,
                pubkey: bad_key.to_string(),
                endpoints: vec![real_looking_https.clone()],
            }
            .can_activate());
        }

        // Placeholder, empty, non-HTTPS, localhost, or example.com endpoint stays OFF
        for bad_url in [
            "",
            "REPLACE_WITH_HTTPS_UPDATER_JSON_URL",
            "http://updates.pocketperch-app.org/latest.json",
            "https://example.com/latest.json",
            "https://localhost:8443/latest.json",
        ] {
            assert!(!UpdaterConfig {
                enabled: true,
                pubkey: synthetic_b64.clone(),
                endpoints: vec![bad_url.to_string()],
            }
            .can_activate());
        }

        assert!(!UpdaterConfig {
            enabled: true,
            pubkey: synthetic_b64.clone(),
            endpoints: Vec::new(),
        }
        .can_activate());

        // Only activates when enabled + valid non-placeholder base64 pubkey + real HTTPS URL
        assert!(UpdaterConfig {
            enabled: true,
            pubkey: synthetic_b64,
            endpoints: vec![real_looking_https],
        }
        .can_activate());
    }
}
