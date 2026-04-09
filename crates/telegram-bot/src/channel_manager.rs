 use teloxide::prelude::*;
use teloxide::types::{InputFile, ChatId, ParseMode, Recipient};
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

async fn send_media_message(
    bot: &Bot,
    chat_id: Recipient,
    text: &str,
    media_url: &str,
    parse_mode: Option<ParseMode>,
) -> ResponseResult<Message> {
    if !media_url.is_empty() {
        let ext = Path::new(media_url)
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        match ext.as_str() {
            "jpg" | "jpeg" | "png" => {
                let mut request = bot.send_photo(chat_id, InputFile::file(media_url)).caption(text);
                if let Some(pm) = parse_mode { request = request.parse_mode(pm); }
                request.await
            }
            "mp4" => {
                let mut request = bot.send_video(chat_id, InputFile::file(media_url)).caption(text);
                if let Some(pm) = parse_mode { request = request.parse_mode(pm); }
                request.await
            }
            _ => {
                let mut request = bot.send_message(chat_id, text);
                if let Some(pm) = parse_mode { request = request.parse_mode(pm); }
                request.await
            }
        }
    } else {
        let mut request = bot.send_message(chat_id, text);
        if let Some(pm) = parse_mode { request = request.parse_mode(pm); }
        request.await
    }
}

