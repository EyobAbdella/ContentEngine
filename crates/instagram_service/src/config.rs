use std::env;

/// Configuration for Instagram/Meta API integration
#[derive(Debug, Clone)]
pub struct InstagramConfig {
    pub app_id: String,
    pub app_secret: String,
    pub redirect_uri: String,
    pub public_url: String,
}

impl InstagramConfig {
    /// Load configuration from environment variables.
    ///
    /// Required env vars:
    /// - INSTAGRAM_APP_ID
    /// - INSTAGRAM_APP_SECRET  
    /// - INSTAGRAM_REDIRECT_URI
    pub fn from_env() -> Self {
        let redirect_uri = env::var("INSTAGRAM_REDIRECT_URI")
            .unwrap_or_else(|_| "http://localhost:3000/auth/instagram/callback".to_string());
            
        let public_url = env::var("PUBLIC_SERVER_URL")
            .unwrap_or_else(|_| {
                // Auto-extract the base URL from the redirect URI if not provided
                redirect_uri.split("/auth/").next().unwrap_or("http://localhost:3000").to_string()
            });

        Self {
            app_id: env::var("INSTAGRAM_APP_ID")
                .expect("INSTAGRAM_APP_ID must be set"),
            app_secret: env::var("INSTAGRAM_APP_SECRET")
                .expect("INSTAGRAM_APP_SECRET must be set"),
            redirect_uri,
            public_url,
        }
    }

    /// Build the exact Instagram Direct OAuth authorization URL.
    pub fn oauth_url(&self) -> String {
        format!(
            "https://www.instagram.com/oauth/authorize?force_reauth=true&client_id={}&redirect_uri={}&response_type=code&scope=instagram_business_basic%2Cinstagram_business_content_publish",
            self.app_id,
            urlencoding(&self.redirect_uri)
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
