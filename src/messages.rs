//! Message types for MBO (Market By Order) data processing

use serde::{Deserialize, Serialize};
use crate::order_book::{OrderAction, Side};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MessageError {
    #[error("Failed to parse message: {0}")]
    ParseError(String),
    
    #[error("Invalid message format")]
    InvalidFormat,
    
    #[error("Missing required field: {0}")]
    MissingField(String),
}

/// MBO Message representing a single order book event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MboMessage {
    pub timestamp: u64,
    pub symbol: String,
    pub action: OrderAction,
    pub order_id: String,
    pub price: f64,
    pub quantity: i64,
    pub side: Side,
}

impl MboMessage {
    /// Parse from CSV line
    /// Expected format: timestamp,symbol,action,order_id,price,quantity,side
    pub fn from_csv(line: &str) -> Result<Self, MessageError> {
        let parts: Vec<&str> = line.split(',').collect();
        
        if parts.len() < 7 {
            return Err(MessageError::InvalidFormat);
        }
        
        let timestamp = parts[0].parse::<u64>()
            .map_err(|e| MessageError::ParseError(format!("timestamp: {}", e)))?;
        
        let symbol = parts[1].to_string();
        
        let action = match parts[2].to_uppercase().as_str() {
            "ADD" | "A" => OrderAction::Add,
            "MODIFY" | "M" => OrderAction::Modify,
            "DELETE" | "D" | "CANCEL" | "C" => OrderAction::Delete,
            "EXECUTE" | "E" | "FILL" | "F" => OrderAction::Execute,
            _ => return Err(MessageError::ParseError(format!("Invalid action: {}", parts[2]))),
        };
        
        let order_id = parts[3].to_string();
        
        let price = parts[4].parse::<f64>()
            .map_err(|e| MessageError::ParseError(format!("price: {}", e)))?;
        
        let quantity = parts[5].parse::<i64>()
            .map_err(|e| MessageError::ParseError(format!("quantity: {}", e)))?;
        
        let side = match parts[6].to_uppercase().trim() {
            "BID" | "B" | "BUY" => Side::Bid,
            "ASK" | "A" | "SELL" => Side::Ask,
            _ => return Err(MessageError::ParseError(format!("Invalid side: {}", parts[6]))),
        };
        
        Ok(Self {
            timestamp,
            symbol,
            action,
            order_id,
            price,
            quantity,
            side,
        })
    }
    
    /// Parse from JSON
    pub fn from_json(json: &str) -> Result<Self, MessageError> {
        serde_json::from_str(json)
            .map_err(|e| MessageError::ParseError(e.to_string()))
    }
    
    /// Serialize to JSON
    pub fn to_json(&self) -> Result<String, MessageError> {
        serde_json::to_string(self)
            .map_err(|e| MessageError::ParseError(e.to_string()))
    }
    
    /// Serialize to bytes (JSON)
    pub fn to_bytes(&self) -> Result<Vec<u8>, MessageError> {
        serde_json::to_vec(self)
            .map_err(|e| MessageError::ParseError(e.to_string()))
    }
}

/// Message for WebSocket clients (includes sequence number)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientMessage {
    pub sequence: u64,
    #[serde(flatten)]
    pub message: MboMessage,
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_parse_csv() {
        let csv = "1234567890,AAPL,ADD,order123,150.50,100,BID";
        let msg = MboMessage::from_csv(csv).unwrap();
        
        assert_eq!(msg.timestamp, 1234567890);
        assert_eq!(msg.symbol, "AAPL");
        assert_eq!(msg.order_id, "order123");
        assert_eq!(msg.price, 150.50);
        assert_eq!(msg.quantity, 100);
    }
    
    #[test]
    fn test_parse_json() {
        let json = r#"{
            "timestamp": 1234567890,
            "symbol": "AAPL",
            "action": "Add",
            "order_id": "order123",
            "price": 150.50,
            "quantity": 100,
            "side": "Bid"
        }"#;
        
        let msg = MboMessage::from_json(json).unwrap();
        assert_eq!(msg.order_id, "order123");
    }
}


