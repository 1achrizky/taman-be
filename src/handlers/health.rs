//! Health check — di luar lapisan auth (infra, bukan bagian kontrak fitur).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::json;

use crate::state::AppState;

/// `GET /health` → 200 `{"status":"ok"}` bila server dan pool aktif.
pub async fn health(State(state): State<AppState>) -> impl IntoResponse {
    // Uji ringan pool agar health benar-benar mencerminkan kesiapan DB.
    match sqlx::query("SELECT 1").execute(&state.pool).await {
        Ok(_) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Err(err) => {
            tracing::error!(error = %err, "health check DB gagal");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "status": "unavailable" })),
            )
        }
    }
}
