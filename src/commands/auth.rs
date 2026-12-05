use std::io::{self, Write};

use anyhow::{Result, bail};
use clap::Subcommand;

use crate::config::{config_path, load_config, mask_token, resolve_token, save_config};
use crate::output::print_json;

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Save a Bytebury API token to `~/.config/bytebury/config.toml`.
    Login {
        /// API token (`bb_live_...`). Prompts interactively if omitted.
        #[arg(long)]
        token: Option<String>,
        /// Optional custom API base URL to save alongside the token.
        #[arg(long)]
        api_url: Option<String>,
    },
    /// Remove the saved API token from `~/.config/bytebury/config.toml`.
    Logout,
    /// Show current authentication status and token source.
    Status,
}

pub async fn run(cmd: AuthCommand, flag_token: Option<&str>, json: bool) -> Result<()> {
    match cmd {
        AuthCommand::Login { token, api_url } => {
            let token = match token {
                Some(t) => t.trim().to_string(),
                None => {
                    eprint!("Enter your Bytebury API token (https://bytebury.com/api-keys): ");
                    io::stderr().flush()?;
                    let mut input = String::new();
                    io::stdin().read_line(&mut input)?;
                    input.trim().to_string()
                }
            };

            if token.is_empty() {
                bail!("API token cannot be empty.");
            }

            let mut cfg = load_config().unwrap_or_default();
            cfg.api_token = Some(token.clone());
            if let Some(url) = api_url {
                cfg.api_url = Some(url);
            }
            let path = save_config(&cfg)?;

            if json {
                print_json(&serde_json::json!({
                    "authenticated": true,
                    "token": mask_token(&token),
                    "config_path": path.display().to_string(),
                }))?;
            } else {
                println!(
                    "Saved Bytebury API token ({}) to {}",
                    mask_token(&token),
                    path.display()
                );
            }
        }
        AuthCommand::Logout => {
            let mut cfg = load_config().unwrap_or_default();
            cfg.api_token = None;
            let path = save_config(&cfg)?;

            if json {
                print_json(&serde_json::json!({
                    "authenticated": false,
                    "config_path": path.display().to_string(),
                }))?;
            } else {
                println!("Removed saved API token from {}", path.display());
            }
        }
        AuthCommand::Status => {
            let resolved = resolve_token(flag_token)?;
            let path = config_path()?;
            match resolved {
                Some((token, source)) => {
                    if json {
                        print_json(&serde_json::json!({
                            "authenticated": true,
                            "token": mask_token(&token),
                            "source": source.to_string(),
                            "config_path": path.display().to_string(),
                        }))?;
                    } else {
                        println!("Authenticated: yes");
                        println!("Token:         {}", mask_token(&token));
                        println!("Source:        {source}");
                        println!("Config path:   {}", path.display());
                    }
                }
                None => {
                    if json {
                        print_json(&serde_json::json!({
                            "authenticated": false,
                            "config_path": path.display().to_string(),
                        }))?;
                    } else {
                        println!("Authenticated: no");
                        println!("Run `bb auth login` or set `BYTEBURY_API_TOKEN`.");
                    }
                }
            }
        }
    }
    Ok(())
}
