# multi-server-common

> **AI usage:** All code in this project was written by hand. The commit that cleaned up this README was made with AI assistance (Claude). Design docs and research notes for this project were created with AI.

Shared library for the multi-server daemon stack. Provides configuration loading, logging, TUI components, and Prometheus metrics used across all daemons.

## Modules

| Module | Source | Description |
| --- | --- | --- |
| `config` | [src/config.rs](src/config.rs) | TOML config loading — `resolve_config_path` (handles `--config`/`-c` CLI arg) + `load_config` |
| `tracing_init` | [src/tracing_init.rs](src/tracing_init.rs) | Tracing setup — TUI subscriber when TTY, file logger otherwise |
| `file_logger` | [src/file_logger.rs](src/file_logger.rs) | Daily-rotating file logger (`{log_dir}/YYYY/MM/DD.log`), non-blocking MPSC write thread |
| `log_buffer` | [src/log_buffer.rs](src/log_buffer.rs) | Fixed-size ring buffer for live TUI log display |
| `tui` | [src/tui.rs](src/tui.rs) | Shared ratatui components — header, footer, panels |
| `metrics_init` | [src/metrics_init.rs](src/metrics_init.rs) | Prometheus HTTP exporter setup, customizable via builder callback |

## Usage

Each daemon depends on this via:

```toml
[dependencies]
multi-server-common = { git = "https://github.com/SEBRP/multi-server-common.git", branch = "main" }
```

Used by [sv-proxy](https://github.com/SEBRP/proxy), the [gRPC daemon](https://github.com/SEBRP/gRPC-connector) and [voice-relay](https://github.com/SEBRP/voice-relay). How the whole stack fits together is explained in [multi-server-stack](https://github.com/SEBRP/multi-server-stack).

## License

[MITNC-1.0](LICENSE) (MIT with an exclusion for Anthropic and its affiliates, source-available).
