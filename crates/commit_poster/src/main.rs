use anyhow::{Context, Result};
use chrono::{Duration, Utc};
use dotenvy::dotenv;
use log::{debug, error, info};
use std::env;

mod generator;
mod github;
mod state;
mod telegram;

use state::AppState;

const STATE_FILE: &str = "commit_poster_state.json";
const STATE_KEY: &str = "__last_checked__";
// Default to checking every 5 hours if not specified
const DEFAULT_INTERVAL_SECS: u64 = 18000;

#[tokio::main]
async fn main() -> Result<()> {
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

    if env::var("OPENAI_API_KEY").is_err() {
        anyhow::bail!("OPENAI_API_KEY is required in .env for commit_poster bot");
    }

    let interval_secs = env::var("COMMIT_POSTER_INTERVAL_SECS")
        .or_else(|_| env::var("X_POST_INTERVAL_SECS"))
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(DEFAULT_INTERVAL_SECS);

    let username = github::get_username().context("Could not detect GitHub username")?;
    info!("Detected GitHub user: {}", username);

    let mut state = AppState::load(STATE_FILE).await?;

    loop {
        info!("Running periodic check for new commits...");
        match process_commits(&mut state, &username, &bot_token, &chat_id).await {
            Ok(_) => info!("Check completed successfully."),
            Err(e) => error!("Error during check: {:?}", e),
        }

        if let Err(e) = state.save(STATE_FILE).await {
            error!("Failed to save state: {:?}", e);
        }

        info!("Sleeping for {} seconds...", interval_secs);
        tokio::time::sleep(tokio::time::Duration::from_secs(interval_secs)).await;
    }
}

async fn process_commits(
    state: &mut AppState,
    username: &str,
    bot_token: &str,
    chat_id: &str,
) -> Result<()> {
    // Fetch events from the last 24 hours to ensure we don't miss delayed events
    // due to the GitHub Events API propagation delay.
    let since = Utc::now() - Duration::hours(24);

    info!("Fetching all your commits since {}", since.to_rfc3339());

    let commits = github::fetch_my_commits_since(username, &since)?;

    info!("GitHub API returned {} raw commits", commits.len());
    let mut new_commits = Vec::new();
    
    // For migrating from the old timestamp-based state: if we have no processed commits,
    // we use the old `__last_checked__` to avoid spamming the user with old commits.
    let legacy_cutoff = if state.processed_commits.is_empty() {
        state.get_last_check(STATE_KEY)
             .and_then(|ts| chrono::DateTime::parse_from_rfc3339(ts).ok())
             .map(|t| t.with_timezone(&Utc))
    } else {
        None
    };
    debug!("legacy_cutoff={:?}, processed_shas_count={}", legacy_cutoff, state.processed_commits.len());

    for commit in commits {
        debug!("Considering sha={} date={}", &commit.sha[..8], commit.date);
        if !state.processed_commits.contains(&commit.sha) {
            let mut skip = false;
            if let Some(cutoff) = legacy_cutoff {
                if let Ok(commit_time) = chrono::DateTime::parse_from_rfc3339(&commit.date) {
                    if commit_time.with_timezone(&Utc) <= cutoff {
                        debug!("Skipping sha={} (before legacy cutoff {})", &commit.sha[..8], cutoff);
                        skip = true;
                    }
                }
            }

            if !skip {
                debug!("Accepting sha={}", &commit.sha[..8]);
                new_commits.push(commit.clone());
            }
            state.processed_commits.push(commit.sha.clone());
        } else {
            debug!("Skipping sha={} (already processed)", &commit.sha[..8]);
        }
    }

    // Keep only the last 1000 processed commits to avoid unbounded growth
    if state.processed_commits.len() > 1000 {
        let excess = state.processed_commits.len() - 1000;
        state.processed_commits.drain(0..excess);
    }

    state.update_last_check(STATE_KEY, Utc::now().to_rfc3339());

    if new_commits.is_empty() {
        info!("No commits found since last check.");
        return Ok(());
    }

    // Group commits by repo for better AI context
    let mut repos: std::collections::HashMap<String, Vec<github::CommitInfo>> =
        std::collections::HashMap::new();
    for commit in new_commits {
        repos.entry(commit.repo.clone()).or_default().push(commit);
    }

    info!(
        "Found commits across {} repo(s). Generating posts...",
        repos.len()
    );

    for (repo_full, repo_commits) in &repos {
        info!("  {} commit(s) in {}", repo_commits.len(), repo_full);

        match generator::generate_tweets(repo_commits).await {
            Ok(content) => {
                let options = generator::parse_tweet_options(&content);

                if !options.x_posts.is_empty() {
                    let mut x_message =
                        format!("🚀 <b>New X / Twitter Ideas for {}!</b>\n\n", repo_full);
                    for (i, opt) in options.x_posts.iter().enumerate().take(5) {
                        x_message.push_str(&format!(
                            "<b>Option {}</b>:\n<code>{}</code>\n\n",
                            i + 1,
                            html_escape(opt)
                        ));
                    }
                    if let Err(e) = telegram::send_to_telegram(bot_token, chat_id, &x_message).await
                    {
                        error!("Failed to send X message for {}: {:?}", repo_full, e);
                    } else {
                        info!("Sent X ideas for {} to Telegram", repo_full);
                    }
                }

                if !options.linkedin_posts.is_empty() {
                    let mut ln_message =
                        format!("💼 <b>New LinkedIn Ideas for {}!</b>\n\n", repo_full);
                    for (i, opt) in options.linkedin_posts.iter().enumerate().take(3) {
                        ln_message.push_str(&format!(
                            "<b>Option {}</b>:\n<code>{}</code>\n\n",
                            i + 1,
                            html_escape(opt)
                        ));
                    }
                    if let Err(e) =
                        telegram::send_to_telegram(bot_token, chat_id, &ln_message).await
                    {
                        error!("Failed to send LinkedIn message for {}: {:?}", repo_full, e);
                    } else {
                        info!("Sent LinkedIn ideas for {} to Telegram", repo_full);
                    }
                }
            }
            Err(e) => {
                error!("Failed to generate posts for {}: {:?}", repo_full, e);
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
