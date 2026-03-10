use std::io::{self, Write};
use dotenvy::dotenv;

mod repost;
mod channel_manager;
mod reel_downloader;

#[tokio::main]
async fn main() {
    dotenv().ok();

    println!("Welcome to Telegram Bot Manager!");
    println!("Available Bots:");
    println!("1. Repost Bot");
    println!("2. Channel Manager Bot");
    println!("\nYou can enter a single number, a comma-separated list (e.g., 1,2), or 'all'.");
    print!("Which bot(s) would you like to run? ");
    io::stdout().flush().unwrap();

    let mut input = String::new();
    io::stdin().read_line(&mut input).expect("Failed to read line");
    let input = input.trim().to_lowercase();

    let mut run_repost = false;
    let mut run_channel_manager = false;

    if input == "all" {
        run_repost = true;
        run_channel_manager = true;
    } else {
        for part in input.split(',') {
            match part.trim() {
                "1" => run_repost = true,
                "2" => run_channel_manager = true,
                _ => println!("Ignoring unknown option: {}", part),
            }
        }
    }

    match (run_repost, run_channel_manager) {
        (true, true) => {
            println!("Starting All Bots concurrently...");
            tokio::join!(
                repost::run(),
                channel_manager::run(),
            );
        }
        (true, false) => {
            println!("Starting Repost Bot...");
            repost::run().await;
        }
        (false, true) => {
            println!("Starting Channel Manager Bot...");
            channel_manager::run().await;
        }
        (false, false) => {
            println!("No valid bots selected. Exiting.");
        }
    }
}




