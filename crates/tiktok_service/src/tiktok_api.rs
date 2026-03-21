use crate::error::AppError;
use serde::{Deserialize, Serialize};

// ─── TikTok API Response Types ─────────────────────────────────

/// Generic TikTok API error envelope
#[derive(Debug, Deserialize)]
struct TikTokApiResponse {
    error: Option<TikTokApiError>,
}

#[derive(Debug, Deserialize)]
struct TikTokApiError {
    code: Option<String>,
    message: Option<String>,
    #[allow(dead_code)]
    log_id: Option<String>,
}

/// Response from the video publish init endpoint
#[derive(Debug, Deserialize)]
struct PublishInitResponse {
    data: Option<PublishInitData>,
    error: Option<TikTokApiError>,
}

#[derive(Debug, Deserialize)]
struct PublishInitData {
    publish_id: Option<String>,
    upload_url: Option<String>,
}

/// Response from the publish status query
#[derive(Debug, Deserialize, Serialize)]
pub struct PublishStatusResponse {
    pub data: Option<PublishStatusData>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PublishStatusData {
    pub status: Option<String>,
    pub publish_id: Option<String>,
    #[allow(dead_code)]
    pub uploaded_bytes: Option<u64>,
    pub video_id: Option<String>,
}

/// Video item from query/list
#[derive(Debug, Deserialize, Serialize)]
pub struct VideoItem {
    pub id: Option<String>,
    pub title: Option<String>,
    pub create_time: Option<i64>,
    pub share_url: Option<String>,
    pub duration: Option<i64>,
    pub like_count: Option<i64>,
    pub comment_count: Option<i64>,
    pub share_count: Option<i64>,
    pub view_count: Option<i64>,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct VideoListResponse {
    pub videos: Vec<VideoItem>,
    pub cursor: Option<i64>,
    pub has_more: Option<bool>,
}

// ─── Helper: check for TikTok API errors ──────────────────────

fn check_tiktok_error(body: &str) -> Result<(), AppError> {
    if let Ok(resp) = serde_json::from_str::<TikTokApiResponse>(body) {
        if let Some(err) = resp.error {
            let code = err.code.as_deref().unwrap_or("unknown");
            let message = err.message.as_deref().unwrap_or("Unknown TikTok API error");

            // Detect rate limiting
            if code == "spam_risk_too_many_posts" || code == "rate_limit_exceeded" {
                return Err(AppError::RateLimited(format!(
                    "TikTok rate limit: {} — {}",
                    code, message
                )));
            }

            // Only return error if it's not "ok"
            if code != "ok" {
                return Err(AppError::TikTokApi(format!("[{}] {}", code, message)));
            }
        }
    }
    Ok(())
}

// ─── Upload a Video (Direct Post via FILE_UPLOAD) ─────────────

/// Upload a video to TikTok using the Content Posting API v2 (Direct Post).
///
/// Steps:
/// 1. POST to `/v2/post/publish/video/init/` with metadata → get `upload_url`
/// 2. PUT the raw video bytes to the `upload_url`
///
/// The video will appear as a notification/draft in the user's TikTok inbox
/// for final confirmation (TikTok API requirement).
///
/// Returns the `publish_id` on success.
pub async fn upload_video(
    access_token: &str,
    video_bytes: Vec<u8>,
    title: &str,
    disable_comment: bool,
    disable_duet: bool,
    disable_stitch: bool,
) -> Result<String, AppError> {
    let client = reqwest::Client::new();
    let video_size = video_bytes.len();

    // ── Step 1: Initialize the direct post ──
    tracing::info!("Initializing TikTok video upload ({} bytes)...", video_size);

    let init_body = serde_json::json!({
        "post_info": {
            "title": title,
            "privacy_level": "SELF_ONLY",
            "disable_comment": disable_comment,
            "disable_duet": disable_duet,
            "disable_stitch": disable_stitch,
        },
        "source_info": {
            "source": "FILE_UPLOAD",
            "video_size": video_size,
            "chunk_size": video_size,
            "total_chunk_count": 1,
        }
    });

    let init_resp = client
        .post("https://open.tiktokapis.com/v2/post/publish/video/init/")
        .header("Authorization", format!("Bearer {}", access_token))
        .header("Content-Type", "application/json; charset=UTF-8")
        .json(&init_body)
        .send()
        .await
        .map_err(|e| AppError::TikTokApi(format!("Upload init request failed: {e}")))?;

    let init_text = init_resp
        .text()
        .await
        .map_err(|e| AppError::TikTokApi(format!("Failed to read init response: {e}")))?;

    tracing::debug!("Upload init response: {}", init_text);

    let init_parsed: PublishInitResponse = serde_json::from_str(&init_text)
        .map_err(|e| AppError::TikTokApi(format!("Failed to parse init response: {e} — body: {init_text}")))?;

    // Check for error
    if let Some(err) = &init_parsed.error {
        let code = err.code.as_deref().unwrap_or("unknown");
        let msg = err.message.as_deref().unwrap_or("Unknown error");
        if code != "ok" {
            return Err(AppError::TikTokApi(format!("[{code}] {msg}")));
        }
    }

    let data = init_parsed.data.ok_or_else(|| {
        AppError::TikTokApi(format!("No data in init response: {init_text}"))
    })?;

    let upload_url = data.upload_url.ok_or_else(|| {
        AppError::TikTokApi("No upload_url in init response".to_string())
    })?;

    let publish_id = data.publish_id.unwrap_or_else(|| "unknown".to_string());

    tracing::info!(
        "Upload URL obtained (publish_id={}), uploading {} bytes...",
        publish_id,
        video_size
    );

    // ── Step 2: Upload the video bytes ──
    let upload_resp = client
        .put(&upload_url)
        .header("Content-Type", "video/mp4")
        .header("Content-Length", video_size.to_string())
        .header("Content-Range", format!("bytes 0-{}/{}", video_size - 1, video_size))
        .body(video_bytes)
        .send()
        .await
        .map_err(|e| AppError::TikTokApi(format!("Video upload failed: {e}")))?;

    let upload_status = upload_resp.status();
    let upload_body = upload_resp.text().await.unwrap_or_default();

    tracing::debug!("Upload response [{}]: {}", upload_status, upload_body);

    if !upload_status.is_success() {
        check_tiktok_error(&upload_body)?;
        return Err(AppError::TikTokApi(format!(
            "Video upload returned [{}]: {}",
            upload_status, upload_body
        )));
    }

    tracing::info!(
        "Video uploaded successfully! publish_id: {}",
        publish_id
    );

    Ok(publish_id)
}

// ─── Check Publish Status ─────────────────────────────────────

/// Check the status of a video publish.
///
/// Status values: PROCESSING_UPLOAD, PROCESSING_DOWNLOAD, SEND_TO_USER_INBOX,
///                PUBLISH_COMPLETE, FAILED
pub async fn check_publish_status(
    access_token: &str,
    publish_id: &str,
) -> Result<PublishStatusData, AppError> {
    let client = reqwest::Client::new();

    let body = serde_json::json!({
        "publish_id": publish_id,
    });

    let resp = client
        .post("https://open.tiktokapis.com/v2/post/publish/status/fetch/")
        .header("Authorization", format!("Bearer {}", access_token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::TikTokApi(format!("Status check request failed: {e}")))?;

    let resp_body = resp
        .text()
        .await
        .map_err(|e| AppError::TikTokApi(format!("Failed to read status response: {e}")))?;

    tracing::info!("Publish status response: {}", resp_body);
    check_tiktok_error(&resp_body)?;

    let parsed: PublishStatusResponse = serde_json::from_str(&resp_body)
        .map_err(|e| AppError::TikTokApi(format!("Failed to parse status response: {e} — body: {resp_body}")))?;

    parsed.data.ok_or_else(|| {
        AppError::TikTokApi(format!("No data in status response: {resp_body}"))
    })
}

// ─── List User Videos ─────────────────────────────────────────

/// List videos for the authenticated user.
///
/// Uses the TikTok v2 video query endpoint.
pub async fn list_videos(
    access_token: &str,
    max_count: u32,
    cursor: Option<i64>,
) -> Result<VideoListResponse, AppError> {
    let client = reqwest::Client::new();

    tracing::info!("Listing TikTok videos (max_count={})...", max_count);

    let mut body = serde_json::json!({
        "max_count": max_count,
    });
    if let Some(c) = cursor {
        body["cursor"] = serde_json::json!(c);
    }

    let resp = client
        .post("https://open.tiktokapis.com/v2/video/list/?fields=id,title,create_time,share_url,duration,like_count,comment_count,share_count,view_count")
        .header("Authorization", format!("Bearer {}", access_token))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::TikTokApi(format!("Video list request failed: {e}")))?;

    let resp_body = resp
        .text()
        .await
        .map_err(|e| AppError::TikTokApi(format!("Failed to read list response: {e}")))?;

    tracing::debug!("Video list response: {}", resp_body);
    check_tiktok_error(&resp_body)?;

    #[derive(Deserialize)]
    struct ListWrapper {
        data: Option<ListData>,
    }

    #[derive(Deserialize)]
    struct ListData {
        videos: Option<Vec<VideoItem>>,
        cursor: Option<i64>,
        has_more: Option<bool>,
    }

    let parsed: ListWrapper = serde_json::from_str(&resp_body)
        .map_err(|e| AppError::TikTokApi(format!("Failed to parse list response: {e} — body: {resp_body}")))?;

    let data = parsed.data.unwrap_or(ListData {
        videos: Some(vec![]),
        cursor: None,
        has_more: Some(false),
    });

    tracing::info!(
        "Listed {} TikTok videos",
        data.videos.as_ref().map_or(0, |v| v.len())
    );

    Ok(VideoListResponse {
        videos: data.videos.unwrap_or_default(),
        cursor: data.cursor,
        has_more: data.has_more,
    })
}
