use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct TunnelConfig {
    pub bind_address: String,
    pub default_port: u16,
}