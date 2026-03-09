use dotenvy::dotenv;
use grammers_client::{Client, SenderPool};
use grammers_session::storages::SqliteSession;
use serde_json;
use std::collections::HashMap;
use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::sync::Arc;
use tokio::time::{sleep, Duration};
use rand::Rng;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenv().ok();

    let api_id: i32 = env::var("TELEGRAM_API_ID")
        .expect("TELEGRAM_API_ID not set")
        .parse()?;
    
    // Use absolute path for session file as it's at workspace root
    let session_path = "/home/user0/Projects/ContentEngine/telegram_session.db";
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

    println!("Connected to Telegram! Fetching dialogs...");

    let mut dialogs = client.iter_dialogs();
    let mut groups = Vec::new();

    while let Some(dialog) = dialogs.next().await? {
        let peer = dialog.peer().clone();
        if let grammers_client::peer::Peer::Group(_) = peer {
            groups.push(peer);
        }
    }

    if groups.is_empty() {
        println!("No groups found!");
        return Ok(());
    }

    println!("Found {} groups:", groups.len());
    for (i, group) in groups.iter().enumerate() {
        println!("{}. {}", i + 1, group.name().unwrap_or("Unknown"));
    }

    print!("Enter the number of the group you want to scrape: ");
    io::stdout().flush()?;
    
    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let choice: usize = input.trim().parse().unwrap_or(0);

    let mut results: HashMap<String, Vec<String>> = HashMap::new();

    let groups_to_scrape = if choice > 0 && choice <= groups.len() {
        vec![groups[choice - 1].clone()]
    } else {
        println!("Invalid choice or chosen 0. Scraping all groups might take a long time and is prone to being flagged. Exiting.");
        return Ok(());
    };

    for group in groups_to_scrape {
        let group_name = group.name().unwrap_or("Unknown").to_string();
        
        let mut members = Vec::new();
        // iter_participants requires a PeerRef
        let peer_ref = group.to_ref().await.expect("Failed to get PeerRef");
        let mut participants = client.iter_participants(peer_ref);
        
        let total_members = participants.total().await.unwrap_or(0);
        println!("\nGroup: {} | Total members: {}", group_name, total_members);
        print!("How many usernames do you want to scrape? (default is 100): ");
        io::stdout().flush()?;
        let mut limit_input = String::new();
        io::stdin().read_line(&mut limit_input)?;
        let limit: usize = limit_input.trim().parse().unwrap_or(100);

        println!("Scraping group: {}...", group_name);
        
        let mut count = 0;
        let mut username_count = 0;
        
        while let Some(participant) = participants.next().await? {
            if let Some(username) = participant.user.username() {
                members.push(username.to_string());
                username_count += 1;
            }
            count += 1;
            
            if username_count >= limit {
                println!("Reached {} usernames from {}, stopping scrape for this group.", limit, group_name);
                break;
            }
            
            // Random delay between 50ms and 200ms to avoid being flagged
            // A delay between 50ms to 200ms per participant translates to ~5-20 requests per second.
            // Telegram usually allows this scale for user accounts.
            let delay = rand::thread_rng().gen_range(50..=200);
            sleep(Duration::from_millis(delay)).await;
            
            if count % 100 == 0 {
                println!("Scraped {} members ({} usernames) from {}...", count, username_count, group_name);
                // Extra delay every 100 members to simulate human behavior
                sleep(Duration::from_secs(rand::thread_rng().gen_range(2..=5))).await;
            }
        }
        println!("Total scraped from {}: {} members ({} usernames)", group_name, count, username_count);
        
        results.insert(group_name, members);
    }

    let json = serde_json::to_string_pretty(&results)?;
    let output_file = "scraped_members.json";
    let mut file = File::create(output_file)?;
    file.write_all(json.as_bytes())?;

    println!("Scraping complete! Saved to {}", output_file);

    // Stop client
    drop(client);
    // Ignore runner result if it cancels when client drops

    Ok(())
}
