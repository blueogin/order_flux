//! High-performance TCP streaming server
//!
//! Design goals:
//! - 50k-500k messages/second throughput
//! - Low latency message distribution
//! - Efficient buffer management

use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::broadcast;
use tokio::time::{sleep, Duration, Instant};
use std::sync::Arc;
use tracing::{info, error, warn, debug};
use crate::messages::MboMessage;
use crate::metrics::Metrics;
use crate::order_book::{SharedOrderBook, OrderAction};
use std::path::Path;
use tokio::fs::File;

const BROADCAST_CHANNEL_SIZE: usize = 10000;

pub struct TcpServer {
    host: String,
    port: u16,
    orderbook: SharedOrderBook,
    metrics: Arc<Metrics>,
    broadcast_tx: broadcast::Sender<Arc<Vec<u8>>>,
    target_msg_per_sec: u64,
}

impl TcpServer {
    pub fn new(
        host: String,
        port: u16,
        orderbook: SharedOrderBook,
        metrics: Arc<Metrics>,
        target_msg_per_sec: u64,
    ) -> Self {
        let (broadcast_tx, _) = broadcast::channel(BROADCAST_CHANNEL_SIZE);
        
        Self {
            host,
            port,
            orderbook,
            metrics,
            broadcast_tx,
            target_msg_per_sec,
        }
    }
    
    /// Start the TCP server
    pub async fn start(self: Arc<Self>) -> anyhow::Result<()> {
        let addr = format!("{}:{}", self.host, self.port);
        let listener = TcpListener::bind(&addr).await?;
        
        info!("TCP server listening on {}", addr);
        
        // Spawn MBO file streamer
        let streamer = self.clone();
        tokio::spawn(async move {
            if let Err(e) = streamer.stream_mbo_file().await {
                error!("MBO file streaming failed: {}", e);
            }
        });
        
        // Accept client connections
        loop {
            match listener.accept().await {
                Ok((socket, addr)) => {
                    info!("New TCP client connected: {}", addr);
                    self.metrics.tcp_connections.inc();
                    
                    let server = self.clone();
                    tokio::spawn(async move {
                        if let Err(e) = server.handle_client(socket).await {
                            error!("Client handler error: {}", e);
                        }
                        server.metrics.tcp_connections.dec();
                        info!("TCP client disconnected: {}", addr);
                    });
                }
                Err(e) => {
                    error!("Failed to accept TCP connection: {}", e);
                }
            }
        }
    }
    
    /// Stream MBO file at configured rate
    async fn stream_mbo_file(&self) -> anyhow::Result<()> {
        let mbo_path = std::env::var("MBO_FILE_PATH")
            .unwrap_or_else(|_| "./data/mbo_data.csv".to_string());
        
        let messages = if mbo_path.ends_with(".dbn") {
            // Parse DBN file
            info!("Parsing DBN file: {}", mbo_path);
            let parser = crate::dbn_parser::DbnParser::new(mbo_path.clone());
            parser.parse()?
        } else {
            // Parse CSV file
            if !Path::new(&mbo_path).exists() {
                warn!("MBO file not found at {}, generating sample data...", mbo_path);
                self.generate_sample_data(&mbo_path).await?;
            }
            
            info!("Parsing CSV file: {}", mbo_path);
            let mut file = File::open(&mbo_path).await?;
            let mut contents = String::new();
            file.read_to_string(&mut contents).await?;
            
            contents.lines()
                .filter(|line| !line.trim().is_empty() && !line.starts_with('#'))
                .filter_map(|line| MboMessage::from_csv(line).ok())
                .collect()
        };
        
        let total_messages = messages.len();
        info!("Loaded {} messages from file", total_messages);
        
        // Calculate delay between messages to achieve target rate
        let delay_micros = if self.target_msg_per_sec > 0 {
            1_000_000 / self.target_msg_per_sec
        } else {
            0
        };
        
        let mut message_count = 0u64;
        let start_time = Instant::now();
        
        loop {
            for msg in &messages {
                let msg_start = Instant::now();
                
                // Apply to order book
                if let Err(e) = self.apply_message(&msg).await {
                    debug!("Failed to apply message: {}", e);
                    self.metrics.messages_failed.inc();
                } else {
                    self.metrics.messages_processed.inc();
                }
                
                let latency_ms = msg_start.elapsed().as_secs_f64() * 1000.0;
                self.metrics.processing_latency.observe(latency_ms);
                
                // Broadcast to TCP clients
                if let Ok(json_bytes) = msg.to_bytes() {
                    let _ = self.broadcast_tx.send(Arc::new(json_bytes));
                }
                
                message_count += 1;
                
                // Rate limiting
                if delay_micros > 0 {
                    sleep(Duration::from_micros(delay_micros)).await;
                }
                
                // Log progress
                if message_count % 10000 == 0 {
                    let elapsed = start_time.elapsed().as_secs_f64();
                    let rate = message_count as f64 / elapsed;
                    info!("Processed {} messages ({:.0} msg/sec)", message_count, rate);
                }
            }
            
            info!("Completed streaming {} messages, restarting...", total_messages);
        }
    }
    
