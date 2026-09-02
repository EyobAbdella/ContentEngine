use regex::Regex;
use std::path::Path;
use tokio::fs::create_dir_all;
use tokio::process::Command;

pub struct ReelDownloader {}

impl ReelDownloader {
    pub fn new() -> Self {
        Self {}
    }

    fn get_shortcode_from_url(&self, url: &str) -> String {
        let re = Regex::new(r"(?:p|reel|reels)/([A-Za-z0-9_-]+)").unwrap();
        re.captures(url)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| url.trim_matches('/').to_string())
            .trim_end_matches('-')
            .to_string()
    }

    pub async fn run(&self, url: &str) -> Option<String> {
        let shortcode = self.get_shortcode_from_url(url);
        let output_path = format!("./files/videos/repost/{}.mp4", shortcode);

        println!("Downloading reel {} using yt-dlp to {}...", shortcode, output_path);

        if let Some(parent) = Path::new(&output_path).parent() {
            let _ = create_dir_all(parent).await;
        }

        let status = Command::new("yt-dlp")
            .arg(url)
            .arg("-o")
            .arg(&output_path)
            .arg("--merge-output-format")
            .arg("mp4")
            .status()
            .await;

        match status {
            Ok(status) if status.success() => {
                println!("Download Complete");
                Some(output_path)
            }
            Ok(status) => {
                println!("Download failed with status: {}", status);
                None
            }
            Err(e) => {
                println!("Failed to execute yt-dlp: {}", e);
                None
            }
        }
    }
}
