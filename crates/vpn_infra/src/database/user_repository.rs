use sqlx::PgPool;
use uuid::Uuid;
use vpn_domain::user::User;

pub struct PostgresUserRepository {
    pool: PgPool,
}

impl PostgresUserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn find_by_id(&self, user_id: Uuid) -> Result<Option<User>, sqlx::Error> {
        // Заглушка под реальный SQL-запрос, когда накатаем миграции
        Ok(None)
    }

    pub async fn save(&self, user: &User) -> Result<(), sqlx::Error> {
        // Сохранение пользователя в базу
        Ok(())
    }
}