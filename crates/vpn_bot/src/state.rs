use std::sync::Arc;
use vpn_infra::database::{
    node_repository::PostgresNodeRepository,
    user_repository::PostgresUserRepository,
};

#[derive(Clone)]
pub struct BotState {
    pub user_repo: Arc<PostgresUserRepository>,
    pub node_repo: Arc<PostgresNodeRepository>,
}
