use dotenvy::dotenv;
use teloxide::prelude::*;
use std::env;


#[tokio::main]
async fn main() {
    dotenv().ok();
    let telegram_api_key = env::var("TELEGRAM_API_KEY").expect("TELEGRAM_API_KEY not set");

    let bot = Bot::new(telegram_api_key);

    teloxide::repl(bot, |bot: Bot, msg: Message| async move {
        if let Some(text) = msg.text() {
            bot.send_message(msg.chat.id, "Hello").await?;
        }
        Ok(())
    } ).await;

}
