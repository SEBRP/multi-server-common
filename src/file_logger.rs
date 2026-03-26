//! Dedicated file-logging layer that writes every log line to daily-rotated
//! files under `<log_dir>/YYYY/MM/DD.log`.
//!
//! Writing happens on a separate **OS thread** (not a tokio task) so that
//! blocking I/O never stalls the async runtime.  Log lines are sent through
//! a bounded `std::sync::mpsc` channel — if the channel is full the line is
//! silently dropped rather than exerting back-pressure on hot paths.

use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, SyncSender, TrySendError};

use chrono::Local;
use tracing::field::{Field, Visit};
use tracing::{Level, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::Layer;

use crate::log_buffer::LogBuffer;

/// Channel capacity — holds a burst of messages while the writer thread
/// catches up.  Oversized on purpose so that we almost never drop.
const CHANNEL_CAP: usize = 8192;

// ────────────────────────────── public API ──────────────────────────────

/// Handle to the background file-logger writer thread.
///
/// Cheap to clone — all clones share the same channel/thread.
/// Use [`write_line`](FileLogger::write_line) for direct (non-tracing) writes
/// or wrap in [`FileLogLayer`] for tracing integration.
#[derive(Clone)]
pub struct FileLogger {
    tx: SyncSender<String>,
}

/// Spawns the writer thread and returns a [`FileLogger`] handle.
///
/// The writer thread runs until every `FileLogger` clone (and every
/// [`FileLogLayer`] wrapping one) is dropped, which closes the channel's
/// send side and lets the thread exit cleanly after flushing.
pub fn spawn_file_logger(log_dir: PathBuf, tui_buffer: Option<LogBuffer>) -> FileLogger {
    let (tx, rx) = mpsc::sync_channel::<String>(CHANNEL_CAP);

    std::thread::Builder::new()
        .name("file-logger".into())
        .spawn(move || writer_loop(log_dir, rx, tui_buffer))
        .expect("Failed to spawn file-logger thread");

    FileLogger { tx }
}

impl FileLogger {
    /// Send a pre-formatted line to the writer thread.
    ///
    /// Non-blocking — silently drops if the channel is full or the writer
    /// thread has exited.  The line should include a trailing newline.
    pub fn write_line(&self, line: String) {
        match self.tx.try_send(line) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
        }
    }
}

// ────────────────────────────── tracing layer ───────────────────────────

/// A tracing [`Layer`] that formats events and sends them to a
/// [`FileLogger`] background writer thread.
pub struct FileLogLayer {
    logger: FileLogger,
}

impl FileLogLayer {
    pub fn new(logger: FileLogger) -> Self {
        Self { logger }
    }
}

struct FieldVisitor {
    message: String,
    fields: Vec<String>,
}

impl FieldVisitor {
    fn new() -> Self {
        Self {
            message: String::new(),
            fields: Vec::new(),
        }
    }
}

impl Visit for FieldVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{:?}", value);
        } else {
            self.fields.push(format!("{}={:?}", field.name(), value));
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.fields.push(format!("{}={}", field.name(), value));
        }
    }
}

impl<S: Subscriber> Layer<S> for FileLogLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        let level = meta.level();

        let mut visitor = FieldVisitor::new();
        event.record(&mut visitor);

        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f");

        let mut line = format!("{} {:>5} {}", timestamp, level, visitor.message);
        if !visitor.fields.is_empty() {
            line.push(' ');
            line.push_str(&visitor.fields.join(" "));
        }
        line.push('\n');

        self.logger.write_line(line);
    }
}

// ────────────────────────────── writer thread ───────────────────────────

/// The writer thread's main loop.  Blocks on the channel, writes to the
/// current day's log file, and rotates when the date changes.
fn writer_loop(log_dir: PathBuf, rx: mpsc::Receiver<String>, tui_buffer: Option<LogBuffer>) {
    let mut current_date = String::new();
    let mut writer: Option<BufWriter<File>> = None;
    let mut open_failed = false;

    for line in rx.iter() {
        let now = Local::now();
        let date_key = now.format("%Y/%m/%d").to_string();

        // Rotate file when the date changes (or on first message).
        if date_key != current_date {
            if let Some(ref mut w) = writer {
                let _ = w.flush();
            }

            open_failed = false;
            match open_log_file(&log_dir, &now) {
                Ok(file) => {
                    writer = Some(BufWriter::new(file));
                    current_date = date_key;
                }
                Err(e) => {
                    writer = None;
                    current_date = date_key;
                    open_failed = true;
                    // Report once per failed rotation attempt — the date
                    // guard prevents this from firing again until the next
                    // day (or until `current_date` is cleared by a write
                    // error).
                    if let Some(ref buf) = tui_buffer {
                        buf.push(crate::log_buffer::LogEntry {
                            timestamp: now.format("%H:%M:%S").to_string(),
                            level: Level::ERROR,
                            message: format!(
                                "[file-logger] Failed to open log file: {e}"
                            ),
                            fields: String::new(),
                        });
                    }
                }
            }
        }

        if open_failed {
            continue;
        }

        if let Some(ref mut w) = writer {
            if w.write_all(line.as_bytes()).is_err() {
                writer = None;
                current_date.clear();
            }
        }
    }

    // Channel closed — flush remaining data.
    if let Some(ref mut w) = writer {
        let _ = w.flush();
    }
}

/// Opens (or creates) the log file for the given timestamp.
///
/// Directory structure: `<log_dir>/YYYY/MM/DD.log`
fn open_log_file(log_dir: &Path, now: &chrono::DateTime<chrono::Local>) -> std::io::Result<File> {
    let year = now.format("%Y").to_string();
    let month = now.format("%m").to_string();
    let day_file = now.format("%d.log").to_string();

    let dir = log_dir.join(&year).join(&month);
    fs::create_dir_all(&dir)?;

    OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(&day_file))
}
