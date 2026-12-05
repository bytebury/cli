use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use bibby::Bibby;
use bibby::pdf::{PageSize, RenderPdfRequest, UploaderSaveOption};
use clap::{Subcommand, ValueEnum};

use crate::output::{format_bytes, parse_json_arg, print_json, write_bytes};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum PageSizeArg {
    A4,
    Letter,
    A3,
    None,
}

impl From<PageSizeArg> for PageSize {
    fn from(v: PageSizeArg) -> Self {
        match v {
            PageSizeArg::A4 => PageSize::A4,
            PageSizeArg::Letter => PageSize::Letter,
            PageSizeArg::A3 => PageSize::A3,
            PageSizeArg::None => PageSize::None,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum PdfCommand {
    /// Render HTML/CSS or a live URL into a PDF file.
    Render {
        /// Inline HTML string (or MiniJinja template).
        #[arg(long)]
        html: Option<String>,
        /// Path to an HTML file.
        #[arg(long)]
        html_file: Option<PathBuf>,
        /// Public web page URL to print (paid plans only).
        #[arg(long)]
        url: Option<String>,
        /// Output `.pdf` file path.
        #[arg(short, long)]
        out: PathBuf,
        /// MiniJinja template context as JSON or `@file.json`.
        #[arg(long)]
        data: Option<String>,
        /// Extra CSS rules.
        #[arg(long)]
        css: Option<String>,
        /// Paper size.
        #[arg(long, value_enum)]
        page_size: Option<PageSizeArg>,
        /// Landscape orientation.
        #[arg(long)]
        landscape: bool,
        /// Page margins in millimeters (`0..=100`).
        #[arg(long)]
        margin_mm: Option<f64>,
        /// PDF metadata title.
        #[arg(long)]
        title: Option<String>,
        /// Generate outline bookmarks from headings.
        #[arg(long)]
        bookmarks: bool,
        /// Emit tagged PDF/UA-1 output.
        #[arg(long)]
        accessible: bool,
        /// Also save the rendered PDF to Bytebury Uploader.
        #[arg(long)]
        save_to_uploader: bool,
    },
}

pub async fn run(client: &Bibby, cmd: PdfCommand, json: bool) -> Result<()> {
    match cmd {
        PdfCommand::Render {
            html,
            html_file,
            url,
            out,
            data,
            css,
            page_size,
            landscape,
            margin_mm,
            title,
            bookmarks,
            accessible,
            save_to_uploader,
        } => {
            let mut req = if let Some(u) = url {
                RenderPdfRequest::from_url(u)
            } else if let Some(path) = html_file {
                let content = fs::read_to_string(&path)
                    .with_context(|| format!("failed to read HTML file {}", path.display()))?;
                RenderPdfRequest::from_html(content)
            } else if let Some(h) = html {
                RenderPdfRequest::from_html(h)
            } else {
                bail!("provide one of `--html`, `--html-file`, or `--url`");
            };

            if let Some(d) = data {
                req = req.data(parse_json_arg(&d)?);
            }
            if let Some(c) = css {
                req = req.css(c);
            }
            if let Some(ps) = page_size {
                req = req.page_size(ps.into());
            }
            if landscape {
                req = req.landscape(true);
            }
            if let Some(m) = margin_mm {
                req = req.margin_mm(m);
            }
            req.title = title;
            if bookmarks {
                req.bookmarks = Some(true);
            }
            if accessible {
                req.accessible = Some(true);
            }
            if let Some(name) = out.file_name().and_then(|n| n.to_str()) {
                req = req.file_name(name);
            }
            if save_to_uploader {
                req = req.save_to_uploader(UploaderSaveOption::save());
            }

            let res = client.pdf().render(&req).await?;
            write_bytes(&out, &res.decode_bytes()?)?;

            if json {
                print_json(&serde_json::json!({
                    "path": out.display().to_string(),
                    "file_name": res.file_name,
                    "size_bytes": res.size_bytes,
                    "warnings": res.warnings,
                    "uploader_file": res.uploader_file,
                    "uploader_error": res.uploader_error,
                }))?;
            } else {
                println!("Wrote {} ({})", out.display(), format_bytes(res.size_bytes));
                if let Some(f) = res.uploader_file {
                    println!(
                        "Saved to Uploader as #{} ({})",
                        f.id,
                        f.public_url.as_deref().unwrap_or("private")
                    );
                }
                for w in res.warnings {
                    eprintln!("Warning: {w}");
                }
            }
        }
    }
    Ok(())
}
