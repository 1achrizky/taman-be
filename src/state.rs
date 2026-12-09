//! State bersama yang dibutuhkan handler/middleware.

use sqlx::PgPool;

/// Clone-per-request; berisi connection pool dan token auth statis (Q3).
#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub auth_token: String,
}
