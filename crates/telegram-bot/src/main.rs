mod reel_downloader;
use reel_downloader::ReelDownloader;
use teloxide::prelude::*;
use dotenvy::dotenv;
use std::sync::Arc;
use emulator::Emulator;
use tokio::sync::Mutex;

#[tokio::main]
async fn main() {
    dotenv().ok();

    let reel_downloader = Arc::new(ReelDownloader::new());
    let emulator = Arc::new(Mutex::new(
            Emulator::new(
               "192.168.8.105:5555",
               "http://localhost:4723",
               "com.instagram.android",
               ".activity.MainTabActivity"
            )
        ));

 

    let bot = Bot::from_env();

    teloxide::repl(bot, {

        move |bot: Bot, msg: Message| {
            let reel_downloader = Arc::clone(&reel_downloader);
            let emulator = Arc::clone(&emulator);

            async move {
                if let Some(reel_url) = msg.text() {
                    if let Some(video_path)= reel_downloader.run(reel_url).await{
                        let mut emu = emulator.lock().await;
                        let remote_path = match emu.push_media_to_android(&video_path, "/sdcard/Download").await{
                            Ok(path) => path,
                            Err(e) => {
                                bot.send_message(msg.chat.id, format!("Push media to android emulator error: {e}")).await?;
                                return Ok(())
                            }
                        };
                        Emulator::sleep_random_secs(5, 10).await;


                        if let Err(e) = emu.create_session().await {
                            bot.send_message(msg.chat.id, format!("session error: {e}")).await?;
                            return Ok(());
                        }
                        

                        Emulator::sleep_random_secs(10, 20).await;
                        if let Err(e) = emu.tap_on_screen(64, 135).await {
                            bot.send_message(msg.chat.id, format!("Tap error: {e}")).await?;
                            return Ok(());
                        }
                        

                        Emulator::sleep_random_secs(2, 5).await;
                        if let Err(e) = emu.tap_on_screen(1026, 72).await {
                            bot.send_message(msg.chat.id, format!("Tap error: {e}")).await?;
                            return Ok(());
                        }

                        Emulator::sleep_random_secs(2, 5).await;
                        if let Err(e) = emu.tap_on_screen(975, 1740).await {
                            bot.send_message(msg.chat.id, format!("Tap error: {e}")).await?;
                            return Ok(());
                        }


                        Emulator::sleep_random_secs(3, 6).await;
                        if let Err(e) = emu.input_text("id", "com.instagram.android:id/caption_input_text_view", "#memetime #memevideo").await{
                            bot.send_message(msg.chat.id, format!("input text eror: {e}")).await?;
                            return Ok(())
                        }

                        Emulator::sleep_random_secs(6, 12).await;
                        if let Err(e) = emu.tap_on_screen(850, 1690).await {
                            bot.send_message(msg.chat.id, format!("Tap error: {e}")).await?;
                            return Ok(());
                        }


                        Emulator::sleep_random_secs(5, 10).await;
                        if let Err(e) = emu.wait_until_text_disappears("open to finish").await{
                            bot.send_message(msg.chat.id, format!("wait until text disappears error: {e}")).await?;
                            return Ok(());
                        }


                        Emulator::sleep_random_secs(2, 5).await;
                        if let Err(e) = emu.close_session().await{
                            bot.send_message(msg.chat.id, format!("close session error: {e}")).await?;
                            return Ok(());
                        
                        }

                        Emulator::sleep_random_secs(2, 5).await;
                        if let Err(e) = emu.terminate_app("com.instagram.android").await{
                            bot.send_message(msg.chat.id, format!("app terminate error: {e}")).await?;
                            return Ok(());
                        }

                        bot.send_message(msg.chat.id, "reel downloaded successfully").await?;
                        
                        if let Err(e) = emu.delete_file_from_emulator(&remote_path).await{
                            println!("Failed deleting video from emulator: {e}");
                        }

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

