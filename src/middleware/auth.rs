//! Autentikasi Bearer token statis — keputusan minimum Q3 (lihat README).

use axum::extract::{Request, State};
use axum::http::header;
use axum::middleware::Next;
use axum::response::Response;

use crate::error::AppError;
use crate::state::AppState;

/// Wajibkan `Authorization: Bearer <token>` cocok dengan `AUTH_TOKEN` dari
/// config. Tidak ada endpoint login/user di sprint ini (di luar kontrak);
/// cek role (PM/Team Member) ditunda sampai model user ada.
pub async fn require_auth(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Result<Response, AppError> {
    let bearer = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));

    match bearer {
        Some(token) if !token.is_empty() && token == state.auth_token.as_str() => {
            Ok(next.run(request).await)
        }
        _ => Err(AppError::Unauthorized),
    }
}
