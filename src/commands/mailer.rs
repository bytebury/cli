use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use bibby::Bibby;
use bibby::mailer::{Attachment, SendEmailRequest};
use clap::{Args, Subcommand};

use crate::output::{print_json, print_kv};

#[derive(Debug, Args)]
pub struct SendEmailArgs {
    /// Recipient address(es) (`--to a@b.com --to c@d.com`).
    #[arg(long, required = true)]
    pub to: Vec<String>,
    /// CC address(es).
    #[arg(long)]
    pub cc: Vec<String>,
    /// BCC address(es).
    #[arg(long)]
    pub bcc: Vec<String>,
    /// Subject line.
    #[arg(long)]
    pub subject: String,
    /// Plain-text email body.
    #[arg(long)]
    pub text: Option<String>,
    /// Inline HTML email body.
    #[arg(long)]
    pub html: Option<String>,
    /// Read HTML body from a file.
    #[arg(long)]
    pub html_file: Option<PathBuf>,
    /// Optional `Reply-To` address.
    #[arg(long)]
    pub reply_to: Option<String>,
    /// Attach local file(s).
    #[arg(long)]
    pub attach: Vec<PathBuf>,
    /// Attach existing Bytebury Uploader file ID(s).
    #[arg(long)]
    pub attach_uploader_id: Vec<i64>,
    /// Optional `Idempotency-Key` header for safe retries.
    #[arg(long)]
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum MailerCommand {
    /// Send a transactional email.
    Send(Box<SendEmailArgs>),
    /// Validate an email address (syntax, MX records, disposable, role, risk).
    Validate {
        /// Email address to validate.
        email: String,
    },
}

pub async fn run(client: &Bibby, cmd: MailerCommand, json: bool) -> Result<()> {
    match cmd {
        MailerCommand::Send(args) => {
            let SendEmailArgs {
                to,
                cc,
                bcc,
                subject,
                text,
                html,
                html_file,
                reply_to,
                attach,
                attach_uploader_id,
                idempotency_key,
            } = *args;
            let html = match (html, html_file) {
                (Some(h), _) => Some(h),
                (None, Some(path)) => Some(
                    fs::read_to_string(&path)
                        .with_context(|| format!("failed to read {}", path.display()))?,
                ),
                (None, None) => None,
            };

            if text.is_none() && html.is_none() {
                bail!("provide `--text`, `--html`, or `--html-file`");
            }

            let mut attachments = Vec::new();
            for path in attach {
                let bytes = fs::read(&path)
                    .with_context(|| format!("failed to read attachment {}", path.display()))?;
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("attachment")
                    .to_string();
                attachments.push(Attachment::from_bytes(
                    name,
                    "application/octet-stream",
                    bytes,
                ));
            }
            for id in attach_uploader_id {
                attachments.push(Attachment::from_uploader(id));
            }

            let req = SendEmailRequest {
                to,
                cc: (!cc.is_empty()).then_some(cc),
                bcc: (!bcc.is_empty()).then_some(bcc),
                subject,
                text,
                html,
                reply_to,
                attachments: (!attachments.is_empty()).then_some(attachments),
            };

            let sent = match idempotency_key.as_deref() {
                Some(key) => client.mailer().send_idempotent(&req, key).await?,
                None => client.mailer().send(&req).await?,
            };

            if json {
                print_json(&sent)?;
            } else {
                print_kv(&[
                    ("Subject", sent.subject),
                    ("To", sent.to.join(", ")),
                    ("Sent at", sent.sent_at),
                ]);
            }
        }
        MailerCommand::Validate { email } => {
            let res = client.mailer().validate(&email).await?;
            if json {
                print_json(&res)?;
            } else {
                print_kv(&[
                    ("Email", res.email),
                    ("Valid", res.valid.to_string()),
                    ("Syntax", res.syntax.to_string()),
                    (
                        "Mail server",
                        res.has_mail_server
                            .map(|b| b.to_string())
                            .unwrap_or_else(|| "unknown".into()),
                    ),
                    ("Disposable", res.disposable.to_string()),
                    ("Role", res.role.to_string()),
                    ("Free provider", res.free_provider.to_string()),
                    ("Risk", format!("{:?}", res.risk.level)),
                ]);
            }
        }
    }
    Ok(())
}
