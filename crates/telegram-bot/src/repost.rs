use crate::reel_downloader::ReelDownloader;
use teloxide::prelude::*;
use std::sync::Arc;



pub async fn run(){
    let reel_downloader = Arc::new(ReelDownloader::new());


    let bot = Bot::new(std::env::var("TELOXIDE_REPOST_TOKEN").unwrap());

    teloxide::repl(bot, {

        move |bot: Bot, msg: Message| {
            let reel_downloader = Arc::clone(&reel_downloader);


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

                use reqwest::multipart::{Form, Part};

                let buffer = match tokio::fs::read(&video_path).await {
                    Ok(b) => b,
                    Err(e) => {
                        bot.send_message(msg.chat.id, format!("Failed to read video file: {}", e)).await?;
                        return Ok(());
                    }
                };

                let client = reqwest::Client::builder()
                    .timeout(std::time::Duration::from_secs(600)) // 10 minutes timeout for gateway operations
                    .build()
                    .unwrap_or_else(|_| reqwest::Client::new());
                let filename = video_path.split('/').last().unwrap_or("video.mp4").to_string();

                bot.send_message(msg.chat.id, "Generating caption with AI...").await?;
                let model_path = std::env::var("WHISPER_MODEL_PATH").unwrap_or_else(|_| "ggml-base.en.bin".to_string());
                
                let generated_caption = match caption_generator_service::generate_caption(&video_path, &model_path).await {
                    Ok(cap) => cap,
                    Err(e) => {
                        bot.send_message(msg.chat.id, format!("Caption generation failed:\n{:?}\nUsing fallback.", e)).await?;
                        "#memaretime #viral".to_string()
                    }
                };
                
                bot.send_message(msg.chat.id, format!("Generated Caption:\n{}", generated_caption)).await?;

                // ─── Instagram Upload ─────────────────────────────────
                {
                    let video_part = Part::bytes(buffer.clone())
                        .file_name(filename.clone())
                        .mime_str("video/mp4")
                        .unwrap();

                    let form = Form::new()
                        .text("caption", generated_caption.clone())
                        .text("share_to_feed", "true")
                        .part("video", video_part);

                    let service_url = "https://content.e-y-o-b.tech";

                    bot.send_message(msg.chat.id, "Uploading to Instagram...").await?;

                    let resp = match client.post(&format!("{}/instagram/publish-reel", service_url))
                        .multipart(form)
                        .send()
                        .await {
                        Ok(res) => res,
                        Err(e) => {
                            bot.send_message(msg.chat.id, format!("Failed to contact instagram_service: {}", e)).await?;
                            return Ok(());
                        }
                    };

                    let status = resp.status();
                    if let Ok(body) = resp.text().await {
                        if status.is_success() && body.contains("\"success\":true") {
                            bot.send_message(msg.chat.id, format!("✅ Instagram: reel posted successfully: {}", body)).await?;
                        } else {
                            bot.send_message(msg.chat.id, format!("❌ Instagram API Warning/Error [{}]: {}", status, body)).await?;
                        }
                    } else {
                        bot.send_message(msg.chat.id, format!("❌ Instagram API Error [{}]", status)).await?;
                    }
                }

                // ─── YouTube Upload ───────────────────────────────────
                {
                    let video_part = Part::bytes(buffer.clone())
                        .file_name(filename.clone())
                        .mime_str("video/mp4")
                        .unwrap();

                    // Sanitize title for YouTube (max 100 chars, no newlines)
                    let mut safe_title = generated_caption.replace('\n', " ");
                    if safe_title.chars().count() > 95 {
                        safe_title = format!("{}...", safe_title.chars().take(95).collect::<String>());
                    }
                    if safe_title.trim().is_empty() {
                        safe_title = "Trending YouTube Short".to_string();
                    }

                    let form = Form::new()
                        .text("title", safe_title)
                        .text("description", format!("{} #shorts", generated_caption))
                        .text("privacy", "public")
                        .text("tags", "memaretime,shorts,viral")
                        .part("video", video_part);

                    let service_url = "https://content.e-y-o-b.tech";

                    bot.send_message(msg.chat.id, "Uploading to YouTube...").await?;

                    let resp = match client.post(&format!("{}/youtube/upload", service_url))
                        .multipart(form)
                        .send()
                        .await {
                        Ok(res) => res,
                        Err(e) => {
                            bot.send_message(msg.chat.id, format!("Failed to contact youtube_service: {}", e)).await?;
                            return Ok(());
                        }
                    };

                    let status = resp.status();
                    if let Ok(body) = resp.text().await {
                        if status.is_success() && body.contains("\"success\":true") {
                            bot.send_message(msg.chat.id, format!("✅ YouTube: video uploaded successfully: {}", body)).await?;
                        } else {
                            bot.send_message(msg.chat.id, format!("❌ YouTube API Warning/Error [{}]: {}", status, body)).await?;
                        }
                    } else {
                        bot.send_message(msg.chat.id, format!("❌ YouTube API Error [{}]", status)).await?;
                    }
                }

                // ─── TikTok Upload ────────────────────────────────────
                // {
                //     let video_part = Part::bytes(buffer.clone())
                //         .file_name(filename.clone())
                //         .mime_str("video/mp4")
                //         .unwrap();

                //     let form = Form::new()
                //         .text("title", "#memaretime #viral #fyp")
                //         .part("video", video_part);

                //     let service_url = std::env::var("BASE_URL")
                //         .unwrap_or_else(|_| "https://content.e-y-o-b.tech".to_string());
                //     let service_url = service_url.trim_end_matches('/');

                //     bot.send_message(msg.chat.id, "Uploading to TikTok...").await?;
                //     bot.send_message(msg.chat.id, format!("============================Check if the video is private======================")).await?;
                //     let resp = match client.post(&format!("{}/tiktok/upload", service_url))
                //         .multipart(form)
                //         .send()
                //         .await {
                //         Ok(res) => res,
                //         Err(e) => {
                //             bot.send_message(msg.chat.id, format!("Failed to contact tiktok_service: {}", e)).await?;
                //             return Ok(());
                //         }
                //     };

                //     let status = resp.status();
                //     if let Ok(body) = resp.text().await {
                //         if status.is_success() {
                //             bot.send_message(msg.chat.id, format!("✅ TikTok: video uploaded successfully: {}", body)).await?;
                //         } else {
                //             bot.send_message(msg.chat.id, format!("❌ TikTok API Error [{}]: {}", status, body)).await?;
                //         }
                //     } else {
                //         bot.send_message(msg.chat.id, format!("❌ TikTok API Error [{}]", status)).await?;
                //     }
                // }

                // ─── Cleanup ──────────────────────────────────────────
                // if let Err(e) = tokio::fs::remove_file(&video_path).await {
                //     bot.send_message(msg.chat.id, format!("Warning: failed to delete temp file: {}", e)).await?;
                // }

                bot.send_message(msg.chat.id, format!("{} ✅ All uploads complete!", video_path)).await?;
                Ok(())
            }
        }
    })
    .await;
}
