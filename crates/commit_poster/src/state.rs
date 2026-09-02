use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use tokio::fs;

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct AppState {
    /// Maps full repo name (owner/repo) to the last checked timestamp (ISO8601).
    pub last_checked_repos: HashMap<String, String>,
    /// Keep track of SHAs we've already processed so we don't duplicate.
    #[serde(default)]
    pub processed_commits: Vec<String>,
}

impl AppState {
    pub async fn load(path: &str) -> Result<Self> {
        if !Path::new(path).exists() {
            return Ok(Self::default());
        }
        let content = fs::read_to_string(path)
            .await
            .context("Failed to read state file")?;
        let state: AppState =
            serde_json::from_str(&content).context("Failed to parse state file")?;
        Ok(state)
    }

    pub async fn save(&self, path: &str) -> Result<()> {
        let content = serde_json::to_string_pretty(self).context("Failed to serialize state")?;
        fs::write(path, content)
            .await
            .context("Failed to write state file")?;
        Ok(())
    }

    pub fn get_last_check(&self, repo: &str) -> Option<&String> {
        self.last_checked_repos.get(repo)
    }

    pub fn update_last_check(&mut self, repo: &str, timestamp: String) {
        self.last_checked_repos.insert(repo.to_string(), timestamp);
    }
}
