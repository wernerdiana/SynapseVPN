use sqlx::{PgPool, Row};
use vpn_domain::node::{NodeStatus, VpnNode};

pub struct PostgresNodeRepository {
    pool: PgPool,
}

impl PostgresNodeRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn get_active_nodes(&self) -> Result<Vec<VpnNode>, sqlx::Error> {
        let rows = sqlx::query(
            r#"
            SELECT id, name, country_code, ip_address, port,
                   capacity, current_load, status
            FROM vpn_nodes
            WHERE status = 'online' AND current_load < capacity
            ORDER BY current_load ASC
            "#,
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows.into_iter().map(map_node_row).collect())
    }

    pub async fn save(&self, node: &VpnNode) -> Result<(), sqlx::Error> {
        let status = match node.status {
            NodeStatus::Online => "online",
            NodeStatus::Offline => "offline",
            NodeStatus::Maintenance => "maintenance",
        };

        sqlx::query(
            r#"
            INSERT INTO vpn_nodes (
                id, name, country_code, ip_address, port,
                capacity, current_load, status
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            ON CONFLICT (id) DO UPDATE SET
                name = EXCLUDED.name,
                country_code = EXCLUDED.country_code,
                ip_address = EXCLUDED.ip_address,
                port = EXCLUDED.port,
                capacity = EXCLUDED.capacity,
                current_load = EXCLUDED.current_load,
                status = EXCLUDED.status
            "#,
        )
        .bind(node.id)
        .bind(&node.name)
        .bind(&node.country_code)
        .bind(&node.ip_address)
        .bind(node.port as i32)
        .bind(node.capacity as i32)
        .bind(node.current_load as i32)
        .bind(status)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

fn map_node_row(row: sqlx::postgres::PgRow) -> VpnNode {
    let status_str: String = row.get("status");
    let status = match status_str.as_str() {
        "online" => NodeStatus::Online,
        "offline" => NodeStatus::Offline,
        "maintenance" => NodeStatus::Maintenance,
        _ => NodeStatus::Offline,
    };

    let port: i32 = row.get("port");
    let capacity: i32 = row.get("capacity");
    let current_load: i32 = row.get("current_load");

    VpnNode {
        id: row.get("id"),
        name: row.get("name"),
        country_code: row.get("country_code"),
        ip_address: row.get("ip_address"),
        port: port as u16,
        capacity: capacity.max(0) as usize,
        current_load: current_load.max(0) as usize,
        status,
    }
}
