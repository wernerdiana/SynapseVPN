use teloxide::prelude::*;
use vpn_domain::user::SubscriptionStatus;

use crate::state::BotState;

pub async fn handle_status(bot: Bot, msg: Message, state: BotState) -> ResponseResult<()> {
    let tg_id = msg.chat.id.0;

    match state.user_repo.find_by_telegram_id(tg_id).await {
        Ok(Some(user)) => {
            let status = match user.subscription_status {
                SubscriptionStatus::Active => "Активна",
                SubscriptionStatus::Expired => "Истекла",
                SubscriptionStatus::Banned => "Заблокирована",
            };
            let used_mb = user.traffic_used_bytes as f64 / (1024.0 * 1024.0);
            let limit_gb = user.traffic_limit_bytes as f64 / (1024.0 * 1024.0 * 1024.0);

            bot.send_message(
                msg.chat.id,
                format!(
                    "Статус: {}\nИстекает: {}\nТрафик: {:.1} MB / {:.1} GB",
                    status,
                    user.expires_at.format("%Y-%m-%d %H:%M UTC"),
                    used_mb,
                    limit_gb
                ),
            )
            .await?;
        }
        Ok(None) => {
            bot.send_message(msg.chat.id, "Ты ещё не зарегистрирован. Жми /start.")
                .await?;
        }
        Err(e) => {
            tracing::error!("DB error on /status for {}: {}", tg_id, e);
            bot.send_message(msg.chat.id, "Ошибка базы данных.").await?;
        }
    }

    Ok(())
}
