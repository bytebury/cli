use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use bibby::vault::{CreateProjectRequest, CreateShareRequest, ListSecretsParams, SetSecretRequest};
use bibby::{Bibby, PageParams};
use clap::Subcommand;

use crate::output::{print_json, print_kv, print_table, write_bytes};

#[derive(Debug, Subcommand)]
pub enum VaultCommand {
    /// List Vault projects.
    Projects {
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Create a new Vault project.
    ProjectCreate {
        /// Project name.
        #[arg(long)]
        name: String,
        /// Optional description.
        #[arg(long)]
        description: Option<String>,
    },
    /// Delete a Vault project and all of its secrets.
    ProjectDelete {
        /// Project ID.
        id: i64,
    },
    /// List environments in a project.
    Envs {
        /// Project ID.
        project_id: i64,
    },
    /// List secret metadata (never plaintext) in a project.
    List {
        /// Project ID.
        project_id: i64,
        /// Filter by environment (e.g. `production`).
        #[arg(long)]
        env: Option<String>,
        /// Search filter on secret key names.
        #[arg(long)]
        q: Option<String>,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Set (create or update) a secret (`KEY=VALUE`).
    Set {
        /// Project ID.
        project_id: i64,
        /// Environment name (e.g. `production`).
        #[arg(long)]
        env: String,
        /// Key/value pair formatted as `KEY=VALUE`.
        pair: String,
    },
    /// Decrypt and reveal a secret's plaintext value.
    Reveal {
        /// Project ID.
        project_id: i64,
        /// Secret ID.
        secret_id: i64,
    },
    /// Delete a secret.
    Delete {
        /// Project ID.
        project_id: i64,
        /// Secret ID.
        secret_id: i64,
    },
    /// Bulk-import secrets from a local `.env` file.
    Import {
        /// Project ID.
        project_id: i64,
        /// Target environment (e.g. `production`).
        #[arg(long)]
        env: String,
        /// Path to the `.env` file.
        file: PathBuf,
    },
    /// Export all secrets for an environment as `.env` text (or JSON with `--json`).
    Export {
        /// Project ID.
        project_id: i64,
        /// Environment name (defaults to server default).
        #[arg(long)]
        env: Option<String>,
        /// Write `.env` output to a file instead of stdout.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// List historical versions for a secret.
    Versions {
        /// Project ID.
        project_id: i64,
        /// Secret ID.
        secret_id: i64,
    },
    /// Restore a previous secret version as the latest version.
    Restore {
        /// Project ID.
        project_id: i64,
        /// Secret ID.
        secret_id: i64,
        /// Version number to restore.
        version: i32,
    },
    /// List active burn-after-reading share links.
    Shares {
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Create a burn-after-reading encrypted share link.
    ShareCreate {
        /// Secret text to encrypt and share.
        secret: String,
        /// Optional display label.
        #[arg(long)]
        label: Option<String>,
        /// Optional passphrase required to reveal.
        #[arg(long)]
        passphrase: Option<String>,
        /// Maximum views (`1..=10`).
        #[arg(long)]
        max_views: Option<i32>,
        /// Expiration in minutes (`5..=10080`).
        #[arg(long)]
        ttl_minutes: Option<i64>,
    },
    /// Revoke and delete a share link.
    ShareDelete {
        /// Share ID.
        id: i64,
    },
}

pub async fn run(client: &Bibby, cmd: VaultCommand, json: bool) -> Result<()> {
    match cmd {
        VaultCommand::Projects { page } => {
            let list = client
                .vault()
                .list_projects(&PageParams {
                    page,
                    page_size: None,
                })
                .await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No Vault projects found.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|p| {
                        vec![
                            p.id.to_string(),
                            p.name.clone(),
                            p.secret_count.to_string(),
                            p.updated_at.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "NAME", "SECRETS", "UPDATED"], &rows);
            }
        }
        VaultCommand::ProjectCreate { name, description } => {
            let mut req = CreateProjectRequest::new(name);
            if let Some(d) = description {
                req = req.description(d);
            }
            let p = client.vault().create_project(&req).await?;
            if json {
                print_json(&p)?;
            } else {
                println!("Created Vault project #{} ({})", p.id, p.name);
            }
        }
        VaultCommand::ProjectDelete { id } => {
            client.vault().delete_project(id).await?;
            if json {
                print_json(&serde_json::json!({ "deleted": true, "id": id }))?;
            } else {
                println!("Deleted Vault project #{id}");
            }
        }
        VaultCommand::Envs { project_id } => {
            let envs = client.vault().list_environments(project_id).await?;
            if json {
                print_json(&envs)?;
            } else {
                for env in envs {
                    println!("{env}");
                }
            }
        }
        VaultCommand::List {
            project_id,
            env,
            q,
            page,
        } => {
            let list = client
                .vault()
                .list_secrets(
                    project_id,
                    &ListSecretsParams {
                        environment: env,
                        q,
                        page,
                        page_size: None,
                    },
                )
                .await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No secrets found.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|s| {
                        vec![
                            s.id.to_string(),
                            s.environment.clone(),
                            s.key.clone(),
                            format!("v{}", s.version),
                            s.updated_at.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "ENV", "KEY", "VERSION", "UPDATED"], &rows);
            }
        }
        VaultCommand::Set {
            project_id,
            env,
            pair,
        } => {
            let Some((key, value)) = pair.split_once('=') else {
                bail!("expected `KEY=VALUE`, got `{pair}`");
            };
            let meta = client
                .vault()
                .set_secret(project_id, &SetSecretRequest::new(env, key, value))
                .await?;
            if json {
                print_json(&meta)?;
            } else {
                println!(
                    "Set {} (v{}) in {} [id={}]",
                    meta.key, meta.version, meta.environment, meta.id
                );
            }
        }
        VaultCommand::Reveal {
            project_id,
            secret_id,
        } => {
            let secret = client.vault().reveal_secret(project_id, secret_id).await?;
            if json {
                print_json(&secret)?;
            } else {
                println!("{}={}", secret.key, secret.value);
            }
        }
        VaultCommand::Delete {
            project_id,
            secret_id,
        } => {
            client.vault().delete_secret(project_id, secret_id).await?;
            if json {
                print_json(&serde_json::json!({ "deleted": true, "id": secret_id }))?;
            } else {
                println!("Deleted secret #{secret_id}");
            }
        }
        VaultCommand::Import {
            project_id,
            env,
            file,
        } => {
            let dotenv = fs::read_to_string(&file)
                .with_context(|| format!("failed to read {}", file.display()))?;
            let summary = client
                .vault()
                .import_dotenv(project_id, &env, &dotenv)
                .await?;
            if json {
                print_json(&summary)?;
            } else {
                println!(
                    "Imported {} secret(s) into {} ({} created, {} updated)",
                    summary.imported, summary.environment, summary.created, summary.updated
                );
            }
        }
        VaultCommand::Export {
            project_id,
            env,
            out,
        } => {
            if json {
                let exported = client
                    .vault()
                    .export_json(project_id, env.as_deref())
                    .await?;
                print_json(&exported)?;
            } else {
                let dotenv = client
                    .vault()
                    .export_dotenv(project_id, env.as_deref())
                    .await?;
                if let Some(path) = out {
                    write_bytes(&path, dotenv.as_bytes())?;
                    println!("Exported secrets to {}", path.display());
                } else {
                    print!("{dotenv}");
                }
            }
        }
        VaultCommand::Versions {
            project_id,
            secret_id,
        } => {
            let versions = client.vault().list_versions(project_id, secret_id).await?;
            if json {
                print_json(&versions)?;
            } else {
                let rows: Vec<Vec<String>> = versions
                    .iter()
                    .map(|v| vec![format!("v{}", v.version), v.created_at.clone()])
                    .collect();
                print_table(&["VERSION", "CREATED"], &rows);
            }
        }
        VaultCommand::Restore {
            project_id,
            secret_id,
            version,
        } => {
            let meta = client
                .vault()
                .restore_version(project_id, secret_id, version)
                .await?;
            if json {
                print_json(&meta)?;
            } else {
                println!("Restored {} to new version v{}", meta.key, meta.version);
            }
        }
        VaultCommand::Shares { page } => {
            let list = client
                .vault()
                .list_shares(&PageParams {
                    page,
                    page_size: None,
                })
                .await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No active share links.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|s| {
                        vec![
                            s.id.to_string(),
                            s.label.clone().unwrap_or_else(|| "-".into()),
                            format!("{}/{}", s.view_count, s.max_views),
                            s.share_url(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "LABEL", "VIEWS", "URL"], &rows);
            }
        }
        VaultCommand::ShareCreate {
            secret,
            label,
            passphrase,
            max_views,
            ttl_minutes,
        } => {
            let mut req = CreateShareRequest::new(secret);
            if let Some(l) = label {
                req = req.label(l);
            }
            if let Some(p) = passphrase {
                req = req.passphrase(p);
            }
            if let Some(mv) = max_views {
                req = req.max_views(mv);
            }
            if let Some(ttl) = ttl_minutes {
                req = req.ttl_minutes(ttl);
            }
            let share = client.vault().create_share(&req).await?;
            if json {
                print_json(&share)?;
            } else {
                print_kv(&[
                    ("ID", share.id.to_string()),
                    ("Share URL", share.share_url()),
                    ("Expires", share.expires_at),
                ]);
            }
        }
        VaultCommand::ShareDelete { id } => {
            client.vault().delete_share(id).await?;
            if json {
                print_json(&serde_json::json!({ "deleted": true, "id": id }))?;
            } else {
                println!("Deleted share link #{id}");
            }
        }
    }
    Ok(())
}
