use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;
use vpn_domain::user::{SubscriptionStatus, User};

pub struct PostgresUserRepository {
    pool: PgPool,
}

impl PostgresUserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn find_by_id(&self, user_id: Uuid) -> Result<Option<User>, sqlx::Error> {
        let row = sqlx::query(
            r#"
            SELECT id, telegram_id, subscription_status, expires_at,
                   traffic_limit_bytes, traffic_used_bytes, created_at
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(map_user_row))
    }

    pub async fn find_by_telegram_id(&self, telegram_id: i64) -> Result<Option<User>, sqlx::Error> {
        let row = sqlx::query(
            r#"
            SELECT id, telegram_id, subscription_status, expires_at,
                   traffic_limit_bytes, traffic_used_bytes, created_at
            FROM users
            WHERE telegram_id = $1
            "#,
        )
        .bind(telegram_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(map_user_row))
    }

    pub async fn save(&self, user: &User) -> Result<(), sqlx::Error> {
        let status = match user.subscription_status {
            SubscriptionStatus::Active => "active",
            SubscriptionStatus::Expired => "expired",
            SubscriptionStatus::Banned => "banned",
        };

        sqlx::query(
            r#"
            INSERT INTO users (
                id, telegram_id, subscription_status, expires_at,
                traffic_limit_bytes, traffic_used_bytes, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (id) DO UPDATE SET
                telegram_id = EXCLUDED.telegram_id,
                subscription_status = EXCLUDED.subscription_status,
                expires_at = EXCLUDED.expires_at,
                traffic_limit_bytes = EXCLUDED.traffic_limit_bytes,
                traffic_used_bytes = EXCLUDED.traffic_used_bytes
            "#,
        )
        .bind(user.id)
        .bind(user.telegram_id)
        .bind(status)
        .bind(user.expires_at)
        .bind(user.traffic_limit_bytes as i64)
        .bind(user.traffic_used_bytes as i64)
        .bind(user.created_at)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

fn map_user_row(row: sqlx::postgres::PgRow) -> User {
    let status_str: String = row.get("subscription_status");
    let subscription_status = match status_str.as_str() {
        "active" => SubscriptionStatus::Active,
        "expired" => SubscriptionStatus::Expired,
        "banned" => SubscriptionStatus::Banned,
        _ => SubscriptionStatus::Expired,
    };

    let traffic_limit: i64 = row.get("traffic_limit_bytes");
    let traffic_used: i64 = row.get("traffic_used_bytes");
    let expires_at: DateTime<Utc> = row.get("expires_at");
    let created_at: DateTime<Utc> = row.get("created_at");

    User {
        id: row.get("id"),
        telegram_id: row.get("telegram_id"),
        subscription_status,
        expires_at,
        traffic_limit_bytes: traffic_limit.max(0) as u64,
        traffic_used_bytes: traffic_used.max(0) as u64,
        created_at,
    }
}
