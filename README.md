# taman-be — Kanban & Gantt Project Management (backend)

Backend Rust untuk proyek **Kanban & Gantt Project Management**.
Cakupan saat ini: **MN1 Sprint 1 — Project Overview** (Project CRUD +
overview counter). Endpoint MN2–MN4 belum ada (sprint lain).

- **Stack:** Rust 1.100, axum 0.8, sqlx 0.8 (PostgreSQL 16), tokio, tracing
- **Konvensi:** `rust-convention.instruction.md`
- **Dokumen kontrak:** `taman-docs/MN1-Project-Overview/Sprints/Sprint_1/Technical/`

## Prasyarat

PostgreSQL 16 dengan role + database untuk user lokal (peer auth via unix
socket — **tanpa password**):

```sh
sudo -n -u postgres psql -c "CREATE ROLE ubuntu LOGIN CREATEDB;"
sudo -n -u postgres psql -c "CREATE DATABASE taman OWNER ubuntu;"
sudo -n -u postgres psql -c "CREATE DATABASE taman_test OWNER ubuntu;"
```

Salin template config lalu isi token acak:

```sh
cp .env.example .env
# ganti AUTH_TOKEN, mis.: openssl rand -hex 24
```

`.env` tidak pernah di-commit; hanya `.env.example` yang masuk repo.

## Cara menjalankan

```sh
cargo run        # baca .env → migrasi otomatis → listen HOST:PORT (default 127.0.0.1:8080)
```

Migrasi self-bootstrapping: tabel `schema_migrations` dibuat sebelum cek
versi, file `migrations/*.sql` multi-statement dieksekusi mentah — build tidak
butuh database hidup.

Smoke test (contoh):

```sh
TOKEN=$(grep '^AUTH_TOKEN=' .env | cut -d= -f2)

curl -s localhost:8080/health
# → {"status":"ok"}

curl -s localhost:8080/api/v1/projects            # tanpa token → 401
# → {"error":"unauthorized","message":"Missing or invalid bearer token"}

curl -s -X POST localhost:8080/api/v1/projects \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"name":"Demo Proyek","start_date":"2026-12-01","deadline":"2027-01-31"}'
# → 201 {"data":{...}}

curl -s localhost:8080/api/v1/projects -H "Authorization: Bearer $TOKEN"
# → 200 {"data":[...],"meta":{"page":1,"page_size":20,"total":N}}
```

## Cara test

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- Unit test: validasi DTO (`src/dto/project.rs`).
- Integration test: `tests/project_flow.rs` — satu alur komprehensif terhadap
  server in-process (`127.0.0.1:0`) + database nyata. Database test:
  `DATABASE_URL_TEST` (default `postgresql:///taman_test?host=/var/run/postgresql`),
  di-reset (TRUNCATE) di awal test.

## Seed mock data

```sh
cargo run --bin seed
```

Idempotent (id tetap + `ON CONFLICT DO UPDATE`), aman dijalankan berulang:

| Entitas | ID | Isi |
|---|---|---|
| Project A (aktif) | `11111111-1111-4111-8111-111111111111` | 6 task: done=2, in_progress=1, todo=3, overdue=1 |
| Project B (archived) | `22222222-2222-4222-8222-222222222222` | 1 task (done) |

Kredensial: tidak ada login endpoint (Q3); akses memakai token statis
`AUTH_TOKEN` dari `.env` sebagai `Authorization: Bearer <token>`.

## Endpoint (MN1 Sprint 1)

| Method | Path | Auth | Status sukses | Error |
|---|---|---|---|---|
| GET | `/health` | tidak | 200 | 503 bila DB tak terjangkau |
| POST | `/api/v1/projects` | Bearer | 201 | 400, 401 |
| GET | `/api/v1/projects` | Bearer | 200 (`data` + `meta`) | 400, 401 |
| GET | `/api/v1/projects/:projectId` | Bearer | 200 | 404, 401 |
| PUT | `/api/v1/projects/:projectId` | Bearer | 200 | 400, 404, 401 |
| DELETE | `/api/v1/projects/:projectId` | Bearer | 204 (tanpa body) | 404, 401 |
| GET | `/api/v1/projects/:projectId/overview` | Bearer | 200 (`project` + `summary`) | 404, 401 |

Envelope error: `{"error":"validation_failed","fields":{...}}` (400),
`{"error":"not_found","message":"Project not found"}` (404),
`{"error":"unauthorized",...}` (401), `{"error":"internal_error",...}` (500).

## Keputusan (open decisions sprint)

Semua keputusan terbuka diputuskan eksplisit di sini (bukan di dokumen sprint):

