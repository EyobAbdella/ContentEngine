use anyhow::{Context, Result};
use teloxide::prelude::*;
use teloxide::types::ParseMode;

pub async fn send_to_telegram(bot_token: &str, chat_id: &str, text: &str) -> Result<()> {
    let bot = Bot::new(bot_token);

    // Parse chat_id string to i64 and wrap in teloxide's ChatId type
    let parsed_chat_id = chat_id
        .parse::<i64>()
        .context("Failed to parse chat_id as a number")?;
    let telegram_chat_id = ChatId(parsed_chat_id);

    bot.send_message(telegram_chat_id, text)
        .parse_mode(ParseMode::Html)
        .send()
        .await
        .context("Failed to send request to Telegram via teloxide")?;

    Ok(())
}
