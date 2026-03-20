use crate::reel_downloader::ReelDownloader;
use teloxide::prelude::*;
use std::sync::Arc;
use emulator::Emulator;
use tokio::sync::Mutex;

macro_rules! emu_action{
    ($bot: expr, $chat: expr, $expr: expr, $msg: expr) => {
        if let Err(e) = $expr{
            $bot.send_message($chat, format!("{}: {}", $msg, e)).await?;
            return Ok(());
        }
    }
}


pub async fn run(){
    let reel_downloader = Arc::new(ReelDownloader::new());
    let emulator = Arc::new(Mutex::new(
            Emulator::new(
               "192.168.8.121:36699",
               "http://localhost:4723",
               "com.instagram.android",
               ".activity.MainTabActivity"
            )
        ));

    let bot = Bot::new(std::env::var("TELOXIDE_REPOST_TOKEN").unwrap());

    teloxide::repl(bot, {

        move |bot: Bot, msg: Message| {
            let reel_downloader = Arc::clone(&reel_downloader);
            let emulator = Arc::clone(&emulator);

            async move {

                bot.send_message(msg.chat.id, "start processing").await?;
                let reel_url = match msg.text(){
                    Some(url) => url,
                    None => {
                        bot.send_message(msg.chat.id, "No reel url provided").await?;
                        return Ok(());
                    }
                };

                let video_path = match reel_downloader.run(reel_url).await{
                    Some(path) => path,
                    None => {
                        bot.send_message(msg.chat.id, "Failed to download reel").await?;
                        return Ok(());
                    }
                };

                let mut emu = emulator.lock().await;

                let remote_path = match emu.push_media_to_android(&video_path, "/sdcard/Download").await {
                    Ok(path) => path,
                    Err(e) => {
                        bot.send_message(msg.chat.id, format!("push media to android emulator error: {e}")).await?;
                        return Ok(());
                    }
                };


                Emulator::sleep_random_secs(5, 10).await;
                emu_action!(bot, msg.chat.id, emu.create_session().await, "session error");

                Emulator::sleep_random_secs(10, 20).await;
                emu_action!(bot, msg.chat.id, emu.tap_on_screen(64, 135).await, "Tap error");


                Emulator::sleep_random_secs(2, 5).await;
                emu_action!(bot, msg.chat.id, emu.tap_on_screen(1026, 72).await, "Tap error");


                Emulator::sleep_random_secs(2, 5).await;
                emu_action!(bot, msg.chat.id, emu.tap_on_screen(975, 1740).await, "Tap error");


                Emulator::sleep_random_secs(3, 6).await;
                emu_action!(bot, msg.chat.id, emu.input_text("id", "com.instagram.android:id/caption_input_text_view", "#memetime #memevideo").await, "Input text error");


                Emulator::sleep_random_secs(6, 12).await;
                emu_action!(bot, msg.chat.id, emu.tap_on_screen(850, 1690).await, "Tap error");


                Emulator::sleep_random_secs(5, 10).await;
                emu_action!(bot, msg.chat.id, emu.wait_until_text_disappears("open to finish").await, "error waiting until text disappears");


                Emulator::sleep_random_secs(15, 25).await;
                emu_action!(bot, msg.chat.id, emu.close_session().await, "close session error");


                Emulator::sleep_random_secs(2, 5).await;
                emu_action!(bot, msg.chat.id, emu.terminate_app("com.instagram.android").await, "app terminate error");


                emu_action!(bot, msg.chat.id, emu.delete_file_from_emulator(&remote_path).await, "Failed deleting video from emulator but the video posted successfully");

                bot.send_message(msg.chat.id, "reel posted successfully").await?;
                Ok(())
            }
        }
    })
    .await;
}
