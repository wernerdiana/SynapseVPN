use chrono::{Duration, Utc};
use teloxide::prelude::*;
use vpn_domain::user::User;

use crate::state::BotState;

const DEFAULT_TRAFFIC_GB: u64 = 100;
const DEFAULT_DAYS: i64 = 30;

pub async fn handle_start(bot: Bot, msg: Message, state: BotState) -> ResponseResult<()> {
    let tg_id = msg.chat.id.0;

    match state.user_repo.find_by_telegram_id(tg_id).await {
        Ok(Some(_)) => {
            bot.send_message(
                msg.chat.id,
                "С возвращением в SynapseVPN. Жми /status или /key.",
            )
            .await?;
        }
        Ok(None) => {
            let limit_bytes = DEFAULT_TRAFFIC_GB * 1024 * 1024 * 1024;
            let expires_at = Utc::now() + Duration::days(DEFAULT_DAYS);
            let user = User::new(tg_id, limit_bytes, expires_at);

            if let Err(e) = state.user_repo.save(&user).await {
                tracing::error!("Failed to save user {}: {}", tg_id, e);
                bot.send_message(msg.chat.id, "Ошибка базы при регистрации.")
                    .await?;
                return Ok(());
            }

            bot.send_message(
                msg.chat.id,
                format!(
                    "Добро пожаловать в SynapseVPN!\nВыдан лимит: {} GB до {}.\nКоманды: /status, /key",
                    DEFAULT_TRAFFIC_GB,
                    user.expires_at.format("%Y-%m-%d")
                ),
            )
            .await?;
        }
        Err(e) => {
            tracing::error!("DB error on /start for {}: {}", tg_id, e);
            bot.send_message(msg.chat.id, "Ошибка базы данных.").await?;
        }
    }

    Ok(())
}
