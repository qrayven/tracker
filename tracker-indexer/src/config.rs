use std::fs;
use std::net::SocketAddr;
use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub api: ApiConfig,
    pub clickhouse: ClickhouseConfig,
    #[serde(default)]
    pub networks: Vec<NetworkConfig>,
    #[serde(default)]
    pub subscriptions: Vec<SubscriptionSeed>,
}

impl Config {
    pub fn load_from_path(path: impl AsRef<Path>) -> anyhow::Result<Self> {
        let data = fs::read_to_string(path)?;
        let config: Self = serde_yaml::from_str(&data)?;
        Ok(config)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ApiConfig {
    #[serde(default = "ApiConfig::default_bind")]
    pub bind: SocketAddr,
    #[serde(default = "ApiConfig::default_cors")]
    pub cors_origins: Vec<String>,
}

impl ApiConfig {
    fn default_bind() -> SocketAddr {
        SocketAddr::from(([0, 0, 0, 0], 8080))
    }

    fn default_cors() -> Vec<String> {
        vec!["*".to_string()]
    }
}

impl Default for ApiConfig {
    fn default() -> Self {
        Self {
            bind: Self::default_bind(),
            cors_origins: Self::default_cors(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClickhouseConfig {
    pub url: String,
    #[serde(default = "ClickhouseConfig::default_database")]
    pub database: String,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default = "ClickhouseConfig::default_timeout_secs")]
    pub timeout_secs: u64,
}

impl ClickhouseConfig {
    fn default_database() -> String {
        "default".into()
    }

    const fn default_timeout_secs() -> u64 {
        10
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct NetworkConfig {
    pub name: String,
    pub checkpoint_url: String,
    #[serde(default)]
    pub package_versions: Vec<PackageVersionConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PackageVersionConfig {
    pub package: String,
    pub version: u64,
    #[serde(default)]
    pub address: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SubscriptionSeed {
    pub network: String,
    pub package: String,
    pub module: String,
    #[serde(default)]
    pub target: SubscriptionTargetSeed,
    #[serde(default)]
    pub owners: Vec<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default = "SubscriptionSeed::default_enabled")]
    pub enabled: bool,
}

impl SubscriptionSeed {
    const fn default_enabled() -> bool {
        true
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SubscriptionTargetSeed {
    Object,
    Event,
}

impl Default for SubscriptionTargetSeed {
    fn default() -> Self {
        Self::Object
    }
}

