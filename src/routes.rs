//! Deklarasi seluruh route di satu tempat (API_Contract.md MN1 Sprint 1).

use axum::routing::get;
use axum::Router;

use crate::handlers;
use crate::middleware;
use crate::state::AppState;

/// Susun router aplikasi: `/health` tanpa auth, `/api/v1/**` di balik middleware
/// Bearer token, dan logging request (method, path, status, latency).
pub fn build(state: AppState) -> Router {
    let api = Router::new()
        .route(
            "/projects",
            get(handlers::project::list).post(handlers::project::create),
        )
        .route(
            "/projects/{projectId}",
            get(handlers::project::detail)
                .put(handlers::project::update)
                .delete(handlers::project::delete),
        )
        .route(
            "/projects/{projectId}/overview",
            get(handlers::project::overview),
        )
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            middleware::auth::require_auth,
        ));

    Router::new()
        .route("/health", get(handlers::health::health))
        .nest("/api/v1", api)
        .layer(axum::middleware::from_fn(middleware::logging::log_request))
        .with_state(state)
}
