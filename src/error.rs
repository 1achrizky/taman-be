//! Satu tipe error lintas layer + satu tempat map error → HTTP.

use std::collections::HashMap;

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// Kategori kegagalan yang dipahami API. Service mengembalikan varian ini dan
/// tidak pernah tahu status HTTP; pemetaan ke status ada di [`IntoResponse`].
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// 400 — input tidak valid; `fields` memetakan nama field ke kode alasan.
    #[error("validation failed")]
    ValidationFailed(HashMap<String, String>),

    /// 404 — entitas tidak dikenal (juga untuk id yang bukan uuid valid).
    #[error("{0}")]
    NotFound(String),

    /// 401 — token Bearer hilang atau tidak cocok (keputusan Q3, lihat README).
    #[error("unauthorized")]
    Unauthorized,

    /// 500 — kegagalan internal; detail hanya di log server.
    #[error("database error")]
    Database(#[from] sqlx::Error),

    /// 500 — kegagalan non-SQL (mis. migrasi/IO); detail hanya di log server.
    #[error("internal error: {0}")]
    Internal(String),
}

impl AppError {
    /// Helper untuk membangun envelope validasi per-field.
    pub fn validation(field: &str, code: &str) -> Self {
        let mut fields = HashMap::new();
        fields.insert(field.to_string(), code.to_string());
        Self::ValidationFailed(fields)
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, body) = match self {
            AppError::ValidationFailed(fields) => (
                StatusCode::BAD_REQUEST,
                json!({ "error": "validation_failed", "fields": fields }),
            ),
            AppError::NotFound(message) => (
                StatusCode::NOT_FOUND,
                json!({ "error": "not_found", "message": message }),
            ),
            AppError::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                json!({
                    "error": "unauthorized",
                    "message": "Missing or invalid bearer token"
                }),
            ),
            AppError::Database(err) => {
                tracing::error!(error = %err, "database error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "internal_error", "message": "Internal server error" }),
                )
            }
            AppError::Internal(message) => {
                tracing::error!(error = %message, "internal error");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "internal_error", "message": "Internal server error" }),
                )
            }
        };

        (status, Json(body)).into_response()
    }
}
