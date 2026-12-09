//! Integration test MN1 Sprint 1: satu alur komprehensif terhadap server
//! in-process + database nyata (`taman_test`). Satu test saja agar truncation
//! paralel tidak saling menimpa.

use chrono::NaiveDate;
use serde_json::{json, Value};
use sqlx::PgPool;
use taman_be::{db, repositories, routes, state::AppState};
use uuid::Uuid;

const AUTH: &str = "Bearer test-token";

async fn setup() -> (String, PgPool) {
    let url = std::env::var("DATABASE_URL_TEST")
        .unwrap_or_else(|_| "postgresql:///taman_test?host=/var/run/postgresql".to_string());

    let pool = db::connect(&url).await.expect("koneksi test DB");
    db::run_migrations(&pool).await.expect("migrasi test DB");
    sqlx::query("TRUNCATE task, project")
        .execute(&pool)
        .await
        .expect("truncate");

    let state = AppState {
        pool: pool.clone(),
        auth_token: "test-token".to_string(),
    };
    let app = routes::build(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = listener.local_addr().expect("local addr");
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve");
    });

    (format!("http://{addr}"), pool)
}

#[tokio::test]
async fn project_end_to_end() {
    let (base, pool) = setup().await;
    let client = reqwest::Client::new();

    // --- health (tanpa auth) ------------------------------------------------
    let res = client.get(format!("{base}/health")).send().await.unwrap();
    assert_eq!(res.status(), 200);
    let health: Value = res.json().await.unwrap();
    assert_eq!(health["status"], "ok");

    // --- auth ----------------------------------------------------------------
    let res = client
        .get(format!("{base}/api/v1/projects"))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 401);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["error"], "unauthorized");

    let res = client
        .get(format!("{base}/api/v1/projects"))
        .header("Authorization", "Bearer salah")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 401);

    // --- POST /projects: happy path (WI-BE-1) --------------------------------
    let create_body = json!({
        "name": "Website Revamp",
        "description": "Redesign website perusahaan",
        "start_date": "2026-12-01",
        "deadline": "2027-01-31",
        "status": "active"
    });
    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .json(&create_body)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 201);
    let created: Value = res.json().await.unwrap();
    let project_id = created["data"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["data"]["name"], "Website Revamp");
    assert_eq!(
        created["data"]["description"],
        "Redesign website perusahaan"
    );
    assert_eq!(created["data"]["start_date"], "2026-12-01");
    assert_eq!(created["data"]["deadline"], "2027-01-31");
    assert_eq!(created["data"]["status"], "active");
    assert!(created["data"]["created_at"].is_string());
    assert!(created["data"]["updated_at"].is_string());

    // --- POST /projects: validasi (WI-BE-1 AC) ------------------------------
    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["error"], "validation_failed");
    assert_eq!(err["fields"]["name"], "required");
    assert_eq!(err["fields"]["start_date"], "required");
    assert_eq!(err["fields"]["deadline"], "required");

    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "X",
            "start_date": "2027-01-01",
            "deadline": "2026-12-31"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["deadline"], "must_be_on_or_after_start_date");

    // nama > 120 karakter
    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "x".repeat(121),
            "start_date": "2026-12-01",
            "deadline": "2026-12-31"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["name"], "too_long");

    // format tanggal tidak valid
    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "X",
            "start_date": "01/12/2026",
            "deadline": "2026-12-31"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["start_date"], "invalid_format");

    // status di luar enum D2
    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "X",
            "start_date": "2026-12-01",
            "deadline": "2026-12-31",
            "status": "completed"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["status"], "invalid_value");

    // body bukan JSON
    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .header("Content-Type", "application/json")
        .body("{not json")
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["error"], "validation_failed");
    assert_eq!(err["fields"]["body"], "invalid_json");

    // --- list projects (WI-BE-2) --------------------------------------------
    let res = client
        .post(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "Mobile App Suite",
            "start_date": "2026-11-01",
            "deadline": "2027-03-31"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 201);
    let second: Value = res.json().await.unwrap();
    let second_id = second["data"]["id"].as_str().unwrap().to_string();
    assert_eq!(second["data"]["status"], "active"); // default D2

    let res = client
        .get(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let list: Value = res.json().await.unwrap();
    assert_eq!(list["meta"]["page"], 1);
    assert_eq!(list["meta"]["page_size"], 20);
    assert_eq!(list["meta"]["total"], 2);
    assert_eq!(list["data"].as_array().unwrap().len(), 2);
    let item = &list["data"][0];
    for key in [
        "id",
        "name",
        "description",
        "start_date",
        "deadline",
        "status",
    ] {
        assert!(item.get(key).is_some(), "item list wajib punya {key}");
    }
    assert!(item.get("created_at").is_none(), "list tanpa created_at");

    // q case-insensitive pada nama
    let res = client
        .get(format!("{base}/api/v1/projects?q=WEBSITE"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    let list: Value = res.json().await.unwrap();
    assert_eq!(list["meta"]["total"], 1);
    assert_eq!(list["data"][0]["name"], "Website Revamp");

    // q tanpa cocok → data [] dan total 0
    let res = client
        .get(format!("{base}/api/v1/projects?q=tidak-ada"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    let list: Value = res.json().await.unwrap();
    assert_eq!(list["meta"]["total"], 0);
    assert_eq!(list["data"].as_array().unwrap().len(), 0);

    // page_size > 100 dibatasi ke 100 (dipilih dari dua opsi kontrak)
    let res = client
        .get(format!("{base}/api/v1/projects?page_size=500"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    let list: Value = res.json().await.unwrap();
    assert_eq!(list["meta"]["page_size"], 100);
    assert!(list["data"].as_array().unwrap().len() <= 100);

    // halaman di luar jangkauan → data kosong, total tetap benar
    let res = client
        .get(format!("{base}/api/v1/projects?page=999"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    let list: Value = res.json().await.unwrap();
    assert_eq!(list["meta"]["total"], 2);
    assert_eq!(list["data"].as_array().unwrap().len(), 0);

    // page/page_size tidak valid → 400
    let res = client
        .get(format!("{base}/api/v1/projects?page=0"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["page"], "invalid_value");

    let res = client
        .get(format!("{base}/api/v1/projects?page_size=abc"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["page_size"], "invalid_value");

    // --- GET detail (WI-BE-3) ------------------------------------------------
    let res = client
        .get(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let detail: Value = res.json().await.unwrap();
    assert_eq!(detail["data"], created["data"]); // round-trip identik

    // bukan uuid valid → 404 not_found
    let res = client
        .get(format!("{base}/api/v1/projects/bukan-uuid"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 404);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["error"], "not_found");
    assert_eq!(err["message"], "Project not found");

    // uuid valid tapi tidak dikenal → 404
    let missing_id = Uuid::new_v4();
    let res = client
        .get(format!("{base}/api/v1/projects/{missing_id}"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 404);

    // --- PUT /projects/:projectId (WI-BE-4) ----------------------------------
    let updated_at_before = created["data"]["updated_at"].clone();
    let res = client
        .put(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "Website Revamp v2",
            "description": "Redesign + CMS",
            "start_date": "2026-12-01",
            "deadline": "2027-02-15",
            "status": "archived"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let updated: Value = res.json().await.unwrap();
    assert_eq!(updated["data"]["name"], "Website Revamp v2");
    assert_eq!(updated["data"]["status"], "archived");
    assert_eq!(updated["data"]["deadline"], "2027-02-15");
    assert!(updated["data"].get("created_at").is_none()); // ikut contoh kontrak
    assert_ne!(updated["data"]["updated_at"], updated_at_before);

    // detail terbaru tanpa cache basi (AC WI-BE-4)
    let res = client
        .get(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let detail_after: Value = res.json().await.unwrap();
    assert_eq!(detail_after["data"]["name"], "Website Revamp v2");
    assert_eq!(detail_after["data"]["status"], "archived");
    assert_eq!(
        detail_after["data"]["updated_at"],
        updated["data"]["updated_at"]
    );

    // nama kosong → 400 fields.name required
    let res = client
        .put(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .json(&json!({
            "start_date": "2026-12-01",
            "deadline": "2027-02-15"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["name"], "required");

    // deadline < start_date → 400
    let res = client
        .put(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "X",
            "start_date": "2027-01-01",
            "deadline": "2026-12-31"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 400);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["fields"]["deadline"], "must_be_on_or_after_start_date");

    // tidak dikenal → 404
    let res = client
        .put(format!("{base}/api/v1/projects/{missing_id}"))
        .header("Authorization", AUTH)
        .json(&json!({
            "name": "X",
            "start_date": "2026-12-01",
            "deadline": "2026-12-31"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 404);

    // --- overview: empty state (WI-BE-6) -------------------------------------
    let res = client
        .get(format!("{base}/api/v1/projects/{project_id}/overview"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let overview: Value = res.json().await.unwrap();
    assert_eq!(overview["data"]["project"]["name"], "Website Revamp v2");
    assert_eq!(overview["data"]["summary"]["total_tasks"], 0);
    assert_eq!(overview["data"]["summary"]["completed_tasks"], 0);
    assert_eq!(overview["data"]["summary"]["in_progress_tasks"], 0);
    assert_eq!(overview["data"]["summary"]["todo_tasks"], 0);
    assert_eq!(overview["data"]["summary"]["overdue_tasks"], 0);
    assert_eq!(overview["data"]["summary"]["overall_progress"], 0);
    assert!(overview["data"]["summary"]["project_health"].is_null());

    // --- overview dengan data task (insert langsung; endpoint task = MN2) ----
    let today: NaiveDate = repositories::project::current_date(&pool).await.unwrap();
    let pid = Uuid::parse_str(&project_id).unwrap();
    let day = chrono::Duration::days;
    let tasks: Vec<(Uuid, &str, &str, i32, NaiveDate, NaiveDate)> = vec![
        // done + lewat → tidak overdue, ikut completed
        (
            Uuid::new_v4(),
            "TASK-001",
            "done",
            100,
            today - day(10),
            today - day(5),
        ),
        (
            Uuid::new_v4(),
            "TASK-002",
            "in_progress",
            50,
            today - day(3),
            today + day(10),
        ),
        // todo lewat → overdue
        (
            Uuid::new_v4(),
            "TASK-003",
            "todo",
            0,
            today - day(5),
            today - day(1),
        ),
        (
            Uuid::new_v4(),
            "TASK-004",
            "backlog",
            0,
            today,
            today + day(3),
        ),
        // ready lewat → overdue
        (
            Uuid::new_v4(),
            "TASK-005",
            "ready",
            20,
            today - day(4),
            today - day(2),
        ),
    ];
    for (id, number, status, progress, start, end) in &tasks {
        sqlx::query(
            "INSERT INTO task (id, project_id, task_number, title, status, progress,
                               planned_start_date, planned_end_date)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(id)
        .bind(pid)
        .bind(number)
        .bind(format!("Task {number}"))
        .bind(status)
        .bind(progress)
        .bind(start)
        .bind(end)
        .execute(&pool)
        .await
        .expect("insert task");
    }

    let res = client
        .get(format!("{base}/api/v1/projects/{project_id}/overview"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    let overview: Value = res.json().await.unwrap();
    let summary = &overview["data"]["summary"];
    assert_eq!(summary["total_tasks"], 5);
    assert_eq!(summary["completed_tasks"], 1); // Q14: status done
    assert_eq!(summary["in_progress_tasks"], 1);
    assert_eq!(summary["todo_tasks"], 3); // todo + backlog + ready
    assert_eq!(summary["overdue_tasks"], 2); // D3: belum done & lewat hari ini
                                             // D1: rata-rata progress = (100+50+0+0+20)/5 = 34
    assert_eq!(summary["overall_progress"], 34);
    assert!(summary["project_health"].is_null()); // MN4 di luar sprint
    assert_eq!(overview["data"]["project"]["status"], "archived");

    // --- DELETE (WI-BE-5) ----------------------------------------------------
    let res = client
        .delete(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 204);
    assert!(res.bytes().await.unwrap().is_empty());

    // hilang dari detail, list, dan overview
    let res = client
        .get(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 404);

    let res = client
        .get(format!("{base}/api/v1/projects/{project_id}/overview"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 404);

    let res = client
        .get(format!("{base}/api/v1/projects"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    let list: Value = res.json().await.unwrap();
    assert_eq!(list["meta"]["total"], 1);
    assert_eq!(list["data"][0]["id"], second_id);

    // hard delete (D2) meng-cascade task terkait
    let task_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM task WHERE project_id = $1")
        .bind(pid)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(task_count, 0);

    // delete dua kali → 404
    let res = client
        .delete(format!("{base}/api/v1/projects/{project_id}"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 404);
    let err: Value = res.json().await.unwrap();
    assert_eq!(err["error"], "not_found");

    // proyek kedua masih bisa dihapus (bersih)
    let res = client
        .delete(format!("{base}/api/v1/projects/{second_id}"))
        .header("Authorization", AUTH)
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), 204);
}
