use grammers_client::{Client, SenderPool};
use grammers_session::types::{PeerId, PeerRef};
use grammers_client::update::Update;
// use grammers_client::message::InputMessage;
use grammers_client::client::UpdatesConfiguration;
use grammers_client::media::Media;
use grammers_session::storages::SqliteSession;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::io::{self, Write};
use std::sync::Arc;
use dotenv::dotenv;
use std::env;
use tokio::fs::create_dir_all;
use tokio::fs;




#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>>{

    let media_dir = "files/content_listener/media";
    create_dir_all(media_dir).await?;
    dotenv().ok();

    let channel_manager_bot_username: &str = &env::var("CHANNEL_MANAGER_BOT_USERNAME").expect("channel manager bot username not set in .env");
    let api_id: i32 = env::var("TELEGRAM_API_ID").expect("telegram api_id not set in .env")
        .parse()
        .expect("telegram api_id must be number");

    let api_hash: &str = &env::var("TELEGRAM_API_HASH").expect("telegram api_hash not set in .env");

    println!("connecting to telegram");



    let session = Arc::new(SqliteSession::open("telegram_session.db").await?);
    let pool = SenderPool::new(session, api_id);
    let handle = pool.handle;
    let updates_channel = pool.updates;
    let client = Client::new(handle); 
    let runner = pool.runner; 
    let network_handle = tokio::spawn(async move {
        runner.run().await; Ok::<(), std::io::Error>(())

    });

    if !client.is_authorized().await?{
        print!("enter phone number: ");
        io::stdout().flush()?;
        let mut phone_number = String::new();
        io::stdin().read_line(&mut phone_number)?;
        let phone_number = phone_number.trim();

        let token = client.request_login_code(&phone_number, api_hash).await?;

        print!("enter code: ");

        io::stdout().flush()?;
        let mut code = String::new();
        io::stdin().read_line(&mut code)?;
        let code = code.trim();


        match client.sign_in(&token, code).await {
            Ok(_) => println!("login successful"),
            Err(grammers_client::SignInError::PasswordRequired(token)) => {
                println!("2FA required");
                print!("enter password");
                io::stdout().flush()?;
                let mut password = String::new();
                io::stdin().read_line(&mut password)?;
                let password = password.trim();

                client.check_password(token, password).await?;
                println!("login successful 2FA");

            }
            Err(e) => return Err(e.into()),
        }
    }


    let bot = client
        .resolve_username(channel_manager_bot_username)
        .await?
        .expect("bot not found");
        
    let bot_peer: PeerRef = bot.to_ref().await.expect("could not get bot peer ref");
    println!("Bot resolve: {:?}", bot_peer);

    let channels_json = fs::read_to_string("channels.json").await?;
    let channel_map: HashMap<String, serde_json::Value> = serde_json::from_str(&channels_json)?;

    // reverse_map: listened channel username -> (parent channel, group_to_forward_id list)
    let mut reverse_map: HashMap<String, (String, Vec<i64>)> = HashMap::new();

    for (key, config) in &channel_map {
        let channels_listen: Vec<String> = config.get("channels_listen")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let group_ids: Vec<i64> = config.get("group_to_forward_id")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();

        for listen_ch in channels_listen {
            reverse_map.insert(listen_ch, (key.clone(), group_ids.clone()));
        }
    }

    println!("resolving target channels...");


    let target_usernames: HashSet<String> = reverse_map.keys().cloned().collect();
    let mut target_ids = HashSet::new();
    let mut peer_to_username: HashMap<PeerId, String> = HashMap::new();

    
    for username in &target_usernames {
        let clean_username = username.trim_start_matches('@');

        match client.resolve_username(clean_username).await {
            Ok(Some(peer)) => {
                println!("resolved {} to {:?}", username, peer.id());
                target_ids.insert(peer.id());
                peer_to_username.insert(peer.id(), username.clone());
            }
            Ok(None) => println!("could not find channel: {}", username),
            Err(e) => println!("error resolving {}: {}", username, e),
        }
    }

    if target_ids.is_empty() {
        println!("warning: no target channels resolved successfully");
    }

    println!("listening for new messages from target channels...");
    let mut updates = client.stream_updates(updates_channel, UpdatesConfiguration::default()).await;
    
    while let Ok(update) = updates.next().await {
       if let Update::NewMessage(message) = update {
           let peer_id = message.peer_id();
           if target_ids.contains(&peer_id) {

                let username = match peer_to_username.get(&peer_id){
                    Some(u) => u,
                    None => continue
                };

                let (parent_channel, group_ids) = match reverse_map.get(username){
                    Some(entry) => entry,
                    None => continue
                };

                let text = message.text().to_string();
                let mut media_url: Option<String> = None;


                // let chat_name = message.peer().and_then(|p| p.name().map(|n| n.to_string())).unwrap_or_else(|| "Unknown".to_string());
                // let sender_name = message.sender().and_then(|s| s.name().map(|n| n.to_string())).unwrap_or_else(|| "Unknown".to_string());
                // println!("[{}] {}: {}", chat_name, sender_name, message.text());

                if let Some(media) = message.media() {
                    // let peer_id = message.peer_id();
                    let msg_id = message.id();
                    let extension = match &media {
                        Media::Document(doc) => doc
                            .mime_type()
                            .and_then(mime_guess::get_mime_extensions_str)
                            .and_then(|exts| exts.first().copied())
                            .unwrap_or("bin"),
                        Media::Photo(_) => "jpg",
                        _ => "bin",
                    }; 
                    let filename = format!("media_{}_{}.{}", peer_id, msg_id, extension);
                    let file_path = format!("{}/{}", media_dir, filename);

                    // println!("Media detected in message {} from chat {}. Starting download...", msg_id, chat_name);

                    // let client_clone = client.clone();
                    // let file_path_clone = file_path.clone();

                    // tokio::spawn(async move {
                    //     let _ = client_clone.download_media(&media, &file_path_clone).await;
                    // });

                    client.download_media(&media, &file_path).await?;

                    media_url = Some(file_path);

                }
                let output = serde_json::json!({
                    "channel": parent_channel,
                    "text": if text.is_empty() {None} else {Some(text)},
                    "media_url": media_url,
                    "group_to_forward_id": group_ids
                });
                let text_message = serde_json::to_string_pretty(&output)?;
                println!("{text_message}");

                match client.send_message(bot_peer, &text_message).await {
                    Ok(_) => println!("message sent to the bot successfully"),
                    Err(e) => eprintln!("failed to send message: {:?}", e)
                }
                // if let Some(path) = media_url{
                //     let uploaded = client.upload_file(&path).await?;
                //     client.send_message(bot_peer, InputMessage::new().text(&text_message).document(uploaded)).await?;
                // } else {
                //     client.send_message(bot_peer, &text_message).await?;
                // }
                
           }
        }
    }

    if let Err(e) = network_handle.await {
        eprintln!("Network runner task joined with error: {:?}", e);
    }
    client.disconnect();

    Ok(())
}
