//! Order Flux - High-performance order book system
//!
//! This system provides:
//! - TCP streaming at 50k-500k msg/sec
//! - WebSocket API for 10-100+ concurrent clients
//! - Sub-50ms p99 latency order book updates
//! - Prometheus metrics for observability
//! - Structured logging

use order_flux::{Config, TcpServer, WebSocketServer, create_shared_orderbook};
use order_flux::metrics::{Metrics, start_metrics_server};
use std::sync::Arc;
use tracing::{info, error};
use tracing_subscriber::{fmt, prelude::*, EnvFilter};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize logging
    setup_logging();
    
    info!("Starting Order Flux...");
    
    // Load configuration
    let config = Config::from_env()?;
    info!("Configuration loaded: {:?}", config);
    
    // Initialize metrics
    let metrics = Arc::new(Metrics::new()?);
    info!("Metrics initialized");
    
    // Create shared order book
    let orderbook = create_shared_orderbook("DEFAULT".to_string());
    info!("Order book created");
    
    // Start metrics server
    if config.enable_metrics {
        let metrics_clone = metrics.clone();
        let metrics_port = config.metrics_port;
        tokio::spawn(async move {
            if let Err(e) = start_metrics_server(metrics_clone, metrics_port).await {
                error!("Metrics server failed: {}", e);
            }
        });
        info!("Metrics server started on port {}", config.metrics_port);
    }
    
    // Start TCP server
    let tcp_server = Arc::new(TcpServer::new(
        config.tcp_host.clone(),
        config.tcp_port,
        orderbook.clone(),
        metrics.clone(),
        config.target_msg_per_sec,
    ));
    
    let tcp_handle = {
        let server = tcp_server.clone();
        tokio::spawn(async move {
            if let Err(e) = server.start().await {
                error!("TCP server failed: {}", e);
            }
        })
    };
    
    // Start WebSocket server
    let ws_server = Arc::new(WebSocketServer::new(
        config.ws_host.clone(),
        config.ws_port,
        orderbook.clone(),
        metrics.clone(),
    ));
    
    let ws_handle = {
        let server = ws_server.clone();
        tokio::spawn(async move {
            if let Err(e) = server.start().await {
                error!("WebSocket server failed: {}", e);
            }
        })
    };
    
    info!("All servers started successfully");
    info!("TCP streaming: {}:{}", config.tcp_host, config.tcp_port);
    info!("WebSocket API: {}:{}", config.ws_host, config.ws_port);
    info!("Metrics: http://localhost:{}/metrics", config.metrics_port);
    
    // Wait for servers
    tokio::select! {
        _ = tcp_handle => {
            error!("TCP server terminated");
        }
        _ = ws_handle => {
            error!("WebSocket server terminated");
        }
        _ = tokio::signal::ctrl_c() => {
            info!("Received shutdown signal");
        }
    }
    
    info!("Shutting down Order Flux...");
    Ok(())
}

fn setup_logging() {
    let log_format = std::env::var("LOG_FORMAT").unwrap_or_else(|_| "json".to_string());
    
    let env_filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    
    if log_format == "json" {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(fmt::layer().json())
            .init();
    } else {
        tracing_subscriber::registry()
            .with(env_filter)
            .with(fmt::layer().pretty())
            .init();
    }
}


