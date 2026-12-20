mod handlers;
mod keyboards;
mod state;

use std::sync::Arc;
use sqlx::postgres::PgPoolOptions;
use teloxide::prelude::*;
use teloxide::utils::command::BotCommands;
use vpn_infra::database::{
    node_repository::PostgresNodeRepository,
    user_repository::PostgresUserRepository,
};

use crate::state::BotState;

#[derive(BotCommands, Clone)]
#[command(rename_rule = "lowercase", description = "Команды SynapseVPN:")]
enum Command {
    #[command(description = "Регистрация")]
    Start,
    #[command(description = "Статус подписки")]
    Status,
    #[command(description = "Список активных нод")]
    Key,
}

async fn answer(bot: Bot, msg: Message, cmd: Command, state: BotState) -> ResponseResult<()> {
    match cmd {
        Command::Start => handlers::start::handle_start(bot, msg, state).await,
        Command::Status => handlers::status::handle_status(bot, msg, state).await,
        Command::Key => handlers::key::handle_key(bot, msg, state).await,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();

    let database_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:5432/synapse_vpn".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await?;

    let state = BotState {
        user_repo: Arc::new(PostgresUserRepository::new(pool.clone())),
        node_repo: Arc::new(PostgresNodeRepository::new(pool)),
    };

    let bot = Bot::from_env();
    tracing::info!("SynapseVPN Bot started");

    let handler = Update::filter_message()
        .filter_command::<Command>()
        .endpoint(answer);

    Dispatcher::builder(bot, handler)
        .dependencies(dptree::deps![state])
        .enable_ctrlc_handler()
        .build()
        .dispatch()
        .await;

    Ok(())
}
