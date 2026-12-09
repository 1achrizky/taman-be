//! Parse environment variable → [`Config`], fail-fast saat startup.

use std::env;

/// Default: unix socket PostgreSQL lokal (peer auth, tanpa password).
const DEFAULT_DATABASE_URL: &str = "postgresql:///taman?host=/var/run/postgresql";
const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8080;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("AUTH_TOKEN wajib diisi dan tidak boleh kosong (set di .env / environment)")]
    MissingAuthToken,
    #[error("PORT tidak valid: {0}")]
    InvalidPort(#[source] std::num::ParseIntError),
}

/// Konfigurasi aplikasi dari environment variable.
#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub auth_token: String,
    pub host: String,
    pub port: u16,
}

impl Config {
    /// Baca konfigurasi dari environment. Gagal cepat bila ada nilai wajib
    /// yang hilang/tidak valid — bukan pada request pertama.
    pub fn load() -> Result<Self, ConfigError> {
        let database_url =
            env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.to_string());

        let auth_token = env::var("AUTH_TOKEN").unwrap_or_default();
        if auth_token.trim().is_empty() {
            return Err(ConfigError::MissingAuthToken);
        }

        let host = env::var("HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string());

        let port = match env::var("PORT") {
            Ok(raw) => raw.parse::<u16>().map_err(ConfigError::InvalidPort)?,
            Err(_) => DEFAULT_PORT,
        };

        Ok(Self {
            database_url,
            auth_token,
            host,
            port,
        })
    }

    /// Alamat `host:port` untuk listener HTTP.
    pub fn addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}
