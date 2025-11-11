//! Convert DBN file to JSON format for the deliverable
//!
//! Usage: cargo run --bin dbn_to_json -- <input.dbn> <output.json>

use order_flux::dbn_parser::DbnParser;
use order_flux::order_book::{OrderBook, Side, OrderAction};
use std::env;
use std::fs::File;
use std::io::Write;

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = env::args().collect();
    
    if args.len() < 3 {
        eprintln!("Usage: {} <input.dbn> <output.json>", args[0]);
        eprintln!("\nThis tool reconstructs the order book from a DBN file and outputs it as JSON.");
        std::process::exit(1);
    }
    
    let input_path = &args[1];
    let output_path = &args[2];
    
    println!("Parsing DBN file: {}", input_path);
    
    // Parse DBN file
    let parser = DbnParser::new(input_path.to_string());
    let messages = parser.parse()?;
    
    println!("Parsed {} messages", messages.len());
    println!("Reconstructing order book...");
    
    // Reconstruct order book
    let mut book = OrderBook::new("DEFAULT".to_string());
    let mut processed = 0;
    let mut failed = 0;
    
    for msg in &messages {
        let result = match msg.action {
            OrderAction::Add => {
                book.add_order(
                    msg.order_id.clone(),
                    msg.price,
                    msg.quantity,
                    msg.side,
                )
            }
            OrderAction::Modify => {
                book.modify_order(&msg.order_id, msg.quantity)
            }
            OrderAction::Delete => {
                book.delete_order(&msg.order_id)
            }
            OrderAction::Execute => {
                book.execute_order(&msg.order_id, msg.quantity)
            }
        };
        
        if result.is_ok() {
            processed += 1;
        } else {
            failed += 1;
        }
    }
    
    println!("Processed: {}, Failed: {}", processed, failed);
    println!("Final order book:");
    println!("  - Active orders: {}", book.order_count());
    println!("  - Best bid: {:?}", book.get_best_bid());
    println!("  - Best ask: {:?}", book.get_best_ask());
    println!("  - Spread: {:?}", book.get_spread());
    
    // Get full depth snapshot
    let snapshot = book.get_depth(100);
    
    // Serialize to JSON
    let json = serde_json::to_string_pretty(&snapshot)?;
    
    // Write to file
    let mut file = File::create(output_path)?;
    file.write_all(json.as_bytes())?;
    
    println!("\nOrder book saved to: {}", output_path);
    println!("Bid levels: {}", snapshot.bids.len());
    println!("Ask levels: {}", snapshot.asks.len());
    
    // Validate invariants
    match book.validate_invariants() {
        Ok(_) => println!("\n✓ Order book invariants validated successfully"),
        Err(violations) => {
            println!("\n✗ Order book invariants violated:");
            for violation in violations {
                println!("  - {}", violation);
            }
        }
    }
    
    Ok(())
}

