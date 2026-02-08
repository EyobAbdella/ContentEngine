mod reels;
use reels::ReelDownloader;
use teloxide::prelude::*;
use dotenvy::dotenv;
use std::sync::Arc;

#[tokio::main]
async fn main() {
    dotenv().ok();

    let reel_downloader = Arc::new(ReelDownloader::new());
    let bot = Bot::from_env();

    teloxide::repl(bot, {

        move |bot: Bot, msg: Message| {
            let reel_downloader = Arc::clone(&reel_downloader);

            async move {
                if let Some(reel_url) = msg.text() {
                    let _video_path = reel_downloader.run(reel_url).await;
                    bot.send_message(msg.chat.id, "Reel downloaded Successfully").await?;
                }
                Ok(())
            }
        }
    })
    .await;
}
