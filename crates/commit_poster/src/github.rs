use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::process::Command;

/// A single GitHub commit with its message and diff.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitInfo {
    pub sha: String,
    pub message: String,
    pub date: String,
    pub diff: String,
    pub repo: String,
}

/// Fetch recent commits from a GitHub repo since a given SHA or timestamp.
/// Uses `gh` CLI which must be authenticated.
pub fn fetch_commits_since(
    owner: &str,
    repo: &str,
    since: Option<&str>, // ISO 8601 timestamp or empty for recent
    limit: usize,
) -> Result<Vec<CommitInfo>> {
    // Get commit list using gh api
    let since_param = match since {
        Some(ts) => format!("&since={}", ts),
        None => String::new(),
    };

    // Quick hack to ensure ContentEngine's 'develop' pushes are caught
    let branch_param = if repo == "ContentEngine" {
        "&sha=develop"
    } else {
        ""
    };

    let output = Command::new("gh")
        .args([
            "api",
            &format!(
                "repos/{}/{}/commits?per_page={}{}{}",
                owner, repo, limit, since_param, branch_param
            ),
        ])
        .output()
        .context("Failed to execute `gh` CLI. Is it installed and authenticated?")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        // GitHub returns an HTTP 409 if the repository is completely empty. We can just ignore that.
        if stderr.contains("HTTP 409") || stderr.contains("is empty") {
            return Ok(Vec::new());
        }
        anyhow::bail!("gh api failed: {}", stderr);
    }

    let body = String::from_utf8_lossy(&output.stdout);
    let commits: Vec<serde_json::Value> =
        serde_json::from_str(&body).context("Failed to parse commits JSON")?;

    let mut result = Vec::new();

    for commit in commits.iter().take(limit) {
        let sha = commit["sha"].as_str().unwrap_or("").to_string();
        let message = commit["commit"]["message"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let date = commit["commit"]["committer"]["date"]
            .as_str()
            .unwrap_or("")
            .to_string();

        // Fetch diff for this commit
        let diff = fetch_commit_diff(owner, repo, &sha).unwrap_or_default();

        result.push(CommitInfo {
            sha,
            message,
            date,
            diff,
            repo: format!("{}/{}", owner, repo),
        });
    }

    Ok(result)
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

/// Get all repos for the authenticated user that have been pushed to recently.
pub fn list_active_repos(limit: usize) -> Result<Vec<(String, String)>> {
    let output = Command::new("gh")
        .args([
            "repo",
            "list",
            "--limit",
            &limit.to_string(),
            "--json",
            "owner,name",
        ])
        .output()
        .context("Failed to list repos")?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("gh repo list failed: {}", stderr);
    }

    let body = String::from_utf8_lossy(&output.stdout);
    let repos: Vec<serde_json::Value> =
        serde_json::from_str(&body).context("Failed to parse repos JSON")?;

    let mut result = Vec::new();
    for repo in repos {
        let owner = repo["owner"]["login"].as_str().unwrap_or("").to_string();
        let name = repo["name"].as_str().unwrap_or("").to_string();
        if !owner.is_empty() && !name.is_empty() {
            result.push((owner, name));
        }
    }

    Ok(result)
}
