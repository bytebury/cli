use anyhow::Result;
use bibby::cron::{CreateJobRequest, HttpMethod, ListJobsParams, UpdateJobRequest};
use bibby::{Bibby, PageParams};
use clap::{Subcommand, ValueEnum};

use crate::output::{parse_headers, print_json, print_kv, print_table};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum MethodArg {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl From<MethodArg> for HttpMethod {
    fn from(v: MethodArg) -> Self {
        match v {
            MethodArg::Get => HttpMethod::Get,
            MethodArg::Post => HttpMethod::Post,
            MethodArg::Put => HttpMethod::Put,
            MethodArg::Patch => HttpMethod::Patch,
            MethodArg::Delete => HttpMethod::Delete,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum CronCommand {
    /// List scheduled cron jobs.
    List {
        /// Filter by name substring.
        #[arg(long)]
        q: Option<String>,
        /// Show only enabled jobs.
        #[arg(long, conflicts_with = "paused")]
        enabled: bool,
        /// Show only paused jobs.
        #[arg(long, conflicts_with = "enabled")]
        paused: bool,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Create a new scheduled cron job.
    Create {
        /// Job name.
        #[arg(long)]
        name: String,
        /// 5-field UTC cron expression or nickname (`@hourly`, `@daily`, ...).
        #[arg(long)]
        schedule: String,
        /// Target public URL.
        #[arg(long)]
        url: String,
        /// HTTP method.
        #[arg(long, value_enum)]
        method: Option<MethodArg>,
        /// Custom header (`KEY=VALUE`), repeatable.
        #[arg(long = "header")]
        headers: Vec<String>,
        /// Optional request body.
        #[arg(long)]
        body: Option<String>,
        /// Start the job paused.
        #[arg(long)]
        paused: bool,
    },
    /// Get a cron job by ID.
    Get {
        /// Job ID.
        id: i64,
    },
    /// Update, pause, or resume a cron job.
    Update {
        /// Job ID.
        id: i64,
        /// Updated name.
        #[arg(long)]
        name: Option<String>,
        /// Updated schedule.
        #[arg(long)]
        schedule: Option<String>,
        /// Updated target URL.
        #[arg(long)]
        url: Option<String>,
        /// Enable the job.
        #[arg(long, conflicts_with = "pause")]
        enable: bool,
        /// Pause the job.
        #[arg(long, conflicts_with = "enable")]
        pause: bool,
    },
    /// Delete a cron job and its run history.
    Delete {
        /// Job ID.
        id: i64,
    },
    /// Trigger a job immediately and print its run result.
    Run {
        /// Job ID.
        id: i64,
    },
    /// List recent runs for a cron job.
    Runs {
        /// Job ID.
        id: i64,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Validate a cron schedule and preview upcoming UTC run times.
    Preview {
        /// 5-field UTC cron expression or nickname.
        schedule: String,
        /// Number of upcoming runs (`1..=20`, default `5`).
        #[arg(long)]
        count: Option<u32>,
    },
}

pub async fn run(client: &Bibby, cmd: CronCommand, json: bool) -> Result<()> {
    match cmd {
        CronCommand::List {
            q,
            enabled,
            paused,
            page,
        } => {
            let page_res = client
                .cron()
                .list_jobs(&ListJobsParams {
                    q,
                    enabled: if enabled {
                        Some(true)
                    } else if paused {
                        Some(false)
                    } else {
                        None
                    },
                    page,
                    page_size: None,
                })
                .await?;
            if json {
                print_json(&page_res)?;
            } else if page_res.is_empty() {
                println!("No cron jobs found.");
            } else {
                let rows: Vec<Vec<String>> = page_res
                    .data
                    .iter()
                    .map(|j| {
                        vec![
                            j.id.to_string(),
                            j.name.clone(),
                            j.schedule.clone(),
                            if j.enabled { "enabled" } else { "paused" }.into(),
                            j.next_run_at.clone().unwrap_or_else(|| "-".into()),
                        ]
                    })
                    .collect();
                print_table(&["ID", "NAME", "SCHEDULE", "STATE", "NEXT RUN"], &rows);
            }
        }
        CronCommand::Create {
            name,
            schedule,
            url,
            method,
            headers,
            body,
            paused,
        } => {
            let mut req = CreateJobRequest::new(name, schedule, url);
            if let Some(m) = method {
                req = req.method(m.into());
            }
            if !headers.is_empty() {
                req = req.headers(parse_headers(&headers)?);
            }
            if let Some(b) = body {
                req = req.body(b);
            }
            if paused {
                req = req.enabled(false);
            }
            let job = client.cron().create_job(&req).await?;
            if json {
                print_json(&job)?;
            } else {
                println!(
                    "Created cron job #{} ({}) — {}",
                    job.id, job.name, job.schedule
                );
            }
        }
        CronCommand::Get { id } => {
            let job = client.cron().get_job(id).await?;
            if json {
                print_json(&job)?;
            } else {
                print_kv(&[
                    ("ID", job.id.to_string()),
                    ("Name", job.name),
                    ("Schedule", job.schedule),
                    ("Target", format!("{:?} {}", job.method, job.url)),
                    ("Enabled", job.enabled.to_string()),
                    (
                        "Next run",
                        job.next_run_at.unwrap_or_else(|| "paused".into()),
                    ),
                ]);
            }
        }
        CronCommand::Update {
            id,
            name,
            schedule,
            url,
            enable,
            pause,
        } => {
            let req = UpdateJobRequest {
                name,
                schedule,
                url,
                enabled: if enable {
                    Some(true)
                } else if pause {
                    Some(false)
                } else {
                    None
                },
                ..Default::default()
            };
            let job = client.cron().update_job(id, &req).await?;
            if json {
                print_json(&job)?;
            } else {
                println!("Updated cron job #{} ({})", job.id, job.name);
            }
        }
        CronCommand::Delete { id } => {
            let job = client.cron().delete_job(id).await?;
            if json {
                print_json(&job)?;
            } else {
                println!("Deleted cron job #{} ({})", job.id, job.name);
            }
        }
        CronCommand::Run { id } => {
            let run = client.cron().run_now(id).await?;
            if json {
                print_json(&run)?;
            } else {
                print_kv(&[
                    ("Run ID", run.id.to_string()),
                    ("Succeeded", run.succeeded.to_string()),
                    (
                        "Status",
                        run.status_code
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "-".into()),
                    ),
                    ("Duration", format!("{} ms", run.duration_ms)),
                    ("Error", run.error.unwrap_or_else(|| "none".into())),
                ]);
            }
        }
        CronCommand::Runs { id, page } => {
            let params = PageParams {
                page,
                page_size: None,
            };
            let runs = client.cron().list_runs(id, &params).await?;
            if json {
                print_json(&runs)?;
            } else if runs.is_empty() {
                println!("No runs recorded yet.");
            } else {
                let rows: Vec<Vec<String>> = runs
                    .data
                    .iter()
                    .map(|r| {
                        vec![
                            r.id.to_string(),
                            if r.succeeded { "ok" } else { "fail" }.into(),
                            r.status_code
                                .map(|c| c.to_string())
                                .unwrap_or_else(|| "-".into()),
                            format!("{} ms", r.duration_ms),
                            r.started_at.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "RESULT", "STATUS", "DURATION", "STARTED"], &rows);
            }
        }
        CronCommand::Preview { schedule, count } => {
            let preview = client.cron().preview_schedule(&schedule, count).await?;
            if json {
                print_json(&preview)?;
            } else {
                println!("Schedule:    {}", preview.schedule);
                println!("Description: {}", preview.description);
                println!("Next runs:");
                for ts in preview.next_runs {
                    println!("  - {ts}");
                }
            }
        }
    }
    Ok(())
}
