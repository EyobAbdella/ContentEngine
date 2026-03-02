use grammers_client::{Client, SenderPool};
use grammers_client::update::Update;
use grammers_client::client::UpdatesConfiguration;
use grammers_session::storages::SqliteSession;
use std::collections::HashSet;
use std::error::Error;
use std::io::{self, Write};
use std::sync::Arc;
use dotenv::dotenv;
use std::env;
use tokio::fs::create_dir_all;




#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>>{

    let media_dir = "files/content_listener/media";
    create_dir_all(media_dir).await?;
    dotenv().ok();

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

    println!("resolving target channels...");
    let target_usernames = vec!["@Arsenal_London", "@Arsenalc", "@LinuxEy0"];
    let mut target_ids = HashSet::new();
    
    for username in &target_usernames {
        let clean_username = username.trim_start_matches('@');
        match client.resolve_username(clean_username).await {
            Ok(Some(peer)) => {
                println!("resolved {} to {:?}", username, peer.id());
                target_ids.insert(peer.id());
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
               let chat_name = message.peer().and_then(|p| p.name().map(|n| n.to_string())).unwrap_or_else(|| "Unknown".to_string());
               let sender_name = message.sender().and_then(|s| s.name().map(|n| n.to_string())).unwrap_or_else(|| "Unknown".to_string());
               println!("[{}] {}: {}", chat_name, sender_name, message.text());

                if let Some(media) = message.media() {
                    let peer_id = message.peer_id();
                    let msg_id = message.id();
                    
                    let filename = format!("media_{}_{}", peer_id, msg_id);
                    let file_path = format!("{}/{}", media_dir, filename);

                    println!("Media detected in message {} from chat {}. Starting download...", msg_id, chat_name);

                    let client_clone = client.clone();
                    let file_path_clone = file_path.clone();

                    tokio::spawn(async move {
                        println!("DEBUG: Task spawned for message {} in chat {}", msg_id, chat_name);
                        let download_future = client_clone.download_media(&media, &file_path_clone);
                        
                        match tokio::time::timeout(std::time::Duration::from_secs(300), download_future).await {
                            Ok(result) => {
                                match result {
                                    Ok(_) => println!("SUCCESS: Saved media for message {} to {}", msg_id, file_path_clone),
                                    Err(e) => println!("ERROR: Download failed for message {}: {:?}", msg_id, e),
                                }
                            }
                            Err(_) => {
                                println!("TIMEOUT: Download for message {} timed out after 300s", msg_id);
                            }
                        }
                    });
                }
           }
        }
    }

    if let Err(e) = network_handle.await {
        eprintln!("Network runner task joined with error: {:?}", e);
    }
    client.disconnect();

    Ok(())
}
