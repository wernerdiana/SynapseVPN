use teloxide::prelude::*;

use crate::state::BotState;

pub async fn handle_key(bot: Bot, msg: Message, state: BotState) -> ResponseResult<()> {
    match state.node_repo.get_active_nodes().await {
        Ok(nodes) if nodes.is_empty() => {
            bot.send_message(msg.chat.id, "Сейчас нет активных нод.")
                .await?;
        }
        Ok(nodes) => {
            let mut text = String::from("Доступные ноды SynapseVPN:\n");
            for n in nodes {
                text.push_str(&format!(
                    "• {} [{}] — {}:{} ({}/{})\n",
                    n.name, n.country_code, n.ip_address, n.port, n.current_load, n.capacity
                ));
            }
            bot.send_message(msg.chat.id, text).await?;
        }
        Err(e) => {
            tracing::error!("DB error on /key: {}", e);
            bot.send_message(msg.chat.id, "Ошибка базы данных.").await?;
        }
    }

    Ok(())
}
