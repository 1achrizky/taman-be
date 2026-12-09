//! Request/response payload Project + validasi di batas request.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Serialize, Serializer};
use serde_json::Value;
use uuid::Uuid;

use crate::error::AppError;
use crate::models::project::{Project, ProjectHealth, ProjectStatus};

const NAME_MAX: usize = 120;
const DESCRIPTION_MAX: usize = 2000;
const DATE_FORMAT: &str = "%Y-%m-%d";

/// Input tervalidasi untuk create/update. Field rules POST dan PUT identik
/// (API_Contract.md): `name`, `start_date`, `deadline` wajib; `description`,
/// `status` opsional dengan default sama seperti create.
#[derive(Debug, Clone)]
pub struct ProjectInput {
    pub name: String,
    pub description: Option<String>,
    pub start_date: NaiveDate,
    pub deadline: NaiveDate,
    pub status: ProjectStatus,
}

// ---------------------------------------------------------------------------
// Envelope
// ---------------------------------------------------------------------------

/// Envelope sukses tunggal: `{ "data": ... }`.
#[derive(Debug, Serialize)]
pub struct DataEnvelope<T: Serialize> {
    pub data: T,
}

/// Envelope daftar: `{ "data": [...], "meta": {...} }`.
#[derive(Debug, Serialize)]
pub struct ListEnvelope<T: Serialize> {
    pub data: Vec<T>,
    pub meta: ListMeta,
}

#[derive(Debug, Serialize)]
pub struct ListMeta {
    pub page: u32,
    /// Nilai efektif setelah pembatasan `page_size` maksimal 100.
    pub page_size: u32,
    pub total: i64,
}

// ---------------------------------------------------------------------------
// Response payload
// ---------------------------------------------------------------------------

