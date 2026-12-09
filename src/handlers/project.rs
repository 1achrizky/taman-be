//! Handler Project — CRUD + overview (API_Contract.md MN1 Sprint 1).

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::Json;
use serde::Deserialize;
use uuid::Uuid;

use crate::dto::project::{
    validate_project_input, DataEnvelope, ListEnvelope, ListMeta, OverviewProject,
    OverviewResponse, ProjectListItem, ProjectResponse, ProjectSummary, UpdateProjectResponse,
};
use crate::error::AppError;
use crate::handlers::ValidJson;
use crate::models::project::Project;
use crate::services;
use crate::state::AppState;

const PROJECT_NOT_FOUND: &str = "Project not found";
const DEFAULT_PAGE: u32 = 1;
const DEFAULT_PAGE_SIZE: u32 = 20;
const MAX_PAGE_SIZE: u32 = 100;

/// `POST /api/v1/projects` → 201.
pub async fn create(
    State(state): State<AppState>,
    ValidJson(body): ValidJson,
) -> Result<impl IntoResponse, AppError> {
    let input = validate_project_input(&body)?;
    let project = services::project::create_project(&state.pool, input).await?;
    Ok((
        StatusCode::CREATED,
        Json(DataEnvelope {
            data: ProjectResponse::from(project),
        }),
    ))
}

/// Query mentah `GET /api/v1/projects` — dinilai manual agar galat per-field
/// memakai envelope `validation_failed` yang sama.
#[derive(Debug, Deserialize)]
pub struct ListQuery {
    page: Option<String>,
    page_size: Option<String>,
    q: Option<String>,
}

fn parse_positive(raw: Option<&str>, field: &str, default: u32) -> Result<u32, AppError> {
    match raw {
        None => Ok(default),
        Some(value) => match value.parse::<u32>() {
            Ok(parsed) if parsed >= 1 => Ok(parsed),
            _ => Err(AppError::validation(field, "invalid_value")),
        },
    }
}

/// `GET /api/v1/projects` → 200 dengan `data` + `meta`.
///
/// `page_size > 100` dibatasi ke 100 (dipilih dari dua opsi kontrak; nilai
/// efektif yang dilaporkan di `meta.page_size`).
pub async fn list(
    State(state): State<AppState>,
    Query(query): Query<ListQuery>,
) -> Result<impl IntoResponse, AppError> {
    let page = parse_positive(query.page.as_deref(), "page", DEFAULT_PAGE)?;
    let requested_page_size =
        parse_positive(query.page_size.as_deref(), "page_size", DEFAULT_PAGE_SIZE)?;
    let page_size = requested_page_size.min(MAX_PAGE_SIZE);

    let q = query.q.as_deref().filter(|raw| !raw.is_empty());
    let (projects, total) =
        services::project::list_projects(&state.pool, page, page_size, q).await?;

    Ok((
        StatusCode::OK,
        Json(ListEnvelope {
            data: projects.iter().map(ProjectListItem::from).collect(),
            meta: ListMeta {
                page,
                page_size,
                total,
            },
        }),
    ))
}

/// Parse path `projectId`; bukan-uuid valid diperlakukan sebagai 404, sesuai
/// AC WI-BE-3.
fn parse_project_id(raw: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(raw).map_err(|_| AppError::NotFound(PROJECT_NOT_FOUND.to_string()))
}

/// `GET /api/v1/projects/:projectId` → 200 / 404.
pub async fn detail(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let id = parse_project_id(&project_id)?;
    let project = services::project::get_project(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(PROJECT_NOT_FOUND.to_string()))?;
    Ok((
        StatusCode::OK,
        Json(DataEnvelope {
            data: ProjectResponse::from(project),
        }),
    ))
}

/// `PUT /api/v1/projects/:projectId` → 200 / 400 / 404.
///
/// Field rules identik dengan create; field opsional yang tidak dikirim
/// di-reset (description → null, status → `active`) — lihat README.
pub async fn update(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
    ValidJson(body): ValidJson,
) -> Result<impl IntoResponse, AppError> {
    let id = parse_project_id(&project_id)?;
    let input = validate_project_input(&body)?;
    let project = services::project::update_project(&state.pool, id, input)
        .await?
        .ok_or_else(|| AppError::NotFound(PROJECT_NOT_FOUND.to_string()))?;
    Ok((
        StatusCode::OK,
        Json(DataEnvelope {
            data: UpdateProjectResponse::from(&project),
        }),
    ))
}

/// `DELETE /api/v1/projects/:projectId` → 204 / 404.
pub async fn delete(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
) -> Result<StatusCode, AppError> {
    let id = parse_project_id(&project_id)?;
    let deleted = services::project::delete_project(&state.pool, id).await?;
    if !deleted {
        return Err(AppError::NotFound(PROJECT_NOT_FOUND.to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/v1/projects/:projectId/overview` → 200 / 404.
pub async fn overview(
    State(state): State<AppState>,
    Path(project_id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let id = parse_project_id(&project_id)?;
    let row = services::project::get_overview(&state.pool, id)
        .await?
        .ok_or_else(|| AppError::NotFound(PROJECT_NOT_FOUND.to_string()))?;

    let project = Project::from(row.project);
    Ok((
        StatusCode::OK,
        Json(DataEnvelope {
            data: OverviewResponse {
                project: OverviewProject::from(&project),
                summary: ProjectSummary {
                    total_tasks: row.total_tasks,
                    completed_tasks: row.completed_tasks,
                    in_progress_tasks: row.in_progress_tasks,
                    todo_tasks: row.todo_tasks,
                    overdue_tasks: row.overdue_tasks,
                    overall_progress: row.overall_progress,
                    project_health: None,
                },
            },
        }),
    ))
}
