use axum::{Router, routing::{get, post}};
use std::sync::Arc;
use tower_http::cors::{CorsLayer, Any};

mod config;
mod instagram_api;
mod oauth;
mod routes;
mod token_store;

use config::InstagramConfig;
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
    let config = InstagramConfig::from_env();
    tracing::info!("Instagram App ID: {}", config.app_id);
    tracing::info!("Redirect URI: {}", config.redirect_uri);

    // Database setup
    let db_url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://instagram_users.db".to_string());
    if db_url.starts_with("sqlite://") {
        let path = &db_url[9..];
        if !Path::new(path).exists() {
            tracing::info!("Creating fresh SQLite database at {}", path);
            std::fs::File::create(path).expect("Failed to create SQLite file");
        }
    }
    tracing::info!("Connecting to SQLite database at {}", db_url);
    let token_store = token_store::TokenStore::new(&db_url).await.expect("Failed to initialize database");

    let state = Arc::new(AppState { config, token_store });

    // CORS layer — allows any origin for development
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    // Build router
    let app = Router::new()
        // OAuth routes
        .route("/auth/instagram", get(routes::auth_redirect))
        .route("/auth/instagram/callback", get(routes::auth_callback))
        .route("/auth/instagram/status", get(routes::auth_status))
        // Instagram API routes
        .route("/instagram/publish-reel", post(routes::publish_reel))
        .route("/instagram/container-status", get(routes::container_status))
        // Health check
        .route("/", get(health_check))
        // Static file serving for uploads
        .nest_service("/uploads", tower_http::services::ServeDir::new("./uploads"))
        .layer(cors)
        .layer(axum::extract::DefaultBodyLimit::disable())
        .with_state(state);

    let addr = "0.0.0.0:3000";
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");

    tracing::info!("🚀 Instagram Service running at http://localhost:3000");
    tracing::info!("📋 Endpoints:");
    tracing::info!("   GET  /auth/instagram          — Start OAuth flow");
    tracing::info!("   GET  /auth/instagram/callback  — OAuth callback");
    tracing::info!("   GET  /auth/instagram/status    — Check auth status");
    tracing::info!("   POST /instagram/publish-reel   — Publish a reel");
    tracing::info!("   GET  /instagram/container-status — Check upload status");

    axum::serve(listener, app)
        .await
        .expect("Failed to start server");
}

async fn health_check() -> &'static str {
    "Instagram Service is running"
}
