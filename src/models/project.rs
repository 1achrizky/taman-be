//! Struct domain Project + baris hasil query.

use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::FromRow;
use uuid::Uuid;

/// Lifecycle status proyek — keputusan D2 (lihat README):
/// `active` (default) atau `archived`; penghapusan memakai hard delete.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectStatus {
    Active,
    Archived,
}

impl Default for ProjectStatus {
    fn default() -> Self {
        Self::Active
    }
}

impl ProjectStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    /// Parse nilai enum dari string mentah; `None` bila bukan nilai yang valid.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

/// Kesehatan proyek — didefinisikan MN4 (di luar cakupan sprint ini).
/// Selalu `null` pada MN1; enum disediakan agar bentuk response stabil.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectHealth {
    OnTrack,
    AtRisk,
    Delayed,
}

/// Entitas Project sesuai Data_Model.md.
#[derive(Debug, Clone)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub start_date: NaiveDate,
    pub deadline: NaiveDate,
    pub status: ProjectStatus,
    #[allow(dead_code)] // tidak diekspos di response kontrak; disimpan untuk audit
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Baris `project` apa adanya dari database (status sebagai text).
#[derive(Debug, FromRow)]
pub struct ProjectRow {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub start_date: NaiveDate,
    pub deadline: NaiveDate,
    pub status: String,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<ProjectRow> for Project {
    fn from(row: ProjectRow) -> Self {
        // Status dijamin lolos CHECK constraint DB; fallback defensif bila tidak.
        let status = ProjectStatus::parse(&row.status).unwrap_or_default();
        Self {
            id: row.id,
            name: row.name,
            description: row.description,
            start_date: row.start_date,
            deadline: row.deadline,
            status,
            created_by: row.created_by,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

/// Baris `GET /projects/:projectId/overview`: identitas proyek + agregasi task.
#[derive(Debug, FromRow)]
pub struct OverviewRow {
    #[sqlx(flatten)]
    pub project: ProjectRow,
    pub total_tasks: i64,
    pub completed_tasks: i64,
    pub in_progress_tasks: i64,
    pub todo_tasks: i64,
    pub overdue_tasks: i64,
    pub overall_progress: f64,
}
