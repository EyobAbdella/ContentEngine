use reqwest::blocking::{Client, Response};
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::{json, Value};
use regex::Regex;
use std::fs::File;
use std::io::{self, Read, Write};
use std::thread::sleep;
use std::time::Duration;

const METADATA_DOC_ID: &str = "10015901848480474";
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

pub struct ReelDownloader {
    client: Client,
}

impl ReelDownloader {
    pub fn new() -> Self {
        let client = Self::anonymous_client();
        Self { client }
    }

    fn anonymous_client() -> Client {
        let mut headers = HeaderMap::new();

        headers.insert("Accept-Encoding", HeaderValue::from_static("gzip, deflate"));
        headers.insert("Accept-Language", HeaderValue::from_static("en-US,en;q=0.8"));
        headers.insert("Connection", HeaderValue::from_static("keep-alive"));
        headers.insert("Content-Length", HeaderValue::from_static("0"));
        headers.insert("Host", HeaderValue::from_static("www.instagram.com"));
        headers.insert("Origin", HeaderValue::from_static("https://www.instagram.com"));
        headers.insert("Referer", HeaderValue::from_static("https://www.instagram.com/"));
        headers.insert("User-Agent", HeaderValue::from_static(USER_AGENT));
        headers.insert("X-Instagram-AJAX", HeaderValue::from_static("1"));
        headers.insert("X-Requested-With", HeaderValue::from_static("XMLHttpRequest"));

        Client::builder()
            .default_headers(headers)
            .cookie_store(true)
            .build()
            .expect("Failed to build reqwest client")
    }

    pub fn extract_shortcode(&self, input: &str) -> String {
        let re = Regex::new(r"(?:p|reel|reels)/([A-Za-z0-9_-]+)").unwrap();

        if let Some(caps) = re.captures(input) {
            caps.get(1).unwrap().as_str().to_string()
        } else {
            input.trim_matches('/').to_string()
        }
    }

pub fn fetch_metadata(&self, shortcode: &str) -> Option<Value> {
    println!("Fetching metadata for {}", shortcode);

    let url = "https://www.instagram.com/graphql/query";
    let variables = json!({ "shortcode": shortcode });

    let mut form = std::collections::HashMap::new();
    form.insert("variables".to_string(), serde_json::to_string(&variables).unwrap());
    form.insert("doc_id".to_string(), METADATA_DOC_ID.to_string());
    form.insert("server_timestamps".to_string(), "true".to_string());

    let mut headers = HeaderMap::new();
    headers.insert("authority", HeaderValue::from_static("www.instagram.com"));
    headers.insert("scheme", HeaderValue::from_static("https"));
    headers.insert("accept", HeaderValue::from_static("*/*"));
    headers.insert(
        "referer",
        HeaderValue::from_str(&format!(
            "https://www.instagram.com/p/{}/",
            shortcode
        ))
        .unwrap(),
    );

    for attempt in 1..=3 {
        let resp = self
            .client
            .post(url)
            .headers(headers.clone())
            .form(&form)
            .send()
            .ok()?;

        if resp.status().is_success() {
            return resp.json::<Value>().ok();
        }

        if resp.status().as_u16() == 403 {
            println!("403 Forbidden (attempt {})", attempt);

            if let Some(set_cookie) = resp.headers().get("set-cookie") {
                if let Ok(cookie_str) = set_cookie.to_str() {
                    if let Some(csrf) = cookie_str
                        .split(';')
                        .find(|c| c.trim().starts_with("csrftoken="))
                        .map(|c| c.trim().replace("csrftoken=", ""))
                    {
                        headers.insert(
                            "X-CSRFToken",
                            HeaderValue::from_str(&csrf).unwrap(),
                        );
                    }
                }
            }

            sleep(Duration::from_secs(1));
            continue;
        }

        println!("HTTP error: {}", resp.status());
        sleep(Duration::from_secs(2));
    }

    None
}

    pub fn download_video(&self, video_url: &str, output_path: &str) -> io::Result<()> {
        println!("Downloading video to {}", output_path);

        let mut response: Response = self
            .client
            .get(video_url)
            .header("User-Agent", USER_AGENT)
            .send()
            .expect("Failed to download video");

        if !response.status().is_success() {
            println!("Download failed: {}", response.status());
            return Ok(());
        }

        let mut file = File::create(output_path)?;
        let mut buffer = [0u8; 8192];

        loop {
            let bytes = response.read(&mut buffer)?;
            if bytes == 0 {
                break;
            }
            file.write_all(&buffer[..bytes])?;
        }

        println!("Download complete");
        Ok(())
    }

    pub fn download_from_url(&self, target: &str) {
        let shortcode = self.extract_shortcode(target);

        let data = match self.fetch_metadata(&shortcode) {
            Some(d) => d,
            None => return,
        };

        let media = &data["data"]["xdt_shortcode_media"];
        if media.is_null() {
            println!("xdt_shortcode_media not found");

            let _ = std::fs::write(
                "debug_instapprouch.json",
                serde_json::to_string_pretty(&data).unwrap(),
            );
            return;
        }

        if let Some(video_url) = media.get("video_url").and_then(|v| v.as_str()) {
            let _ = self.download_video(video_url, &format!("{}.mp4", shortcode));
        } else {
            println!("No video_url found");
        }
    }
}

