//! Seed mock data — bin terpisah, idempotent, dijalankan manual:
//!
//! ```sh
//! cargo run --bin seed
//! ```
//!
//! Menggunakan id tetap + `ON CONFLICT ... DO UPDATE`, aman dijalankan
//! berulang. Kredensial & sample ID dicatat di README.

use chrono::NaiveDate;
use sqlx::PgPool;
use taman_be::config::Config;
use taman_be::{db, repositories};

const PROJECT_A: &str = "11111111-1111-4111-8111-111111111111";
const PROJECT_B: &str = "22222222-2222-4222-8222-222222222222";

struct TaskSeed {
    id: &'static str,
    project_id: &'static str,
    task_number: &'static str,
    title: &'static str,
    status: &'static str,
    progress: i32,
    planned_start: i64, // offset hari dari hari ini (sesi DB)
    planned_end: i64,
}

const TASKS: &[TaskSeed] = &[
    TaskSeed {
        id: "a1000000-0000-4000-8000-000000000001",
        project_id: PROJECT_A,
        task_number: "TASK-001",
        title: "Riset kompetitor",
        status: "done",
        progress: 100,
        planned_start: -30,
        planned_end: -25,
    },
    TaskSeed {
        id: "a1000000-0000-4000-8000-000000000002",
        project_id: PROJECT_A,
        task_number: "TASK-002",
        title: "Wireframe homepage",
        status: "done",
        progress: 100,
        planned_start: -24,
        planned_end: -18,
    },
    TaskSeed {
        id: "a1000000-0000-4000-8000-000000000003",
        project_id: PROJECT_A,
        task_number: "TASK-003",
        title: "Implementasi halaman produk",
        status: "in_progress",
        progress: 50,
        planned_start: -10,
        planned_end: 15,
    },
    TaskSeed {
        // overdue: belum done dan lewat hari ini
        id: "a1000000-0000-4000-8000-000000000004",
        project_id: PROJECT_A,
        task_number: "TASK-004",
        title: "Perbaikan bug checkout",
        status: "todo",
        progress: 0,
        planned_start: -7,
        planned_end: -2,
    },
    TaskSeed {
        id: "a1000000-0000-4000-8000-000000000005",
        project_id: PROJECT_A,
        task_number: "TASK-005",
        title: "Integrasi payment gateway",
        status: "backlog",
        progress: 0,
        planned_start: 5,
        planned_end: 20,
    },
    TaskSeed {
        id: "a1000000-0000-4000-8000-000000000006",
        project_id: PROJECT_A,
        task_number: "TASK-006",
        title: "Review desain final",
        status: "ready",
        progress: 20,
        planned_start: -1,
        planned_end: 10,
    },
    TaskSeed {
        id: "b1000000-0000-4000-8000-000000000001",
        project_id: PROJECT_B,
        task_number: "TASK-001",
        title: "Setup repositori mobile",
        status: "done",
        progress: 100,
        planned_start: -14,
        planned_end: -10,
    },
];

fn offset_date(today: NaiveDate, days: i64) -> NaiveDate {
    today + chrono::Duration::days(days)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = Config::load()?;
    let pool: PgPool = db::connect(&config.database_url).await?;
    db::run_migrations(&pool).await?;

    // Hari ini menurut sesi DB — konsisten dengan aturan overdue (D3).
    let today = repositories::project::current_date(&pool).await?;
    let start = offset_date(today, -30);
    let deadline = offset_date(today, 60);

    for (id, name, description, status) in [
        (
            PROJECT_A,
            "Website Revamp",
            "Redesign website perusahaan",
            "active",
        ),
        (
            PROJECT_B,
            "Mobile App Revamp",
            "Aplikasi mobile versi 2",
            "archived",
        ),
    ] {
        sqlx::query(
            "INSERT INTO project (id, name, description, start_date, deadline, status)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (id) DO UPDATE SET
               name = EXCLUDED.name,
               description = EXCLUDED.description,
               start_date = EXCLUDED.start_date,
               deadline = EXCLUDED.deadline,
               status = EXCLUDED.status,
               updated_at = now()",
        )
        .bind(uuid::Uuid::parse_str(id)?)
        .bind(name)
        .bind(description)
        .bind(start)
        .bind(deadline)
        .bind(status)
        .execute(&pool)
        .await?;
        tracing::info!(project = name, id, "project seed siap");
    }

    for task in TASKS {
        sqlx::query(
            "INSERT INTO task (id, project_id, task_number, title, status, progress,
                               planned_start_date, planned_end_date)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (id) DO UPDATE SET
               title = EXCLUDED.title,
               status = EXCLUDED.status,
               progress = EXCLUDED.progress,
               planned_start_date = EXCLUDED.planned_start_date,
               planned_end_date = EXCLUDED.planned_end_date,
               updated_at = now()",
        )
        .bind(uuid::Uuid::parse_str(task.id)?)
        .bind(uuid::Uuid::parse_str(task.project_id)?)
        .bind(task.task_number)
        .bind(task.title)
        .bind(task.status)
        .bind(task.progress)
        .bind(offset_date(today, task.planned_start))
        .bind(offset_date(today, task.planned_end))
        .execute(&pool)
        .await?;
    }

    println!("Seed selesai.");
    println!("Project A (aktif): {PROJECT_A} — 6 task (done=2, in_progress=1, todo=3, overdue=1)");
    println!("Project B (archived): {PROJECT_B} — 1 task");
    Ok(())
}
