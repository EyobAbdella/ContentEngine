mod reels;
use reels::ReelDownloader;
use teloxide::prelude::*;
use dotenvy::dotenv;
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    dotenv().ok();

    let reel_downloader = Arc::new(ReelDownloader::new());
    let bot = Bot::from_env();

    teloxide::repl(bot, {
        let reel_downloader = Arc::clone(&reel_downloader);

        move |bot: Bot, msg: Message| {
            let reel_downloader = Arc::clone(&reel_downloader);

            async move {
                if let Some(text) = msg.text() {
                    reel_downloader.run(text).await;
                    bot.send_message(msg.chat.id, "Reel downloaded Successfully").await?;
                }
                Ok(())
            }
        }
    })
    .await;
}
