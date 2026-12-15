use uuid::Uuid;
use chrono::{DateTime, Utc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionState {
    Active,
    Disconnected,
    TerminatedByLimit,
}

#[derive(Debug, Clone)]
pub struct VpnSession {
    pub id: Uuid,
    pub user_id: Uuid,
    pub node_id: Uuid,
    pub state: SessionState,
    pub bytes_transferred: u64,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
}

impl VpnSession {
    pub fn new(user_id: Uuid, node_id: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            user_id,
            node_id,
            state: SessionState::Active,
            bytes_transferred: 0,
            started_at: Utc::now(),
            ended_at: None,
        }
    }

    pub fn terminate(&mut self, state: SessionState) {
        self.state = state;
        self.ended_at = Some(Utc::now());
    }

    pub fn add_traffic(&mut self, bytes: u64) {
        self.bytes_transferred += bytes;
    }
}