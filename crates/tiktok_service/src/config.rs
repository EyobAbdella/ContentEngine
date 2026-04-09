use std::env;
use rand::Rng;
use sha2::Digest;
use base64::Engine;

/// Configuration for TikTok API integration.
///
/// Required environment variables:
/// - `TIKTOK_CLIENT_KEY`      — TikTok app Client Key
/// - `TIKTOK_CLIENT_SECRET`   — TikTok app Client Secret
/// - `TIKTOK_REDIRECT_URI`    — OAuth2 callback URL (default: http://localhost:3002/auth/tiktok/callback)
#[derive(Debug, Clone)]
pub struct TikTokConfig {
    pub client_key: String,
    pub client_secret: String,
    pub redirect_uri: String,
}

impl TikTokConfig {
    /// Load configuration from environment variables.
    pub fn from_env() -> Self {
        let base_url = env::var("BASE_URL")
            .unwrap_or_else(|_| "http://localhost:3002".to_string());
        let base_url = base_url.trim_end_matches('/');

        let redirect_uri = format!("{}/auth/tiktok/callback", base_url);

        Self {
            client_key: env::var("TIKTOK_CLIENT_KEY")
                .expect("TIKTOK_CLIENT_KEY must be set"),
            client_secret: env::var("TIKTOK_CLIENT_SECRET")
                .expect("TIKTOK_CLIENT_SECRET must be set"),
            redirect_uri,
        }
    }

    /// Build the TikTok OAuth2 authorization URL.
    ///
    /// Scopes requested:
    /// - `user.info.basic`  — Basic user profile
    /// - `video.publish`    — Publish videos
    /// - `video.list`       — List user videos
    pub fn oauth_url(&self, csrf_state: &str) -> (String, String) {
        let scopes = "user.info.basic,video.upload,video.publish";

        // Generate PKCE code_verifier (min 43 chars per spec)
        let mut verifier_bytes: [u8; 32] = [0; 32];
        rand::thread_rng().fill(&mut verifier_bytes);
        let code_verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(verifier_bytes);

        // Generate code_challenge (SHA256 of verifier, base64 url encoded)
        let mut hasher = sha2::Sha256::new();
        hasher.update(code_verifier.as_bytes());
        let code_challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(hasher.finalize());

        let url = format!(
            "https://www.tiktok.com/v2/auth/authorize/?\
             client_key={}\
             &response_type=code\
             &scope={}\
             &redirect_uri={}\
             &state={}\
             &code_challenge={}\
             &code_challenge_method=S256",
            urlencoding(&self.client_key),
            urlencoding(scopes),
            urlencoding(&self.redirect_uri),
            urlencoding(csrf_state),
            urlencoding(&code_challenge),
        );

        (url, code_verifier)
    }
}

/// Percent-encode special URL characters.
fn urlencoding(s: &str) -> String {
    s.replace(' ', "%20")
        .replace("://", "%3A%2F%2F")
        .replace('/', "%2F")
        .replace(':', "%3A")
        .replace('?', "%3F")
        .replace('&', "%26")
        .replace('=', "%3D")
        .replace(',', "%2C")
}
