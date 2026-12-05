use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use bibby::Bibby;
use serde::{Deserialize, Serialize};

/// Persisted CLI configuration stored at `~/.config/bytebury/config.toml`.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct CliConfig {
    pub api_token: Option<String>,
    pub api_url: Option<String>,
}

/// Where the active API token came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenSource {
    Flag,
    Env,
    ConfigFile,
}

impl std::fmt::Display for TokenSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Flag => f.write_str("--token flag"),
            Self::Env => f.write_str("BYTEBURY_API_TOKEN (env / .env)"),
            Self::ConfigFile => f.write_str("config file"),
        }
    }
}

pub fn config_path() -> Result<PathBuf> {
    let base = dirs::config_dir().context("could not determine user config directory")?;
    Ok(base.join("bytebury").join("config.toml"))
}

pub fn load_config() -> Result<CliConfig> {
    let path = config_path()?;
    if !path.exists() {
        return Ok(CliConfig::default());
    }
    let text =
        fs::read_to_string(&path).with_context(|| format!("failed to read {}", path.display()))?;
    toml::from_str(&text).with_context(|| format!("failed to parse {}", path.display()))
}

pub fn save_config(config: &CliConfig) -> Result<PathBuf> {
    let path = config_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    let serialized = toml::to_string_pretty(config)?;
    fs::write(&path, serialized).with_context(|| format!("failed to write {}", path.display()))?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
    }

    Ok(path)
}

/// Resolves the API token and its source without failing if missing.
pub fn resolve_token(flag_token: Option<&str>) -> Result<Option<(String, TokenSource)>> {
    let _ = dotenvy::dotenv();

    if let Some(token) = flag_token.map(str::trim).filter(|s| !s.is_empty()) {
        return Ok(Some((token.to_string(), TokenSource::Flag)));
    }

    if let Ok(token) = std::env::var(bibby::API_TOKEN_ENV) {
        let trimmed = token.trim();
        if !trimmed.is_empty() {
            return Ok(Some((trimmed.to_string(), TokenSource::Env)));
        }
    }

    let cfg = load_config()?;
    if let Some(token) = cfg
        .api_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(Some((token.to_string(), TokenSource::ConfigFile)));
    }

    Ok(None)
}

/// Builds a [`Bibby`] client from CLI flags, `.env` / environment variables,
/// and `~/.config/bytebury/config.toml`.
pub fn build_client(flag_token: Option<&str>, flag_api_url: Option<&str>) -> Result<Bibby> {
    let (token, _) = match resolve_token(flag_token)? {
        Some(found) => found,
        None => bail!(
            "No Bytebury API token found.\n\n\
             Run `bb auth login`, set `BYTEBURY_API_TOKEN` in your environment / `.env`, \
             or pass `--token <KEY>`.\n\
             Create an API key at https://bytebury.com/api-keys."
        ),
    };

    let cfg = load_config().unwrap_or_default();
    let api_url = flag_api_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            std::env::var(bibby::API_URL_ENV)
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .or(cfg.api_url);

    let mut builder = Bibby::builder().api_token(token);
    if let Some(url) = api_url {
        builder = builder.base_url(url);
    }

    builder.build().context("failed to initialize Bibby client")
}

/// Masks an API key for display (e.g. `bb_live_...9a2f`).
pub fn mask_token(token: &str) -> String {
    if token.len() <= 12 {
        return "***".to_string();
    }
    format!("{}...{}", &token[..8], &token[token.len() - 4..])
}
