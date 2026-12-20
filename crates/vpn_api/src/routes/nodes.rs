use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vpn_domain::node::{NodeStatus, VpnNode};

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct CreateNodeRequest {
    pub name: String,
    pub country_code: String,
    pub ip_address: String,
    pub port: u16,
    pub capacity: usize,
}

#[derive(Serialize)]
pub struct NodeResponse {
    pub id: Uuid,
    pub name: String,
    pub country_code: String,
    pub ip_address: String,
    pub port: u16,
    pub capacity: usize,
    pub current_load: usize,
    pub status: &'static str,
}

impl From<VpnNode> for NodeResponse {
    fn from(n: VpnNode) -> Self {
        let status = match n.status {
            NodeStatus::Online => "online",
            NodeStatus::Offline => "offline",
            NodeStatus::Maintenance => "maintenance",
        };
        Self {
            id: n.id,
            name: n.name,
            country_code: n.country_code,
            ip_address: n.ip_address,
            port: n.port,
            capacity: n.capacity,
            current_load: n.current_load,
            status,
        }
    }
}

pub async fn list_active_nodes(
    State(state): State<AppState>,
) -> Result<Json<Vec<NodeResponse>>, ApiError> {
    let nodes = state.node_repo.get_active_nodes().await?;
    Ok(Json(nodes.into_iter().map(NodeResponse::from).collect()))
}

pub async fn create_node(
    State(state): State<AppState>,
    Json(req): Json<CreateNodeRequest>,
) -> Result<(StatusCode, Json<NodeResponse>), ApiError> {
    let node = VpnNode::new(
        req.name,
        req.country_code,
        req.ip_address,
        req.port,
        req.capacity,
    );
    state.node_repo.save(&node).await?;
    Ok((StatusCode::CREATED, Json(NodeResponse::from(node))))
}
