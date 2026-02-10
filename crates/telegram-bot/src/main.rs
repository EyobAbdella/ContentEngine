mod reel_downloader;
use reel_downloader::ReelDownloader;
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
                    if let Some(_video_path)= reel_downloader.run(reel_url).await{
                        bot.send_message(msg.chat.id, "reel downloaded successfully").await?;

                    }  else {
                        bot.send_message(msg.chat.id, "Failed to download reel").await?;
                    }

                } else {
                    bot.send_message(msg.chat.id, "No reel url provided").await?;
                }
                Ok(())
            }
        }
    })
    .await;
}
