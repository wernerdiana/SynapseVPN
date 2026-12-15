use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeStatus {
    Online,
    Offline,
    Maintenance,
}

#[derive(Debug, Clone)]
pub struct VpnNode {
    pub id: Uuid,
    pub name: String,
    pub country_code: String, // например, "NL", "DE", "KZ"
    pub ip_address: String,
    pub port: u16,
    pub capacity: usize,
    pub current_load: usize,
    pub status: NodeStatus,
}

impl VpnNode {
    pub fn new(name: String, country_code: String, ip_address: String, port: u16, capacity: usize) -> Self {
        Self {
            id: Uuid::new_v4(),
            name,
            country_code,
            ip_address,
            port,
            capacity,
            current_load: 0,
            status: NodeStatus::Online,
        }
    }

    pub fn has_capacity(&self) -> bool {
        self.status == NodeStatus::Online && self.current_load < self.capacity
    }

    pub fn increment_load(&mut self) {
        if self.current_load < self.capacity {
            self.current_load += 1;
        }
    }

    pub fn decrement_load(&mut self) {
        if self.current_load > 0 {
            self.current_load -= 1;
        }
    }
}