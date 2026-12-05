# Bytebury CLI (`bytebury` / `bb`)

[![Crates.io](https://img.shields.io/crates/v/bytebury-cli.svg)](https://crates.io/crates/bytebury-cli)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

The official command-line interface for [Bytebury](https://bytebury.com), built on top of the [`bibby`](https://crates.io/crates/bibby) Rust SDK.

Installing `bytebury-cli` provides both **`bytebury`** and its short alias **`bb`**.

## Installation

```sh
cargo install bytebury-cli
```

## Authentication

`bb` resolves your Bytebury API key in this order:

1. `--token <KEY>` CLI flag
2. `BYTEBURY_API_TOKEN` environment variable (automatically loads `.env` if present)
3. Saved credentials in `~/.config/bytebury/config.toml` (`0600` permissions)

```sh
# Interactive login (stores token in ~/.config/bytebury/config.toml)
bb auth login

# Check active authentication source
bb auth status

# Remove saved token
bb auth logout
```

Every command supports `--json` (`-j`) for scripting and piping to `jq`, plus `--api-url` (or `BYTEBURY_API_URL`) for staging/local gateways.

## Command Reference

### Geo
```sh
bb geo lookup 8.8.8.8
bb geo lookup 8.8.8.8 --save-map map.svg
bb geo random --country US --v6
bb geo correct 203.0.113.42 --country US --region US-CT
```

### Images (alias: `img`)
```sh
bb img info photo.jpg
bb img transform photo.jpg -o thumb.webp --width 400 --height 400 --fit cover --format webp
bb img remove-bg portrait.png -o cutout.png
bb img vectorize logo.png -o logo.svg --style poster
bb img analyze hero.jpg --colors 6
bb img icons logo.png --out-dir ./public
bb img compare before.png after.png --diff-out diff.png
bb img qr-gen "https://bytebury.com" -o qr.png --size 512
bb img qr-read qr.png
```

### PDF
```sh
bb pdf render --html-file invoice.html --data @invoice.json -o invoice.pdf --page-size a4 --margin-mm 15
bb pdf render --url https://bytebury.com -o page.pdf --save-to-uploader
```

### Mailer (alias: `mail`)
```sh
bb mail send --to ada@example.com --subject "Hello" --html "<h1>Welcome!</h1>" --idempotency-key welcome-1
bb mail validate ada@example.com
```

### Uploader (aliases: `files`, `up`)
```sh
bb up upload report.pdf --public
bb up list --kind image
bb up get 42
bb up share 42 --expires-in 1440
bb up upload-link --name avatar.png --public
bb up storage
```

### Cron
```sh
bb cron list
bb cron create --name "Nightly Sync" --schedule "@daily" --url https://example.com/sync --method post
bb cron run 12
bb cron runs 12
bb cron preview "*/15 * * * *" --count 5
```

### Forms
```sh
bb forms list
bb forms create --name "Contact" --origin https://example.com --block-high-risk
bb forms submissions 3
bb forms export 3 -o submissions.csv
```

### Webhooks (alias: `wh`)
```sh
bb wh list
bb wh create --name "Billing" --url https://example.com/hooks --event "order.*"
bb wh publish order.created --payload '{"order_id": 42}'
bb wh deliveries --status failed
bb wh replay-failed --since-hours 24
bb wh verify --secret whsec_... --signature "t=...,v1=..." --body-file payload.json
```

### Monitors (alias: `mon`)
```sh
bb mon status --days 30
bb mon create --name "API" --url https://api.example.com/health --interval 60
bb mon check 7
bb mon incidents --open
bb mon incident-create --title "Elevated latency" --severity major
bb mon heartbeats
```

### Vault
```sh
bb vault projects
bb vault list 5 --env production
bb vault set 5 --env production API_KEY=supersecret
bb vault import 5 --env production .env
bb vault export 5 --env production > .env
bb vault reveal 5 42
bb vault share-create "top-secret-password" --max-views 1 --ttl-minutes 60
```

### Shell Completions
```sh
bb completions zsh > ~/.zfunc/_bb
bb completions bash > ~/.local/share/bash-completion/completions/bb
bb completions fish > ~/.config/fish/completions/bb.fish
```

## License

MIT — see [LICENSE](LICENSE).
