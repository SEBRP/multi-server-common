//! In-memory log buffer for TUI display.
//!
//! Provides a structured [`LogEntry`] type and a thread-safe [`LogBuffer`]
//! backed by `Arc<Mutex<VecDeque>>`.  The buffer is fed by a tracing
//! [`Layer`] ([`TuiLogLayer`]) and efficiently drained by the TUI render
//! loop via [`LogBuffer::drain_into`].

use std::collections::VecDeque;
use std::fmt;
use std::fmt::Write as FmtWrite;
use std::sync::{Arc, Mutex};

use chrono::Local;
use tracing::field::{Field, Visit};
use tracing::{Level, Subscriber};
use tracing_subscriber::layer::Context;
use tracing_subscriber::Layer;

/// Default maximum entries kept in the shared buffer before the oldest are
/// discarded.  The TUI-side `drain_into` target may use its own cap.
const DEFAULT_MAX_LINES: usize = 4000;

// ────────────────────────────── LogEntry ─────────────────────────────────

/// A single captured log event with structured metadata.
#[derive(Debug, Clone)]
pub struct LogEntry {
    pub timestamp: String,
    pub level: Level,
    pub message: String,
    pub fields: String,
}

// ────────────────────────────── LogBuffer ────────────────────────────────

/// Thread-safe ring buffer of [`LogEntry`] items.
///
/// The buffer is written to by the tracing layer on any thread and read by
/// the TUI on its render thread.
#[derive(Debug, Clone)]
pub struct LogBuffer {
    inner: Arc<Mutex<VecDeque<LogEntry>>>,
    max_lines: usize,
}

impl LogBuffer {
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_MAX_LINES)
    }

    pub fn with_capacity(max_lines: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(VecDeque::with_capacity(max_lines))),
            max_lines,
        }
    }

    /// Push a single entry, evicting the oldest if at capacity.
    pub fn push(&self, entry: LogEntry) {
        let mut buf = self.inner.lock().unwrap();
        if buf.len() >= self.max_lines {
            buf.pop_front();
        }
        buf.push_back(entry);
    }

    /// Move **all** buffered entries into `target`, keeping `target` at most
    /// `max_retained` entries (oldest are discarded from the front).
    ///
    /// This avoids cloning: the shared buffer is fully drained each tick and
    /// the TUI-side deque becomes the single owner.
    pub fn drain_into(&self, target: &mut VecDeque<LogEntry>, max_retained: usize) {
        let mut buf = self.inner.lock().unwrap();
        for entry in buf.drain(..) {
            if target.len() >= max_retained {
                target.pop_front();
            }
            target.push_back(entry);
        }
    }
}

impl Default for LogBuffer {
    fn default() -> Self {
        Self::new()
    }
}

// ────────────────────────────── tracing layer ───────────────────────────

/// Tracing [`Layer`] that captures every event into a [`LogBuffer`] for
/// TUI display.
pub struct TuiLogLayer {
    buffer: LogBuffer,
}

impl TuiLogLayer {
    pub fn new(buffer: LogBuffer) -> Self {
        Self { buffer }
    }
}

#[derive(Default)]
struct FieldVisitor {
    message: String,
    fields: String,
}

impl FieldVisitor {
    fn push_field(&mut self, name: &str, value: impl fmt::Display) {
        if !self.fields.is_empty() {
            self.fields.push(' ');
        }
        write!(&mut self.fields, "{name}={value}").ok();
    }
}

impl Visit for FieldVisitor {
    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.push_field(field.name(), value);
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{value:?}");
        } else {
            self.push_field(field.name(), format_args!("{value:?}"));
        }
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.push_field(field.name(), value);
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.push_field(field.name(), value);
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.push_field(field.name(), value);
    }
}

impl<S: Subscriber> Layer<S> for TuiLogLayer {
    fn on_event(&self, event: &tracing::Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        let mut visitor = FieldVisitor::default();
        event.record(&mut visitor);

        let timestamp = Local::now().format("%H:%M:%S").to_string();

        self.buffer.push(LogEntry {
            timestamp,
            level: *meta.level(),
            message: visitor.message,
            fields: visitor.fields,
        });
    }
}
