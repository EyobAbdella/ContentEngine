use axum::{Router, routing::{get, post, put}};
use std::sync::Arc;
use tower_http::cors::{CorsLayer, Any};
use std::path::Path;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_target(false)
        .with_level(true)
        .init();

    dotenvy::dotenv().ok();

    // ─── Instagram Setup ──────────────────────────────────────
    let ig_config = instagram_service::config::InstagramConfig::from_env();
    tracing::info!("📸 Instagram App ID: {}", ig_config.app_id);

    let ig_db_url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://instagram_users.db".to_string());
    ensure_sqlite_exists(&ig_db_url);
    let ig_token_store = instagram_service::token_store::TokenStore::new(&ig_db_url)
        .await
        .expect("Failed to initialize Instagram database");

    let ig_state = Arc::new(instagram_service::routes::AppState {
        config: ig_config,
        token_store: ig_token_store,
    });

    // ─── YouTube Setup ────────────────────────────────────────
    let yt_config = youtube_service::config::YoutubeConfig::from_env();
    tracing::info!("🎬 YouTube Client ID: {}", yt_config.client_id);

    let yt_db_url = std::env::var("YOUTUBE_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://youtube_users.db".to_string());
    ensure_sqlite_exists(&yt_db_url);
    let yt_token_store = youtube_service::token_store::TokenStore::new(&yt_db_url)
        .await
        .expect("Failed to initialize YouTube database");

    let yt_state = Arc::new(youtube_service::routes::AppState {
        config: yt_config,
        token_store: yt_token_store,
    });

    // ─── TikTok Setup ─────────────────────────────────────────
    let tt_config = tiktok_service::config::TikTokConfig::from_env();
    tracing::info!("🎵 TikTok Client Key: {}", tt_config.client_key);

    let tt_db_url = std::env::var("TIKTOK_DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://tiktok_users.db".to_string());
    ensure_sqlite_exists(&tt_db_url);
    let tt_token_store = tiktok_service::token_store::TokenStore::new(&tt_db_url)
        .await
        .expect("Failed to initialize TikTok database");

    let tt_state = Arc::new(tiktok_service::routes::AppState {
        config: tt_config,
        token_store: tt_token_store,
        pkce_store: Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
    });

    // ─── Build Sub-Routers ────────────────────────────────────
    let ig_router = Router::new()
        .route("/auth/instagram", get(instagram_service::routes::auth_redirect))
        .route("/auth/instagram/callback", get(instagram_service::routes::auth_callback))
        .route("/auth/instagram/status", get(instagram_service::routes::auth_status))
        .route("/instagram/publish-reel", post(instagram_service::routes::publish_reel))
        .route("/instagram/container-status", get(instagram_service::routes::container_status))
        .nest_service("/uploads", tower_http::services::ServeDir::new("./uploads"))
        .with_state(ig_state);

    let yt_router = Router::new()
        .route("/auth/youtube", get(youtube_service::routes::auth_redirect))
        .route("/auth/youtube/callback", get(youtube_service::routes::auth_callback))
        .route("/auth/youtube/status", get(youtube_service::routes::auth_status))
        .route("/youtube/channels", get(youtube_service::routes::list_channels))
        .route("/youtube/upload", post(youtube_service::routes::upload_video))
        .route("/youtube/videos", get(youtube_service::routes::list_videos))
        .route("/youtube/videos", put(youtube_service::routes::update_video))
        .route("/youtube/analytics", get(youtube_service::routes::channel_analytics))
        .with_state(yt_state);

    let tt_router = Router::new()
        .route("/auth/tiktok", get(tiktok_service::routes::auth_redirect))
        .route("/auth/tiktok/callback", get(tiktok_service::routes::auth_callback))
        .route("/auth/tiktok/status", get(tiktok_service::routes::auth_status))
        .route("/tiktok/accounts", get(tiktok_service::routes::list_accounts))
        .route("/tiktok/upload", post(tiktok_service::routes::upload_video))
        .route("/tiktok/publish-status", get(tiktok_service::routes::publish_status))
        .route("/tiktok/videos", get(tiktok_service::routes::list_videos))
        .with_state(tt_state);

    // ─── Merge into a single app ──────────────────────────────
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let app = Router::new()
        .route("/", get(health_check))
        .merge(ig_router)
        .merge(yt_router)
        .merge(tt_router)
        .layer(cors)
        .layer(axum::extract::DefaultBodyLimit::disable());

    let port = std::env::var("SOCIAL_GATEWAY_PORT").unwrap_or_else(|_| "3000".to_string());
    let addr = format!("0.0.0.0:{}", port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("Failed to bind TCP listener");

    tracing::info!("🚀 Social Gateway running at http://localhost:{}", port);
    tracing::info!("══════════════════════════════════════════════════");
    tracing::info!("📸 Instagram Endpoints:");
    tracing::info!("   GET  /auth/instagram              — Start OAuth flow");
    tracing::info!("   GET  /auth/instagram/callback      — OAuth callback");
    tracing::info!("   GET  /auth/instagram/status         — Check auth status");
    tracing::info!("   POST /instagram/publish-reel        — Publish a reel");
    tracing::info!("   GET  /instagram/container-status    — Check upload status");
    tracing::info!("──────────────────────────────────────────────────");
    tracing::info!("🎬 YouTube Endpoints:");
    tracing::info!("   GET  /auth/youtube                 — Start Google OAuth flow");
    tracing::info!("   GET  /auth/youtube/callback         — OAuth callback");
    tracing::info!("   GET  /auth/youtube/status            — Check auth status");
    tracing::info!("   GET  /youtube/channels               — List connected channels");
    tracing::info!("   POST /youtube/upload                 — Upload a video");
    tracing::info!("   GET  /youtube/videos                 — List channel videos");
    tracing::info!("   PUT  /youtube/videos                 — Update video metadata");
    tracing::info!("   GET  /youtube/analytics              — Channel analytics");
    tracing::info!("──────────────────────────────────────────────────");
    tracing::info!("🎵 TikTok Endpoints:");
    tracing::info!("   GET  /auth/tiktok                  — Start TikTok OAuth flow");
    tracing::info!("   GET  /auth/tiktok/callback          — OAuth callback");
    tracing::info!("   GET  /auth/tiktok/status             — Check auth status");
    tracing::info!("   GET  /tiktok/accounts                — List connected accounts");
    tracing::info!("   POST /tiktok/upload                  — Upload a video");
    tracing::info!("   GET  /tiktok/publish-status          — Check publish status");
    tracing::info!("   GET  /tiktok/videos                  — List user videos");
    tracing::info!("══════════════════════════════════════════════════");

    axum::serve(listener, app)
        .await
        .expect("Failed to start server");
}

async fn health_check() -> &'static str {
    "Social Gateway is running — Instagram + YouTube + TikTok"
}

/// Ensure the SQLite file exists on disk before connecting.
fn ensure_sqlite_exists(db_url: &str) {
    if db_url.starts_with("sqlite://") {
        let path = &db_url[9..];
        if !Path::new(path).exists() {
            tracing::info!("Creating fresh SQLite database at {}", path);
            std::fs::File::create(path).expect("Failed to create SQLite file");
        }
    }
}
