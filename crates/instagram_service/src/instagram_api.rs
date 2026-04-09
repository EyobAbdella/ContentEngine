use serde::Deserialize;

/// Response from creating a media container
#[derive(Debug, Deserialize)]
pub struct CreateMediaResponse {
    pub id: String,
}

/// Status of a media container
#[derive(Debug, Deserialize)]
pub struct ContainerStatusResponse {
    pub status_code: Option<String>,
    pub status: Option<String>,
}

/// Response from publishing a media container
#[derive(Debug, Deserialize)]
pub struct PublishResponse {
    pub id: String,
}

/// Error response from the Graph API
#[derive(Debug, Deserialize)]
struct GraphApiError {
    error: Option<GraphApiErrorDetail>,
}

#[derive(Debug, Deserialize)]
struct GraphApiErrorDetail {
    message: String,
    #[allow(dead_code)]
    code: Option<i64>,
    #[allow(dead_code)]
    error_subcode: Option<i64>,
}

/// Create a Reels media container.
///
/// The `video_url` must be a publicly accessible URL to an MP4/MOV file.
/// Video requirements:
/// - Format: MP4 or MOV
/// - Codec: H.264 or HEVC
/// - Aspect ratio: 9:16 recommended (1080x1920)
/// - Duration: 3-90 seconds
/// - Max file size: 100MB
pub async fn create_reel_container(
    ig_user_id: &str,
    access_token: &str,
    video_url: &str,
    caption: Option<&str>,
    share_to_feed: bool,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let mut params = vec![
        ("media_type", "REELS".to_string()),
        ("video_url", video_url.to_string()),
        ("access_token", access_token.to_string()),
        (
            "share_to_feed",
            if share_to_feed { "true" } else { "false" }.to_string(),
        ),
    ];

    if let Some(cap) = caption {
        params.push(("caption", cap.to_string()));
    }

    let url = format!(
        "https://graph.instagram.com/{}/media",
        ig_user_id
    );

    tracing::info!("Creating reel container for IG user {}...", ig_user_id);

    let form_body = serde_urlencoded::to_string(&params).map_err(|e| e.to_string())?;

    let resp = client
        .post(&url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|e| format!("Create container request failed: {e}"))?;

    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read create container response: {e}"))?;

    tracing::debug!("Create container response: {}", body);

    // Check for API error
    if let Ok(err) = serde_json::from_str::<GraphApiError>(&body) {
        if let Some(detail) = err.error {
            return Err(format!("Instagram API error: {}", detail.message));
        }
    }

    let parsed: CreateMediaResponse = serde_json::from_str(&body)
        .map_err(|e| format!("Failed to parse create container response: {e} — body: {body}"))?;

    tracing::info!("Created media container: {}", parsed.id);
    Ok(parsed.id)
}

/// Check the status of a media container.
///
/// Returns the status code: EXPIRED, ERROR, FINISHED, IN_PROGRESS, PUBLISHED
pub async fn check_container_status(
    container_id: &str,
    access_token: &str,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let url = format!(
        "https://graph.instagram.com/{}?fields=status_code,status&access_token={}",
        container_id, access_token
    );

    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Status check request failed: {e}"))?;

    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read status response: {e}"))?;

    tracing::info!("Container status response: {}", body);

    let parsed: ContainerStatusResponse = serde_json::from_str(&body)
        .map_err(|e| format!("Failed to parse status response: {e} — body: {body}"))?;

    Ok(parsed.status_code.unwrap_or_else(|| "UNKNOWN".to_string()))
}

/// Publish a finished media container as a Reel.
pub async fn publish_container(
    ig_user_id: &str,
    container_id: &str,
    access_token: &str,
) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let url = format!(
        "https://graph.instagram.com/{}/media_publish",
        ig_user_id
    );

    let params = [
        ("creation_id", container_id),
        ("access_token", access_token),
    ];

    tracing::info!("Publishing container {} for IG user {}...", container_id, ig_user_id);

    let form_body = serde_urlencoded::to_string(&params).map_err(|e| e.to_string())?;

    let resp = client
        .post(&url)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|e| format!("Publish request failed: {e}"))?;

    let body = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read publish response: {e}"))?;

    tracing::debug!("Publish response: {}", body);

    // Check for API error
    if let Ok(err) = serde_json::from_str::<GraphApiError>(&body) {
        if let Some(detail) = err.error {
            return Err(format!("Instagram API error: {}", detail.message));
        }
    }

    let parsed: PublishResponse = serde_json::from_str(&body)
        .map_err(|e| format!("Failed to parse publish response: {e} — body: {body}"))?;

    tracing::info!("Published reel with media ID: {}", parsed.id);
    Ok(parsed.id)
}

/// Full reel publishing flow: create container → poll status → publish.
///
/// This handles the entire lifecycle:
/// 1. Creates a media container with the video URL
/// 2. Polls the container status until it's FINISHED (or errors/expires)
/// 3. Publishes the container as a Reel
///
/// Returns the published media ID on success.
pub async fn publish_reel(
    ig_user_id: &str,
    access_token: &str,
    video_url: &str,
    caption: Option<&str>,
    share_to_feed: bool,
) -> Result<String, String> {
    // Step 1: Create media container
    let container_id = create_reel_container(
        ig_user_id,
        access_token,
        video_url,
        caption,
        share_to_feed,
    )
    .await?;

    // Step 2: Poll for container status — video needs time to process
    tracing::info!("Waiting for media container to finish processing...");

    let max_attempts = 30; // Max ~5 minutes (30 * 10s)
    for attempt in 1..=max_attempts {
        // Wait before checking (Instagram needs processing time)
        tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;

        let status = check_container_status(&container_id, access_token).await?;
        tracing::info!(
            "Container {} status (attempt {}/{}): {}",
            container_id,
            attempt,
            max_attempts,
            status
        );

        match status.as_str() {
            "FINISHED" => {
                // Step 3: Publish
                let media_id =
                    publish_container(ig_user_id, &container_id, access_token).await?;
                return Ok(media_id);
            }
            "ERROR" => {
                return Err(format!(
                    "Media container {} encountered an error during processing",
                    container_id
                ));
            }
            "EXPIRED" => {
                return Err(format!(
                    "Media container {} expired before it could be published",
                    container_id
                ));
            }
            "IN_PROGRESS" => {
                // Keep polling
                continue;
            }
            other => {
                tracing::warn!("Unknown container status: {}", other);
                continue;
            }
        }
    }

    Err(format!(
        "Media container {} did not finish processing within the timeout period",
        container_id
    ))
}
