use std::path::PathBuf;

use anyhow::{Result, bail};
use bibby::Bibby;
use bibby::images::{
    AnalyzeRequest, CompareRequest, ErrorCorrection, Fit, FlipDirection, GenerateQrCodeRequest,
    IconsRequest, ImageFormat, Operation, PrepareRequest, RemoveBackgroundRequest,
    TransformRequest, VectorCurves, VectorStyle, VectorizeRequest,
};
use clap::{Subcommand, ValueEnum};

use crate::output::{format_bytes, load_image_source, print_json, print_kv, write_bytes};

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FormatArg {
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
    Tiff,
    Svg,
}

impl From<FormatArg> for ImageFormat {
    fn from(v: FormatArg) -> Self {
        match v {
            FormatArg::Png => ImageFormat::Png,
            FormatArg::Jpeg => ImageFormat::Jpeg,
            FormatArg::Webp => ImageFormat::Webp,
            FormatArg::Gif => ImageFormat::Gif,
            FormatArg::Bmp => ImageFormat::Bmp,
            FormatArg::Tiff => ImageFormat::Tiff,
            FormatArg::Svg => ImageFormat::Svg,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FitArg {
    Contain,
    Cover,
    Fill,
}

impl From<FitArg> for Fit {
    fn from(v: FitArg) -> Self {
        match v {
            FitArg::Contain => Fit::Contain,
            FitArg::Cover => Fit::Cover,
            FitArg::Fill => Fit::Fill,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum FlipArg {
    Horizontal,
    Vertical,
}

impl From<FlipArg> for FlipDirection {
    fn from(v: FlipArg) -> Self {
        match v {
            FlipArg::Horizontal => FlipDirection::Horizontal,
            FlipArg::Vertical => FlipDirection::Vertical,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum StyleArg {
    Poster,
    Photo,
    LineArt,
}

impl From<StyleArg> for VectorStyle {
    fn from(v: StyleArg) -> Self {
        match v {
            StyleArg::Poster => VectorStyle::Poster,
            StyleArg::Photo => VectorStyle::Photo,
            StyleArg::LineArt => VectorStyle::LineArt,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum CurvesArg {
    Smooth,
    Polygon,
    Pixel,
}

impl From<CurvesArg> for VectorCurves {
    fn from(v: CurvesArg) -> Self {
        match v {
            CurvesArg::Smooth => VectorCurves::Smooth,
            CurvesArg::Polygon => VectorCurves::Polygon,
            CurvesArg::Pixel => VectorCurves::Pixel,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum EcArg {
    Low,
    Medium,
    Quartile,
    High,
}

impl From<EcArg> for ErrorCorrection {
    fn from(v: EcArg) -> Self {
        match v {
            EcArg::Low => ErrorCorrection::Low,
            EcArg::Medium => ErrorCorrection::Medium,
            EcArg::Quartile => ErrorCorrection::Quartile,
            EcArg::High => ErrorCorrection::High,
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum ImagesCommand {
    /// Inspect format, dimensions, and color metadata for an image file or URL.
    Info {
        /// Local file path or `http(s)://` URL.
        input: String,
    },
    /// Resize, convert, or apply filters to an image.
    Transform {
        /// Local file path or `http(s)://` URL.
        input: String,
        /// Output file path.
        #[arg(short, long)]
        out: PathBuf,
        /// Target width in pixels.
        #[arg(long)]
        width: Option<u32>,
        /// Target height in pixels.
        #[arg(long)]
        height: Option<u32>,
        /// Resize fit mode.
        #[arg(long, value_enum)]
        fit: Option<FitArg>,
        /// Output format.
        #[arg(long, value_enum)]
        format: Option<FormatArg>,
        /// JPEG quality (`1..=100`).
        #[arg(long)]
        quality: Option<u8>,
        /// Convert to grayscale.
        #[arg(long)]
        grayscale: bool,
        /// Invert colors.
        #[arg(long)]
        invert: bool,
        /// Gaussian blur sigma (`0.1..=50.0`).
        #[arg(long)]
        blur: Option<f64>,
        /// Rotate clockwise (`90`, `180`, `270`, `-90`).
        #[arg(long)]
        rotate: Option<i32>,
        /// Flip horizontally or vertically.
        #[arg(long, value_enum)]
        flip: Option<FlipArg>,
        /// Flatten transparency onto a hex background color (`#rrggbb`).
        #[arg(long)]
        bg: Option<String>,
    },
    /// Remove the background from an image (paid plans only).
    RemoveBg {
        /// Local file path or `http(s)://` URL.
        input: String,
        /// Output file path.
        #[arg(short, long)]
        out: PathBuf,
        /// Optional replacement background hex color.
        #[arg(long)]
        bg: Option<String>,
        /// Output format (`png`, `webp`, or `jpeg`).
        #[arg(long, value_enum)]
        format: Option<FormatArg>,
    },
    /// Trace a raster image into an SVG vector.
    Vectorize {
        /// Local file path or `http(s)://` URL.
        input: String,
        /// Output `.svg` path.
        #[arg(short, long)]
        out: PathBuf,
        /// Tracing style.
        #[arg(long, value_enum)]
        style: Option<StyleArg>,
        /// Curve fitting mode.
        #[arg(long, value_enum)]
        curves: Option<CurvesArg>,
        /// Maximum palette colors (`2..=64`).
        #[arg(long)]
        max_colors: Option<u32>,
    },
    /// Extract dominant color palette, BlurHash, and ThumbHash.
    Analyze {
        /// Local file path or `http(s)://` URL.
        input: String,
        /// Number of palette colors (`1..=12`).
        #[arg(long)]
        colors: Option<u32>,
    },
    /// Downscale and compress an image for vision models or low bandwidth.
    Prepare {
        /// Local file path or `http(s)://` URL.
        input: String,
        /// Output file path.
        #[arg(short, long)]
        out: PathBuf,
        /// Maximum side length in pixels (`64..=10000`).
        #[arg(long)]
        max_side: Option<u32>,
        /// Output format.
        #[arg(long, value_enum)]
        format: Option<FormatArg>,
    },
    /// Generate a favicon & web app icon pack into a directory.
    Icons {
        /// Source logo file path or `http(s)://` URL.
        input: String,
        /// Directory where icon files will be written.
        #[arg(long)]
        out_dir: PathBuf,
        /// Optional background hex color.
        #[arg(long)]
        bg: Option<String>,
    },
    /// Compare two images perceptually and pixel-by-pixel.
    Compare {
        /// First image file or URL.
        first: String,
        /// Second image file or URL.
        second: String,
        /// Per-channel difference tolerance (`0..=254`).
        #[arg(long)]
        tolerance: Option<u8>,
        /// Optional path to save the red-highlighted PNG diff image.
        #[arg(long)]
        diff_out: Option<PathBuf>,
    },
    /// Read QR codes from an image.
    QrRead {
        /// Local file path or `http(s)://` URL.
        input: String,
    },
    /// Generate a QR code image from text or a URL.
    QrGen {
        /// Text or URL to encode.
        text: String,
        /// Output image file path.
        #[arg(short, long)]
        out: PathBuf,
        /// Square pixel size (`21..=4096`).
        #[arg(long)]
        size: Option<u32>,
        /// Quiet-zone margin in modules (`0..=20`).
        #[arg(long)]
        margin: Option<u32>,
        /// Error correction level.
        #[arg(long, value_enum)]
        ec: Option<EcArg>,
        /// Foreground hex color.
        #[arg(long)]
        dark: Option<String>,
        /// Background hex color.
        #[arg(long)]
        light: Option<String>,
        /// Output image format.
        #[arg(long, value_enum)]
        format: Option<FormatArg>,
    },
}

pub async fn run(client: &Bibby, cmd: ImagesCommand, json: bool) -> Result<()> {
    match cmd {
        ImagesCommand::Info { input } => {
            let info = client.images().info(load_image_source(&input)?).await?;
            if json {
                print_json(&info)?;
            } else {
                print_kv(&[
                    ("Format", format!("{} ({})", info.format, info.mime_type)),
                    ("Dimensions", format!("{}x{}", info.width, info.height)),
                    ("Color", info.color),
                    ("Alpha", info.has_alpha.to_string()),
                    ("Size", format_bytes(info.size_bytes as i64)),
                ]);
            }
        }
        ImagesCommand::Transform {
            input,
            out,
            width,
            height,
            fit,
            format,
            quality,
            grayscale,
            invert,
            blur,
            rotate,
            flip,
            bg,
        } => {
            let mut ops = Vec::new();
            if width.is_some() || height.is_some() || fit.is_some() {
                ops.push(Operation::Resize {
                    width,
                    height,
                    fit: fit.map(Into::into),
                });
            }
            if let Some(degrees) = rotate {
                ops.push(Operation::Rotate { degrees });
            }
            if let Some(direction) = flip {
                ops.push(Operation::Flip {
                    direction: direction.into(),
                });
            }
            if grayscale {
                ops.push(Operation::Grayscale);
            }
            if invert {
                ops.push(Operation::Invert);
            }
            if let Some(sigma) = blur {
                ops.push(Operation::Blur { sigma });
            }
            if let Some(color) = bg {
                ops.push(Operation::Background { color });
            }

            let mut req = TransformRequest::new(load_image_source(&input)?).operations(ops);
            if let Some(f) = format {
                req = req.format(f.into());
            }
            if let Some(q) = quality {
                req = req.quality(q);
            }

            let res = client.images().transform(&req).await?;
            write_bytes(&out, &res.decode_bytes()?)?;
            if json {
                print_json(&serde_json::json!({
                    "path": out.display().to_string(),
                    "format": res.format,
                    "width": res.width,
                    "height": res.height,
                    "size_bytes": res.size_bytes,
                }))?;
            } else {
                println!(
                    "Wrote {} ({}x{}, {}, {})",
                    out.display(),
                    res.width,
                    res.height,
                    res.format,
                    format_bytes(res.size_bytes as i64)
                );
            }
        }
        ImagesCommand::RemoveBg {
            input,
            out,
            bg,
            format,
        } => {
            let mut req = RemoveBackgroundRequest::new(load_image_source(&input)?);
            if let Some(hex) = bg {
                req = req.background(hex);
            }
            if let Some(f) = format {
                req = req.format(f.into());
            }
            let res = client.images().remove_background(&req).await?;
            write_bytes(&out, &res.decode_bytes()?)?;
            if json {
                print_json(&serde_json::json!({
                    "path": out.display().to_string(),
                    "width": res.width,
                    "height": res.height,
                    "size_bytes": res.size_bytes,
                }))?;
            } else {
                println!(
                    "Wrote {} ({}x{}, {})",
                    out.display(),
                    res.width,
                    res.height,
                    format_bytes(res.size_bytes as i64)
                );
            }
        }
        ImagesCommand::Vectorize {
            input,
            out,
            style,
            curves,
            max_colors,
        } => {
            let mut req = VectorizeRequest::new(load_image_source(&input)?);
            if let Some(s) = style {
                req = req.style(s.into());
            }
            if let Some(c) = curves {
                req = req.curves(c.into());
            }
            if let Some(mc) = max_colors {
                req = req.max_colors(mc);
            }
            let res = client.images().vectorize(&req).await?;
            write_bytes(&out, res.svg.as_bytes())?;
            if json {
                print_json(&serde_json::json!({
                    "path": out.display().to_string(),
                    "width": res.width,
                    "height": res.height,
                    "paths": res.paths,
                    "size_bytes": res.size_bytes,
                }))?;
            } else {
                println!(
                    "Wrote {} ({} paths, {})",
                    out.display(),
                    res.paths,
                    format_bytes(res.size_bytes as i64)
                );
            }
        }
        ImagesCommand::Analyze { input, colors } => {
            let mut req = AnalyzeRequest::new(load_image_source(&input)?);
            if let Some(c) = colors {
                req = req.colors(c);
            }
            let res = client.images().analyze(&req).await?;
            if json {
                print_json(&res)?;
            } else {
                let palette = res
                    .palette
                    .iter()
                    .map(|c| format!("{} ({:.0}%)", c.hex, c.share * 100.0))
                    .collect::<Vec<_>>()
                    .join(", ");
                print_kv(&[
                    ("Dimensions", format!("{}x{}", res.width, res.height)),
                    ("Transparent", res.transparent.to_string()),
                    (
                        "Average",
                        res.average_color.unwrap_or_else(|| "none".into()),
                    ),
                    ("Palette", palette),
                    ("BlurHash", res.blurhash),
                    ("ThumbHash", res.thumbhash),
                ]);
            }
        }
        ImagesCommand::Prepare {
            input,
            out,
            max_side,
            format,
        } => {
            let mut req = PrepareRequest::new(load_image_source(&input)?);
            req.max_side = max_side;
            req.format = format.map(Into::into);
            let res = client.images().prepare(&req).await?;
            write_bytes(&out, &res.decode_bytes()?)?;
            if json {
                print_json(&serde_json::json!({
                    "path": out.display().to_string(),
                    "width": res.width,
                    "height": res.height,
                    "size_bytes": res.size_bytes,
                }))?;
            } else {
                println!(
                    "Wrote {} ({}x{}, {})",
                    out.display(),
                    res.width,
                    res.height,
                    format_bytes(res.size_bytes as i64)
                );
            }
        }
        ImagesCommand::Icons { input, out_dir, bg } => {
            let mut req = IconsRequest::new(load_image_source(&input)?);
            if let Some(hex) = bg {
                req = req.background(hex);
            }
            let set = client.images().icons(&req).await?;
            for file in &set.files {
                let dest = out_dir.join(&file.name);
                write_bytes(&dest, &file.decode_bytes()?)?;
            }
            if json {
                print_json(&serde_json::json!({
                    "out_dir": out_dir.display().to_string(),
                    "files": set.files.iter().map(|f| &f.name).collect::<Vec<_>>(),
                    "html": set.html,
                }))?;
            } else {
                println!(
                    "Wrote {} icon files to {}:",
                    set.files.len(),
                    out_dir.display()
                );
                for f in &set.files {
                    println!("  - {} ({})", f.name, format_bytes(f.size_bytes as i64));
                }
                println!("\nHTML tags:\n{}", set.html);
            }
        }
        ImagesCommand::Compare {
            first,
            second,
            tolerance,
            diff_out,
        } => {
            let mut req =
                CompareRequest::new(load_image_source(&first)?, load_image_source(&second)?);
            if let Some(t) = tolerance {
                req = req.tolerance(t);
            }
            let cmp = client.images().compare(&req).await?;
            if let Some(path) = diff_out {
                if let Some(pixels) = &cmp.pixels {
                    write_bytes(&path, &pixels.diff.decode_bytes()?)?;
                    if !json {
                        eprintln!("Saved diff image to {}", path.display());
                    }
                } else {
                    bail!("images have different dimensions, so no pixel diff image was generated");
                }
            }
            if json {
                print_json(&cmp)?;
            } else {
                let mut rows = vec![
                    ("Identical", cmp.identical.to_string()),
                    ("Same picture", cmp.same_picture.to_string()),
                    ("Similarity", format!("{:.2}%", cmp.similarity * 100.0)),
                    (
                        "Dimensions",
                        format!(
                            "{}x{} vs {}x{}",
                            cmp.first.width, cmp.first.height, cmp.second.width, cmp.second.height
                        ),
                    ),
                ];
                if let Some(p) = &cmp.pixels {
                    rows.push((
                        "Changed",
                        format!("{} px ({:.2}%)", p.changed_pixels, p.changed_share * 100.0),
                    ));
                }
                print_kv(&rows);
            }
        }
        ImagesCommand::QrRead { input } => {
            let res = client
                .images()
                .read_qr_codes(load_image_source(&input)?)
                .await?;
            if json {
                print_json(&res)?;
            } else if res.codes.is_empty() {
                println!("No QR codes found.");
            } else {
                for (i, code) in res.codes.iter().enumerate() {
                    println!("{}. {}", i + 1, code.text);
                }
            }
        }
        ImagesCommand::QrGen {
            text,
            out,
            size,
            margin,
            ec,
            dark,
            light,
            format,
        } => {
            let mut req = GenerateQrCodeRequest::new(text);
            if let Some(s) = size {
                req = req.size(s);
            }
            if let Some(m) = margin {
                req = req.margin(m);
            }
            if let Some(level) = ec {
                req = req.error_correction(level.into());
            }
            if let Some(d) = dark {
                req = req.dark(d);
            }
            if let Some(l) = light {
                req = req.light(l);
            }
            if let Some(f) = format {
                req = req.format(f.into());
            }
            let res = client.images().generate_qr_code(&req).await?;
            write_bytes(&out, &res.decode_bytes()?)?;
            if json {
                print_json(&serde_json::json!({
                    "path": out.display().to_string(),
                    "width": res.width,
                    "height": res.height,
                    "size_bytes": res.size_bytes,
                }))?;
            } else {
                println!(
                    "Wrote QR code to {} ({}x{}, {})",
                    out.display(),
                    res.width,
                    res.height,
                    format_bytes(res.size_bytes as i64)
                );
            }
        }
    }
    Ok(())
}
