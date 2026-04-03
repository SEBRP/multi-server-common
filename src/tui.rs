//! Shared TUI helpers for ratatui-based dashboards.
//!
//! Common formatting functions, log-line rendering, and a reusable
//! footer bar for log-level controls.

use std::collections::VecDeque;
use std::time::Duration;

use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;
use tracing::Level;

use crate::log_buffer::LogEntry;

// ────────────────────────────── tiny style helpers ───────────────────────

/// Return [`Color::Yellow`] when the panel is focused, [`Color::DarkGray`]
/// otherwise — the standard focused-border convention across all dashboards.
pub fn focused_border_color(focused: bool) -> Color {
    if focused {
        Color::Yellow
    } else {
        Color::DarkGray
    }
}

/// Map a staleness [`Duration`] to a traffic-light colour.
///
/// * `< warn_secs` → **Green**
/// * `< error_secs` → **Yellow**
/// * otherwise → **Red**
pub fn staleness_color(age: Duration, warn_secs: u64, error_secs: u64) -> Color {
    let s = age.as_secs();
    if s < warn_secs {
        Color::Green
    } else if s < error_secs {
        Color::Yellow
    } else {
        Color::Red
    }
}

/// Build a keybind badge + description pair for use in footer bars.
///
/// Returns two [`Span`]s: an inverted (Black-on-White) key badge and a plain
/// description.
pub fn keybind<'a>(key: &'a str, desc: &'a str) -> [Span<'a>; 2] {
    [
        Span::styled(
            format!(" {key} "),
            Style::default().fg(Color::Black).bg(Color::White),
        ),
        Span::raw(format!(" {desc}  ")),
    ]
}

/// Keybind hints shared by every dashboard: Ctrl+C to stop, Ctrl+P,Q to
/// detach from a docker-attached session.
pub fn common_keybinds() -> Vec<Span<'static>> {
    let mut v = Vec::new();
    v.extend(keybind("Ctrl+C", "stop"));
    v.extend(keybind("Ctrl+P,Q", "detach"));
    v
}

// ────────────────────────────── format helpers ──────────────────────────

/// Format an elapsed [`Duration`] as a human-readable "ago" string
/// (for heartbeat / last-seen columns).
pub fn format_elapsed(d: Duration) -> String {
    let secs = d.as_secs();
    let m = secs / 60;
    let h = secs / 3600;
    let d_val = secs / 86400;
    if d_val > 0 {
        format!("{}d{}h ago", d_val, (secs % 86400) / 3600)
    } else if h > 0 {
        format!("{}h{:02}m ago", h, (secs % 3600) / 60)
    } else if m > 0 {
        format!("{}m{:02}s ago", m, secs % 60)
    } else {
        format!("{secs}s ago")
    }
}

/// Format a duration given in whole seconds as "Xs" / "XmYYs" / "XhYYm" / "XdYYh".
pub fn format_duration(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if d > 0 {
        format!("{}d{:02}h", d, h)
    } else if h > 0 {
        format!("{}h{:02}m", h, m)
    } else if m > 0 {
        format!("{}m{:02}s", m, s)
    } else {
        format!("{}s", s)
    }
}

// ────────────────────────────── log level helpers ────────────────────────

/// Cycle through log levels: ERROR → WARN → INFO → DEBUG → ERROR.
pub fn cycle_log_level(current: Level) -> Level {
    match current {
        Level::ERROR => Level::WARN,
        Level::WARN => Level::INFO,
        Level::INFO => Level::DEBUG,
        Level::DEBUG => Level::ERROR,
        Level::TRACE => Level::ERROR,
    }
}

/// Map a [`Level`] to a display colour.
pub fn level_color(level: Level) -> Color {
    match level {
        Level::ERROR => Color::Red,
        Level::WARN => Color::Yellow,
        Level::INFO => Color::Green,
        Level::DEBUG => Color::Cyan,
        Level::TRACE => Color::White,
    }
}

/// Padded 5-char label for a log [`Level`].
pub fn level_label(level: Level) -> &'static str {
    match level {
        Level::ERROR => "ERROR",
        Level::WARN  => "WARN ",
        Level::INFO  => "INFO ",
        Level::DEBUG => "DEBUG",
        Level::TRACE => "TRACE",
    }
}

// ────────────────────────────── log rendering ───────────────────────────

/// Convert a [`LogEntry`] into a styled ratatui [`Line`] with coloured
/// timestamp, level badge, message text, and dim fields.
pub fn log_entry_to_line(entry: &LogEntry) -> Line<'static> {
    let mut spans = vec![
        Span::styled(
            format!("{} ", entry.timestamp),
            Style::default().fg(Color::DarkGray),
        ),
        Span::styled(
            format!("{} ", level_label(entry.level)),
            Style::default()
                .fg(level_color(entry.level))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(entry.message.clone()),
    ];

    if !entry.fields.is_empty() {
        spans.push(Span::styled(
            format!("  {}", entry.fields),
            Style::default().fg(Color::DarkGray),
        ));
    }

    Line::from(spans)
}

