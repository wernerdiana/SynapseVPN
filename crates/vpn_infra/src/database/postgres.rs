use sqlx::{PgPool, Pool, Postgres};
use vpn_config::database::DatabaseConfig;

pub async fn create_pg_pool(config: &DatabaseConfig) -> Result<Pool<Postgres>, sqlx::Error> {
    PgPool::connect(&config.database_url).await
}