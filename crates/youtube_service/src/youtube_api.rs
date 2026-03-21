use crate::error::AppError;
use serde::{Deserialize, Serialize};

// ─── YouTube API Response Types ────────────────────────────────

/// Error envelope from the YouTube Data API v3.
#[derive(Debug, Deserialize)]
struct YouTubeErrorResponse {
    error: Option<YouTubeErrorDetail>,
}

#[derive(Debug, Deserialize)]
struct YouTubeErrorDetail {
    code: Option<i64>,
    message: String,
    errors: Option<Vec<YouTubeErrorReason>>,
}

#[derive(Debug, Deserialize)]
struct YouTubeErrorReason {
    reason: Option<String>,
    #[allow(dead_code)]
    domain: Option<String>,
}

/// Response from the resumable upload initiation.
#[derive(Debug, Deserialize, Serialize)]
pub struct VideoResource {
    pub id: Option<String>,
    pub snippet: Option<VideoSnippet>,
    pub status: Option<VideoStatus>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoSnippet {
    pub title: Option<String>,
    pub description: Option<String>,
    pub channel_id: Option<String>,
    pub published_at: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoStatus {
    pub upload_status: Option<String>,
    pub privacy_status: Option<String>,
}

/// Response from channels.list
#[derive(Debug, Deserialize, Serialize)]
pub struct ChannelListResponse {
    pub items: Option<Vec<ChannelItem>>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ChannelItem {
    pub id: String,
    pub snippet: Option<ChannelSnippet>,
    pub statistics: Option<ChannelStatistics>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ChannelSnippet {
    pub title: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelStatistics {
    pub view_count: Option<String>,
    pub subscriber_count: Option<String>,
    pub video_count: Option<String>,
}

/// Response from videos.list
#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoListResponse {
    pub items: Option<Vec<VideoListItem>>,
    pub page_info: Option<PageInfo>,
    pub next_page_token: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoListItem {
    pub id: String,
    pub snippet: Option<VideoSnippet>,
    pub statistics: Option<VideoStatistics>,
    pub status: Option<VideoStatus>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoStatistics {
    pub view_count: Option<String>,
    pub like_count: Option<String>,
    pub comment_count: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub total_results: Option<i64>,
    pub results_per_page: Option<i64>,
}

// ─── Helper: check for YouTube API errors ─────────────────────

fn check_youtube_error(body: &str) -> Result<(), AppError> {
    if let Ok(err_resp) = serde_json::from_str::<YouTubeErrorResponse>(body) {
        if let Some(detail) = err_resp.error {
            // Detect quota exhaustion
            let is_quota = detail.errors.as_ref().map_or(false, |errs| {
                errs.iter()
                    .any(|e| e.reason.as_deref() == Some("quotaExceeded"))
            });
            if is_quota {
                return Err(AppError::RateLimited(format!(
                    "YouTube API quota exceeded: {}",
                    detail.message
                )));
            }
            return Err(AppError::YouTubeApi(format!(
                "[{}] {}",
                detail.code.unwrap_or(0),
                detail.message
            )));
        }
    }
    Ok(())
}

// ─── Upload a Video (Resumable Upload) ────────────────────────

/// Upload a video to YouTube using the resumable upload protocol.
///
/// Steps:
/// 1. POST metadata to initiate the resumable upload → receive an `upload_url`
/// 2. PUT the raw video bytes to the `upload_url`
///
/// Returns the created `VideoResource` on success.
pub async fn upload_video(
    access_token: &str,
    video_bytes: Vec<u8>,
    title: &str,
    description: &str,
    privacy: &str,
    tags: Option<Vec<String>>,
) -> Result<VideoResource, AppError> {
    let client = reqwest::Client::new();

    // ── Step 1: Initiate resumable upload ──
    tracing::info!("Initiating resumable upload for \"{}\"...", title);

    let mut snippet = serde_json::json!({
        "title": title,
        "description": description,
        "categoryId": "22",
    });
    if let Some(ref t) = tags {
        snippet["tags"] = serde_json::json!(t);
    }

    let metadata = serde_json::json!({
        "snippet": snippet,
        "status": {
            "privacyStatus": privacy,
            "selfDeclaredMadeForKids": false,
        }
    });

    let init_resp = client
        .post("https://www.googleapis.com/upload/youtube/v3/videos?uploadType=resumable&part=snippet,status")
        .bearer_auth(access_token)
        .header("Content-Type", "application/json; charset=UTF-8")
        .header("X-Upload-Content-Type", "video/*")
        .header("X-Upload-Content-Length", video_bytes.len().to_string())
        .json(&metadata)
        .send()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Upload initiation failed: {e}")))?;

    if !init_resp.status().is_success() {
        let err_body = init_resp.text().await.unwrap_or_default();
        check_youtube_error(&err_body)?;
        return Err(AppError::YouTubeApi(format!(
            "Upload initiation returned non-200: {err_body}"
        )));
    }

    let upload_url = init_resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .ok_or_else(|| {
            AppError::YouTubeApi("No Location header in resumable upload response".to_string())
        })?;

    tracing::info!("Resumable upload URL obtained, uploading {} bytes...", video_bytes.len());

    // ── Step 2: Upload the video bytes ──
    let upload_resp = client
        .put(&upload_url)
        .header("Content-Type", "video/*")
        .header("Content-Length", video_bytes.len().to_string())
        .body(video_bytes)
        .send()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Video upload failed: {e}")))?;

    let upload_body = upload_resp
        .text()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Failed to read upload response: {e}")))?;

    tracing::debug!("Upload response: {}", upload_body);

    check_youtube_error(&upload_body)?;

    let video: VideoResource = serde_json::from_str(&upload_body).map_err(|e| {
        AppError::YouTubeApi(format!(
            "Failed to parse upload response: {e} — body: {upload_body}"
        ))
    })?;

    tracing::info!(
        "Video uploaded successfully! ID: {:?}",
        video.id
    );

    Ok(video)
}

// ─── Update Video Metadata ────────────────────────────────────

/// Update the metadata (title, description) of an existing video.
pub async fn update_video_metadata(
    access_token: &str,
    video_id: &str,
    title: Option<&str>,
    description: Option<&str>,
    tags: Option<Vec<String>>,
) -> Result<VideoResource, AppError> {
    let client = reqwest::Client::new();

    // First, fetch the current snippet to preserve fields we're not updating
    tracing::info!("Updating metadata for video {}...", video_id);

    let mut snippet = serde_json::json!({});
    if let Some(t) = title {
        snippet["title"] = serde_json::json!(t);
    }
    if let Some(d) = description {
        snippet["description"] = serde_json::json!(d);
    }
    if let Some(t) = tags {
        snippet["tags"] = serde_json::json!(t);
    }
    // categoryId is required when updating snippet
    snippet["categoryId"] = serde_json::json!("22");

    let body = serde_json::json!({
        "id": video_id,
        "snippet": snippet,
    });

    let resp = client
        .put("https://www.googleapis.com/youtube/v3/videos?part=snippet")
        .bearer_auth(access_token)
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Update metadata request failed: {e}")))?;

    let resp_body = resp
        .text()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Failed to read update response: {e}")))?;

    tracing::debug!("Update metadata response: {}", resp_body);
    check_youtube_error(&resp_body)?;

    let video: VideoResource = serde_json::from_str(&resp_body).map_err(|e| {
        AppError::YouTubeApi(format!(
            "Failed to parse update response: {e} — body: {resp_body}"
        ))
    })?;

    tracing::info!("Video {} metadata updated successfully", video_id);
    Ok(video)
}

// ─── List Channel Videos ──────────────────────────────────────

/// List videos uploaded to the authenticated user's channel.
///
/// Uses `search.list` with `forMine=true` to get videos for the authenticated channel,
/// then enriches with `videos.list` for full statistics.
pub async fn list_my_videos(
    access_token: &str,
    max_results: u32,
    page_token: Option<&str>,
) -> Result<VideoListResponse, AppError> {
    let client = reqwest::Client::new();

    tracing::info!("Listing videos (max_results={})...", max_results);

    let mut search_url = format!(
        "https://www.googleapis.com/youtube/v3/search?part=snippet&forMine=true&type=video&maxResults={}&order=date",
        max_results
    );
    if let Some(pt) = page_token {
        search_url.push_str(&format!("&pageToken={}", pt));
    }

    // Step 1: search.list to get video IDs
    let search_resp = client
        .get(&search_url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Search request failed: {e}")))?;

    let search_body = search_resp
        .text()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Failed to read search response: {e}")))?;

    check_youtube_error(&search_body)?;

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SearchResult {
        items: Option<Vec<SearchItem>>,
        next_page_token: Option<String>,
    }

    #[derive(Deserialize)]
    struct SearchItem {
        id: SearchItemId,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct SearchItemId {
        video_id: Option<String>,
    }

    let search: SearchResult = serde_json::from_str(&search_body).map_err(|e| {
        AppError::YouTubeApi(format!("Failed to parse search response: {e} — body: {search_body}"))
    })?;

    let video_ids: Vec<String> = search
        .items
        .unwrap_or_default()
        .into_iter()
        .filter_map(|item| item.id.video_id)
        .collect();

    if video_ids.is_empty() {
        return Ok(VideoListResponse {
            items: Some(vec![]),
            page_info: None,
            next_page_token: search.next_page_token,
        });
    }

    // Step 2: videos.list to get full details
    let ids_str = video_ids.join(",");
    let videos_url = format!(
        "https://www.googleapis.com/youtube/v3/videos?part=snippet,statistics,status&id={}",
        ids_str
    );
    let videos_resp = client
        .get(&videos_url)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Videos list request failed: {e}")))?;

    let videos_body = videos_resp
        .text()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Failed to read videos response: {e}")))?;

    check_youtube_error(&videos_body)?;

    let mut result: VideoListResponse = serde_json::from_str(&videos_body).map_err(|e| {
        AppError::YouTubeApi(format!(
            "Failed to parse videos response: {e} — body: {videos_body}"
        ))
    })?;

    // Carry over the next page token from the search result
    result.next_page_token = search.next_page_token;

    tracing::info!(
        "Listed {} videos",
        result.items.as_ref().map_or(0, |i| i.len())
    );

    Ok(result)
}

// ─── Channel Analytics (Basic) ────────────────────────────────

/// Get basic channel statistics (views, subscribers, video count).
///
/// Uses `channels.list?mine=true` with `statistics` part.
pub async fn get_channel_analytics(
    access_token: &str,
) -> Result<ChannelItem, AppError> {
    let client = reqwest::Client::new();

    tracing::info!("Fetching channel analytics...");

    let resp = client
        .get("https://www.googleapis.com/youtube/v3/channels?part=snippet,statistics&mine=true")
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Channel analytics request failed: {e}")))?;

    let body = resp
        .text()
        .await
        .map_err(|e| AppError::YouTubeApi(format!("Failed to read analytics response: {e}")))?;

    check_youtube_error(&body)?;

    let list: ChannelListResponse = serde_json::from_str(&body).map_err(|e| {
        AppError::YouTubeApi(format!(
            "Failed to parse analytics response: {e} — body: {body}"
        ))
    })?;

    list.items
        .and_then(|mut items| if items.is_empty() { None } else { Some(items.remove(0)) })
        .ok_or_else(|| {
            AppError::YouTubeApi("No channel found for authenticated user".to_string())
        })
}
