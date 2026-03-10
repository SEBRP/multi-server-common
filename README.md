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
use multi_server_common::config::{resolve_config_path, load_config, LoggingConfig};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Config {
    pub your_field: String,
    #[serde(default)]
    pub logging: LoggingConfig,  // optional, defaults to "logs"
}

fn main() -> anyhow::Result<()> {
    let path = resolve_config_path("config.toml");
    let config: Config = load_config(&path)?;
    Ok(())
}
```

#### Built-in `LoggingConfig`

```rust
#[derive(Debug, Clone, Deserialize)]
pub struct LoggingConfig {
    /// Directory for daily log files (YYYY/MM/DD.log).
    /// Default: "logs"
    pub log_dir: String,
}
```

Embed in your daemon's config with `#[serde(default)]`:

```toml
[logging]
log_dir = "/var/log/my-daemon"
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

## Dependencies

- `serde` (with `derive` feature) — configuration deserialization
- `toml` — TOML config file parsing
- `anyhow` — ergonomic error handling
- `chrono` — timestamp handling for daily log rotation
- `ratatui` — TUI rendering
- `tracing`, `tracing-subscriber` — structured logging

## Edition

Rust 2024 (MSRV: 1.70+)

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
