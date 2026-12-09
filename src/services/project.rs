//! Business logic fitur project. Tahu HTTP maupun SQL: menerima input
//! tervalidasi, memanggil repository, mengembalikan domain/`AppError`.

use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::dto::project::ProjectInput;
use crate::error::AppError;
use crate::models::project::{OverviewRow, Project};
use crate::repositories;

#[instrument]
pub async fn create_project(pool: &PgPool, input: ProjectInput) -> Result<Project, AppError> {
    repositories::project::insert(pool, input).await
}

#[instrument(skip(pool, q))]
pub async fn list_projects(
    pool: &PgPool,
    page: u32,
    page_size: u32,
    q: Option<&str>,
) -> Result<(Vec<Project>, i64), AppError> {
    repositories::project::list(pool, page, page_size, q).await
}

/// Ambil detail; `None` → handler memetakan ke 404.
#[instrument]
pub async fn get_project(pool: &PgPool, id: Uuid) -> Result<Option<Project>, AppError> {
    repositories::project::find_by_id(pool, id).await
}

#[instrument]
pub async fn update_project(
    pool: &PgPool,
    id: Uuid,
    input: ProjectInput,
) -> Result<Option<Project>, AppError> {
    repositories::project::update(pool, id, input).await
}

/// `true` bila terhapus, `false` bila id tidak dikenal.
#[instrument]
pub async fn delete_project(pool: &PgPool, id: Uuid) -> Result<bool, AppError> {
    repositories::project::delete(pool, id).await
}

#[instrument]
pub async fn get_overview(pool: &PgPool, id: Uuid) -> Result<Option<OverviewRow>, AppError> {
    repositories::project::overview(pool, id).await
}
