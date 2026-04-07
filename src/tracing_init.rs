//! Shared tracing initialization for all daemons.
//!
//! Every daemon in the multi-server stack wants the same tracing setup:
//!
//! 1. `EnvFilter` sourced from `RUST_LOG`, defaulting to `info`.
//! 2. A [`TuiLogLayer`] that feeds a shared [`LogBuffer`] for the in-TUI
//!    log panel.
//! 3. A [`FileLogLayer`] that writes every line to `<log_dir>/YYYY/MM/DD.log`
//!    via a dedicated OS thread — only enabled when `log_dir` is provided.
//! 4. In headless mode (no TTY), an additional `fmt::layer()` that prints
//!    to stdout so the logs are visible in `docker logs` / systemd journals.
//!    In TTY mode this layer is omitted because the TUI owns the screen.
//!
//! Pass `is_tty = std::io::stdout().is_terminal()` from the caller.

use std::path::PathBuf;

use tracing_subscriber::prelude::*;
use tracing_subscriber::EnvFilter;

use crate::file_logger::{self, FileLogLayer};
use crate::log_buffer::{LogBuffer, TuiLogLayer};

/// Initialize the global tracing subscriber for a daemon.
///
/// - `is_tty`: whether stdout is a terminal. When `false`, an stdout fmt
///   layer is added so logs show up in `docker logs` / journals.
/// - `log_buffer`: shared ring buffer the TUI reads from.
/// - `log_dir`: optional directory for daily-rotated file logs. When
///   `Some`, a background writer thread is spawned and a `FileLogLayer`
///   is attached.
pub fn init_tracing(is_tty: bool, log_buffer: &LogBuffer, log_dir: Option<&str>) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));

    let file_layer: Option<FileLogLayer> = log_dir.map(|dir| {
        let path = PathBuf::from(dir);
        eprintln!("File logging enabled → {}", path.display());
        let logger = file_logger::spawn_file_logger(path, Some(log_buffer.clone()));
        FileLogLayer::new(logger)
    });

    let tui_layer = TuiLogLayer::new(log_buffer.clone());

    if is_tty {
        // TUI mode: no stdout fmt layer — the TUI owns the screen.
        tracing_subscriber::registry()
            .with(filter)
            .with(tui_layer)
            .with(file_layer)
            .init();
    } else {
        // Headless mode: add stdout fmt so logs appear in container logs.
        tracing_subscriber::registry()
            .with(filter)
            .with(tracing_subscriber::fmt::layer().with_target(false))
            .with(tui_layer)
            .with(file_layer)
            .init();
    }
}
