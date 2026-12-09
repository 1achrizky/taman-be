//! Satu-satunya tempat query SQL untuk fitur project.

use chrono::NaiveDate;
use sqlx::PgPool;
use uuid::Uuid;

use crate::dto::project::ProjectInput;
use crate::error::AppError;
use crate::models::project::{OverviewRow, Project, ProjectRow};

const PROJECT_COLUMNS: &str =
    "id, name, description, start_date, deadline, status, created_by, created_at, updated_at";

/// Escape karakter LIKE agar `q` dipakai sebagai teks literal, bukan wildcard.
fn like_pattern(q: &str) -> String {
    let escaped = q
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

/// Insert proyek baru (created_by null — model user belum ada, Q3).
pub async fn insert(pool: &PgPool, input: ProjectInput) -> Result<Project, AppError> {
    let row = sqlx::query_as::<_, ProjectRow>(&format!(
        "INSERT INTO project (id, name, description, start_date, deadline, status)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING {PROJECT_COLUMNS}"
    ))
    .bind(Uuid::new_v4())
    .bind(&input.name)
    .bind(&input.description)
    .bind(input.start_date)
    .bind(input.deadline)
    .bind(input.status.as_str())
    .fetch_one(pool)
    .await?;
    Ok(row.into())
}

/// Daftar proyek: pencarian nama case-insensitive + pagination.
pub async fn list(
    pool: &PgPool,
    page: u32,
    page_size: u32,
    q: Option<&str>,
) -> Result<(Vec<Project>, i64), AppError> {
    let pattern = q.map(like_pattern);
    let offset = i64::from(page - 1) * i64::from(page_size);

    let total: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM project
         WHERE ($1::text IS NULL OR name ILIKE $1 ESCAPE '\\')",
    )
    .bind(&pattern)
    .fetch_one(pool)
    .await?;

    let rows = sqlx::query_as::<_, ProjectRow>(&format!(
        "SELECT {PROJECT_COLUMNS} FROM project
         WHERE ($1::text IS NULL OR name ILIKE $1 ESCAPE '\\')
         ORDER BY created_at DESC
         LIMIT $2 OFFSET $3"
    ))
    .bind(&pattern)
    .bind(i64::from(page_size))
    .bind(offset)
    .fetch_all(pool)
    .await?;

    Ok((rows.into_iter().map(Project::from).collect(), total))
}

/// Ambil satu proyek berdasar id; `None` bila tidak ada.
pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<Project>, AppError> {
    let row = sqlx::query_as::<_, ProjectRow>(&format!(
        "SELECT {PROJECT_COLUMNS} FROM project WHERE id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(Project::from))
}

/// Update proyek; `None` bila id tidak dikenal.
pub async fn update(
    pool: &PgPool,
    id: Uuid,
    input: ProjectInput,
) -> Result<Option<Project>, AppError> {
    let row = sqlx::query_as::<_, ProjectRow>(&format!(
        "UPDATE project
         SET name = $2, description = $3, start_date = $4, deadline = $5,
             status = $6, updated_at = now()
         WHERE id = $1
         RETURNING {PROJECT_COLUMNS}"
    ))
    .bind(id)
    .bind(&input.name)
    .bind(&input.description)
    .bind(input.start_date)
    .bind(input.deadline)
    .bind(input.status.as_str())
    .fetch_optional(pool)
    .await?;
    Ok(row.map(Project::from))
}

/// Hard delete (keputusan D2); `false` bila id tidak dikenal.
pub async fn delete(pool: &PgPool, id: Uuid) -> Result<bool, AppError> {
    let result = sqlx::query("DELETE FROM project WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// Ringkasan overview: identitas proyek + agregasi task dihitung langsung dari
/// tabel `task` (sumber yang sama dengan MN2/MN4), bukan hardcode.
///
/// - `completed_tasks` = status `done` (keputusan Q14).
/// - `todo_tasks` = `backlog`/`todo`/`ready`.
/// - `overdue_tasks` = belum `done` DAN `planned_end_date < CURRENT_DATE`
///   (keputusan D3; `CURRENT_DATE` = tanggal sesi DB).
/// - `overall_progress` = rata-rata `progress` seluruh task, 2 desimal
///   (keputusan D1); `project_health` selalu `null` (MN4).
pub async fn overview(pool: &PgPool, id: Uuid) -> Result<Option<OverviewRow>, AppError> {
    let row = sqlx::query_as::<_, OverviewRow>(
        "SELECT p.id, p.name, p.description, p.start_date, p.deadline, p.status,
                p.created_by, p.created_at, p.updated_at,
                COALESCE(a.total_tasks, 0) AS total_tasks,
                COALESCE(a.completed_tasks, 0) AS completed_tasks,
                COALESCE(a.in_progress_tasks, 0) AS in_progress_tasks,
                COALESCE(a.todo_tasks, 0) AS todo_tasks,
                COALESCE(a.overdue_tasks, 0) AS overdue_tasks,
                COALESCE(a.overall_progress, 0)::float8 AS overall_progress
         FROM project p
         LEFT JOIN (
             SELECT project_id,
                    COUNT(*) AS total_tasks,
                    COUNT(*) FILTER (WHERE status = 'done') AS completed_tasks,
                    COUNT(*) FILTER (WHERE status = 'in_progress') AS in_progress_tasks,
                    COUNT(*) FILTER (WHERE status IN ('backlog', 'todo', 'ready')) AS todo_tasks,
                    COUNT(*) FILTER (
                        WHERE status <> 'done' AND planned_end_date < CURRENT_DATE
                    ) AS overdue_tasks,
                    ROUND(AVG(progress)::numeric, 2)::float8 AS overall_progress
             FROM task
             WHERE project_id = $1
             GROUP BY project_id
         ) a ON a.project_id = p.id
         WHERE p.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row)
}

/// (untuk seed) Tanggal hari ini menurut sesi DB — sama dengan aturan overdue.
pub async fn current_date(pool: &PgPool) -> Result<NaiveDate, AppError> {
    let today = sqlx::query_scalar::<_, NaiveDate>("SELECT CURRENT_DATE")
        .fetch_one(pool)
        .await?;
    Ok(today)
}
