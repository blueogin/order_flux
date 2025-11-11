//! Prometheus metrics for observability

use prometheus::{
    Counter, Histogram, Gauge, HistogramOpts, Opts, Registry, TextEncoder, Encoder,
    register_counter_with_registry, register_histogram_with_registry,
    register_gauge_with_registry,
};
use std::sync::Arc;
use tokio::net::TcpListener;
use tokio::io::AsyncWriteExt;
use tracing::{info, error};

pub struct Metrics {
    pub registry: Registry,
    
    // Throughput metrics
    pub messages_processed: Counter,
    pub messages_failed: Counter,
    
    // Latency metrics (in milliseconds)
    pub processing_latency: Histogram,
    
    // Order book state
    pub active_orders: Gauge,
    pub bid_depth: Gauge,
    pub ask_depth: Gauge,
    pub best_bid: Gauge,
    pub best_ask: Gauge,
    pub spread: Gauge,
    
    // Connection metrics
    pub tcp_connections: Gauge,
    pub ws_connections: Gauge,
    pub bytes_sent: Counter,
    pub bytes_received: Counter,
}

impl Metrics {
    pub fn new() -> anyhow::Result<Self> {
        let registry = Registry::new();
        
        let messages_processed = register_counter_with_registry!(
            Opts::new("orderbook_messages_processed_total", 
                     "Total number of messages processed"),
            registry
        )?;
        
        let messages_failed = register_counter_with_registry!(
            Opts::new("orderbook_messages_failed_total",
                     "Total number of failed messages"),
            registry
        )?;
        
        let processing_latency = register_histogram_with_registry!(
            HistogramOpts::new("orderbook_processing_latency_ms",
                              "Processing latency in milliseconds")
                .buckets(vec![0.1, 0.5, 1.0, 5.0, 10.0, 25.0, 50.0, 100.0, 250.0, 500.0, 1000.0]),
            registry
        )?;
        
        let active_orders = register_gauge_with_registry!(
            Opts::new("orderbook_active_orders", "Number of active orders"),
            registry
        )?;
        
        let bid_depth = register_gauge_with_registry!(
            Opts::new("orderbook_bid_depth", "Number of bid price levels"),
            registry
        )?;
        
        let ask_depth = register_gauge_with_registry!(
            Opts::new("orderbook_ask_depth", "Number of ask price levels"),
            registry
        )?;
        
        let best_bid = register_gauge_with_registry!(
            Opts::new("orderbook_best_bid", "Current best bid price"),
            registry
        )?;
        
        let best_ask = register_gauge_with_registry!(
            Opts::new("orderbook_best_ask", "Current best ask price"),
            registry
        )?;
        
        let spread = register_gauge_with_registry!(
            Opts::new("orderbook_spread", "Current bid-ask spread"),
            registry
        )?;
        
        let tcp_connections = register_gauge_with_registry!(
            Opts::new("tcp_active_connections", "Active TCP connections"),
            registry
        )?;
        
        let ws_connections = register_gauge_with_registry!(
            Opts::new("websocket_active_connections", "Active WebSocket connections"),
            registry
        )?;
        
        let bytes_sent = register_counter_with_registry!(
            Opts::new("network_bytes_sent_total", "Total bytes sent"),
            registry
        )?;
        
        let bytes_received = register_counter_with_registry!(
            Opts::new("network_bytes_received_total", "Total bytes received"),
            registry
        )?;
        
        Ok(Self {
            registry,
            messages_processed,
            messages_failed,
            processing_latency,
            active_orders,
            bid_depth,
            ask_depth,
            best_bid,
            best_ask,
            spread,
            tcp_connections,
            ws_connections,
            bytes_sent,
            bytes_received,
        })
    }
    
    pub fn gather(&self) -> String {
        let encoder = TextEncoder::new();
        let metric_families = self.registry.gather();
        let mut buffer = Vec::new();
        encoder.encode(&metric_families, &mut buffer).unwrap();
        String::from_utf8(buffer).unwrap()
    }
}

/// Start Prometheus metrics HTTP server
pub async fn start_metrics_server(metrics: Arc<Metrics>, port: u16) -> anyhow::Result<()> {
    let addr = format!("0.0.0.0:{}", port);
    let listener = TcpListener::bind(&addr).await?;
    
    info!("Metrics server started on {}", addr);
    
    loop {
        match listener.accept().await {
            Ok((mut socket, _)) => {
                let metrics = metrics.clone();
                tokio::spawn(async move {
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\n\r\n{}",
                        metrics.gather()
                    );
                    
                    if let Err(e) = socket.write_all(response.as_bytes()).await {
                        error!("Failed to send metrics response: {}", e);
                    }
                });
            }
            Err(e) => {
                error!("Failed to accept metrics connection: {}", e);
            }
        }
    }
}


