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

const STATE_FILE: &str = "commit_poster_state.json";
// Default to checking every 2 hours if not specified
const DEFAULT_INTERVAL_SECS: u64 = 7200;

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logger and load env
    env_logger::init_from_env(env_logger::Env::default().default_filter_or("info"));
    dotenv().ok();

    info!("Starting Commit Poster Daemon...");

    let bot_token = env::var("COMMIT_POSTER_TOKEN")
        .or_else(|_| env::var("X_POST_TOKEN"))
        .or_else(|_| env::var("TELOXIDE_REPOST_TOKEN"))
        .context("COMMIT_POSTER_TOKEN not found in env")?;
    let chat_id = env::var("COMMIT_POSTER_CHAT_ID")
        .or_else(|_| env::var("X_POST_CHAT_ID"))
        .or_else(|_| env::var("CHANNEL_MANAGER_CHAT_ID"))
        .context("COMMIT_POSTER_CHAT_ID not found in env")?;

    // Validate OpenAI API key
    if env::var("OPENAI_API_KEY").is_err() {
        anyhow::bail!("OPENAI_API_KEY is required in .env for commit_poster bot");
    }

    let interval_secs = env::var("COMMIT_POSTER_INTERVAL_SECS")
        .or_else(|_| env::var("X_POST_INTERVAL_SECS"))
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

                if !options.x_posts.is_empty() {
                    let mut x_message = format!("🚀 <b>New X / Twitter Ideas for {}!</b>\n\n", repo_full);
                    for (i, opt) in options.x_posts.iter().enumerate().take(5) {
                        x_message.push_str(&format!(
                            "<b>Option {}</b>:\n<code>{}</code>\n\n",
                            i + 1,
                            html_escape(opt)
                        ));
                    }
                    if let Err(e) = telegram::send_to_telegram(bot_token, chat_id, &x_message).await {
                        error!("Failed to send X Telegram message for {}: {:?}", repo_full, e);
                    } else {
                        info!("Successfully sent X tweet options for {} to Telegram", repo_full);
                    }
                }

                if !options.linkedin_posts.is_empty() {
                    let mut ln_message = format!("🚀 <b>New LinkedIn Ideas for {}!</b>\n\n", repo_full);
                    for (i, opt) in options.linkedin_posts.iter().enumerate().take(3) {
                        ln_message.push_str(&format!(
                            "<b>Option {}</b>:\n<code>{}</code>\n\n",
                            i + 1,
                            html_escape(opt)
                        ));
                    }
                    if let Err(e) = telegram::send_to_telegram(bot_token, chat_id, &ln_message).await {
                        error!("Failed to send LinkedIn Telegram message for {}: {:?}", repo_full, e);
                    } else {
                        info!("Successfully sent LinkedIn options for {} to Telegram", repo_full);
                    }
                }

                // Update state after sending attempts
                state.update_last_check(&repo_full, now);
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