| ID | Keputusan | Alasan |
|---|---|---|
| **D1** — rumus `overall_progress` | **Rata-rata `progress` seluruh task aktif, dibulatkan 2 desimal; `0` bila tanpa task.** | Peka terhadap progres parsial; `completed/total` hanya melompat 0→100 dan mengabaikan pekerjaan yang sedang berjalan. Rumus Data Model menyebut "rata-rata `progress`" sebagai kandidat pertama. |
| **D2** — lifecycle & delete | **`ProjectStatus` = `active` (default) \| `archived`. DELETE = hard delete + `ON DELETE CASCADE` ke task.** | Kontrak tidak meminta restore/arsip terhapus; hard delete paling sederhana dan langsung memenuhi AC (204, hilang dari list, 404 setelahnya) tanpa kolom/penyaringan tambahan. Arsip memakai status `archived`, bukan penghapusan. |
| **D3** — definisi overdue | **Task ber-status bukan `done` DAN `planned_end_date < CURRENT_DATE` (tanggal sesi DB).** | Mengikuti aturan Data Model ("task completed tidak dihitung overdue"). Acuan timezone proyek (D5/Q9) belum ada — `CURRENT_DATE` adalah placeholder yang deterministik untuk test. |
| **D4** — single vs multi-project | **API mendukung multi-project (0..N, tanpa batas jumlah).** | Kontrak list sudah 0..N dan tidak ada field "proyek aktif"; membatasi di API hanya menambah aturan tanpa ada kebutuhan UI sprint ini. Dashboard lintas-proyek tetap di luar scope. |
| **Q3** — auth/otorisasi | **Middleware `Authorization: Bearer <token>` divalidasi ke statis `AUTH_TOKEN` (env, fail-fast). Tidak ada endpoint login/user di sprint ini. Cek role (PM/Team Member) ditunda sampai model user ada.** | Kontrak hanya mensyaratkan "Bearer token user terautentikasi" dan melarang mengarang endpoint auth di luar kontrak. Token statis minimum yang terverifikasi tanpa menambah model user. `created_by` disimpan `NULL`. |
| **Q14** — definisi completed | **`status = 'done'`** (bukan `progress = 100`). | Konsisten dengan `completed_tasks` di Data Model ("task dengan status `done`"); `progress` tetap dipakai untuk D1. |
| **Q-MN1-2/D4** — visibilitas Team Member | **Team Member melihat seluruh proyek (tanpa filtering per user) untuk MVP.** | Belum ada model user/keanggotaan (Q3); filtering per user baru bisa benar setelah entitas user & membership ada. |

Catatan lain:

- **Validasi memakai `400`**, bukan 422: API_Contract.md menetapkan 400 untuk
  `validation_failed` — kontrak menang atas kebiasaan umum.
- Kode alasan `fields`: `required`, `must_be_on_or_after_start_date`,
  `too_long`, `invalid_format`, `invalid_type`, `invalid_value`,
  `invalid_json`/`must_be_object`/`invalid_body` (untuk `body`).
- `page_size > 100` **dibatasi ke 100** (satu dari dua opsi kontrak); nilai
  efektif dilaporkan di `meta.page_size` — diuji di integration test.
- `PUT` bersifat **replace**: field opsional yang tidak dikirim di-reset
  (`description` → `null`, `status` → `active`), konsisten dengan aturan create.
- FK `created_by` / `assignee_id` → `User.id` **ditunda** (tabel User di luar
  cakupan MN1); kolom uuid tetap dibuat nullable agar kompatibel.
- `project_health` selalu `null` (perhitungan milik MN4, di luar sprint).
- `/health`, envelope `401`/`500` di luar kontrak: kebutuhan infrastruktur dan
  konsekuensi Bearer auth; tidak mengubah endpoint fitur.
- Tabel `task` dibuat di sprint ini (sumber counter overview, skema per
  Data_Model.md MN1); endpoint task milik MN2.

## Struktur crate

```
src/
├── main.rs              # bootstrap: dotenv, tracing, config, migrasi, serve
├── lib.rs               # deklarasi modul
├── config.rs            # env → Config (fail-fast)
├── error.rs             # AppError (thiserror) + satu IntoResponse
├── routes.rs            # seluruh route di satu tempat
├── db.rs                # pool + bootstrap migrasi self-bootstrapping
├── state.rs             # AppState (pool + auth token)
├── handlers/            # batas HTTP: ValidJson extractor, project, health
├── services/            # business logic (tahu HTTP maupun SQL)
├── repositories/        # satu-satunya tempat query SQL
├── models/              # domain Project + row DB
├── dto/                 # request/response + validasi (unit test di sini)
├── middleware/           # require_auth (Bearer statis)
└── bin/seed.rs          # mock data idempotent
migrations/              # 0001_project.sql, 0002_task.sql
tests/project_flow.rs    # integration: server in-process + DB nyata
```

Dependency utama (`Cargo.toml`): `axum` 0.8, `tokio`, `sqlx` 0.8
(postgres, runtime-tokio, tls-rustls, uuid, chrono, macros), `serde`/`serde_json`,
`thiserror`, `tracing`/`tracing-subscriber`, `chrono`, `uuid`,
`dotenvy`, `anyhow` (hanya bin/main); dev: `reqwest` (rustls).
