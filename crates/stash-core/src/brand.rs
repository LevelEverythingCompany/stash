use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const RAW_BRAND_JSON: &str = include_str!("../../../brand.json");

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyDataDirSpec {
    pub qualifier: String,
    pub organization: String,
    pub application: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrandConfig {
    pub app_name: String,
    pub tagline: String,
    pub window_title: String,
    pub mascot_name: String,
    pub mascot_species: String,
    pub ai_helper_key: String,
    pub mcp_binary_stem: String,
    pub mcp_server_info_name: String,
    pub data_dir_qualifier: String,
    pub data_dir_organization: String,
    pub data_dir_application: String,
    pub legacy_data_dirs: Vec<LegacyDataDirSpec>,
}

static BRAND_INSTANCE: OnceLock<BrandConfig> = OnceLock::new();

/// Returns the single-source brand configuration compiled directly from root `brand.json`.
pub fn brand() -> &'static BrandConfig {
    BRAND_INSTANCE.get_or_init(|| {
        serde_json::from_str(RAW_BRAND_JSON)
            .expect("root brand.json must match BrandConfig schema")
    })
}
