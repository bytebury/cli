use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use bibby::Bibby;
use bibby::webhooks::{
    CreateEndpointRequest, DeliveryStatus, ListDeliveriesParams, ListEndpointsParams,
    PublishEventRequest, verify_signature,
};
use clap::{Subcommand, ValueEnum};

use crate::output::{parse_headers, parse_json_arg, print_json, print_kv, print_table};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum DeliveryStatusArg {
    Pending,
    Delivered,
    Failed,
}

impl From<DeliveryStatusArg> for DeliveryStatus {
    fn from(v: DeliveryStatusArg) -> Self {
        match v {
            DeliveryStatusArg::Pending => DeliveryStatus::Pending,
            DeliveryStatusArg::Delivered => DeliveryStatus::Delivered,
            DeliveryStatusArg::Failed => DeliveryStatus::Failed,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum WebhooksCommand {
    /// List configured webhook endpoints.
    List {
        /// Substring filter.
        #[arg(long)]
        q: Option<String>,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Create a new webhook endpoint.
    Create {
        /// Endpoint display name.
        #[arg(long)]
        name: String,
        /// Target public URL.
        #[arg(long)]
        url: String,
        /// Subscribed event pattern(s) (e.g. `order.*`), repeatable.
        #[arg(long = "event")]
        events: Vec<String>,
        /// Custom header (`KEY=VALUE`), repeatable.
        #[arg(long = "header")]
        headers: Vec<String>,
    },
    /// Get a webhook endpoint by ID.
    Get {
        /// Endpoint ID.
        id: i64,
    },
    /// Delete a webhook endpoint.
    Delete {
        /// Endpoint ID.
        id: i64,
    },
    /// Rotate an endpoint's signing secret (`whsec_...`).
    RotateSecret {
        /// Endpoint ID.
        id: i64,
    },
    /// Publish an event to all matching endpoints.
    Publish {
        /// Event type (e.g. `order.created`).
        event_type: String,
        /// JSON object payload or `@file.json`.
        #[arg(long)]
        payload: String,
        /// Optional idempotency key.
        #[arg(long)]
        idempotency_key: Option<String>,
    },
    /// List webhook deliveries.
    Deliveries {
        /// Filter by endpoint ID.
        #[arg(long)]
        endpoint_id: Option<i64>,
        /// Filter by exact event type.
        #[arg(long)]
        event_type: Option<String>,
        /// Filter by status.
        #[arg(long, value_enum)]
        status: Option<DeliveryStatusArg>,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
    },
    /// Inspect a single delivery and all its attempts.
    Delivery {
        /// Delivery ID.
        id: i64,
    },
    /// Replay a delivery immediately.
    Replay {
        /// Delivery ID.
        id: i64,
    },
    /// Replay all failed deliveries from the last N hours (default `24`).
    ReplayFailed {
        /// Lookback window in hours.
        #[arg(long, default_value_t = 24)]
        since_hours: i64,
    },
    /// Verify an incoming `X-Bytebury-Signature` header locally (no API call).
    Verify {
        /// Endpoint signing secret (`whsec_...`).
        #[arg(long)]
        secret: String,
        /// Value of the `X-Bytebury-Signature` header (`t=...,v1=...`).
        #[arg(long)]
        signature: String,
        /// Inline raw request body string.
        #[arg(long)]
        body: Option<String>,
        /// Path to a file containing the exact raw request body bytes.
        #[arg(long)]
        body_file: Option<PathBuf>,
    },
}

pub fn run_offline_verify(
    secret: &str,
    signature: &str,
    body: Option<String>,
    body_file: Option<PathBuf>,
    json: bool,
) -> Result<()> {
    let raw = match (body, body_file) {
        (Some(s), _) => s.into_bytes(),
        (None, Some(path)) => {
            fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?
        }
        (None, None) => bail!("provide either `--body` or `--body-file`"),
    };

    verify_signature(secret, signature, &raw)?;
    if json {
        print_json(&serde_json::json!({ "valid": true }))?;
    } else {
        println!("Signature is valid.");
    }
    Ok(())
}

pub async fn run(client: &Bibby, cmd: WebhooksCommand, json: bool) -> Result<()> {
    match cmd {
        WebhooksCommand::Verify {
            secret,
            signature,
            body,
            body_file,
        } => run_offline_verify(&secret, &signature, body, body_file, json)?,
        WebhooksCommand::List { q, page } => {
            let page_res = client
                .webhooks()
                .list_endpoints(&ListEndpointsParams {
                    q,
                    page,
                    page_size: None,
                })
                .await?;
            if json {
                print_json(&page_res)?;
            } else if page_res.is_empty() {
                println!("No webhook endpoints found.");
            } else {
                let rows: Vec<Vec<String>> = page_res
                    .data
                    .iter()
                    .map(|e| {
                        vec![
                            e.id.to_string(),
                            e.name.clone(),
                            e.url.clone(),
                            if e.enabled { "enabled" } else { "paused" }.into(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "NAME", "URL", "STATE"], &rows);
            }
        }
        WebhooksCommand::Create {
            name,
            url,
            events,
            headers,
        } => {
            let mut req = CreateEndpointRequest::new(name, url);
            if !events.is_empty() {
                req = req.event_types(events);
            }
            if !headers.is_empty() {
                req = req.headers(parse_headers(&headers)?);
            }
            let ep = client.webhooks().create_endpoint(&req).await?;
            if json {
                print_json(&ep)?;
            } else {
                print_kv(&[
                    ("ID", ep.id.to_string()),
                    ("Name", ep.name),
                    ("URL", ep.url),
                    ("Secret", ep.secret),
                ]);
            }
        }
        WebhooksCommand::Get { id } => {
            let ep = client.webhooks().get_endpoint(id).await?;
            if json {
                print_json(&ep)?;
            } else {
                print_kv(&[
                    ("ID", ep.id.to_string()),
                    ("Name", ep.name),
                    ("URL", ep.url),
                    (
                        "Events",
                        if ep.event_types.is_empty() {
                            "*".into()
                        } else {
                            ep.event_types.join(", ")
                        },
                    ),
                    ("Enabled", ep.enabled.to_string()),
                ]);
            }
        }
        WebhooksCommand::Delete { id } => {
            let ep = client.webhooks().delete_endpoint(id).await?;
            if json {
                print_json(&ep)?;
            } else {
                println!("Deleted endpoint #{} ({})", ep.id, ep.name);
            }
        }
        WebhooksCommand::RotateSecret { id } => {
            let ep = client.webhooks().rotate_secret(id).await?;
            if json {
                print_json(&ep)?;
            } else {
                println!("New secret for endpoint #{}: {}", ep.id, ep.secret);
            }
        }
        WebhooksCommand::Publish {
            event_type,
            payload,
            idempotency_key,
        } => {
            let req = PublishEventRequest {
                event_type,
                payload: parse_json_arg(&payload)?,
                idempotency_key,
            };
            let res = client.webhooks().publish_event(&req).await?;
            if json {
                print_json(&res)?;
            } else {
                println!(
                    "Published {} ({} delivery/deliveries queued)",
                    res.event_id, res.deliveries_queued
                );
            }
        }
        WebhooksCommand::Deliveries {
            endpoint_id,
            event_type,
            status,
            page,
        } => {
            let list = client
                .webhooks()
                .list_deliveries(&ListDeliveriesParams {
                    endpoint_id,
                    event_type,
                    status: status.map(Into::into),
                    page,
                    page_size: None,
                })
                .await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No deliveries found.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|d| {
                        vec![
                            d.id.to_string(),
                            d.event_type.clone(),
                            format!("{:?}", d.status),
                            d.last_status_code
                                .map(|c| c.to_string())
                                .unwrap_or_else(|| "-".into()),
                            d.attempt_count.to_string(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "EVENT", "STATUS", "HTTP", "ATTEMPTS"], &rows);
            }
        }
        WebhooksCommand::Delivery { id } => {
            let detail = client.webhooks().get_delivery(id).await?;
            if json {
                print_json(&detail)?;
            } else {
                print_kv(&[
                    ("ID", detail.delivery.id.to_string()),
                    ("Event", detail.delivery.event_type),
                    ("URL", detail.delivery.url),
                    ("Status", format!("{:?}", detail.delivery.status)),
                    ("Attempts", detail.attempts.len().to_string()),
                ]);
            }
        }
        WebhooksCommand::Replay { id } => {
            let d = client.webhooks().replay_delivery(id).await?;
            if json {
                print_json(&d)?;
            } else {
                println!("Queued replay for delivery #{} ({:?})", d.id, d.status);
            }
        }
        WebhooksCommand::ReplayFailed { since_hours } => {
            let res = client.webhooks().replay_failed(since_hours).await?;
            if json {
                print_json(&res)?;
            } else {
                println!(
                    "Queued {} failed delivery/deliveries for replay.",
                    res.replayed
                );
            }
        }
    }
    Ok(())
}
