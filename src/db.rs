//! Connection pool + bootstrap migrasi yang self-bootstrapping.

use std::path::Path;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use crate::error::AppError;

/// Direktori migrasi (relatif terhadap working directory saat runtime).
const MIGRATIONS_DIR: &str = "migrations";

/// Buat connection pool ke database pada `database_url`.
pub async fn connect(database_url: &str) -> Result<PgPool, AppError> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
        .map_err(AppError::Database)
}

/// Jalankan seluruh migrasi yang belum terpakai, urut nama file.
///
/// Self-bootstrapping: tabel bookkeeping dibuat sebelum dicek, dan file SQL
/// multi-statement dieksekusi lewat executor mentah (`raw_sql`) — build tidak
/// pernah membutuhkan database URL yang hidup karena semua query runtime.
pub async fn run_migrations(pool: &PgPool) -> Result<(), AppError> {
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version text PRIMARY KEY,
            applied_at timestamptz NOT NULL DEFAULT now()
        )",
    )
    .execute(pool)
    .await?;

    let mut files = migration_files()?;
    files.sort();

    for file in files {
        let version = file
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .ok_or_else(|| {
                AppError::Internal(format!("nama file migrasi tidak valid: {file:?}"))
            })?;

        let applied: Option<String> =
            sqlx::query_scalar("SELECT version FROM schema_migrations WHERE version = $1")
                .bind(&version)
                .fetch_optional(pool)
                .await?;
        if applied.is_some() {
            continue;
        }

        let sql = std::fs::read_to_string(&file)
            .map_err(|err| AppError::Internal(format!("gagal membaca {version}: {err}")))?;

        let mut tx = pool.begin().await?;
        sqlx::raw_sql(&sql)
            .execute(&mut *tx)
            .await
            .map_err(|err| AppError::Internal(format!("gagal menjalankan {version}: {err}")))?;
        sqlx::query("INSERT INTO schema_migrations (version) VALUES ($1)")
            .bind(&version)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        tracing::info!(version, "migrasi diterapkan");
    }

    Ok(())
}

/// Daftar file `.sql` di direktori migrasi.
fn migration_files() -> Result<Vec<std::path::PathBuf>, AppError> {
    let dir = Path::new(MIGRATIONS_DIR);
    if !dir.is_dir() {
        return Err(AppError::Internal(format!(
            "direktori migrasi tidak ditemukan: {MIGRATIONS_DIR}"
        )));
    }

    let mut files = Vec::new();
    let entries = std::fs::read_dir(dir)
        .map_err(|err| AppError::Internal(format!("gagal membaca {MIGRATIONS_DIR}: {err}")))?;
    for entry in entries {
        let entry = entry
            .map_err(|err| AppError::Internal(format!("gagal membaca {MIGRATIONS_DIR}: {err}")))?;
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "sql") {
            files.push(path);
        }
    }
    Ok(files)
}
