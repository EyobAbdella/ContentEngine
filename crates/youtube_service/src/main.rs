use axum::{Router, routing::{get, post, put}};
use std::sync::Arc;
use tower_http::cors::{CorsLayer, Any};

mod config;
mod error;
mod oauth;
mod routes;
mod token_store;
mod youtube_api;

use config::YoutubeConfig;
use routes::AppState;
use std::path::Path;

#[tokio::main]
async fn main() {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_target(false)
        .with_level(true)
        .init();

    // Load .env file
    dotenvy::dotenv().ok();

    // Load configuration
    let config = YoutubeConfig::from_env();
    tracing::info!("YouTube Client ID: {}", config.client_id);
    tracing::info!("Redirect URI: {}", config.redirect_uri);

    // Database setup
    let db_url = std::env::var("YOUTUBE_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://youtube_users.db".to_string());
    if db_url.starts_with("sqlite://") {
        let path = &db_url[9..];
        if !Path::new(path).exists() {
            tracing::info!("Creating fresh SQLite database at {}", path);
            std::fs::File::create(path).expect("Failed to create SQLite file");
        }
    }
    tracing::info!("Connecting to SQLite database at {}", db_url);
    let token_store = token_store::TokenStore::new(&db_url)
        .await
        .expect("Failed to initialize database");

    let state = Arc::new(AppState { config, token_store });

    // CORS layer — allows any origin for development
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Build router
    let app = Router::new()
        // ── OAuth routes ──
        .route("/auth/youtube", get(routes::auth_redirect))
        .route("/auth/youtube/callback", get(routes::auth_callback))
        .route("/auth/youtube/status", get(routes::auth_status))
        // ── YouTube API routes ──
        .route("/youtube/channels", get(routes::list_channels))
        .route("/youtube/upload", post(routes::upload_video))
        .route("/youtube/videos", get(routes::list_videos))
        .route("/youtube/videos", put(routes::update_video))
        .route("/youtube/analytics", get(routes::channel_analytics))
        // ── Health check ──
        .route("/", get(health_check))
        .layer(cors)
        .layer(axum::extract::DefaultBodyLimit::disable())
        .with_state(state);

    let port = std::env::var("YOUTUBE_SERVICE_PORT").unwrap_or_else(|_| "3001".to_string());
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind TCP listener");

    tracing::info!("🚀 YouTube Service running at http://localhost:{}", port);
    tracing::info!("📋 Endpoints:");
    tracing::info!("   GET  /auth/youtube             — Start Google OAuth flow");
    tracing::info!("   GET  /auth/youtube/callback     — OAuth callback");
    tracing::info!("   GET  /auth/youtube/status        — Check auth status");
    tracing::info!("   GET  /youtube/channels           — List connected channels");
    tracing::info!("   POST /youtube/upload             — Upload a video");
    tracing::info!("   GET  /youtube/videos             — List channel videos");
    tracing::info!("   PUT  /youtube/videos             — Update video metadata");
    tracing::info!("   GET  /youtube/analytics          — Channel analytics");

    axum::serve(listener, app)
        .await
        .expect("Failed to start server");
}

async fn health_check() -> &'static str {
    "YouTube Service is running"
}
