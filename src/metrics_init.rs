//! Shared Prometheus exporter initialization for all daemons.
//!
//! Parses a `host:port` string, installs a
//! [`PrometheusBuilder`](metrics_exporter_prometheus::PrometheusBuilder)
//! with an HTTP listener, and optionally lets the caller customize the
//! builder (e.g. to register custom histogram buckets) before install.

use std::net::SocketAddr;

use anyhow::{Context, Result};
use metrics_exporter_prometheus::PrometheusBuilder;

/// Install a Prometheus exporter bound to `bind_addr` (e.g. `0.0.0.0:9100`).
///
/// `customize` runs after `with_http_listener` and before `install`, so
/// callers can register custom histogram buckets, global labels, etc.
/// Pass a no-op closure (`|b| b`) if no customization is needed.
pub fn init_prometheus<F>(bind_addr: &str, customize: F) -> Result<SocketAddr>
where
    F: FnOnce(PrometheusBuilder) -> PrometheusBuilder,
{
    let addr: SocketAddr = bind_addr
        .parse()
        .with_context(|| format!("invalid metrics bind address: {bind_addr}"))?;

    let builder = PrometheusBuilder::new().with_http_listener(addr);
    customize(builder)
        .install()
        .context("failed to install Prometheus exporter")?;

    Ok(addr)
}
