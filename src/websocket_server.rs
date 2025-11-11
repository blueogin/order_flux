//! WebSocket API server for order book data
//!
//! Supports:
//! - Real-time order book snapshots
//! - Subscribe to order book updates
//! - 10-100+ concurrent clients

use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::{accept_async, tungstenite::Message};
use futures_util::{StreamExt, SinkExt, stream::StreamExt as _};
use std::sync::Arc;
use tracing::{info, error, warn};
use serde::{Deserialize, Serialize};
use crate::order_book::SharedOrderBook;
use crate::metrics::Metrics;
use tokio::time::{interval, Duration};

#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
enum ClientRequest {
    #[serde(rename = "subscribe")]
    Subscribe { symbol: String, depth: Option<usize> },
    
    #[serde(rename = "unsubscribe")]
    Unsubscribe,
    
    #[serde(rename = "snapshot")]
    Snapshot { depth: Option<usize> },
    
    #[serde(rename = "ping")]
    Ping,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type")]
enum ServerResponse {
    #[serde(rename = "snapshot")]
    Snapshot {
        data: serde_json::Value,
    },
    
    #[serde(rename = "update")]
    Update {
        data: serde_json::Value,
    },
    
    #[serde(rename = "error")]
    Error {
        message: String,
    },
    
    #[serde(rename = "pong")]
    Pong,
}

pub struct WebSocketServer {
    host: String,
    port: u16,
    orderbook: SharedOrderBook,
    metrics: Arc<Metrics>,
}

impl WebSocketServer {
    pub fn new(
        host: String,
        port: u16,
        orderbook: SharedOrderBook,
        metrics: Arc<Metrics>,
    ) -> Self {
        Self {
            host,
            port,
            orderbook,
            metrics,
        }
    }
    
    pub async fn start(self: Arc<Self>) -> anyhow::Result<()> {
        let addr = format!("{}:{}", self.host, self.port);
        let listener = TcpListener::bind(&addr).await?;
        
        info!("WebSocket server listening on {}", addr);
        
        loop {
            match listener.accept().await {
                Ok((socket, addr)) => {
                    info!("New WebSocket client: {}", addr);
                    self.metrics.ws_connections.inc();
                    
                    let server = self.clone();
                    tokio::spawn(async move {
                        if let Err(e) = server.handle_connection(socket).await {
                            error!("WebSocket error: {}", e);
                        }
                        server.metrics.ws_connections.dec();
                        info!("WebSocket client disconnected: {}", addr);
                    });
                }
                Err(e) => {
                    error!("Failed to accept WebSocket connection: {}", e);
                }
            }
        }
    }
    
    async fn handle_connection(&self, socket: TcpStream) -> anyhow::Result<()> {
        let ws_stream = accept_async(socket).await?;
        let (mut ws_sender, mut ws_receiver) = ws_stream.split();
        
        let mut subscribed = false;
        let mut update_depth = 10;
        let mut update_interval = interval(Duration::from_millis(100)); // 10 updates/sec
        
        loop {
            tokio::select! {
                // Handle incoming messages from client
                Some(msg_result) = ws_receiver.next() => {
                    match msg_result {
                        Ok(Message::Text(text)) => {
                            match self.handle_request(&text, &mut subscribed, &mut update_depth).await {
                                Ok(Some(response)) => {
                                    let json = serde_json::to_string(&response)?;
                                    ws_sender.send(Message::Text(json)).await?;
                                }
                                Ok(None) => {}
                                Err(e) => {
                                    let error_response = ServerResponse::Error {
                                        message: e.to_string(),
                                    };
                                    let json = serde_json::to_string(&error_response)?;
                                    ws_sender.send(Message::Text(json)).await?;
                                }
                            }
                        }
                        Ok(Message::Close(_)) => {
                            break;
                        }
                        Ok(Message::Ping(data)) => {
                            ws_sender.send(Message::Pong(data)).await?;
                        }
                        _ => {}
                    }
                }
                
                // Send periodic updates if subscribed
                _ = update_interval.tick(), if subscribed => {
                    match self.get_snapshot(update_depth).await {
                        Ok(snapshot) => {
                            let response = ServerResponse::Update {
                                data: serde_json::to_value(&snapshot)?,
                            };
                            let json = serde_json::to_string(&response)?;
                            if ws_sender.send(Message::Text(json)).await.is_err() {
                                break;
                            }
                        }
                        Err(e) => {
                            warn!("Failed to get snapshot: {}", e);
                        }
                    }
                }
            }
        }
        
        Ok(())
    }
    
    async fn handle_request(
        &self,
        text: &str,
        subscribed: &mut bool,
        depth: &mut usize,
    ) -> anyhow::Result<Option<ServerResponse>> {
        let request: ClientRequest = serde_json::from_str(text)?;
        
        match request {
            ClientRequest::Subscribe { symbol: _, depth: requested_depth } => {
                *subscribed = true;
                *depth = requested_depth.unwrap_or(10).min(100);
                
                // Send initial snapshot
                let snapshot = self.get_snapshot(*depth).await?;
                Ok(Some(ServerResponse::Snapshot {
                    data: serde_json::to_value(&snapshot)?,
                }))
            }
            
            ClientRequest::Unsubscribe => {
                *subscribed = false;
                Ok(None)
            }
            
            ClientRequest::Snapshot { depth: requested_depth } => {
                let depth = requested_depth.unwrap_or(10).min(100);
                let snapshot = self.get_snapshot(depth).await?;
                Ok(Some(ServerResponse::Snapshot {
                    data: serde_json::to_value(&snapshot)?,
                }))
            }
            
            ClientRequest::Ping => {
                Ok(Some(ServerResponse::Pong))
            }
        }
    }
    
    async fn get_snapshot(&self, depth: usize) -> anyhow::Result<serde_json::Value> {
        let book = self.orderbook.read();
        let snapshot = book.get_depth(depth);
        
        // Update metrics
        self.metrics.active_orders.set(book.order_count() as f64);
        
        if let Some((bid_price, _)) = book.get_best_bid() {
            self.metrics.best_bid.set(bid_price);
        }
        
        if let Some((ask_price, _)) = book.get_best_ask() {
            self.metrics.best_ask.set(ask_price);
        }
        
        if let Some(spread) = book.get_spread() {
            self.metrics.spread.set(spread);
        }
        
        Ok(serde_json::to_value(&snapshot)?)
    }
}


