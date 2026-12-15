pub mod database;
pub mod redis;
pub mod api;
pub mod tunnel;
pub mod cloud;

use serde::Deserialize;
use database::DatabaseConfig;
use redis::RedisConfig;
use api::ApiConfig;
use tunnel::TunnelConfig;
use cloud::CloudConfig;

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub database: DatabaseConfig,
    pub redis: RedisConfig,
    pub api: ApiConfig,
    pub tunnel: TunnelConfig,
    pub cloud: CloudConfig,
}

impl Settings {
    pub fn new() -> Result<Self, config::ConfigError> {
        dotenvy::dotenv().ok();
        
        let s = config::Config::builder()
            .add_source(config::Environment::with_prefix("SYNAPSE").separator("__"))
            .build()?;

        s.try_deserialize()
    }
}