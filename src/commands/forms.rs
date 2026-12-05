use std::path::PathBuf;

use anyhow::Result;
use bibby::Bibby;
use bibby::forms::{CreateFormRequest, ListFormsParams, ListSubmissionsParams};
use clap::Subcommand;

use crate::output::{print_json, print_kv, print_table, write_bytes};

#[derive(Debug, Subcommand)]
pub enum FormsCommand {
    /// List form endpoints in your account.
    List {
        /// Substring filter.
        #[arg(long)]
        q: Option<String>,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Create a new form endpoint.
    Create {
        /// Form name.
        #[arg(long)]
        name: String,
        /// Allowed submission origin(s), repeatable.
        #[arg(long = "origin")]
        origins: Vec<String>,
        /// Optional redirect URL after submission.
        #[arg(long)]
        redirect: Option<String>,
        /// Reject submissions with high-risk email addresses.
        #[arg(long)]
        block_high_risk: bool,
    },
    /// Get a form by ID.
    Get {
        /// Form ID.
        id: i64,
    },
    /// Delete a form and all its submissions.
    Delete {
        /// Form ID.
        id: i64,
    },
    /// List submissions for a form.
    Submissions {
        /// Form ID.
        form_id: i64,
        /// Substring search query.
        #[arg(long)]
        q: Option<String>,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Export submissions for a form as CSV.
    Export {
        /// Form ID.
        form_id: i64,
        /// Write CSV to a file instead of stdout.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}

pub async fn run(client: &Bibby, cmd: FormsCommand, json: bool) -> Result<()> {
    match cmd {
        FormsCommand::List { q, page } => {
            let page_res = client
                .forms()
                .list(&ListFormsParams {
                    q,
                    page,
                    page_size: None,
                })
                .await?;
            if json {
                print_json(&page_res)?;
            } else if page_res.is_empty() {
                println!("No forms found.");
            } else {
                let rows: Vec<Vec<String>> = page_res
                    .data
                    .iter()
                    .map(|f| {
                        vec![
                            f.id.to_string(),
                            f.name.clone(),
                            f.public_id.clone(),
                            f.submission_count.to_string(),
                            if f.enabled { "enabled" } else { "paused" }.into(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "NAME", "PUBLIC ID", "SUBMISSIONS", "STATE"], &rows);
            }
        }
        FormsCommand::Create {
            name,
            origins,
            redirect,
            block_high_risk,
        } => {
            let mut req = CreateFormRequest::new(name);
            if !origins.is_empty() {
                req = req.allowed_origins(origins);
            }
            if let Some(url) = redirect {
                req = req.redirect_url(url);
            }
            if block_high_risk {
                req = req.block_high_risk_emails(true);
            }
            let form = client.forms().create(&req).await?;
            if json {
                print_json(&form)?;
            } else {
                print_kv(&[
                    ("ID", form.id.to_string()),
                    ("Name", form.name.clone()),
                    ("Submit URL", form.submit_url()),
                ]);
            }
        }
        FormsCommand::Get { id } => {
            let form = client.forms().get(id).await?;
            if json {
                print_json(&form)?;
            } else {
                print_kv(&[
                    ("ID", form.id.to_string()),
                    ("Name", form.name.clone()),
                    ("Submit URL", form.submit_url()),
                    ("Submissions", form.submission_count.to_string()),
                    ("Enabled", form.enabled.to_string()),
                ]);
            }
        }
        FormsCommand::Delete { id } => {
            let form = client.forms().delete(id).await?;
            if json {
                print_json(&form)?;
            } else {
                println!("Deleted form #{} ({})", form.id, form.name);
            }
        }
        FormsCommand::Submissions { form_id, q, page } => {
            let subs = client
                .forms()
                .list_submissions(
                    form_id,
                    &ListSubmissionsParams {
                        q,
                        page,
                        page_size: None,
                    },
                )
                .await?;
            if json {
                print_json(&subs)?;
            } else if subs.is_empty() {
                println!("No submissions found.");
            } else {
                let rows: Vec<Vec<String>> = subs
                    .data
                    .iter()
                    .map(|s| {
                        vec![
                            s.id.to_string(),
                            s.email.clone().unwrap_or_else(|| "-".into()),
                            s.fields.len().to_string(),
                            s.created_at.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "EMAIL", "FIELDS", "CREATED"], &rows);
            }
        }
        FormsCommand::Export { form_id, out } => {
            let csv = client.forms().export_submissions_csv(form_id).await?;
            if let Some(path) = out {
                write_bytes(&path, csv.as_bytes())?;
                println!("Exported CSV to {}", path.display());
            } else {
                print!("{csv}");
            }
        }
    }
    Ok(())
}
