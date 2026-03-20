use crate::config::InstagramConfig;
use crate::token_store::{StoredToken, save_token};
use serde::Deserialize;

/// Response from Facebook's OAuth token exchange
#[derive(Debug, Deserialize)]
struct FacebookTokenResponse {
    access_token: String,
    #[allow(dead_code)]
    token_type: Option<String>,
    #[allow(dead_code)]
    expires_in: Option<u64>,
}

/// Response from the long-lived token exchange
#[derive(Debug, Deserialize)]
struct LongLivedTokenResponse {
    access_token: String,
    #[allow(dead_code)]
    token_type: Option<String>,
    expires_in: Option<u64>,
}

/// Facebook Page info
#[derive(Debug, Deserialize)]
struct FacebookPage {
    id: String,
    #[allow(dead_code)]
    name: String,
    access_token: String,
}

/// Facebook Pages response
#[derive(Debug, Deserialize)]
struct PagesResponse {
    data: Vec<FacebookPage>,
}

/// Instagram Business Account linked to a Facebook Page
#[derive(Debug, Deserialize)]
struct IgBusinessAccount {
    id: String,
    #[allow(dead_code)]
    username: Option<String>,
}

/// Response when querying a page for its Instagram business account
#[derive(Debug, Deserialize)]
struct PageIgResponse {
    instagram_business_account: Option<IgBusinessAccount>,
}

/// Exchange the OAuth authorization code for tokens and resolve the IG Business Account.
///
/// Flow:
/// 1. Exchange code → short-lived Facebook User access token
/// 2. Exchange short-lived → long-lived token (60 days)
/// 3. Get Facebook Pages the user manages
/// 4. For each page, check for a linked Instagram Business Account
/// 5. Store the token + IG user ID
pub async fn exchange_code_for_token(
    code: &str,
    config: &InstagramConfig,
) -> Result<StoredToken, String> {
    let client = reqwest::Client::new();

    // Step 1: Exchange authorization code for short-lived access token
    tracing::info!("Exchanging authorization code for short-lived token...");
    let token_url = format!(
        "https://graph.facebook.com/v22.0/oauth/access_token?client_id={}&redirect_uri={}&client_secret={}&code={}",
        config.app_id, config.redirect_uri, config.app_secret, code
    );

    let resp = client
        .get(&token_url)
        .send()
        .await
        .map_err(|e| format!("Token exchange request failed: {e}"))?;

    let resp_text = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read token response: {e}"))?;

    tracing::debug!("Short-lived token response: {}", resp_text);

    let short_lived: FacebookTokenResponse = serde_json::from_str(&resp_text)
        .map_err(|e| format!("Failed to parse token response: {e} — body: {resp_text}"))?;

    // Step 2: Exchange for long-lived token
    tracing::info!("Exchanging for long-lived token...");
    let ll_url = format!(
        "https://graph.facebook.com/v22.0/oauth/access_token?grant_type=fb_exchange_token&client_id={}&client_secret={}&fb_exchange_token={}",
        config.app_id, config.app_secret, short_lived.access_token
    );

    let ll_resp = client
        .get(&ll_url)
        .send()
        .await
        .map_err(|e| format!("Long-lived token exchange failed: {e}"))?;

    let ll_text = ll_resp
        .text()
        .await
        .map_err(|e| format!("Failed to read long-lived token response: {e}"))?;

    tracing::debug!("Long-lived token response: {}", ll_text);

    let long_lived: LongLivedTokenResponse = serde_json::from_str(&ll_text)
        .map_err(|e| format!("Failed to parse long-lived token: {e} — body: {ll_text}"))?;

    // Step 3: Get user's Facebook Pages
    tracing::info!("Fetching Facebook Pages...");
    let pages_url = format!(
        "https://graph.facebook.com/v22.0/me/accounts?access_token={}",
        long_lived.access_token
    );

    let pages_resp = client
        .get(&pages_url)
        .send()
        .await
        .map_err(|e| format!("Pages request failed: {e}"))?;

    let pages_text = pages_resp
        .text()
        .await
        .map_err(|e| format!("Failed to read pages response: {e}"))?;

    tracing::debug!("Pages response: {}", pages_text);

    let pages: PagesResponse = serde_json::from_str(&pages_text)
        .map_err(|e| format!("Failed to parse pages: {e} — body: {pages_text}"))?;

    if pages.data.is_empty() {
        return Err("No Facebook Pages found. Make sure your Instagram Business Account is linked to a Facebook Page.".to_string());
    }

    // Step 4: Find Instagram Business Account linked to a page
    tracing::info!("Looking for Instagram Business Account...");
    for page in &pages.data {
        let ig_url = format!(
            "https://graph.facebook.com/v22.0/{}?fields=instagram_business_account{{id,username}}&access_token={}",
            page.id, page.access_token
        );

        let ig_resp = client
            .get(&ig_url)
            .send()
            .await
            .map_err(|e| format!("IG account request failed: {e}"))?;

        let ig_text = ig_resp
            .text()
            .await
            .map_err(|e| format!("Failed to read IG account response: {e}"))?;

        tracing::debug!("IG account response for page {}: {}", page.id, ig_text);

        if let Ok(ig_page) = serde_json::from_str::<PageIgResponse>(&ig_text) {
            if let Some(ig_account) = ig_page.instagram_business_account {
                let stored = StoredToken {
                    access_token: page.access_token.clone(),
                    ig_user_id: ig_account.id,
                    ig_username: ig_account.username.unwrap_or_default(),
                    page_id: page.id.clone(),
                    created_at: std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs(),
                    expires_in: long_lived.expires_in.unwrap_or(5_184_000), // 60 days default
                };

                save_token(&stored)?;
                tracing::info!(
                    "Successfully authenticated Instagram account: {} (ID: {})",
                    stored.ig_username,
                    stored.ig_user_id
                );

                return Ok(stored);
            }
        }
    }

    Err("No Instagram Business Account found linked to any of your Facebook Pages.".to_string())
}
