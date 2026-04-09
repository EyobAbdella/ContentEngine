use dotenvy::dotenv;
use grammers_client::{Client, SenderPool};
use grammers_session::storages::SqliteSession;
use std::env;
use std::sync::Arc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();
    let api_id: i32 = env::var("TELEGRAM_API_ID")
        .expect("TELEGRAM_API_ID not set")
        .parse()?;
    
    let session = Arc::new(SqliteSession::open("telegram_session.db").await?);
    let pool = SenderPool::new(session, api_id);
    let handle = pool.handle;
    let mut client = Client::new(handle);
    let runner = pool.runner;
    
    let _network_handle = tokio::spawn(async move {
        runner.run().await;
        Ok::<(), std::io::Error>(())
    });

    if !client.is_authorized().await? {
        println!("Error: The session is not authorized. Please log in first.");
        return Ok(());
    }

    println!("Listing your groups/channels:");
    let mut dialogs = client.iter_dialogs();

    while let Some(dialog) = dialogs.next().await? {
        let chat = dialog.chat();
        let name = chat.name();
        let id = chat.id();
        let username = chat.username().unwrap_or("None");
        
        // Print all so you can find the ones you want
        println!("Name: {:<30} | ID: {:<15} | Username: {}", name, id, username);
    }

    Ok(())
}
