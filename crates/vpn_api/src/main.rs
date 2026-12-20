mod error;
mod routes;
mod state;

use std::sync::Arc;
use axum::extract::{Request, State};
use axum::http::{header, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use vpn_infra::database::{
    node_repository::PostgresNodeRepository,
    user_repository::PostgresUserRepository,
};

use crate::state::AppState;

async fn bearer_auth(
    State(expected_key): State<Arc<String>>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let auth_header = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    match auth_header.and_then(|v| v.strip_prefix("Bearer ")) {
        Some(token) if token == expected_key.as_str() => Ok(next.run(req).await),
        _ => Err(StatusCode::UNAUTHORIZED),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432/synapse_vpn".to_string());
    let bind_addr = std::env::var("API_BIND_ADDR")
        .unwrap_or_else(|_| "127.0.0.1:8080".to_string());
    let api_key = Arc::new(
        std::env::var("API_KEY").map_err(|_| "Set API_KEY env var for vpn_api auth")?,
    );

    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;

    let state = AppState {
        user_repo: Arc::new(PostgresUserRepository::new(pool.clone())),
        node_repo: Arc::new(PostgresNodeRepository::new(pool)),
    };

    let protected = Router::new()
        .route("/users", post(routes::users::create_user))
        .route("/users/{id}", get(routes::users::get_user_by_id))
        .route(
            "/nodes",
            get(routes::nodes::list_active_nodes).post(routes::nodes::create_node),
        )
        .route_layer(middleware::from_fn_with_state(api_key, bearer_auth));

    let app = Router::new()
        .route("/health", get(routes::health::health_check))
        .merge(protected)
        .with_state(state);

    let listener = TcpListener::bind(&bind_addr).await?;
    tracing::info!("SynapseVPN API listening on {}", bind_addr);
    axum::serve(listener, app).await?;

    Ok(())
}
