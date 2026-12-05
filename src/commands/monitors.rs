use anyhow::Result;
use bibby::monitors::{
    CreateHeartbeatRequest, CreateIncidentRequest, CreateMonitorRequest, IncidentSeverity,
    IncidentStatus, ListIncidentsParams, ListMonitorsParams, MonitorMethod, UpdateIncidentRequest,
};
use bibby::{Bibby, PageParams};
use clap::{Subcommand, ValueEnum};

use crate::output::{parse_headers, print_json, print_kv, print_table};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum MonitorMethodArg {
    Get,
    Head,
    Post,
}

impl From<MonitorMethodArg> for MonitorMethod {
    fn from(v: MonitorMethodArg) -> Self {
        match v {
            MonitorMethodArg::Get => MonitorMethod::Get,
            MonitorMethodArg::Head => MonitorMethod::Head,
            MonitorMethodArg::Post => MonitorMethod::Post,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum SeverityArg {
    Minor,
    Major,
    Critical,
    Maintenance,
}

impl From<SeverityArg> for IncidentSeverity {
    fn from(v: SeverityArg) -> Self {
        match v {
            SeverityArg::Minor => IncidentSeverity::Minor,
            SeverityArg::Major => IncidentSeverity::Major,
            SeverityArg::Critical => IncidentSeverity::Critical,
            SeverityArg::Maintenance => IncidentSeverity::Maintenance,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum IncidentStatusArg {
    Investigating,
    Identified,
    Monitoring,
    Resolved,
}

impl From<IncidentStatusArg> for IncidentStatus {
    fn from(v: IncidentStatusArg) -> Self {
        match v {
            IncidentStatusArg::Investigating => IncidentStatus::Investigating,
            IncidentStatusArg::Identified => IncidentStatus::Identified,
            IncidentStatusArg::Monitoring => IncidentStatus::Monitoring,
            IncidentStatusArg::Resolved => IncidentStatus::Resolved,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum MonitorsCommand {
    /// List uptime monitors.
    List {
        /// Substring filter on name or URL.
        #[arg(long)]
        q: Option<String>,
        /// Show only enabled monitors.
        #[arg(long, conflicts_with = "paused")]
        enabled: bool,
        /// Show only paused monitors.
        #[arg(long, conflicts_with = "enabled")]
        paused: bool,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Create a new HTTP uptime monitor.
    Create {
        /// Display name.
        #[arg(long)]
        name: String,
        /// Target URL.
        #[arg(long)]
        url: String,
        /// HTTP method.
        #[arg(long, value_enum)]
        method: Option<MonitorMethodArg>,
        /// Expected status code (`0` = any 2xx).
        #[arg(long)]
        expected_status: Option<i32>,
        /// Check interval in seconds.
        #[arg(long)]
        interval: Option<i32>,
        /// Timeout in seconds (`1..=30`).
        #[arg(long)]
        timeout: Option<i32>,
        /// Custom header (`KEY=VALUE`), repeatable.
        #[arg(long = "header")]
        headers: Vec<String>,
    },
    /// Get a monitor by ID.
    Get {
        /// Monitor ID.
        id: i64,
    },
    /// Delete a monitor.
    Delete {
        /// Monitor ID.
        id: i64,
    },
    /// Run an immediate on-demand check for a monitor.
    Check {
        /// Monitor ID.
        id: i64,
    },
    /// List recent checks for a monitor.
    Checks {
        /// Monitor ID.
        id: i64,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Show overall uptime status summary across all monitors.
    Status {
        /// Lookback window in days (`1..=90`, default `30`).
        #[arg(long)]
        days: Option<i64>,
    },
    /// List status-page incidents.
    Incidents {
        /// Show only open incidents.
        #[arg(long, conflicts_with = "resolved")]
        open: bool,
        /// Show only resolved incidents.
        #[arg(long, conflicts_with = "open")]
        resolved: bool,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Create a new status-page incident.
    IncidentCreate {
        /// Incident title.
        #[arg(long)]
        title: String,
        /// Optional monitor ID.
        #[arg(long)]
        monitor_id: Option<i64>,
        /// Severity level.
        #[arg(long, value_enum)]
        severity: Option<SeverityArg>,
        /// Initial timeline message.
        #[arg(long)]
        message: Option<String>,
    },
    /// Update or resolve a status-page incident.
    IncidentUpdate {
        /// Incident ID.
        id: i64,
        /// New status.
        #[arg(long, value_enum)]
        status: Option<IncidentStatusArg>,
        /// Timeline update message.
        #[arg(long)]
        message: Option<String>,
    },
    /// List dead-man's-switch heartbeats.
    Heartbeats,
    /// Create a dead-man's-switch heartbeat monitor.
    HeartbeatCreate {
        /// Heartbeat name.
        #[arg(long)]
        name: String,
        /// Expected ping interval in seconds.
        #[arg(long)]
        period: i32,
        /// Optional grace period in seconds.
        #[arg(long)]
        grace: Option<i32>,
    },
    /// Delete a heartbeat monitor.
    HeartbeatDelete {
        /// Heartbeat ID.
        id: i64,
    },
}

pub async fn run(client: &Bibby, cmd: MonitorsCommand, json: bool) -> Result<()> {
    match cmd {
        MonitorsCommand::List {
            q,
            enabled,
            paused,
            page,
        } => {
            let list = client
                .monitors()
                .list(&ListMonitorsParams {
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
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No monitors found.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|m| {
                        vec![
                            m.id.to_string(),
                            m.name.clone(),
                            format!("{:?}", m.status),
                            m.last_response_ms
                                .map(|ms| format!("{ms} ms"))
                                .unwrap_or_else(|| "-".into()),
                            m.url.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "NAME", "STATUS", "LATENCY", "URL"], &rows);
            }
        }
        MonitorsCommand::Create {
            name,
            url,
            method,
            expected_status,
            interval,
            timeout,
            headers,
        } => {
            let mut req = CreateMonitorRequest::new(name, url);
            if let Some(m) = method {
                req = req.method(m.into());
            }
            if let Some(s) = expected_status {
                req = req.expected_status(s);
            }
            if let Some(i) = interval {
                req = req.interval_seconds(i);
            }
            req.timeout_seconds = timeout;
            if !headers.is_empty() {
                req = req.headers(parse_headers(&headers)?);
            }
            let mon = client.monitors().create(&req).await?;
            if json {
                print_json(&mon)?;
            } else {
                println!("Created monitor #{} ({}) — {}", mon.id, mon.name, mon.url);
            }
        }
        MonitorsCommand::Get { id } => {
            let m = client.monitors().get(id).await?;
            if json {
                print_json(&m)?;
            } else {
                print_kv(&[
                    ("ID", m.id.to_string()),
                    ("Name", m.name),
                    ("URL", m.url),
                    ("Status", format!("{:?}", m.status)),
                    ("Interval", format!("{}s", m.interval_seconds)),
                    (
                        "Last latency",
                        m.last_response_ms
                            .map(|ms| format!("{ms} ms"))
                            .unwrap_or_else(|| "-".into()),
                    ),
                ]);
            }
        }
        MonitorsCommand::Delete { id } => {
            let del = client.monitors().delete(id).await?;
            if json {
                print_json(&del)?;
            } else {
                println!("Deleted monitor #{}", del.id);
            }
        }
        MonitorsCommand::Check { id } => {
            let chk = client.monitors().check_now(id).await?;
            if json {
                print_json(&chk)?;
            } else {
                print_kv(&[
                    ("Status", format!("{:?}", chk.status)),
                    (
                        "HTTP",
                        chk.status_code
                            .map(|c| c.to_string())
                            .unwrap_or_else(|| "-".into()),
                    ),
                    ("Duration", format!("{} ms", chk.duration_ms)),
                    ("Error", chk.error.unwrap_or_else(|| "none".into())),
                ]);
            }
        }
        MonitorsCommand::Checks { id, page } => {
            let list = client
                .monitors()
                .list_checks(
                    id,
                    &PageParams {
                        page,
                        page_size: None,
                    },
                )
                .await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No checks recorded yet.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|c| {
                        vec![
                            c.id.to_string(),
                            format!("{:?}", c.status),
                            c.status_code
                                .map(|s| s.to_string())
                                .unwrap_or_else(|| "-".into()),
                            format!("{} ms", c.duration_ms),
                            c.checked_at.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "STATUS", "HTTP", "DURATION", "CHECKED AT"], &rows);
            }
        }
        MonitorsCommand::Status { days } => {
            let summary = client.monitors().status(days).await?;
            if json {
                print_json(&summary)?;
            } else {
                println!(
                    "Overall: {:?} (as of {})\n",
                    summary.overall, summary.checked_at
                );
                if !summary.monitors.is_empty() {
                    let rows: Vec<Vec<String>> = summary
                        .monitors
                        .iter()
                        .map(|m| {
                            vec![
                                m.id.to_string(),
                                m.name.clone(),
                                format!("{:?}", m.status),
                                m.uptime_percent
                                    .map(|u| format!("{u:.2}%"))
                                    .unwrap_or_else(|| "-".into()),
                                m.avg_response_ms
                                    .map(|ms| format!("{ms} ms"))
                                    .unwrap_or_else(|| "-".into()),
                            ]
                        })
                        .collect();
                    print_table(&["ID", "NAME", "STATUS", "UPTIME", "AVG LATENCY"], &rows);
                }
            }
        }
        MonitorsCommand::Incidents {
            open,
            resolved,
            page,
        } => {
            let list = client
                .monitors()
                .list_incidents(&ListIncidentsParams {
                    open: if open {
                        Some(true)
                    } else if resolved {
                        Some(false)
                    } else {
                        None
                    },
                    page,
                    page_size: None,
                })
                .await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No incidents found.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|i| {
                        vec![
                            i.id.to_string(),
                            i.title.clone(),
                            format!("{:?}", i.status),
                            format!("{:?}", i.severity),
                            i.started_at.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "TITLE", "STATUS", "SEVERITY", "STARTED"], &rows);
            }
        }
        MonitorsCommand::IncidentCreate {
            title,
            monitor_id,
            severity,
            message,
        } => {
            let mut req = CreateIncidentRequest::new(title);
            if let Some(m) = monitor_id {
                req = req.monitor_id(m);
            }
            if let Some(s) = severity {
                req = req.severity(s.into());
            }
            if let Some(msg) = message {
                req = req.message(msg);
            }
            let inc = client.monitors().create_incident(&req).await?;
            if json {
                print_json(&inc)?;
            } else {
                println!("Created incident #{} ({})", inc.id, inc.title);
            }
        }
        MonitorsCommand::IncidentUpdate {
            id,
            status,
            message,
        } => {
            let inc = client
                .monitors()
                .update_incident(
                    id,
                    &UpdateIncidentRequest {
                        status: status.map(Into::into),
                        message,
                        ..Default::default()
                    },
                )
                .await?;
            if json {
                print_json(&inc)?;
            } else {
                println!("Updated incident #{} ({:?})", inc.id, inc.status);
            }
        }
        MonitorsCommand::Heartbeats => {
            let list = client.monitors().list_heartbeats().await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No heartbeats found.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .iter()
                    .map(|h| {
                        vec![
                            h.id.to_string(),
                            h.name.clone(),
                            h.status.clone(),
                            format!("{}s", h.period_seconds),
                            h.ping_url(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "NAME", "STATUS", "PERIOD", "PING URL"], &rows);
            }
        }
        MonitorsCommand::HeartbeatCreate {
            name,
            period,
            grace,
        } => {
            let hb = client
                .monitors()
                .create_heartbeat(&CreateHeartbeatRequest {
                    name,
                    period_seconds: period,
                    grace_seconds: grace,
                })
                .await?;
            if json {
                print_json(&hb)?;
            } else {
                print_kv(&[
                    ("ID", hb.id.to_string()),
                    ("Name", hb.name.clone()),
                    ("Ping URL", hb.ping_url()),
                ]);
            }
        }
        MonitorsCommand::HeartbeatDelete { id } => {
            client.monitors().delete_heartbeat(id).await?;
            if json {
                print_json(&serde_json::json!({ "deleted": true, "id": id }))?;
            } else {
                println!("Deleted heartbeat #{id}");
            }
        }
    }
    Ok(())
}