/// Payload create/detail (201/200): identitas lengkap termasuk timestamp.
#[derive(Debug, Serialize)]
pub struct ProjectResponse {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub start_date: NaiveDate,
    pub deadline: NaiveDate,
    pub status: ProjectStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Payload update (200) — mengikuti contoh kontrak: tanpa `created_at`.
#[derive(Debug, Serialize)]
pub struct UpdateProjectResponse {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub start_date: NaiveDate,
    pub deadline: NaiveDate,
    pub status: ProjectStatus,
    pub updated_at: DateTime<Utc>,
}

/// Item daftar proyek (list): identitas tanpa timestamp.
#[derive(Debug, Serialize)]
pub struct ProjectListItem {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub start_date: NaiveDate,
    pub deadline: NaiveDate,
    pub status: ProjectStatus,
}

/// Identitas proyek di dalam overview.
#[derive(Debug, Serialize)]
pub struct OverviewProject {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub start_date: NaiveDate,
    pub deadline: NaiveDate,
    pub status: ProjectStatus,
}

/// Ringkasan task teragregasi (dihitung dari tabel `task`, bukan hardcode).
#[derive(Debug, Serialize)]
pub struct ProjectSummary {
    pub total_tasks: i64,
    pub completed_tasks: i64,
    pub in_progress_tasks: i64,
    pub todo_tasks: i64,
    pub overdue_tasks: i64,
    /// D1 (lihat README): rata-rata `progress` task, 2 desimal, 0 bila kosong.
    #[serde(serialize_with = "serialize_progress")]
    pub overall_progress: f64,
    /// Dihitung MN4; selalu `null` pada sprint ini.
    pub project_health: Option<ProjectHealth>,
}

/// `GET /projects/:projectId/overview` payload.
#[derive(Debug, Serialize)]
pub struct OverviewResponse {
    pub project: OverviewProject,
    pub summary: ProjectSummary,
}

/// Serialisasi persis seperti contoh kontrak: `0` (bukan `0.0`) untuk bilangan
/// bulat, `41.67` untuk desimal.
fn serialize_progress<S: Serializer>(value: &f64, serializer: S) -> Result<S::Ok, S::Error> {
    let rounded = (value * 100.0).round() / 100.0;
    if rounded.fract() == 0.0 {
        serializer.serialize_i64(rounded as i64)
    } else {
        serializer.serialize_f64(rounded)
    }
}

impl From<Project> for ProjectResponse {
    fn from(project: Project) -> Self {
        Self {
            id: project.id,
            name: project.name,
            description: project.description,
            start_date: project.start_date,
            deadline: project.deadline,
            status: project.status,
            created_at: project.created_at,
            updated_at: project.updated_at,
        }
    }
}

impl From<&Project> for UpdateProjectResponse {
    fn from(project: &Project) -> Self {
        Self {
            id: project.id,
            name: project.name.clone(),
            description: project.description.clone(),
            start_date: project.start_date,
            deadline: project.deadline,
            status: project.status,
            updated_at: project.updated_at,
        }
    }
}

impl From<&Project> for ProjectListItem {
    fn from(project: &Project) -> Self {
        Self {
            id: project.id,
            name: project.name.clone(),
            description: project.description.clone(),
            start_date: project.start_date,
            deadline: project.deadline,
            status: project.status,
        }
    }
}

impl From<&Project> for OverviewProject {
    fn from(project: &Project) -> Self {
        Self {
            id: project.id,
            name: project.name.clone(),
            description: project.description.clone(),
            start_date: project.start_date,
            deadline: project.deadline,
            status: project.status,
        }
    }
}

// ---------------------------------------------------------------------------
// Validasi (dipakai POST dan PUT)
// ---------------------------------------------------------------------------

/// Validasi body JSON create/update. Mengumpulkan **semua** error per-field
/// dalam satu respons `400 validation_failed`.
pub fn validate_project_input(body: &Value) -> Result<ProjectInput, AppError> {
    let mut fields = HashMap::new();

    let name = require_name(body, &mut fields);
    let description = optional_description(body, &mut fields);
    let start_date = require_date(body, "start_date", &mut fields);
    let deadline = require_date(body, "deadline", &mut fields);
    let status = optional_status(body, &mut fields);

    if let (Some(start), Some(end)) = (start_date, deadline) {
        if end < start {
            fields.insert(
                "deadline".to_string(),
                "must_be_on_or_after_start_date".to_string(),
            );
        }
    }

    if !fields.is_empty() {
        return Err(AppError::ValidationFailed(fields));
    }

    // Aman tanpa unwrap: setiap kegagalan di atas sudah mengisi `fields`.
    match (name, start_date, deadline) {
        (Some(name), Some(start_date), Some(deadline)) => Ok(ProjectInput {
            name,
            description,
            start_date,
            deadline,
            status: status.unwrap_or_default(),
        }),
        // Defensif: tidak tercapai karena `fields` pasti kosong hanya di sini.
        _ => Err(AppError::ValidationFailed(fields)),
    }
}

fn insert_field(fields: &mut HashMap<String, String>, field: &str, code: &str) {
    fields.insert(field.to_string(), code.to_string());
}

fn require_name(body: &Value, fields: &mut HashMap<String, String>) -> Option<String> {
    match body.get("name") {
        None | Some(Value::Null) => {
            insert_field(fields, "name", "required");
            None
        }
        Some(Value::String(raw)) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                insert_field(fields, "name", "required");
                None
            } else if trimmed.chars().count() > NAME_MAX {
                insert_field(fields, "name", "too_long");
                None
            } else {
                Some(trimmed.to_string())
            }
        }
        Some(_) => {
            insert_field(fields, "name", "invalid_type");
            None
        }
    }
}

fn optional_description(body: &Value, fields: &mut HashMap<String, String>) -> Option<String> {
    match body.get("description") {
        None | Some(Value::Null) => None,
        Some(Value::String(raw)) => {
            if raw.chars().count() > DESCRIPTION_MAX {
                insert_field(fields, "description", "too_long");
                None
            } else {
                Some(raw.clone())
            }
        }
        Some(_) => {
            insert_field(fields, "description", "invalid_type");
            None
        }
    }
}

fn require_date(
    body: &Value,
    field: &str,
    fields: &mut HashMap<String, String>,
) -> Option<NaiveDate> {
    match body.get(field) {
        None | Some(Value::Null) => {
            insert_field(fields, field, "required");
            None
        }
        Some(Value::String(raw)) => match parse_date(raw) {
            Some(date) => Some(date),
            None => {
                insert_field(fields, field, "invalid_format");
                None
            }
        },
        Some(_) => {
            insert_field(fields, field, "invalid_type");
            None
        }
    }
}

fn optional_status(body: &Value, fields: &mut HashMap<String, String>) -> Option<ProjectStatus> {
    match body.get("status") {
        None | Some(Value::Null) => Some(ProjectStatus::default()),
        Some(Value::String(raw)) => match ProjectStatus::parse(raw) {
            Some(status) => Some(status),
            None => {
                insert_field(fields, "status", "invalid_value");
                None
            }
        },
        Some(_) => {
            insert_field(fields, "status", "invalid_type");
            None
        }
    }
}

