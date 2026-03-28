use anyhow::{Context, Result};
use chrono::Utc;
use dotenvy::dotenv;
use log::{error, info};
use std::env;

mod generator;
mod github;
mod state;
mod telegram;

use state::AppState;

const STATE_FILE: &str = "x_post_state.json";
// Default to checking every 2 hours if not specified
const DEFAULT_INTERVAL_SECS: u64 = 7200;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logger and load env
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));
    dotenv().ok();

    info!("Starting X Post Bot Daemon...");

    let bot_token = env::var("X_POST_TOKEN")
        .or_else(|_| env::var("TELOXIDE_REPOST_TOKEN"))
        .context("X_POST_TOKEN not found in env")?;
    let chat_id = env::var("X_POST_CHAT_ID")
        .or_else(|_| env::var("CHANNEL_MANAGER_CHAT_ID"))
        .context("X_POST_CHAT_ID or CHANNEL_MANAGER_CHAT_ID not found in env")?;

    // Validate OpenAI API key
    if env::var("OPENAI_API_KEY").is_err() {
        anyhow::bail!("OPENAI_API_KEY is required in .env for x_post bot");
    }

    let interval_secs = env::var("X_POST_INTERVAL_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_INTERVAL_SECS);

    // To prevent sending initial backlog, we fetch commits from now minus 1 minute if state is completely empty
    // But State allows keeping track per-repo. Let's just run loop.

    let mut state = AppState::load(STATE_FILE).await?;

    loop {
        info!("Running periodic check for new commits...");
        match process_repos(&mut state, &bot_token, &chat_id).await {
            Ok(_) => info!("Check completed successfully."),
            Err(e) => error!("Error during check: {:?}", e),
        }

        // Save state at the end of each iteration
        if let Err(e) = state.save(STATE_FILE).await {
            error!("Failed to save state: {:?}", e);
        }

        info!("Sleeping for {} seconds...", interval_secs);
        tokio::time::sleep(tokio::time::Duration::from_secs(interval_secs)).await;
    }
}

async fn process_repos(state: &mut AppState, bot_token: &str, chat_id: &str) -> Result<()> {
    // Fetch top 8 active repos (private or public) that the user is working on
    let repos = github::list_active_repos(8)?;
    if repos.is_empty() {
        info!("No active repos found.");
        return Ok(());
    }

    for (owner, repo) in repos {
        let repo_full = format!("{}/{}", owner, repo);

        let since = state.get_last_check(&repo_full).cloned();

        // If we haven't checked this repo before, we shouldn't fetch all past commits (could be huge)
        // We will default to starting from right now.
        let actual_since = if let Some(ref s) = since {
            Some(s.as_str())
        } else {
            // New repo: we don't fetch historical commits to avoid a flood.
            // Just mark it with current time and continue.
            let now = Utc::now().to_rfc3339();
            state.update_last_check(&repo_full, now);
            info!("Tracking new repo for the first time: {}", repo_full);
            continue;
        };

        info!(
            "Checking {} for commits since {:?}",
            repo_full, actual_since
        );

        // Fetch up to 5 newest commits
        let commits = github::fetch_commits_since(&owner, &repo, actual_since, 5)?;

        if commits.is_empty() {
            info!("No new commits in {}", repo_full);
            continue;
        }

        // Update state to the newest commit's date + 1 second to avoid fetching the same commit again,
        // or just use Utc::now(). Using Utc::now() is safer for checking the interval.
        let now = Utc::now().to_rfc3339();

        info!(
            "Found {} new commits in {}. Generating tweets...",
            commits.len(),
            repo_full
        );

        // Generate tweets via OpenAI
        match generator::generate_tweets(&commits).await {
            Ok(content) => {
                let options = generator::parse_tweet_options(&content);

                // Format message for Telegram
                let mut message = format!("🚀 <b>New X Post Ideas for {}!</b>\n\n", repo_full);
                for (i, opt) in options.iter().enumerate().take(5) {
                    message.push_str(&format!(
                        "<b>Option {}</b>:\n<code>{}</code>\n\n",
                        i + 1,
                        html_escape(opt)
                    ));
                }

                // Send to telegram
                if let Err(e) = telegram::send_to_telegram(bot_token, chat_id, &message).await {
                    error!("Failed to send Telegram message for {}: {:?}", repo_full, e);
                } else {
                    info!(
                        "Successfully sent tweet options for {} to Telegram",
                        repo_full
                    );
                    // Update state only if we successfully sent the message
                    state.update_last_check(&repo_full, now);
                }
            }
            Err(e) => {
                error!("Failed to generate tweets for {}: {:?}", repo_full, e);
            }
        }
    }

    Ok(())
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
