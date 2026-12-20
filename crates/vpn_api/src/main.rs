mod error;
mod routes;
mod state;

use std::sync::Arc;
use axum::routing::{get, post};
use axum::Router;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use vpn_infra::database::{
    node_repository::PostgresNodeRepository,
    user_repository::PostgresUserRepository,
};

use crate::state::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432/synapse_vpn".to_string());
    let bind_addr = std::env::var("API_BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    let state = AppState {
        user_repo: Arc::new(PostgresUserRepository::new(pool.clone())),
        node_repo: Arc::new(PostgresNodeRepository::new(pool)),
    };

    let app = Router::new()
        .route("/health", get(routes::health::health_check))
        .route("/users", post(routes::users::create_user))
        .route("/users/{id}", get(routes::users::get_user_by_id))
        .route(
            "/nodes",
            get(routes::nodes::list_active_nodes).post(routes::nodes::create_node),
        )
        .with_state(state);

    let listener = TcpListener::bind(&bind_addr).await?;
    tracing::info!("SynapseVPN API listening on {}", bind_addr);
    axum::serve(listener, app).await?;

    Ok(())
}
