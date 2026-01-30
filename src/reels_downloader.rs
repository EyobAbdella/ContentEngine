use rand::Rng;
use reqwest::blocking::{Client, Response};
use reqwest::header::{HeaderMap, HeaderValue};
use serde_json::Value;
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

const SHORTCODE: &str = "DQvTzG3DCDw";
const DOC_ID: &str = "8845758582119845";
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36";

fn main() {
    println!("Fetching Reel: {}", SHORTCODE);

    let client = Client::builder()
        .cookie_store(true)
        .user_agent(USER_AGENT)
        .build()
        .expect("Failed to build client");

    let mut headers = HeaderMap::new();
    headers.insert("Accept-Encoding", HeaderValue::from_static("gzip, deflate"));
    headers.insert("Accept-Language", HeaderValue::from_static("en-US,en;q=0.8"));
    headers.insert("Referer", HeaderValue::from_static("https://www.instagram.com/"));

    let url = "https://www.instagram.com/graphql/query";

    let variables = serde_json::json!({
        "shortcode": SHORTCODE
    });

    let params = [
        ("variables", variables.to_string()),
        ("doc_id", DOC_ID.to_string()),
        ("server_timestamps", "true".to_string()),
    ];

    println!("Initializing anonymous session...");

    for attempt in 1..=3 {
        let response = client
            .post(url)
            .headers(headers.clone())
            .form(&params)
            .send();

        match response {
            Ok(r) => {
                if r.status().is_success() {
                    println!("Session active. Request successful.");
                    handle_success(r);
                    return;
                } else if r.status().as_u16() == 403 {
                    println!("403 Forbidden on attempt {}", attempt);
                } else {
                    println!(
                        "HTTP {} on attempt {}",
                        r.status().as_u16(),
                        attempt
                    );
                }
            }
            Err(e) => {
                println!("Request error: {}", e);
            }
        }

        let wait = rand::thread_rng().gen_range(2..=5);
        sleep(Duration::from_secs(wait));
    }

    println!("Failed to fetch video after retries.");
}

fn handle_success(response: Response) {
    let json: Value = match response.json() {
        Ok(v) => v,
        Err(e) => {
            println!("JSON parse error: {}", e);
            return;
        }
    };

    let media = json
        .get("data")
        .and_then(|d| d.get("xdt_shortcode_media"));

    let Some(media) = media else {
        println!("xdt_shortcode_media not found");
        return;
    };

    let video_url = media.get("video_url").and_then(|v| v.as_str());

    let Some(video_url) = video_url else {
        println!("No video_url in metadata");
        return;
    };

    println!("Found video URL");
    download_video(video_url, PathBuf::from(format!("{}.mp4", SHORTCODE)));
}

fn download_video(url: &str, output: PathBuf) {
    println!("Downloading to {:?}", output);

    let client = Client::new();
    let response = client.get(url).send();

    let mut response = match response {
        Ok(r) => r,
        Err(e) => {
            println!("Download error: {}", e);
            return;
        }
    };

    if !response.status().is_success() {
        println!("Download failed: HTTP {}", response.status());
        return;
    }

    let mut file = match File::create(&output) {
        Ok(f) => f,
        Err(e) => {
            println!("File error: {}", e);
            return;
        }
    };

    if let Err(e) = response.copy_to(&mut file) {
        println!("Write error: {}", e);
        return;
    }

    println!("Download complete");
}