/// Parse ketat `YYYY-MM-DD`: panjang 10, dua tanda strip di posisi tetap,
/// seluruh sisanya digit, lalu validitas kalender dicek chrono.
fn parse_date(raw: &str) -> Option<NaiveDate> {
    let bytes = raw.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit())
    {
        return None;
    }
    NaiveDate::parse_from_str(raw, DATE_FORMAT).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn validation_fields(result: Result<ProjectInput, AppError>) -> HashMap<String, String> {
        match result {
            Err(AppError::ValidationFailed(fields)) => fields,
            other => panic!("diharapkan validation_failed, dapat {other:?}"),
        }
    }

    fn valid_body() -> Value {
        json!({
            "name": "Website Revamp",
            "description": "Redesign",
            "start_date": "2026-12-01",
            "deadline": "2027-01-31",
            "status": "active"
        })
    }

    #[test]
    fn accepts_valid_body() {
        let input = validate_project_input(&valid_body()).expect("valid");
        assert_eq!(input.name, "Website Revamp");
        assert_eq!(input.start_date.to_string(), "2026-12-01");
        assert_eq!(input.status, ProjectStatus::Active);
    }

    #[test]
    fn defaults_optional_fields() {
        let input = validate_project_input(&json!({
            "name": "  Proyek Baru  ",
            "start_date": "2026-12-01",
            "deadline": "2026-12-01"
        }))
        .expect("valid");
        assert_eq!(input.name, "Proyek Baru"); // trim + tidak kosong
        assert!(input.description.is_none());
        assert_eq!(input.status, ProjectStatus::Active);
    }

    #[test]
    fn collects_all_missing_required_fields() {
        let fields = validation_fields(validate_project_input(&json!({})));
        assert_eq!(fields.get("name").map(String::as_str), Some("required"));
        assert_eq!(
            fields.get("start_date").map(String::as_str),
            Some("required")
        );
        assert_eq!(fields.get("deadline").map(String::as_str), Some("required"));
    }

    #[test]
    fn rejects_deadline_before_start_date() {
        let fields = validation_fields(validate_project_input(&json!({
            "name": "X",
            "start_date": "2027-01-01",
            "deadline": "2026-12-31"
        })));
        assert_eq!(
            fields.get("deadline").map(String::as_str),
            Some("must_be_on_or_after_start_date")
        );
    }

    #[test]
    fn rejects_bad_date_format() {
        let fields = validation_fields(validate_project_input(&json!({
            "name": "X",
            "start_date": "01-12-2026",
            "deadline": "2026-12-31"
        })));
        assert_eq!(
            fields.get("start_date").map(String::as_str),
            Some("invalid_format")
        );

        let fields = validation_fields(validate_project_input(&json!({
            "name": "X",
            "start_date": "2026-02-30",
            "deadline": "2026-03-01"
        })));
        assert_eq!(
            fields.get("start_date").map(String::as_str),
            Some("invalid_format")
        );
    }

    #[test]
    fn rejects_unknown_status_and_long_name() {
        let mut body = valid_body();
        body["status"] = json!("completed");
        body["name"] = json!("x".repeat(121));
        let fields = validation_fields(validate_project_input(&body));
        assert_eq!(
            fields.get("status").map(String::as_str),
            Some("invalid_value")
        );
        assert_eq!(fields.get("name").map(String::as_str), Some("too_long"));
    }

    #[test]
    fn rejects_non_string_name_and_overlong_description() {
        let mut body = valid_body();
        body["name"] = json!(42);
        body["description"] = json!("y".repeat(2001));
        let fields = validation_fields(validate_project_input(&body));
        assert_eq!(fields.get("name").map(String::as_str), Some("invalid_type"));
        assert_eq!(
            fields.get("description").map(String::as_str),
            Some("too_long")
        );
    }

    #[test]
    fn overall_progress_serializes_like_contract() {
        let zero = serde_json::to_string(&ProjectSummary {
            total_tasks: 0,
            completed_tasks: 0,
            in_progress_tasks: 0,
            todo_tasks: 0,
            overdue_tasks: 0,
            overall_progress: 0.0,
            project_health: None,
        })
        .expect("serialize");
        assert!(zero.contains("\"overall_progress\":0"), "{zero}");

        let partial = serde_json::to_string(&ProjectSummary {
            total_tasks: 12,
            completed_tasks: 4,
            in_progress_tasks: 3,
            todo_tasks: 4,
            overdue_tasks: 1,
            overall_progress: 41.666_666,
            project_health: None,
        })
        .expect("serialize");
        assert!(partial.contains("\"overall_progress\":41.67"), "{partial}");
    }
}
