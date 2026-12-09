//! Modul handler (batas HTTP): validasi input, panggil service, mapping response.

pub mod health;
pub mod project;

use axum::body::to_bytes;
use axum::extract::{FromRequest, Request};
use serde_json::Value;

use crate::error::AppError;

/// Extractor body JSON yang menjaga bentuk envelope proyek: JSON rusak,
/// bukan-objek, atau body gagal dibaca tetap menjadi `400 validation_failed`
/// dari [`AppError`], bukan rejection bawaan framework.
///
/// `Content-Type` tidak dipaksa (kontrak tidak menentukan status untuk itu);
/// body selalu di-parse sebagai JSON.
pub struct ValidJson(pub Value);

impl<S> FromRequest<S> for ValidJson
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request(request: Request, _state: &S) -> Result<Self, Self::Rejection> {
        let bytes = to_bytes(request.into_body(), usize::MAX)
            .await
            .map_err(|_| AppError::validation("body", "invalid_body"))?;
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| AppError::validation("body", "invalid_json"))?;
        if !value.is_object() {
            return Err(AppError::validation("body", "must_be_object"));
        }
        Ok(ValidJson(value))
    }
}
