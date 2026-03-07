 use teloxide::prelude::*;
use teloxide::types::{InputFile, ChatId, ParseMode};
use teloxide::utils::command::BotCommands;
use serde_json::Value;
use dotenvy::dotenv;
use std::env;
use std::collections::HashMap;
use tokio::sync::Mutex;
use std::sync::Arc;
use ai_engine::AiRequest;
use shared::constants::CONTENT_LISTENER_PROMPT;
use std::path::Path;

#[derive(BotCommands, Clone)]
#[command(rename_rule="lowercase")]
enum Command{
    Edit(String),
    Post,
}

pub async fn run() {
    dotenv().ok();
    let bot = Bot::new(env::var("TELOXIDE_CHANNEL_MANAGER_TOKEN").unwrap());
    let channel_manager_chat_id = ChatId(
    env::var("CHANNEL_MANAGER_CHAT_ID")
        .unwrap()
        .parse::<i64>()
        .unwrap(),
);
    let content_listener_username = Arc::new(env::var("CONTENT_LISTENER_USERNAME").unwrap());
    let channel_manager_username = Arc::new(env::var("CHANNEL_MANAGER_USERNAME").unwrap());
    
    let orig_post_cache: Arc<Mutex<HashMap<i32, (String, String)>>> = Arc::new(Mutex::new(HashMap::new()));

    teloxide::repl(bot, move |bot: Bot, msg: Message| {
                let content_listener_username = Arc::clone(&content_listener_username);
                let channel_manager_username = Arc::clone(&channel_manager_username);
                let orig_post_cache = Arc::clone(&orig_post_cache);
                let mut channel = String::new();
                let mut media_url = String::new();
                let mut text_content = String::new();
                let separator = "✅".repeat(10);
                async move {
                    if msg.from().and_then(|u| u.username.as_deref()) == Some(&content_listener_username){
                        if let Some(text) = msg.text(){
                            println!("test");
                            if let Ok(json_value) = serde_json::from_str::<Value>(text) {
                                if let Value::Object(map) = json_value {
                                    channel = map.get("channel").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                    media_url = map.get("media_url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                    text_content = map.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                }
                            }


                            let ai_request = AiRequest::new(CONTENT_LISTENER_PROMPT, &text_content);
                            let ai_response = match ai_request.geminie().await {
                                Ok(res) => res,
                                Err(e) => {
                                    bot.send_message(channel_manager_chat_id, format!("{e}")).await?;
                                    return Ok(());
                                }
                            };

                            let _ = bot.send_message(channel_manager_chat_id, &separator).await?;
                            if !media_url.is_empty() {
                                let ext = Path::new(&media_url).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
                                bot.send_message(channel_manager_chat_id, "=============Before AI edit===========").await?;
                                let sent_message = match ext.as_str(){
                                        "jpg" | "jpeg" | "png" => {
                                            bot.send_photo(
                                                channel_manager_chat_id, InputFile::file(&media_url),
                                            ).caption(format!("``` \n {text_content} \n```")) .parse_mode(ParseMode::MarkdownV2) .await?
                                        }

                                       "mp4" => {
                                            bot.send_video(
                                                channel_manager_chat_id, InputFile::file(&media_url),
                                            )
                                            .caption(format!("``` \n {text_content} \n```")) .parse_mode(ParseMode::MarkdownV2) .await?
                                        } 



                                        _ => {
                                            bot.send_message(
                                            channel_manager_chat_id, format!("``` \n {text_content} \n```")
                                        ).parse_mode(ParseMode::MarkdownV2) .await?
                                    }
                                };
                                bot.send_message(channel_manager_chat_id, "=============After AI edit =======").await?;
                                let msg2 = bot.send_message(
                                    channel_manager_chat_id,
                                    format!("``` \n {ai_response} \n```"),
                                ) .reply_to_message_id(sent_message.id) .parse_mode(ParseMode::MarkdownV2) .await?;

                                orig_post_cache.lock().await.insert(sent_message.id.0, (text_content.clone(), channel.clone()));
                                orig_post_cache.lock().await.insert(msg2.id.0, (text_content.clone(), channel.clone()));

                            } else {
                                bot.send_message(channel_manager_chat_id, "==========Before AI edit ================").await?;
                                let sent_message_without_media = bot.send_message(channel_manager_chat_id, format!("``` \n {} \n```", text_content.clone())).parse_mode(ParseMode::MarkdownV2).await?;
                                bot.send_message(channel_manager_chat_id, "============After AI edit =======").await?;
                                let msg2 = bot.send_message(channel_manager_chat_id, format!("``` \n {} \n```", ai_response)).reply_to_message_id(sent_message_without_media.id).parse_mode(ParseMode::MarkdownV2) .await?;
                                
                                orig_post_cache.lock().await.insert(sent_message_without_media.id.0, (text_content.clone(), channel.clone()));
                                orig_post_cache.lock().await.insert(msg2.id.0, (text_content.clone(), channel.clone()));
                                    
                            }

                            let _ = bot.send_message(channel_manager_chat_id, &separator).await?;
                        }
                    }

                    if msg.from().and_then(|u| u.username.as_deref()) == Some(&channel_manager_username){
                        if let Some(text) = msg.text(){
                            if let Ok(cmd) = Command::parse(text, ""){
                                match cmd {
                                    Command::Edit(prompt) => {
                                        if let Some(reply) = msg.reply_to_message() {
                                            let after_edit_text = reply.text().or(reply.caption()).unwrap_or("");
                                            let cache = orig_post_cache.lock().await;
                                            let before_edit_text = cache.get(&reply.id.0).map_or("", |(v, _)| v.as_str());
                                            
                                            bot.send_message(
                                                channel_manager_chat_id,
                                                format!("\n Before: {before_edit_text}\n  After: \n {after_edit_text}\n Prompt: {prompt}"),
                                            )
                                            .await?;
                                        }
                                        return Ok(());
                                    },
                                    Command::Post => {
                                        if let Some(reply) = msg.reply_to_message() {
                                            if let Some(text) = reply.text() {
                                                let cache = orig_post_cache.lock().await;
                                                if let Some((_, orig_channel)) = cache.get(&reply.id.0) {
                                                    if orig_channel.is_empty() {
                                                        let _ = bot.send_message(
                                                            channel_manager_chat_id,
                                                            "❌ Error: The channel name was empty in the original system request.",
                                                        ).await;
                                                    } else {
                                                        let target_channel = if orig_channel.starts_with('@') {
                                                            orig_channel.clone()
                                                        } else {
                                                            format!("@{}", orig_channel)
                                                        };
                                                        
                                                        match bot.send_message(target_channel.clone(), text).await {
                                                            Ok(_) => {
                                                                let _ = bot.send_message(
                                                                    channel_manager_chat_id,
                                                                    format!("✅ Successfully posted result to {target_channel}"),
                                                                ).await;
                                                            },
                                                            Err(e) => {
                                                                let _ = bot.send_message(
                                                                    channel_manager_chat_id,
                                                                    format!("❌ Failed to post result to {target_channel}: {e}"),
                                                                ).await;
                                                            }
                                                        }
                                                    }
                                                } else {
                                                    let _ = bot.send_message(
                                                        channel_manager_chat_id,
                                                        "❌ Could not find the original channel for this message in cache.",
                                                    ).await;
                                                }
                                            }
                                        }
                                        return Ok(());
                                    }

                                }
                            }

                        }
                    }

                    Ok(())
        }
    }).await;

}








