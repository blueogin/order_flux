//! DBN (Databento) file parser for MBO data
//!
//! Parses Databento Binary Encoding format containing Market By Order data

use dbn::decode::{DbnDecoder, DbnMetadata, DecodeRecordRef};
use dbn::RecordRef;
use dbn::MboMsg;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use tracing::{info, warn};
use crate::messages::MboMessage;
use crate::order_book::{OrderAction, Side};

pub struct DbnParser {
    file_path: String,
}

impl DbnParser {
    pub fn new(file_path: String) -> Self {
        Self { file_path }
    }
    
    /// Parse DBN file and convert to our internal MboMessage format
    pub fn parse(&self) -> anyhow::Result<Vec<MboMessage>> {
        info!("Parsing DBN file: {}", self.file_path);
        
        let path = Path::new(&self.file_path);
        if !path.exists() {
            return Err(anyhow::anyhow!("DBN file not found: {}", self.file_path));
        }
        
        let file = File::open(path)?;
        let reader = BufReader::new(file);
        
        let mut decoder = DbnDecoder::new(reader)?;
        let metadata = decoder.metadata().clone();
        
        info!("DBN Metadata: schema={}, dataset={}", 
              metadata.schema.as_ref().map(|s| s.as_str()).unwrap_or("unknown"),
              metadata.dataset);
        
        let mut messages = Vec::new();
        let mut record_count = 0;
        
        while let Some(record_ref) = decoder.decode_record_ref()? {
            record_count += 1;
            
            if let Some(msg) = self.convert_record(record_ref, &metadata)? {
                messages.push(msg);
            }
            
            if record_count % 10000 == 0 {
                info!("Parsed {} records, converted {} messages", record_count, messages.len());
            }
        }
        
        info!("Successfully parsed {} records into {} messages", record_count, messages.len());
        Ok(messages)
    }
    
    /// Convert DBN record to MboMessage
    fn convert_record(
        &self,
        record_ref: RecordRef,
        metadata: &dbn::Metadata,
    ) -> anyhow::Result<Option<MboMessage>> {
        match record_ref {
            RecordRef::Mbo(mbo) => {
                self.convert_mbo_message(mbo, metadata)
            }
            _ => {
                // Skip non-MBO records
                Ok(None)
            }
        }
    }
    
    /// Convert MBO message from DBN format
    fn convert_mbo_message(
        &self,
        mbo: &MboMsg,
        metadata: &dbn::Metadata,
    ) -> anyhow::Result<Option<MboMessage>> {
        // Extract symbol from metadata
        let symbol = metadata.symbols
            .first()
            .and_then(|s| s.split('\t').next())
            .unwrap_or("UNKNOWN")
            .to_string();
        
        // Convert action (i8 to u8 to char)
        let action = match (mbo.action as u8) as char {
            'A' => OrderAction::Add,
            'M' => OrderAction::Modify,
            'C' | 'D' => OrderAction::Delete,
            'F' | 'E' => OrderAction::Execute,
            _ => {
                warn!("Unknown action: {}", mbo.action);
                return Ok(None);
            }
        };
        
        // Convert side (i8 to u8 to char)
        let side = match (mbo.side as u8) as char {
            'B' => Side::Bid,
            'A' | 'S' => Side::Ask,
            _ => {
                warn!("Unknown side: {}", mbo.side);
                return Ok(None);
            }
        };
        
        // Convert price (DBN stores prices as integers with fixed precision)
        // The price is typically in fixed-point format (e.g., 1e-9 multiplier)
        let price = mbo.price as f64 / 1_000_000_000.0;
        
        // Quantity
        let quantity = mbo.size as i64;
        
        // Timestamp (nanoseconds)
        let timestamp = mbo.ts_recv;
        
        // Order ID
        let order_id = mbo.order_id.to_string();
        
        Ok(Some(MboMessage {
            timestamp,
            symbol,
            action,
            order_id,
            price,
            quantity,
            side,
        }))
    }
    
    /// Convert DBN file to CSV for debugging/analysis
    pub fn to_csv(&self, output_path: &str) -> anyhow::Result<()> {
        use std::io::Write;
        
        info!("Converting DBN to CSV: {} -> {}", self.file_path, output_path);
        
        let messages = self.parse()?;
        let mut file = File::create(output_path)?;
        
        // Write header
        writeln!(file, "timestamp,symbol,action,order_id,price,quantity,side")?;
        
        for msg in &messages {
            let action_str = match msg.action {
                OrderAction::Add => "ADD",
                OrderAction::Modify => "MODIFY",
                OrderAction::Delete => "DELETE",
                OrderAction::Execute => "EXECUTE",
            };
            
            let side_str = match msg.side {
                Side::Bid => "BID",
                Side::Ask => "ASK",
            };
            
            writeln!(
                file,
                "{},{},{},{},{},{},{}",
                msg.timestamp,
                msg.symbol,
                action_str,
                msg.order_id,
                msg.price,
                msg.quantity,
                side_str
            )?;
        }
        
        info!("Successfully converted {} messages to CSV", messages.len());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    #[ignore] // Run with actual DBN file
    fn test_parse_dbn_file() {
        let parser = DbnParser::new("./data/CLX5_mbo (2).dbn".to_string());
        match parser.parse() {
            Ok(messages) => {
                assert!(!messages.is_empty());
                println!("Parsed {} messages", messages.len());
            }
            Err(e) => {
                eprintln!("Failed to parse: {}", e);
            }
        }
    }
}

