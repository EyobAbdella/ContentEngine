use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use log::{debug, warn};
use serde::{Deserialize, Serialize};
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

/// A single GitHub commit with its message and diff.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitInfo {
    pub sha: String,
    pub message: String,
    pub date: String,
    pub diff: String,
    pub repo: String,
}

/// Fetch all commits authored by `username` across all their repos since `since`.
///
/// Strategy: list all repos via `user/repos`, filter to those with `pushed_at > since`,
/// then query the Commits API for each. This avoids the GitHub Events API which has
/// multi-hour propagation delays and causes the daemon to miss recent commits.
pub fn fetch_my_commits_since(
    username: &str,
    since: &DateTime<Utc>,
) -> Result<Vec<CommitInfo>> {
    let repos = list_recently_pushed_repos(since)?;
    debug!("Repos with recent pushes: {:?}", repos);

    let mut all_commits: Vec<CommitInfo> = Vec::new();
    let since_str = since.to_rfc3339();

    for (owner, repo) in &repos {
        let commits = fetch_repo_commits_since(owner, repo, username, &since_str)
            .unwrap_or_else(|e| {
                warn!("Failed to fetch commits for {}/{}: {:?}", owner, repo, e);
                Vec::new()
            });

        for commit in commits {
            // Deduplicate in case repos overlap
            if !all_commits.iter().any(|c| c.sha == commit.sha) {
                all_commits.push(commit);
            }
        }
    }

    Ok(all_commits)
}

/// Run a `gh api <url>` command with up to 3 attempts, sleeping 3s between.
/// Retries on both spawn failure and non-success exit (e.g. TLS handshake timeout).
fn gh_api(url: &str) -> Result<Output> {
    let mut last_err: Option<anyhow::Error> = None;
    for attempt in 1..=3u32 {
        let result = Command::new("gh").args(["api", url]).output();
        match result {
            Err(e) => {
                warn!("gh api {} attempt {} spawn failed: {:?}", url, attempt, e);
                last_err = Some(e.into());
            }
            Ok(out) if !out.status.success() => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                // Retry transient network errors; pass through real API errors (4xx)
                let is_transient = stderr.contains("TLS")
                    || stderr.contains("timeout")
                    || stderr.contains("connection")
                    || stderr.contains("net/http");
                if is_transient && attempt < 3 {
                    warn!("gh api {} attempt {} transient error, retrying: {}", url, attempt, stderr.trim());
                    last_err = Some(anyhow::anyhow!("transient: {}", stderr.trim()));
                } else {
                    // Non-transient or final attempt: return as-is for caller to handle
                    return Ok(out);
                }
            }
            Ok(out) => return Ok(out),
        }
        thread::sleep(Duration::from_secs(3));
    }
    Err(last_err.unwrap_or_else(|| anyhow::anyhow!("gh_api failed")))
}

/// Returns a list of (owner, repo) pairs where `pushed_at > since`.
/// Fetches all pages of `user/repos` (up to 300 repos).
fn list_recently_pushed_repos(since: &DateTime<Utc>) -> Result<Vec<(String, String)>> {
    let mut result = Vec::new();

    for page in 1..=3u32 {
        let url = format!(
            "user/repos?per_page=100&page={}&sort=pushed&direction=desc",
            page
        );

        let output = match gh_api(&url) {
            Ok(o) => o,
            Err(e) => {
                warn!("gh api user/repos page {} failed after retries: {:?}", page, e);
                break;
            }
        };

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            warn!("gh api user/repos page {} returned error: {}", page, stderr);
            break;
        }

        let body = String::from_utf8_lossy(&output.stdout);
        let repos: Vec<serde_json::Value> =
            serde_json::from_str(&body).context("Failed to parse repos JSON")?;

        if repos.is_empty() {
            break;
        }

        let mut found_old = false;
        for repo in &repos {
            let pushed_at_str = repo["pushed_at"].as_str().unwrap_or("");
            let pushed_at = match DateTime::parse_from_rfc3339(pushed_at_str) {
                Ok(t) => t.with_timezone(&Utc),
                Err(_) => continue,
            };

            // Repos are sorted by pushed desc; stop once we hit repos older than since
            if pushed_at <= *since {
                found_old = true;
                break;
            }

            let full_name = repo["full_name"].as_str().unwrap_or("").to_string();
            let parts: Vec<&str> = full_name.splitn(2, '/').collect();
            if parts.len() == 2 {
                result.push((parts[0].to_string(), parts[1].to_string()));
            }
        }

        if found_old {
            break;
        }
    }

    Ok(result)
}

/// Fetch commits in a specific repo authored by `author` since `since_str`.
fn fetch_repo_commits_since(
    owner: &str,
    repo: &str,
    author: &str,
    since_str: &str,
) -> Result<Vec<CommitInfo>> {
    let repo_full = format!("{}/{}", owner, repo);
    let url = format!(
        "repos/{}/{}/commits?author={}&since={}&per_page=30",
        owner, repo, author, since_str
    );

    debug!("Fetching commits from {}/{} since {}", owner, repo, since_str);

    let output = match gh_api(&url) {
        Ok(o) => o,
        Err(e) => {
            warn!("fetch commits for {}/{} failed after retries: {:?}", owner, repo, e);
            return Ok(Vec::new());
        }
    };

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        warn!("Commits API error for {}/{}: {}", owner, repo, stderr.trim());
        return Ok(Vec::new());
    }

    let body = String::from_utf8_lossy(&output.stdout);
    debug!("Commits API response for {}/{}: {} bytes", owner, repo, body.len());
    let commits: Vec<serde_json::Value> = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(e) => {
            warn!("Failed to parse commits JSON for {}/{}: {:?} | body[:200]: {}", owner, repo, e, &body.chars().take(200).collect::<String>());
            return Ok(Vec::new());
        }
    };

    debug!("{}/{}: parsed {} commits from API", owner, repo, commits.len());
    let mut result = Vec::new();
    for commit in &commits {
        let sha = commit["sha"].as_str().unwrap_or("").to_string();
        let message = commit["commit"]["message"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let date = commit["commit"]["author"]["date"]
            .as_str()
            .unwrap_or("")
            .to_string();

        if sha.is_empty() || message.is_empty() {
            continue;
        }

        let diff = fetch_commit_diff(owner, repo, &sha).unwrap_or_default();

        result.push(CommitInfo {
            sha,
            message,
            date,
            diff,
            repo: repo_full.clone(),
        });
    }

    Ok(result)
}

/// Get the authenticated GitHub username.
pub fn get_username() -> Result<String> {
    let output = Command::new("gh")
        .args(["api", "user", "--jq", ".login"])
        .output()
        .context("Failed to get GitHub username")?;

    if !output.status.success() {
        anyhow::bail!("Failed to get GitHub username");
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Fetch the diff for a single commit.
fn fetch_commit_diff(owner: &str, repo: &str, sha: &str) -> Result<String> {
    let output = Command::new("gh")
        .args([
            "api",
            &format!("repos/{}/{}/commits/{}", owner, repo, sha),
            "-H",
            "Accept: application/vnd.github.v3.diff",
        ])
        .output()
        .context("Failed to fetch commit diff")?;

    if !output.status.success() {
        return Ok(String::new());
    }

    let diff = String::from_utf8_lossy(&output.stdout).to_string();

    // Truncate very large diffs to keep within AI token limits
    let max_chars = 4000;
    if diff.len() > max_chars {
        Ok(format!(
            "{}\n\n... [diff truncated, {} more chars]",
            &diff[..max_chars],
            diff.len() - max_chars
        ))
    } else {
        Ok(diff)
    }
}