async fn send_preview(
    bot: &Bot,
    chat_id: ChatId,
    before_text: &str,
    after_text: &str,
    media_url: &str,
    channel: &str,
    group_ids: &[i64],
    cache: &Arc<Mutex<HashMap<i32, (String, String, String, Vec<i64>)>>>,
    separator: &str,
) -> ResponseResult<()> {
    let _ = bot.send_message(chat_id, separator).await?;

    let channel_info = format!("📢 This content will be posted to: {}", channel);
    let _ = bot.send_message(chat_id, &channel_info).await?;

    if !media_url.is_empty() {
        bot.send_message(chat_id, "=============Before AI edit===========").await?;
    } else {
        bot.send_message(chat_id, "==========Before AI edit ================").await?;
    }

    let before_html = format!("<pre>{}</pre>", teloxide::utils::html::escape(before_text));
    let sent_message = send_media_message(
        bot,
        chat_id.into(),
        &before_html,
        media_url,
        Some(ParseMode::Html),
    ).await?;

    bot.send_message(chat_id, "=============After AI edit =======").await?;

    let after_trimmed = after_text.trim();
    if after_trimmed.is_empty() {
        bot.send_message(chat_id, "⚠️ The AI returned an empty response. Please try a different prompt.").await?;
        return Ok(());
    }

    let after_html = format!("<pre>{}</pre>", teloxide::utils::html::escape(after_trimmed));
    let msg2_res = bot.send_message(chat_id, &after_html)
        .reply_to_message_id(sent_message.id)
        .parse_mode(ParseMode::Html)
        .await;

    let msg2 = match msg2_res {
        Ok(m) => m,
        Err(_) => {
            bot.send_message(chat_id, after_trimmed)
                .reply_to_message_id(sent_message.id)
                .await?
        }
    };

    let mut cache = cache.lock().await;
    cache.insert(sent_message.id.0, (before_text.to_string(), channel.to_string(), media_url.to_string(), group_ids.to_vec()));
    cache.insert(msg2.id.0, (before_text.to_string(), channel.to_string(), media_url.to_string(), group_ids.to_vec()));

    let _ = bot.send_message(chat_id, separator).await?;
    Ok(())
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
    
    let orig_post_cache: Arc<Mutex<HashMap<i32, (String, String, String, Vec<i64>)>>> = Arc::new(Mutex::new(HashMap::new()));

    teloxide::repl(bot, move |bot: Bot, msg: Message| {
                let content_listener_username = Arc::clone(&content_listener_username);
                let channel_manager_username = Arc::clone(&channel_manager_username);
                let orig_post_cache = Arc::clone(&orig_post_cache);
                let mut channel = String::new();
                let mut media_url = String::new();
                let mut text_content = String::new();
                let mut group_ids: Vec<i64> = Vec::new();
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
                                    group_ids = map.get("group_to_forward_id")
                                        .and_then(|v| v.as_array())
                                        .map(|arr| arr.iter().filter_map(|id| id.as_i64()).collect())
                                        .unwrap_or_default();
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

                            if let Err(e) = send_preview(
                                &bot,
                                channel_manager_chat_id,
                                &text_content,
                                &ai_response,
                                &media_url,
                                &channel,
                                &group_ids,
                                &orig_post_cache,
                                &separator,
                            ).await {
                                let _ = bot.send_message(channel_manager_chat_id, format!("❌ Listener Preview Error: {e}")).await;
                            }
                        }
                    }

                    if msg.from().and_then(|u| u.username.as_deref()) == Some(&channel_manager_username){
                        if let Some(text) = msg.text(){
                            if let Ok(cmd) = Command::parse(text, ""){
                                match cmd {
                                    Command::Edit(prompt) => {
                                        if let Some(reply) = msg.reply_to_message() {
                                            let after_edit_text = reply.text().or(reply.caption()).unwrap_or("");
                                            let (before_edit_text, channel, media_url, group_ids) = {
                                                let cache = orig_post_cache.lock().await;
                                                cache.get(&reply.id.0).cloned().unwrap_or(("".to_string(), "".to_string(), "".to_string(), Vec::new()))
                                            };

                                            if before_edit_text.is_empty() {
                                                 let _ = bot.send_message(channel_manager_chat_id, "❌ Could not find the original context for this message.").await;
                                                 return Ok(());
                                            }


                                            let refinement_input = format!(
                                                "Before: {}\nAfter: {}",
                                                before_edit_text, after_edit_text
                                            );

                                            let ai_request = AiRequest::new(&prompt, &refinement_input);
                                            let ai_response = match ai_request.geminie().await {
                                                Ok(res) => res,
                                                Err(e) => {
                                                    bot.send_message(channel_manager_chat_id, format!("{e}")).await?;
                                                    return Ok(());
                                                }
                                            };

                                            if let Err(e) = send_preview(
                                                &bot,
                                                channel_manager_chat_id,
                                                &before_edit_text,
                                                &ai_response,
                                                &media_url,
                                                &channel,
                                                &group_ids,
                                                &orig_post_cache,
                                                &separator,
                                            ).await {
                                                let _ = bot.send_message(channel_manager_chat_id, format!("❌ Edit Preview Error: {e}")).await;
                                            }
                                        }
                                        return Ok(());
                                    },
                                    Command::Post => {
                                        if let Some(reply) = msg.reply_to_message() {
                                            let text = reply.text().or(reply.caption()).unwrap_or("");
                                            let cache = orig_post_cache.lock().await;
                                            if let Some((_, orig_channel, orig_media_url, orig_group_ids)) = cache.get(&reply.id.0) {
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
                                                    
                                                    let send_result = send_media_message(
                                                        &bot,
                                                        target_channel.clone().into(),
                                                        text,
                                                        orig_media_url,
                                                        None,
                                                    ).await;

                                                    match send_result {
                                                        Ok(_) => {
                                                            let _ = bot.send_message(
                                                                channel_manager_chat_id,
                                                                format!("✅ Successfully posted result to {target_channel}"),
                                                            ).await;

                                                            // Forward to groups
                                                            for group_id in orig_group_ids {
                                                                let group_chat_id: Recipient = ChatId(*group_id).into();
                                                                let forward_result = send_media_message(
                                                                    &bot,
                                                                    group_chat_id,
                                                                    text,
                                                                    orig_media_url,
                                                                    None,
                                                                ).await;

                                                                match forward_result {
                                                                    Ok(_) => {
                                                                        let _ = bot.send_message(
                                                                            channel_manager_chat_id,
                                                                            format!("📤 Forwarded to group {group_id}"),
                                                                        ).await;
                                                                    },
                                                                    Err(e) => {
                                                                        let _ = bot.send_message(
                                                                            channel_manager_chat_id,
                                                                            format!("❌ Failed to forward to group {group_id}: {e}"),
                                                                        ).await;
                                                                    }
                                                                }
                                                            }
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








