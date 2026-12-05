use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use bibby::Bibby;
use bibby::uploader::{
    CreateShareLinkRequest, CreateUploadLinkRequest, FileKind, ListFilesParams, UpdateFileRequest,
    UploadOptions,
};
use clap::{Subcommand, ValueEnum};

use crate::output::{format_bytes, print_json, print_kv, print_table};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum KindArg {
    Image,
    Video,
    Audio,
    Pdf,
    Text,
}

impl From<KindArg> for FileKind {
    fn from(v: KindArg) -> Self {
        match v {
            KindArg::Image => FileKind::Image,
            KindArg::Video => FileKind::Video,
            KindArg::Audio => FileKind::Audio,
            KindArg::Pdf => FileKind::Pdf,
            KindArg::Text => FileKind::Text,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum UploaderCommand {
    /// Upload a local file to Bytebury Uploader.
    Upload {
        /// Path to the file to upload.
        path: PathBuf,
        /// Override the stored filename.
        #[arg(long)]
        name: Option<String>,
        /// Override the MIME content type.
        #[arg(long)]
        content_type: Option<String>,
        /// Make the uploaded file public.
        #[arg(long, conflicts_with = "private")]
        public: bool,
        /// Make the uploaded file private.
        #[arg(long, conflicts_with = "public")]
        private: bool,
        /// Optional expiration in minutes (`1..=525600`).
        #[arg(long)]
        expires_in: Option<i64>,
    },
    /// List files in your account.
    List {
        /// Substring filter on filename.
        #[arg(long)]
        q: Option<String>,
        /// Filter by file kind.
        #[arg(long, value_enum)]
        kind: Option<KindArg>,
        /// Show only public files.
        #[arg(long, conflicts_with = "private")]
        public: bool,
        /// Show only private files.
        #[arg(long, conflicts_with = "public")]
        private: bool,
        /// Page number.
        #[arg(long)]
        page: Option<i64>,
        /// Page size (`1..=100`).
        #[arg(long)]
        page_size: Option<i64>,
    },
    /// Get file metadata and a fresh signed download URL.
    Get {
        /// File ID.
        id: i64,
        /// Signed URL expiry in minutes (`1..=10080`, default `60`).
        #[arg(long)]
        link_expires: Option<i64>,
    },
    /// Rename a file or change its public/private visibility.
    Update {
        /// File ID.
        id: i64,
        /// New filename.
        #[arg(long)]
        name: Option<String>,
        /// Make public.
        #[arg(long, conflicts_with = "private")]
        public: bool,
        /// Make private (revokes existing public URL).
        #[arg(long, conflicts_with = "public")]
        private: bool,
    },
    /// Permanently delete a file.
    Delete {
        /// File ID.
        id: i64,
    },
    /// Create a share link for a file.
    Share {
        /// File ID.
        id: i64,
        /// Optional share link expiry in minutes (`1..=525600`).
        #[arg(long)]
        expires_in: Option<i64>,
    },
    /// Revoke all share links for a file.
    Unshare {
        /// File ID.
        id: i64,
    },
    /// Create a one-time unauthenticated upload link.
    UploadLink {
        /// Optional filename.
        #[arg(long)]
        name: Option<String>,
        /// Make the uploaded file public.
        #[arg(long)]
        public: bool,
        /// Uploaded file TTL in minutes.
        #[arg(long)]
        expires_in: Option<i64>,
        /// Upload link TTL in minutes (`1..=1440`, default `15`).
        #[arg(long)]
        link_expires: Option<i64>,
    },
    /// Show total storage bytes and file count.
    Storage,
}

pub async fn run(client: &Bibby, cmd: UploaderCommand, json: bool) -> Result<()> {
    match cmd {
        UploaderCommand::Upload {
            path,
            name,
            content_type,
            public,
            private,
            expires_in,
        } => {
            let bytes =
                fs::read(&path).with_context(|| format!("failed to read {}", path.display()))?;
            let filename = name.unwrap_or_else(|| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("upload.bin")
                    .to_string()
            });
            let mut opts = UploadOptions::new(filename);
            if let Some(ct) = content_type {
                opts = opts.content_type(ct);
            }
            if public {
                opts = opts.public(true);
            } else if private {
                opts = opts.public(false);
            }
            if let Some(mins) = expires_in {
                opts = opts.expires_in_minutes(mins);
            }

            let uploaded = client.uploader().upload(bytes, &opts).await?;
            if json {
                print_json(&uploaded)?;
            } else {
                let mut rows = vec![
                    ("ID", uploaded.file.id.to_string()),
                    ("Name", uploaded.file.name),
                    ("Size", format_bytes(uploaded.file.size_bytes)),
                    ("Signed URL", uploaded.url),
                ];
                if let Some(pub_url) = uploaded.file.public_url {
                    rows.push(("Public URL", pub_url));
                }
                print_kv(&rows);
            }
        }
        UploaderCommand::List {
            q,
            kind,
            public,
            private,
            page,
            page_size,
        } => {
            let params = ListFilesParams {
                q,
                kind: kind.map(Into::into),
                public: if public {
                    Some(true)
                } else if private {
                    Some(false)
                } else {
                    None
                },
                page,
                page_size,
            };
            let list = client.uploader().list(&params).await?;
            if json {
                print_json(&list)?;
            } else if list.is_empty() {
                println!("No files found.");
            } else {
                let rows: Vec<Vec<String>> = list
                    .data
                    .iter()
                    .map(|f| {
                        vec![
                            f.id.to_string(),
                            f.name.clone(),
                            format_bytes(f.size_bytes),
                            if f.public_url.is_some() {
                                "public".into()
                            } else {
                                "private".into()
                            },
                            f.created_at.clone(),
                        ]
                    })
                    .collect();
                print_table(&["ID", "NAME", "SIZE", "VISIBILITY", "CREATED"], &rows);
            }
        }
        UploaderCommand::Get { id, link_expires } => {
            let linked = client.uploader().get(id, link_expires).await?;
            if json {
                print_json(&linked)?;
            } else {
                let mut rows = vec![
                    ("ID", linked.file.id.to_string()),
                    ("Name", linked.file.name),
                    ("Type", linked.file.content_type),
                    ("Size", format_bytes(linked.file.size_bytes)),
                    ("Signed URL", linked.url),
                    ("Expires", linked.url_expires_at),
                ];
                if let Some(pub_url) = linked.file.public_url {
                    rows.push(("Public URL", pub_url));
                }
                print_kv(&rows);
            }
        }
        UploaderCommand::Update {
            id,
            name,
            public,
            private,
        } => {
            let req = UpdateFileRequest {
                name,
                public: if public {
                    Some(true)
                } else if private {
                    Some(false)
                } else {
                    None
                },
            };
            let file = client.uploader().update(id, &req).await?;
            if json {
                print_json(&file)?;
            } else {
                println!("Updated file #{} ({})", file.id, file.name);
            }
        }
        UploaderCommand::Delete { id } => {
            let deleted = client.uploader().delete(id).await?;
            if json {
                print_json(&deleted)?;
            } else {
                println!("Deleted file #{} ({})", deleted.id, deleted.name);
            }
        }
        UploaderCommand::Share { id, expires_in } => {
            let link = client
                .uploader()
                .create_share_link(
                    id,
                    &CreateShareLinkRequest {
                        expires_in_minutes: expires_in,
                    },
                )
                .await?;
            if json {
                print_json(&link)?;
            } else {
                println!("{}", link.url);
            }
        }
        UploaderCommand::Unshare { id } => {
            let res = client.uploader().revoke_share_links(id).await?;
            if json {
                print_json(&res)?;
            } else {
                println!(
                    "Revoked {} share link(s) for file #{}",
                    res.stopped, res.file_id
                );
            }
        }
        UploaderCommand::UploadLink {
            name,
            public,
            expires_in,
            link_expires,
        } => {
            let link = client
                .uploader()
                .create_upload_link(&CreateUploadLinkRequest {
                    name,
                    public: public.then_some(true),
                    content_type: None,
                    expires_in_minutes: expires_in,
                    redirect_url: None,
                    link_expires_in_minutes: link_expires,
                })
                .await?;
            if json {
                print_json(&link)?;
            } else {
                print_kv(&[
                    ("Upload URL", link.upload_url),
                    ("Methods", link.methods.join(", ")),
                    ("Expires", link.expires_at),
                ]);
            }
        }
        UploaderCommand::Storage => {
            let usage = client.uploader().storage().await?;
            if json {
                print_json(&usage)?;
            } else {
                print_kv(&[
                    ("Files", usage.files.to_string()),
                    ("Storage", format_bytes(usage.bytes)),
                ]);
            }
        }
    }
    Ok(())
}
