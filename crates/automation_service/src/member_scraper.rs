use grammers_client::Client;
use std::collections::HashMap;
use std::io::{self, Write};
use tokio::time::{sleep, Duration};
use rand::Rng;
use std::fs::File;

pub async fn run_scraper(client: &Client) -> anyhow::Result<()> {
    println!("Connected to Telegram! Fetching dialogs...");

    let mut dialogs = client.iter_dialogs();
    let mut groups = Vec::new();

    while let Some(dialog) = dialogs.next().await? {
        let peer = dialog.peer().clone();
        if let grammers_client::peer::Peer::Group(_) = peer {
            groups.push(peer);
        } else if let grammers_client::peer::Peer::Channel(channel) = &peer {
            // Some "groups" are actually megagroups (channels with megagroup flag)
             if channel.raw.megagroup {
                groups.push(peer);
             }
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
            
            let delay = rand::thread_rng().gen_range(50..=200);
            sleep(Duration::from_millis(delay)).await;
            
            if count % 100 == 0 {
                println!("Scraped {} members ({} usernames) from {}...", count, username_count, group_name);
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
    Ok(())
}
