use teloxide::prelude::*;
use teloxide::types::{InputFile, ChatId, ParseMode};
use serde_json::Value;
use dotenvy::dotenv;
use std::env;
use std::sync::Arc;
use ai_engine::AiRequest;
use shared::constants::CONTENT_LISTENER_PROMPT;
use std::path::Path;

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
    teloxide::repl(bot, move |bot: Bot, msg: Message| {
                let content_listener_username = Arc::clone(&content_listener_username);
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
                                bot.send_message(
                                    channel_manager_chat_id,
                                    format!("``` \n {ai_response} \n```"),
                                ) .reply_to_message_id(sent_message.id) .parse_mode(ParseMode::MarkdownV2) .await?;

                            } else {

                                let combined = format!(
                                    "Original post \n ```  {}  ``` \n\n Edited post \n ```  {}  ```",
                                    text_content, ai_response 
                                );

                                bot.send_message(channel_manager_chat_id, combined)
                                    .parse_mode(ParseMode::MarkdownV2)
                                    .await?;
                            }

                            let _ = bot.send_message(channel_manager_chat_id, &separator).await?;
                        }
                    }

                    Ok(())
        }
    }).await;

}








