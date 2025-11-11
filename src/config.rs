//! Configuration management

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_tcp_host")]
    pub tcp_host: String,
    
    #[serde(default = "default_tcp_port")]
    pub tcp_port: u16,
    
    #[serde(default = "default_ws_host")]
    pub ws_host: String,
    
    #[serde(default = "default_ws_port")]
    pub ws_port: u16,
    
    #[serde(default = "default_metrics_port")]
    pub metrics_port: u16,
    
    #[serde(default = "default_target_msg_per_sec")]
    pub target_msg_per_sec: u64,
    
    #[serde(default = "default_max_concurrent_clients")]
    pub max_concurrent_clients: usize,
    
    #[serde(default = "default_enable_metrics")]
    pub enable_metrics: bool,
}

fn default_tcp_host() -> String {
    "0.0.0.0".to_string()
}

fn default_tcp_port() -> u16 {
    9000
}

fn default_ws_host() -> String {
    "0.0.0.0".to_string()
}

fn default_ws_port() -> u16 {
    8000
}

fn default_metrics_port() -> u16 {
    9090
}

fn default_target_msg_per_sec() -> u64 {
    100000
}

fn default_max_concurrent_clients() -> usize {
    100
}

fn default_enable_metrics() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Self {
            tcp_host: default_tcp_host(),
            tcp_port: default_tcp_port(),
            ws_host: default_ws_host(),
            ws_port: default_ws_port(),
            metrics_port: default_metrics_port(),
            target_msg_per_sec: default_target_msg_per_sec(),
            max_concurrent_clients: default_max_concurrent_clients(),
            enable_metrics: default_enable_metrics(),
        }
    }
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        dotenv::dotenv().ok();
        
        let mut config = Config::default();
        
        if let Ok(host) = std::env::var("TCP_HOST") {
            config.tcp_host = host;
        }
        
        if let Ok(port) = std::env::var("TCP_PORT") {
            config.tcp_port = port.parse()?;
        }
        
        if let Ok(host) = std::env::var("WS_HOST") {
            config.ws_host = host;
        }
        
        if let Ok(port) = std::env::var("WS_PORT") {
            config.ws_port = port.parse()?;
        }
        
        if let Ok(port) = std::env::var("METRICS_PORT") {
            config.metrics_port = port.parse()?;
        }
        
        if let Ok(rate) = std::env::var("TARGET_MSG_PER_SEC") {
            config.target_msg_per_sec = rate.parse()?;
        }
        
        if let Ok(clients) = std::env::var("MAX_CONCURRENT_CLIENTS") {
            config.max_concurrent_clients = clients.parse()?;
        }
        
        if let Ok(enable) = std::env::var("ENABLE_METRICS") {
            config.enable_metrics = enable.parse().unwrap_or(true);
        }
        
        Ok(config)
    }
}


