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

    let session_path = "telegram_session.db";
    println!("Loading session from {}", session_path);

    let session = Arc::new(SqliteSession::open(session_path).await?);
    let pool = SenderPool::new(session, api_id);
    let handle = pool.handle;
    let client = Client::new(handle);
    let runner = pool.runner;

    let _network_handle = tokio::spawn(async move {
        runner.run().await;
        Ok::<(), std::io::Error>(())
    });

    if !client.is_authorized().await? {
        println!("Error: The session is not authorized. Please log in first.");
        return Ok(());
    }

    println!("\n{:<40} | {:<25} | {:<20} | Type", "Name", "ID", "Username");
    println!("{}", "-".repeat(110));

    let mut dialogs = client.iter_dialogs();

    while let Some(dialog) = dialogs.next().await? {
        let peer = &dialog.peer;
        let name = peer.name().unwrap_or_default().to_string();
        let id = peer.id();
        let username = peer.username().unwrap_or("(none)");

        // Determine the type
        let peer_type = match &dialog.peer {
            grammers_client::peer::Peer::User(_) => "User",
            grammers_client::peer::Peer::Group(_) => "Group",
            grammers_client::peer::Peer::Channel(_) => "Channel",
        };

        println!("{:<40} | {:<25} | {:<20} | {}", 
            if name.len() > 38 { format!("{}...", &name[..35]) } else { name },
            format!("{:?}", id),
            username,
            peer_type,
        );
    }

    Ok(())
}
