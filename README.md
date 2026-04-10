# multi-server-common

Shared library for the multi-server daemon stack. Provides configuration management, logging utilities, and TUI components used across all daemons.

## Modules

### `config`

**TOML configuration loading** — standardized across all daemons.

Every daemon in the multi-server stack follows the same pattern:

1. **Determine the config file path** via [`resolve_config_path`]:
   - Checks for `--config <path>` / `-c <path>` CLI argument
   - Falls back to a default path if none is provided
   - Handles `--help` / `-h` automatically

2. **Load and deserialize** via [`load_config`]:
   - Reads the TOML file
   - Deserializes into your daemon's `Config` struct (any type implementing `serde::Deserialize`)
   - Returns `anyhow::Result<T>` for ergonomic error handling

#### Usage

```rust
use multi_server_common::config::{resolve_config_path, load_config};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Config {
    pub your_field: String,
}

fn main() -> anyhow::Result<()> {
    let path = resolve_config_path("config.toml");
    let config: Config = load_config(&path)?;
    Ok(())
}
```

### `tracing_init`

**Standardized tracing setup** — every daemon hard-codes its log directory
under `/var/<daemon-name>/logs/` and passes it to `init_tracing`. The path
is intentionally not configurable: it's mounted as a Docker named volume in
the daemon stack.

```rust
use multi_server_common::{log_buffer::LogBuffer, tracing_init};
use std::path::Path;

let log_buffer = LogBuffer::new();
let is_tty = std::io::IsTerminal::is_terminal(&std::io::stdout());
tracing_init::init_tracing(is_tty, &log_buffer, Path::new("/var/my-daemon/logs"));
```

### `file_logger`

**Thread-safe file logging** with daily rotation.

- Spawns a dedicated OS thread for I/O
- Writes to `{log_dir}/YYYY/MM/DD.log`
- Creates directories automatically
- Non-blocking: logs are queued in an MPSC channel

Used by all daemons for persistent audit logs.

### `log_buffer`

**Ring buffer for TUI display** of recent log lines.

- Fixed-size in-memory buffer
- Stores recent log events for display in the daemon's TUI
- Thread-safe: used alongside `file_logger` to show logs in real time

### `tui`

**TUI utilities and components** for daemon terminals.

- Shared rendering logic
- Reusable UI components (header, footer, panels)
- Cross-platform (Linux/macOS/Windows) via `ratatui` and `crossterm`

### `metrics_init`

**Shared Prometheus exporter initialization** for all daemons.

- Parses a `host:port` bind address and installs a Prometheus HTTP exporter
- Customizable builder callback for per-daemon histogram buckets, global labels, etc.

```rust
use multi_server_common::metrics_init::init_prometheus;

let addr = init_prometheus("0.0.0.0:9100", |b| b)?;
```

## Dependencies

- `serde` (with `derive` feature) — configuration deserialization
- `toml` — TOML config file parsing
- `anyhow` — ergonomic error handling
- `chrono` — timestamp handling for daily log rotation
- `ratatui` — TUI rendering
- `tracing`, `tracing-subscriber` — structured logging
- `metrics`, `metrics-exporter-prometheus` — Prometheus metrics export

## Edition

Rust 2024

## Integration

This crate is used by:

- **sv-proxy** — Source Engine game server proxy
- **grpc-daemon** — gRPC connector daemon
- **voice-relay** — Voice comms relay daemon

Each daemon depends on this via:

```toml
[dependencies]
multi-server-common = { git = "https://github.com/SEBRP/multi-server-common.git", branch = "main" }
```
