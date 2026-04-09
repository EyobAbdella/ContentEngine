use axum::{Router, routing::{get, post}};
use std::sync::Arc;
use tower_http::cors::{CorsLayer, Any};
mod config;
mod error;
mod oauth;
mod routes;
mod tiktok_api;
mod token_store;
use config::TikTokConfig;
use routes::AppState;
use std::path::Path;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt().with_target(false).with_level(true).init();
    dotenvy::dotenv().ok();

    let config = TikTokConfig::from_env();
    tracing::info!("TikTok Client Key: {}", config.client_key);
    tracing::info!("Redirect URI: {}", config.redirect_uri);

    let db_url = std::env::var("TIKTOK_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://tiktok_users.db".to_string());
    if db_url.starts_with("sqlite://") {
        let path = &db_url[9..];
        if !Path::new(path).exists() {
            tracing::info!("Creating fresh SQLite database at {}", path);
            std::fs::File::create(path).expect("Failed to create SQLite file");
        }
    }
    tracing::info!("Connecting to SQLite database at {}", db_url);
    let token_store = token_store::TokenStore::new(&db_url).await.expect("Failed to initialize database");

    let state = Arc::new(AppState {
        config,
        token_store,
        pkce_store: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
    });

    let cors = CorsLayer::new().allow_origin(Any).allow_methods(Any).allow_headers(Any);

    let app = Router::new()
        .route("/auth/tiktok", get(routes::auth_redirect))
        .route("/auth/tiktok/callback", get(routes::auth_callback))
        .route("/auth/tiktok/status", get(routes::auth_status))
        .route("/tiktok/accounts", get(routes::list_accounts))
        .route("/tiktok/upload", post(routes::upload_video))
        .route("/tiktok/publish-status", get(routes::publish_status))
        .route("/tiktok/videos", get(routes::list_videos))
        .route("/", get(health_check))
        .layer(cors)
        .with_state(state);

    let port = std::env::var("TIKTOK_SERVICE_PORT").unwrap_or_else(|_| "3002".to_string());
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("Failed to bind TCP listener");

    tracing::info!("🚀 TikTok Service running at http://localhost:{}", port);
    tracing::info!("📋 Endpoints:");
    tracing::info!("   GET  /auth/tiktok               — Start TikTok OAuth flow");
    tracing::info!("   GET  /auth/tiktok/callback       — OAuth callback");
    tracing::info!("   GET  /auth/tiktok/status          — Check auth status");
    tracing::info!("   GET  /tiktok/accounts             — List connected accounts");
    tracing::info!("   POST /tiktok/upload               — Upload a video");
    tracing::info!("   GET  /tiktok/publish-status       — Check publish status");
    tracing::info!("   GET  /tiktok/videos               — List user videos");

    axum::serve(listener, app).await.expect("Failed to start server");
}

async fn health_check() -> &'static str {
    "TikTok Service is running"
}
