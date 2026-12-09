//! Logging akses: satu baris per request berisi method, path, status, latency.

use std::time::Instant;

use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

/// Layer terluar router — mencakup request yang berakhir 401 maupun 500.
pub async fn log_request(request: Request, next: Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_string();
    let started = Instant::now();

    let response = next.run(request).await;

    let status = response.status();
    let latency_ms = started.elapsed().as_millis() as u64;
    tracing::info!(%method, %path, %status, latency_ms, "request");
    response
}
