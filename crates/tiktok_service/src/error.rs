use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use std::fmt;

/// Unified error type for the TikTok service.
#[derive(Debug)]
pub enum AppError {
    /// OAuth or authentication failures
    Auth(String),
    /// TikTok API returned an error
    TikTokApi(String),
    /// Database / SQLx errors
    Database(String),
    /// Request validation errors
    Validation(String),
    /// Rate limit exceeded
    RateLimited(String),
    /// Generic internal errors
    Internal(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Auth(msg) => write!(f, "Authentication error: {msg}"),
            Self::TikTokApi(msg) => write!(f, "TikTok API error: {msg}"),
            Self::Database(msg) => write!(f, "Database error: {msg}"),
            Self::Validation(msg) => write!(f, "Validation error: {msg}"),
            Self::RateLimited(msg) => write!(f, "Rate limited: {msg}"),
            Self::Internal(msg) => write!(f, "Internal error: {msg}"),
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, error_type, message) = match &self {
            AppError::Auth(msg) => (StatusCode::UNAUTHORIZED, "auth_error", msg.clone()),
            AppError::TikTokApi(msg) => (StatusCode::BAD_GATEWAY, "tiktok_api_error", msg.clone()),
            AppError::Database(msg) => {
                tracing::error!("Database error: {msg}");
                (StatusCode::INTERNAL_SERVER_ERROR, "database_error", "Internal database error".to_string())
            }
            AppError::Validation(msg) => (StatusCode::BAD_REQUEST, "validation_error", msg.clone()),
            AppError::RateLimited(msg) => (StatusCode::TOO_MANY_REQUESTS, "rate_limited", msg.clone()),
            AppError::Internal(msg) => {
                tracing::error!("Internal error: {msg}");
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error", "An internal error occurred".to_string())
            }
        };

        (
            status,
            Json(json!({
                "success": false,
                "error": {
                    "type": error_type,
                    "message": message,
                }
            })),
        )
            .into_response()
    }
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        AppError::Database(e.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(e: reqwest::Error) -> Self {
        AppError::Internal(format!("HTTP request failed: {e}"))
    }
}
