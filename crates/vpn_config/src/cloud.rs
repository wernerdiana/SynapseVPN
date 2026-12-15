use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct CloudConfig {
    pub hetzner_token: Option<String>,
    pub digitalocean_token: Option<String>,
}