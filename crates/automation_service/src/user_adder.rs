use grammers_client::Client;
use grammers_tl_types as tl;
use std::io::{self, Write};
use tokio::time::{sleep, Duration};
use rand::Rng;
use std::fs;
use std::path::Path;
use std::collections::HashMap;

pub async fn run_adder(client: &Client) -> anyhow::Result<()> {
    println!("\n--- Telegram User Adder ---");

    // 1. Get Target Channel
    print!("Enter the target channel/group username (e.g., @mychannel): ");
    io::stdout().flush()?;
    let mut channel_username = String::new();
    io::stdin().read_line(&mut channel_username)?;
    let channel_username = channel_username.trim().trim_start_matches('@');

    let channel = match client.resolve_username(channel_username).await? {
        Some(c) => c,
        None => {
            println!("Could not find the channel: {}", channel_username);
            return Ok(());
        }
    };

    // 2. Select File
    let current_dir = Path::new(".");
    let files: Vec<_> = fs::read_dir(current_dir)?
        .filter_map(|res| res.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .collect();

    println!("\nAvailable JSON files in current directory:");
    for (i, file) in files.iter().enumerate() {
        println!("{}. {}", i + 1, file.display());
    }
    
    print!("Select a file number or enter a custom file path: ");
    io::stdout().flush()?;
    let mut file_input = String::new();
    io::stdin().read_line(&mut file_input)?;
    let file_input = file_input.trim();

    let selected_path = if let Ok(idx) = file_input.parse::<usize>() {
        if idx > 0 && idx <= files.len() {
            files[idx - 1].clone()
        } else {
            println!("Invalid selection.");
            return Ok(());
        }
    } else {
        Path::new(file_input).to_path_buf()
    };

    if !selected_path.exists() {
        println!("File does not exist: {}", selected_path.display());
        return Ok(());
    }

    // 3. Load Usernames
    let content = fs::read_to_string(&selected_path)?;
    let data: HashMap<String, Vec<String>> = serde_json::from_str(&content)?;
    
    // Flatten all usernames from all groups in the JSON
    let mut all_usernames: Vec<String> = data.values().flatten().filter(|u| *u != "pass").cloned().collect();
    
    if all_usernames.is_empty() {
        println!("No usernames found in the file.");
        return Ok(());
    }

    // 4. Fetch Current Members to Avoid Duplicates
    println!("Checking for existing members in the channel to avoid duplicates...");
    let mut current_members = std::collections::HashSet::new();
    let channel_peer_ref = channel.to_ref().await.expect("Failed to get Channel PeerRef");
    let mut participants = client.iter_participants(channel_peer_ref);
    
    while let Some(participant) = participants.next().await? {
        if let Some(username) = participant.user.username() {
            current_members.insert(username.to_lowercase());
        }
    }
    
    let original_count = all_usernames.len();
    all_usernames.retain(|u| !current_members.contains(&u.to_lowercase()));
    let filtered_count = all_usernames.len();
    let skipped_existing = original_count - filtered_count;
    
    if skipped_existing > 0 {
        println!("Skipped {} users who are already members of the target channel.", skipped_existing);
    }
    
    if all_usernames.is_empty() {
        println!("All users from the file are already in the channel!");
        return Ok(());
    }

    // 5. Get addition parameters
    print!("How many users do you want to add? (Max available: {}): ", all_usernames.len());
    io::stdout().flush()?;
    let mut count_input = String::new();
    io::stdin().read_line(&mut count_input)?;
    let add_count: usize = count_input.trim().parse().unwrap_or(50);
    let add_count = add_count.min(all_usernames.len());

    print!("Over what duration (in hours)? ");
    io::stdout().flush()?;
    let mut duration_input = String::new();
    io::stdin().read_line(&mut duration_input)?;
    let duration_hours: f64 = duration_input.trim().parse().unwrap_or(5.0);
    let total_seconds = (duration_hours * 3600.0) as u64;

    if add_count == 0 {
        return Ok(());
    }

    let avg_delay = total_seconds / add_count as u64;
    println!("Starting to add {} users over {} hours (avg delay: {}s)...", add_count, duration_hours, avg_delay);

    // 6. Shuffle usernames for randomness
    use rand::seq::SliceRandom;
    let mut rng = rand::thread_rng();
    all_usernames.shuffle(&mut rng);

    let mut added_count = 0;
    let mut fail_count = 0;
    let mut privacy_count = 0;

    for i in 0..add_count {
        let username = &all_usernames[i];
        println!("[{}/{}] Attempting to add @{}...", i + 1, add_count, username);

        match client.resolve_username(username).await {
            Ok(Some(user_peer)) => {
                let input_user = user_peer.to_ref().await.expect("Failed to get User PeerRef");
                
                let invite_req = match channel.clone() {
                    grammers_client::peer::Peer::Channel(c) => {
                        tl::functions::channels::InviteToChannel {
                            channel: c.to_ref().await.expect("Failed to get Channel PeerRef").into(),
                            users: vec![input_user.into()],
                        }
                    },
                    grammers_client::peer::Peer::Group(_g) => {
                        // For small groups
                        println!("Note: Target is a small group. using AddChatUser.");
                         // Actually InviteToChannel works for megagroups. 
                         // If it's a small group we might need messages::AddChatUser
                         return Ok(()); // Placeholder for simplicity if not megagroup
                    },
                    _ => {
                        println!("Target is not a group or channel.");
                        return Ok(());
                    }
                };

                // Type erasures and raw invokes for InviteToChannel as higher level API might not have a direct "add_user" yet in 0.9.0
                match client.invoke(&invite_req).await {
                    Ok(_) => {
                        println!("✅ SUCCESS: @{} has been added to the channel.", username);
                        added_count += 1;
                    }
                    Err(e) => {
                        let err_str = e.to_string();
                        if err_str.contains("USER_PRIVACY_RESTRICTED") || err_str.contains("PRIVACY_RESTRICTED") {
                            println!("🔒 PRIVACY: @{} cannot be added due to their privacy settings.", username);
                            privacy_count += 1;
                        } else if err_str.contains("PEER_FLOOD") {
                            println!("⚠️ PEER_FLOOD: Telegram thinks you are spamming. Stopping immediately to avoid a ban.");
                            break;
                        } else if err_str.contains("FLOOD_WAIT") {
                            println!("⏳ FLOOD_WAIT: Telegram temporary rate limit hit ({}). Stopping for your safety.", err_str);
                            break;
                        } else if err_str.contains("USER_ALREADY_PARTICIPANT") {
                            println!("ℹ️ INFO: @{} is already a member of this channel.", username);
                        } else if err_str.contains("USER_BOT") {
                            println!("🤖 SKIP: @{} is a bot and cannot be added this way.", username);
                            fail_count += 1;
                        } else {
                            println!("❌ ERROR: Failed to add @{} - {}", username, err_str);
                            fail_count += 1;
                        }
                    }
                }
            }
            Ok(None) => {
                println!("Could not resolve @{}", username);
                fail_count += 1;
            }
            Err(e) => {
                println!("Error resolving @{}: {}", username, e);
                fail_count += 1;
            }
        }

        // Delay until next addition
        if i < add_count - 1 {
            // Randomize delay between 80% and 120% of average
            let jitter = rng.gen_range(0.8..1.2);
            let delay_sec = (avg_delay as f64 * jitter) as u64;
            println!("Waiting {} seconds before next add...", delay_sec);
            sleep(Duration::from_secs(delay_sec)).await;
        }
    }

    println!("\n--- Finished ---");
    println!("Successfully added: {}", added_count);
    println!("Skipped (Privacy): {}", privacy_count);
    println!("Failed: {}", fail_count);

    Ok(())
}