    /// Apply message to order book
    async fn apply_message(&self, msg: &MboMessage) -> Result<(), Box<dyn std::error::Error>> {
        let mut book = self.orderbook.write();
        
        match msg.action {
            OrderAction::Add => {
                book.add_order(
                    msg.order_id.clone(),
                    msg.price,
                    msg.quantity,
                    msg.side,
                )?;
            }
            OrderAction::Modify => {
                book.modify_order(&msg.order_id, msg.quantity)?;
            }
            OrderAction::Delete => {
                book.delete_order(&msg.order_id)?;
            }
            OrderAction::Execute => {
                book.execute_order(&msg.order_id, msg.quantity)?;
            }
        }
        
        Ok(())
    }
    
    /// Handle individual client connection
    async fn handle_client(&self, mut socket: TcpStream) -> anyhow::Result<()> {
        let mut rx = self.broadcast_tx.subscribe();
        
        while let Ok(msg_bytes) = rx.recv().await {
            // Add newline delimiter for easy parsing
            let mut data = (*msg_bytes).clone();
            data.push(b'\n');
            
            match socket.write_all(&data).await {
                Ok(_) => {
                    self.metrics.bytes_sent.inc_by(data.len() as f64);
                }
                Err(_) => {
                    // Client disconnected
                    break;
                }
            }
        }
        
        Ok(())
    }
    
    /// Generate sample MBO data for testing
    async fn generate_sample_data(&self, path: &str) -> anyhow::Result<()> {
        use std::io::Write;
        
        info!("Generating sample MBO data...");
        
        let mut file = std::fs::File::create(path)?;
        
        // Generate 100k sample messages
        let symbols = vec!["AAPL", "GOOGL", "MSFT", "AMZN", "TSLA"];
        let mut order_counter = 0;
        
        for i in 0..100000 {
            let symbol = symbols[i % symbols.len()];
            let timestamp = 1700000000000000u64 + (i as u64 * 1000);
            
            let action = match i % 10 {
                0..=6 => "ADD",
                7..=8 => "DELETE",
                _ => "EXECUTE",
            };
            
            let price = 100.0 + ((i % 100) as f64) * 0.5;
            let quantity = 100 + (i % 500) as i64;
            let side = if i % 2 == 0 { "BID" } else { "ASK" };
            
            order_counter += 1;
            let order_id = format!("order_{}", order_counter);
            
            writeln!(
                file,
                "{},{},{},{},{},{},{}",
                timestamp, symbol, action, order_id, price, quantity, side
            )?;
        }
        
        info!("Generated 100k sample messages at {}", path);
        Ok(())
    }
}


