use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vpn_domain::user::{SubscriptionStatus, User};

use crate::error::ApiError;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct CreateUserRequest {
    pub telegram_id: i64,
    #[serde(default = "default_traffic_gb")]
    pub traffic_limit_gb: u64,
    #[serde(default = "default_days")]
    pub days: i64,
}

fn default_traffic_gb() -> u64 {
    100
}
fn default_days() -> i64 {
    30
}

#[derive(Serialize)]
pub struct UserResponse {
    pub id: Uuid,
    pub telegram_id: i64,
    pub subscription_status: &'static str,
    pub expires_at: DateTime<Utc>,
    pub traffic_limit_bytes: u64,
    pub traffic_used_bytes: u64,
    pub created_at: DateTime<Utc>,
}

impl From<User> for UserResponse {
    fn from(u: User) -> Self {
        let subscription_status = match u.subscription_status {
            SubscriptionStatus::Active => "active",
            SubscriptionStatus::Expired => "expired",
            SubscriptionStatus::Banned => "banned",
        };
        Self {
            id: u.id,
            telegram_id: u.telegram_id,
            subscription_status,
            expires_at: u.expires_at,
            traffic_limit_bytes: u.traffic_limit_bytes,
            traffic_used_bytes: u.traffic_used_bytes,
            created_at: u.created_at,
        }
    }
}

pub async fn create_user(
    State(state): State<AppState>,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserResponse>), ApiError> {
    if req.days <= 0 {
        return Err(ApiError::bad_request("days must be positive"));
    }

    let limit_bytes = req.traffic_limit_gb.saturating_mul(1024 * 1024 * 1024);
    let expires_at = Utc::now() + Duration::days(req.days);
    let user = User::new(req.telegram_id, limit_bytes, expires_at);

    state.user_repo.save(&user).await?;
    Ok((StatusCode::CREATED, Json(UserResponse::from(user))))
}

pub async fn get_user_by_id(
    State(state): State<AppState>,
    Path(user_id): Path<Uuid>,
) -> Result<Json<UserResponse>, ApiError> {
    let user = state
        .user_repo
        .find_by_id(user_id)
        .await?
        .ok_or_else(|| ApiError::not_found("User not found"))?;

    Ok(Json(UserResponse::from(user)))
}
