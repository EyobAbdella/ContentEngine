use crate::config::InstagramConfig;
use crate::token_store::StoredToken;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct IgTokenResponse {
    access_token: String,
    user_id: serde_json::Value,
}

#[derive(Debug, Deserialize)]
struct LongLivedIgTokenResponse {
    access_token: String,
    expires_in: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct IgMeResponse {
    username: Option<String>,
}

/// Exchange the OAuth authorization code from Instagram Direct Login.
///
/// Flow:
/// 1. Exchange code at api.instagram.com → short-lived Instagram token + user_id
/// 2. Exchange short-lived token at graph.instagram.com → long-lived token (60 days)
/// 3. Store the token immediately without querying Facebook Pages!
pub async fn exchange_code_for_token(
    code: &str,
    config: &InstagramConfig,
    token_store: &crate::token_store::TokenStore,
) -> Result<StoredToken, String> {
    let client = reqwest::Client::new();

    // Step 1: Exchange authorization code for short-lived access token
    tracing::info!("Exchanging code for short-lived Instagram token...");
    
    // Instagram requires the POST body to be form-urlencoded
    let params = [
        ("client_id", config.app_id.clone()),
        ("client_secret", config.app_secret.clone()),
        ("grant_type", "authorization_code".to_string()),
        ("redirect_uri", config.redirect_uri.clone()),
        ("code", code.to_string()),
    ];
    let form_body = serde_urlencoded::to_string(&params).map_err(|e| e.to_string())?;

    let resp = client
        .post("https://api.instagram.com/oauth/access_token")
        .header("Content-Type", "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .await
        .map_err(|e| format!("Token exchange request failed: {e}"))?;

    let resp_text = resp
        .text()
        .await
        .map_err(|e| format!("Failed to read token response: {e}"))?;

    tracing::debug!("Short-lived token response: {}", resp_text);

    let short_lived: IgTokenResponse = serde_json::from_str(&resp_text)
        .map_err(|e| format!("Failed to parse token response: {e} — body: {resp_text}"))?;
        
    let ig_user_id = match short_lived.user_id {
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => s,
        _ => return Err("Unexpected user_id format from Instagram".to_string()),
    };

    // Step 2: Exchange for long-lived token
    tracing::info!("Exchanging for long-lived Instagram token...");
    let ll_url = format!(
        "https://graph.instagram.com/access_token?grant_type=ig_exchange_token&client_secret={}&access_token={}",
        config.app_secret, short_lived.access_token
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

    let long_lived: LongLivedIgTokenResponse = serde_json::from_str(&ll_text)
        .map_err(|e| format!("Failed to parse long-lived token: {e} — body: {ll_text}"))?;

    // Optional: Get basic profile data to store the username visually
    let me_url = format!(
        "https://graph.instagram.com/me?fields=username&access_token={}",
        long_lived.access_token
    );
    let ig_username = if let Ok(resp) = client.get(&me_url).send().await {
        if let Ok(text) = resp.text().await {
            if let Ok(me) = serde_json::from_str::<IgMeResponse>(&text) {
                me.username.unwrap_or(ig_user_id.clone())
            } else {
                ig_user_id.clone()
            }
        } else {
            ig_user_id.clone()
        }
    } else {
        ig_user_id.clone()
    };

    let stored = StoredToken {
        access_token: long_lived.access_token,
        ig_user_id: ig_user_id.clone(),
        ig_username,
        page_id: "DIRECT_IG_LOGIN".to_string(), // We don't use FB Pages anymore!
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs(),
        expires_in: long_lived.expires_in.unwrap_or(5_184_000), // 60 days default
    };

    token_store.save_token(&stored)
        .await
        .map_err(|e| format!("Failed to save token to database: {e}"))?;

    tracing::info!(
        "Successfully authenticated Instagram account ID: {}",
        stored.ig_user_id
    );

    Ok(stored)
}