// ────────────────────────────── footer bar ───────────────────────────────

/// Render a log-level indicator bar in the footer area.
///
/// Active levels (≤ `current_level`) are shown as coloured badges, inactive
/// ones are dimmed.  `extra_spans` are appended after a separator (use this
/// for keybind hints).
pub fn draw_log_level_bar(
    frame: &mut Frame,
    area: Rect,
    current_level: Level,
    extra_spans: Vec<Span<'static>>,
) {
    let levels: [(Level, &str); 4] = [
        (Level::ERROR, "1:Error"),
        (Level::WARN, "2:Warn"),
        (Level::INFO, "3:Info"),
        (Level::DEBUG, "4:Debug"),
    ];

    let mut spans: Vec<Span> = Vec::new();
    spans.push(Span::styled(" Log: ", Style::default().fg(Color::DarkGray)));

    for (i, (level, label)) in levels.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" "));
        }
        if *level <= current_level {
            spans.push(Span::styled(
                format!(" {} ", label),
                Style::default().fg(Color::Black).bg(level_color(*level)),
            ));
        } else {
            spans.push(Span::styled(
                format!(" {} ", label),
                Style::default().fg(Color::DarkGray),
            ));
        }
    }

    if !extra_spans.is_empty() {
        spans.push(Span::styled(" │ ", Style::default().fg(Color::DarkGray)));
        spans.extend(extra_spans);
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

// ────────────────────────────── generic level bar ────────────────────────

/// A single level badge descriptor for [`draw_generic_level_bar`].
pub struct LevelBadge<'a> {
    pub label: &'a str,
    pub color: Color,
    pub active: bool,
}

/// Render a footer bar with arbitrary level badges + keybind hints.
///
/// This is the type-agnostic version of [`draw_log_level_bar`] — use it when
/// the dashboard has a non-tracing level enum (e.g. voice-relay's custom
/// `LogLevel`).
pub fn draw_generic_level_bar(
    frame: &mut Frame,
    area: Rect,
    badges: &[LevelBadge<'_>],
    extra_spans: Vec<Span<'static>>,
) {
    let mut spans: Vec<Span> = Vec::new();
    spans.push(Span::styled(" Log: ", Style::default().fg(Color::DarkGray)));

    for (i, badge) in badges.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw(" "));
        }
        if badge.active {
            spans.push(Span::styled(
                format!(" {} ", badge.label),
                Style::default().fg(Color::Black).bg(badge.color),
            ));
        } else {
            spans.push(Span::styled(
                format!(" {} ", badge.label),
                Style::default().fg(Color::DarkGray),
            ));
        }
    }

    if !extra_spans.is_empty() {
        spans.push(Span::styled(" │ ", Style::default().fg(Color::DarkGray)));
        spans.extend(extra_spans);
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

// ────────────────────────────── log panel ────────────────────────────────

/// Render a scrollable, auto-scrolling log panel with a bordered block.
///
/// `lines` should already be filtered / styled.  The function handles
/// wrapping, the bordered block, and the auto-scroll ↔ manual-scroll
/// toggle.
///
/// Returns the computed scroll offset so callers can persist it.
pub fn draw_log_panel(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    focused: bool,
    lines: Vec<Line<'static>>,
    auto_scroll: bool,
    manual_scroll: usize,
) -> u16 {
    let border_color = focused_border_color(focused);
    let inner_width = area.width.saturating_sub(2);
    let inner_height = area.height.saturating_sub(2);

    let widget = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .block(
            Block::bordered()
                .title(format!(" {title} "))
                .bold()
                .border_style(Style::default().fg(border_color)),
        );

    let scroll = if auto_scroll {
        let total_rows = widget.line_count(inner_width) as u16;
        total_rows.saturating_sub(inner_height)
    } else {
        manual_scroll as u16
    };

    frame.render_widget(widget.scroll((scroll, 0)), area);
    scroll
}

/// Convenience wrapper: filters [`LogEntry`] items by tracing [`Level`],
/// converts them to styled lines, and renders via [`draw_log_panel`].
///
/// Title is rendered as `"{title_prefix} [{LEVEL}]"`.
pub fn draw_tracing_log_panel(
    frame: &mut Frame,
    area: Rect,
    title_prefix: &str,
    focused: bool,
    logs: &VecDeque<LogEntry>,
    log_level: Level,
    auto_scroll: bool,
    manual_scroll: usize,
) -> u16 {
    let lines: Vec<Line> = logs
        .iter()
        .filter(|e| e.level <= log_level)
        .map(|e| log_entry_to_line(e))
        .collect();

    draw_log_panel(
        frame,
        area,
        &format!("{title_prefix} [{}]", level_label(log_level).trim()),
        focused,
        lines,
        auto_scroll,
        manual_scroll,
    )
}
