use std::env;

/// Configuration for Instagram/Meta API integration
#[derive(Debug, Clone)]
pub struct InstagramConfig {
    pub app_id: String,
    pub app_secret: String,
    pub redirect_uri: String,
}

impl InstagramConfig {
    /// Load configuration from environment variables.
    ///
    /// Required env vars:
    /// - INSTAGRAM_APP_ID
    /// - INSTAGRAM_APP_SECRET  
    /// - INSTAGRAM_REDIRECT_URI
    pub fn from_env() -> Self {
        Self {
            app_id: env::var("INSTAGRAM_APP_ID")
                .expect("INSTAGRAM_APP_ID must be set"),
            app_secret: env::var("INSTAGRAM_APP_SECRET")
                .expect("INSTAGRAM_APP_SECRET must be set"),
            redirect_uri: env::var("INSTAGRAM_REDIRECT_URI")
                .unwrap_or_else(|_| "http://localhost:3000/auth/instagram/callback".to_string()),
        }
    }

    /// Build the Facebook OAuth authorization URL.
    /// Uses Facebook Login (not Instagram Basic Display) because we need
    /// instagram_content_publish permission which requires the Graph API.
    pub fn oauth_url(&self) -> String {
        let scopes = [
            "pages_show_list",
            "pages_read_engagement",
            "instagram_basic",
            "instagram_content_publish",
            "business_management",
        ]
        .join(",");

        format!(
            "https://www.facebook.com/v22.0/dialog/oauth?client_id={}&redirect_uri={}&scope={}&response_type=code",
            self.app_id,
            urlencoding(&self.redirect_uri),
            scopes
        )
    }
}

/// Simple URL encoding for the redirect URI
fn urlencoding(s: &str) -> String {
    s.replace("://", "%3A%2F%2F")
        .replace("/", "%2F")
        .replace(":", "%3A")
        .replace("?", "%3F")
        .replace("&", "%26")
        .replace("=", "%3D")
}
