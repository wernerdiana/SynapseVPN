use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubscriptionStatus {
    Active,
    Expired,
    Banned,
}

#[derive(Debug, Clone)]
pub struct User {
    pub id: Uuid,
    pub telegram_id: i64,
    pub subscription_status: SubscriptionStatus,
    pub expires_at: DateTime<Utc>,
    pub traffic_limit_bytes: u64,
    pub traffic_used_bytes: u64,
    pub created_at: DateTime<Utc>,
}

impl User {
    pub fn new(telegram_id: i64, traffic_limit_bytes: u64, expires_at: DateTime<Utc>) -> Self {
        Self {
            id: Uuid::new_v4(),
            telegram_id,
            subscription_status: SubscriptionStatus::Active,
            expires_at,
            traffic_limit_bytes,
            traffic_used_bytes: 0,
            created_at: Utc::now(),
        }
    }

    pub fn is_active(&self) -> bool {
        self.subscription_status == SubscriptionStatus::Active && self.expires_at > Utc::now()
    }

    pub fn has_traffic_left(&self) -> bool {
        self.traffic_used_bytes < self.traffic_limit_bytes
    }
}