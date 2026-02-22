use reqwest::{Client };
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::{json, Value};
use regex::Regex;
use std::collections::HashMap;
use std::io::{self};
use std::thread::sleep;
use std::time::Duration;
use std::path::Path;
use tokio::fs::create_dir_all;

const METADATA_DOC_ID: &str = "10015901848480474";
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

pub struct ReelDownloader {
    client: Client,
}

impl ReelDownloader {
    pub fn new() -> Self {
        let client = Client::builder()
            .cookie_store(true)
            .build()
            .expect("Failed to create client");
        Self { client }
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

    async fn fetch_metadata(&self, shortcode: &str) -> Option<Value> {
        println!("Fetching metadata for {} using Doc ID {}...", shortcode, METADATA_DOC_ID);

        let url = "https://www.instagram.com/graphql/query";
        let variables = json!({ "shortcode": shortcode });


        let mut params = HashMap::new();
        params.insert("variables", serde_json::to_string(&variables).unwrap());
        params.insert("doc_id", METADATA_DOC_ID.to_string());
        params.insert("server_timestamps", "true".to_string());

        let mut headers = HeaderMap::new();
        headers.insert("User-Agent", HeaderValue::from_static(USER_AGENT));
        headers.insert("accept", HeaderValue::from_static("*/*"));
        headers.insert("authority", HeaderValue::from_static("www.instagram.com"));
        headers.insert("scheme", HeaderValue::from_static("https"));
        headers.insert(
            "referer",
            HeaderValue::from_str(&format!("https://www.instagram.com/p/{}/", shortcode)).unwrap(),
        );


        for attempt in 1..=3 {
            let resp = self
                .client
                .post(url)
                .headers(headers.clone())
                .form(&params)
                .send()
                .await
                .ok()?;
            resp.cookies()
                .find(|c| c.name() == "csrftoken")
                .and_then(|csrf| {
                    headers.insert(
                        "X-CSRFToken", HeaderValue::from_str(csrf.value()).ok()?,
                    );
                    Some(())
                });

            if resp.status().is_success() {
                return resp.json::<Value>().await.ok();
            } else if resp.status().as_u16() == 403 {
                println!("Got 403 Forbidden (Attempt {}). Updating CSRF token...", attempt);
                sleep(Duration::from_secs(1));
                continue;
            } else {
                println!("HTTP Error: {}", resp.status());
                sleep(Duration::from_secs(2));
            }
        }

        None
    }

    async fn download_video(&self, video_url: &str, output_path: &str) -> io::Result<()>{
        println!("Download Video to {}...", output_path);
        if let Some(parent) = Path::new(output_path).parent(){
            create_dir_all(parent).await?;
        }
        let resp = self
                .client
                .get(video_url)
                .header("User-Agent", USER_AGENT)
                .send()
                .await
                .expect("Failed request");
        if !resp.status().is_success(){
            println!("Download failed: {}", resp.status());
            return Ok(());
        }

        let bytes = resp.bytes().await.expect("Failed to read body");
        tokio::fs::write(output_path, &bytes).await?;
        println!("Download Complete");
        Ok(())
    }

    pub async fn run(&self, url: &str) -> Option<String> {
        let shortcode = self.get_shortcode_from_url(url);
        let data = match self.fetch_metadata(&shortcode).await {
            Some(d) => d,
            None => {
                println!("Failed to fetch metadata");
                return None;
            }
        };

        let media = data
            .get("data")
            .and_then(|d| d.get("xdt_shortcode_media"));

        let media = match media {
            Some(m) => m,
            None => {
                println!("xdt_shortcode_media not found in response");
                let _ = std::fs::write("debug_instapprouch.json", serde_json::to_string_pretty(&data).unwrap());
                return None;
            }
        };

        let video_url = media
            .get("video_url")
            .and_then(|v| v.as_str());

        if let Some(url) = video_url {
            println!("Found video URL: {}...", &url[..50.min(url.len())]);
            let output_path = format!("./files/videos/repost/{}.mp4", shortcode);
            println!("{:?}", output_path);
            if let Err(e) = self.download_video(url, &output_path).await{
                println!("Download failed: {e}");
                return None;
            }
            Some(output_path)
        } else {
            println!("This post does not appear to contain a video_url.");
            None
        }
    }
}

