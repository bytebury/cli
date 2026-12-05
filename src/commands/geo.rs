use std::path::PathBuf;

use anyhow::Result;
use bibby::Bibby;
use bibby::geo::{CorrectionRequest, IpLocation, LookupOptions, RandomIpOptions};
use clap::Subcommand;

use crate::output::{print_json, print_kv, write_bytes};

#[derive(Debug, Subcommand)]
pub enum GeoCommand {
    /// Look up geolocation metadata for an IPv4 or IPv6 address.
    Lookup {
        /// IPv4 or IPv6 address (e.g. `8.8.8.8`).
        ip: String,
        /// Include an SVG map in the response (paid plans only; counts as 2 lookups).
        #[arg(long)]
        map: bool,
        /// Save the returned SVG map to a file (implies `--map`).
        #[arg(long)]
        save_map: Option<PathBuf>,
    },
    /// Fetch a random known IP address and its geolocation.
    Random {
        /// ISO 3166-1 alpha-2 country code (e.g. `US`).
        #[arg(long)]
        country: Option<String>,
        /// ISO 3166-2 region code (e.g. `US-CT`).
        #[arg(long)]
        region: Option<String>,
        /// Request an IPv6 address instead of IPv4.
        #[arg(long)]
        v6: bool,
    },
    /// Submit a geolocation correction for an IP's block.
    Correct {
        /// IPv4 or IPv6 address.
        ip: String,
        /// ISO 3166-1 alpha-2 country code (e.g. `US`).
        #[arg(long)]
        country: String,
        /// Optional ISO 3166-2 region code (e.g. `US-CT`).
        #[arg(long)]
        region: Option<String>,
    },
}

pub async fn run(client: &Bibby, cmd: GeoCommand, json: bool) -> Result<()> {
    match cmd {
        GeoCommand::Lookup { ip, map, save_map } => {
            let want_map = map || save_map.is_some();
            let loc = if want_map {
                client
                    .geo()
                    .lookup_with_options(&ip, &LookupOptions::with_map())
                    .await?
            } else {
                client.geo().lookup(&ip).await?
            };

            if let Some(path) = save_map
                && let Some(svg) = &loc.map
            {
                write_bytes(&path, svg.as_bytes())?;
                if !json {
                    eprintln!("Saved SVG map to {}", path.display());
                }
            }

            if json {
                print_json(&loc)?;
            } else {
                print_location(&loc);
            }
        }
        GeoCommand::Random {
            country,
            region,
            v6,
        } => {
            let mut opts = RandomIpOptions::default();
            if let Some(c) = country {
                opts = opts.country(c);
            }
            if let Some(r) = region {
                opts = opts.region(r);
            }
            if v6 {
                opts = opts.version(6);
            }
            let loc = client.geo().random(&opts).await?;
            if json {
                print_json(&loc)?;
            } else {
                print_location(&loc);
            }
        }
        GeoCommand::Correct {
            ip,
            country,
            region,
        } => {
            let mut req = CorrectionRequest::new(country);
            if let Some(r) = region {
                req = req.region_code(r);
            }
            let loc = client.geo().submit_correction(&ip, &req).await?;
            if json {
                print_json(&loc)?;
            } else {
                print_location(&loc);
            }
        }
    }
    Ok(())
}

fn print_location(loc: &IpLocation) {
    let mut rows = vec![
        ("IP", loc.ip.clone()),
        (
            "Country",
            format!("{} ({})", loc.country.name, loc.country.code),
        ),
    ];
    if let Some(region) = &loc.region {
        rows.push(("Region", format!("{} ({})", region.name, region.code)));
    }
    if let Some(city) = &loc.city {
        rows.push(("City", city.clone()));
    }
    if let (Some(lat), Some(lon)) = (loc.latitude, loc.longitude) {
        rows.push(("Coords", format!("{lat:.4}, {lon:.4}")));
    }
    if let Some(tz) = &loc.timezone {
        rows.push(("Timezone", tz.clone()));
    }
    if let Some(net) = &loc.network {
        let org = net.organisation.as_deref().unwrap_or("Unknown");
        rows.push(("Network", format!("AS{} — {org}", net.asn)));
    }
    rows.push(("Risk", format!("{:?}", loc.risk.level)));
    rows.push((
        "Confidence",
        format!(
            "{:?} ({:.0}%)",
            loc.confidence,
            loc.confidence_score * 100.0
        ),
    ));
    print_kv(&rows);
}
