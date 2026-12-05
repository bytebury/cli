mod commands;
mod config;
mod output;

use std::io;
use std::process::ExitCode;

use anyhow::Result;
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{Shell, generate};

use crate::commands::auth::AuthCommand;
use crate::commands::cron::CronCommand;
use crate::commands::forms::FormsCommand;
use crate::commands::geo::GeoCommand;
use crate::commands::images::ImagesCommand;
use crate::commands::mailer::MailerCommand;
use crate::commands::monitors::MonitorsCommand;
use crate::commands::pdf::PdfCommand;
use crate::commands::uploader::UploaderCommand;
use crate::commands::vault::VaultCommand;
use crate::commands::webhooks::WebhooksCommand;

/// The official Bytebury CLI (`bytebury` / `bb`), powered by the `bibby` Rust SDK.
#[derive(Debug, Parser)]
#[command(
    name = "bb",
    version,
    about = "The official Bytebury CLI (alias: bb) — Geo, Images, PDF, Mailer, Uploader, Cron, Forms, Webhooks, Monitors & Vault"
)]
struct Cli {
    /// Output raw JSON (ideal for scripting and `jq`).
    #[arg(short, long, global = true)]
    json: bool,

    /// Override the Bytebury API token (`BYTEBURY_API_TOKEN`).
    #[arg(long, global = true, hide_env_values = true)]
    token: Option<String>,

    /// Override the Bytebury API base URL (`BYTEBURY_API_URL`).
    #[arg(long, global = true)]
    api_url: Option<String>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Manage CLI authentication (`~/.config/bytebury/config.toml`).
    Auth {
        #[command(subcommand)]
        cmd: AuthCommand,
    },
    /// Bytebury Geo — IP geolocation, SVG maps, random IPs, corrections.
    Geo {
        #[command(subcommand)]
        cmd: GeoCommand,
    },
    /// Bytebury Images — resize, transform, background removal, vectorize, analyze, icons, QR codes.
    #[command(visible_alias = "img")]
    Images {
        #[command(subcommand)]
        cmd: ImagesCommand,
    },
    /// Bytebury PDF — HTML/CSS and URL to PDF rendering.
    Pdf {
        #[command(subcommand)]
        cmd: PdfCommand,
    },
    /// Bytebury Mailer — transactional email sending & address validation.
    #[command(visible_alias = "mail")]
    Mailer {
        #[command(subcommand)]
        cmd: MailerCommand,
    },
    /// Bytebury Uploader — file storage, signed URLs, share links, upload links.
    #[command(visible_aliases = ["files", "up"])]
    Uploader {
        #[command(subcommand)]
        cmd: UploaderCommand,
    },
    /// Bytebury Cron — scheduled UTC HTTP jobs, manual runs, schedule previews.
    Cron {
        #[command(subcommand)]
        cmd: CronCommand,
    },
    /// Bytebury Forms — form backends, submissions, CSV export.
    Forms {
        #[command(subcommand)]
        cmd: FormsCommand,
    },
    /// Bytebury Webhooks — endpoints, events, deliveries, replay, signature verification.
    #[command(visible_alias = "wh")]
    Webhooks {
        #[command(subcommand)]
        cmd: WebhooksCommand,
    },
    /// Bytebury Monitors — uptime monitors, checks, status summaries, incidents, heartbeats.
    #[command(visible_alias = "mon")]
    Monitors {
        #[command(subcommand)]
        cmd: MonitorsCommand,
    },
    /// Bytebury Vault — encrypted secrets, `.env` import/export, versions, one-time shares.
    Vault {
        #[command(subcommand)]
        cmd: VaultCommand,
    },
    /// Generate shell completions for bash, zsh, fish, powershell, or elvish.
    Completions {
        /// Target shell.
        shell: Shell,
    },
}

pub async fn run() -> ExitCode {
    match dispatch().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::FAILURE
        }
    }
}

async fn dispatch() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Command::Auth { cmd } => commands::auth::run(cmd, cli.token.as_deref(), cli.json).await,
        Command::Completions { shell } => {
            let mut cmd = Cli::command();
            let name = cmd.get_name().to_string();
            generate(shell, &mut cmd, name, &mut io::stdout());
            Ok(())
        }
        Command::Webhooks {
            cmd:
                WebhooksCommand::Verify {
                    secret,
                    signature,
                    body,
                    body_file,
                },
        } => commands::webhooks::run_offline_verify(&secret, &signature, body, body_file, cli.json),
        other => {
            let client = config::build_client(cli.token.as_deref(), cli.api_url.as_deref())?;
            match other {
                Command::Geo { cmd } => commands::geo::run(&client, cmd, cli.json).await,
                Command::Images { cmd } => commands::images::run(&client, cmd, cli.json).await,
                Command::Pdf { cmd } => commands::pdf::run(&client, cmd, cli.json).await,
                Command::Mailer { cmd } => commands::mailer::run(&client, cmd, cli.json).await,
                Command::Uploader { cmd } => commands::uploader::run(&client, cmd, cli.json).await,
                Command::Cron { cmd } => commands::cron::run(&client, cmd, cli.json).await,
                Command::Forms { cmd } => commands::forms::run(&client, cmd, cli.json).await,
                Command::Webhooks { cmd } => commands::webhooks::run(&client, cmd, cli.json).await,
                Command::Monitors { cmd } => commands::monitors::run(&client, cmd, cli.json).await,
                Command::Vault { cmd } => commands::vault::run(&client, cmd, cli.json).await,
                Command::Auth { .. } | Command::Completions { .. } => unreachable!(),
            }
        }
    }
}
