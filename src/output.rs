use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use bibby::images::ImageSource;
use serde::Serialize;
use serde_json::Value;

/// Prints `value` as pretty-printed JSON.
pub fn print_json<T: Serialize + ?Sized>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}

/// Prints a clean aligned key/value summary table.
pub fn print_kv(rows: &[(&str, String)]) {
    let width = rows.iter().map(|(k, _)| k.len()).max().unwrap_or(0);
    for (k, v) in rows {
        println!("{k:<width$}  {v}");
    }
}

/// Prints a simple column-aligned table with a header row.
pub fn print_table(headers: &[&str], rows: &[Vec<String>]) {
    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for row in rows {
        for (i, cell) in row.iter().enumerate() {
            if let Some(w) = widths.get_mut(i) {
                *w = (*w).max(cell.len());
            }
        }
    }

    let header_line: Vec<String> = headers
        .iter()
        .enumerate()
        .map(|(i, h)| format!("{h:<width$}", width = widths[i]))
        .collect();
    println!("{}", header_line.join("  "));

    let sep_line: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
    println!("{}", sep_line.join("  "));

    for row in rows {
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                let w = widths.get(i).copied().unwrap_or(0);
                format!("{cell:<w$}")
            })
            .collect();
        println!("{}", cells.join("  "));
    }
}

/// Formats a byte count into human-readable units (e.g. `1.42 MB`).
pub fn format_bytes(bytes: i64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut val = bytes.max(0) as f64;
    let mut idx = 0;
    while val >= 1024.0 && idx < UNITS.len() - 1 {
        val /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{bytes} B")
    } else {
        format!("{val:.2} {}", UNITS[idx])
    }
}

/// Parses `KEY=VALUE` (or `KEY:VALUE`) pairs into a `BTreeMap`.
pub fn parse_headers(raw: &[String]) -> Result<BTreeMap<String, String>> {
    let mut map = BTreeMap::new();
    for item in raw {
        let pair = item
            .split_once('=')
            .or_else(|| item.split_once(':'))
            .with_context(|| format!("invalid header `{item}`: expected `Name=Value`"))?;
        let key = pair.0.trim();
        let val = pair.1.trim();
        if key.is_empty() {
            bail!("header name cannot be empty in `{item}`");
        }
        map.insert(key.to_string(), val.to_string());
    }
    Ok(map)
}

/// Parses a JSON value from either an inline JSON string or `@path/to/file.json`.
pub fn parse_json_arg(raw: &str) -> Result<Value> {
    if let Some(path) = raw.strip_prefix('@') {
        let text = fs::read_to_string(path)
            .with_context(|| format!("failed to read JSON file `{path}`"))?;
        serde_json::from_str(&text).with_context(|| format!("failed to parse JSON from `{path}`"))
    } else {
        serde_json::from_str(raw).with_context(|| "invalid JSON argument")
    }
}

/// Loads an [`ImageSource`] from either an `http(s)://` URL or a local file path.
pub fn load_image_source(input: &str) -> Result<ImageSource> {
    if input.starts_with("http://") || input.starts_with("https://") {
        Ok(ImageSource::from_url(input))
    } else {
        let bytes =
            fs::read(input).with_context(|| format!("failed to read image file `{input}`"))?;
        Ok(ImageSource::from_bytes(bytes))
    }
}

/// Writes binary output to `path`, creating parent directories if needed.
pub fn write_bytes(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes).with_context(|| format!("failed to write {}", path.display()))
}
