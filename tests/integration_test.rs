//! Integration tests for order book correctness and invariants

use order_flux::order_book::{OrderBook, Side, OrderBookError};

#[test]
fn test_add_order_basic() {
    let mut book = OrderBook::new("TEST".to_string());
    
    assert!(book.add_order("order1".to_string(), 100.0, 10, Side::Bid).is_ok());
    assert_eq!(book.order_count(), 1);
    
    // Duplicate order should fail
    assert!(matches!(
        book.add_order("order1".to_string(), 100.0, 10, Side::Bid),
        Err(OrderBookError::DuplicateOrderId(_))
    ));
}

#[test]
fn test_price_time_priority() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Add orders at same price, different times
    book.add_order("order1".to_string(), 100.0, 10, Side::Bid).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1));
    book.add_order("order2".to_string(), 100.0, 20, Side::Bid).unwrap();
    
    let snapshot = book.get_depth(10);
    assert_eq!(snapshot.bids.len(), 1);
    assert_eq!(snapshot.bids[0].quantity, 30); // Both orders aggregated
    assert_eq!(snapshot.bids[0].orders, 2); // Two separate orders
}

#[test]
fn test_best_bid_ask_ordering() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Add bids - best bid should be highest price
    book.add_order("bid1".to_string(), 99.0, 10, Side::Bid).unwrap();
    book.add_order("bid2".to_string(), 100.0, 20, Side::Bid).unwrap();
    book.add_order("bid3".to_string(), 98.0, 15, Side::Bid).unwrap();
    
    // Add asks - best ask should be lowest price
    book.add_order("ask1".to_string(), 102.0, 25, Side::Ask).unwrap();
    book.add_order("ask2".to_string(), 101.0, 15, Side::Ask).unwrap();
    book.add_order("ask3".to_string(), 103.0, 30, Side::Ask).unwrap();
    
    assert_eq!(book.get_best_bid(), Some((100.0, 20)));
    assert_eq!(book.get_best_ask(), Some((101.0, 15)));
    assert_eq!(book.get_spread(), Some(1.0));
}

#[test]
fn test_order_execution_partial() {
    let mut book = OrderBook::new("TEST".to_string());
    
    book.add_order("order1".to_string(), 100.0, 50, Side::Bid).unwrap();
    
    // Partial execution
    book.execute_order("order1", 30).unwrap();
    
    let (_, qty) = book.get_best_bid().unwrap();
    assert_eq!(qty, 20);
    assert_eq!(book.order_count(), 1);
}

#[test]
fn test_order_execution_full() {
    let mut book = OrderBook::new("TEST".to_string());
    
    book.add_order("order1".to_string(), 100.0, 50, Side::Bid).unwrap();
    
    // Full execution
    book.execute_order("order1", 50).unwrap();
    
    assert!(book.get_best_bid().is_none());
    assert_eq!(book.order_count(), 0);
}

#[test]
fn test_modify_order_loses_priority() {
    let mut book = OrderBook::new("TEST".to_string());
    
    book.add_order("order1".to_string(), 100.0, 10, Side::Bid).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1));
    book.add_order("order2".to_string(), 100.0, 20, Side::Bid).unwrap();
    
    // Modify order1 - it should lose time priority
    book.modify_order("order1", 15).unwrap();
    
    let snapshot = book.get_depth(10);
    assert_eq!(snapshot.bids[0].quantity, 35); // 20 + 15
}

#[test]
fn test_delete_order() {
    let mut book = OrderBook::new("TEST".to_string());
    
    book.add_order("order1".to_string(), 100.0, 10, Side::Bid).unwrap();
    book.add_order("order2".to_string(), 99.0, 20, Side::Bid).unwrap();
    
    assert_eq!(book.order_count(), 2);
    
    book.delete_order("order1").unwrap();
    assert_eq!(book.order_count(), 1);
    assert_eq!(book.get_best_bid(), Some((99.0, 20)));
    
    // Deleting non-existent order should fail
    assert!(matches!(
        book.delete_order("order999"),
        Err(OrderBookError::OrderNotFound(_))
    ));
}

#[test]
fn test_invalid_quantities() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Zero quantity should fail
    assert!(matches!(
        book.add_order("order1".to_string(), 100.0, 0, Side::Bid),
        Err(OrderBookError::InvalidQuantity(_))
    ));
    
    // Negative quantity should fail
    assert!(matches!(
        book.add_order("order2".to_string(), 100.0, -10, Side::Bid),
        Err(OrderBookError::InvalidQuantity(_))
    ));
}

#[test]
fn test_invalid_prices() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Zero price should fail
    assert!(matches!(
        book.add_order("order1".to_string(), 0.0, 10, Side::Bid),
        Err(OrderBookError::InvalidPrice(_))
    ));
    
    // Negative price should fail
    assert!(matches!(
        book.add_order("order2".to_string(), -100.0, 10, Side::Bid),
        Err(OrderBookError::InvalidPrice(_))
    ));
}

#[test]
fn test_depth_levels() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Add multiple price levels
    for i in 0..20 {
        book.add_order(
            format!("bid{}", i),
            100.0 - (i as f64),
            10,
            Side::Bid
        ).unwrap();
        
        book.add_order(
            format!("ask{}", i),
            101.0 + (i as f64),
            10,
            Side::Ask
        ).unwrap();
    }
    
    // Request only top 5 levels
    let snapshot = book.get_depth(5);
    assert_eq!(snapshot.bids.len(), 5);
    assert_eq!(snapshot.asks.len(), 5);
    
    // Verify bids are in descending order
    for i in 0..snapshot.bids.len() - 1 {
        assert!(snapshot.bids[i].price > snapshot.bids[i + 1].price);
    }
    
    // Verify asks are in ascending order
    for i in 0..snapshot.asks.len() - 1 {
        assert!(snapshot.asks[i].price < snapshot.asks[i + 1].price);
    }
}

#[test]
fn test_invariants_maintained() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Perform various operations
    book.add_order("order1".to_string(), 100.0, 10, Side::Bid).unwrap();
    book.add_order("order2".to_string(), 101.0, 20, Side::Ask).unwrap();
    book.add_order("order3".to_string(), 99.0, 15, Side::Bid).unwrap();
    
    book.modify_order("order1", 12).unwrap();
    book.execute_order("order2", 5).unwrap();
    book.delete_order("order3").unwrap();
    
    // Invariants should still hold
    assert!(book.validate_invariants().is_ok());
}

#[test]
fn test_crossed_book() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Add non-crossed book (bid < ask)
    book.add_order("bid1".to_string(), 99.0, 10, Side::Bid).unwrap();
    book.add_order("ask1".to_string(), 101.0, 10, Side::Ask).unwrap();
    
    let spread = book.get_spread().unwrap();
    assert!(spread > 0.0);
    
    // Note: In a real system, crossed books would trigger matching.
    // This implementation doesn't handle matching, only reconstruction.
}

#[test]
fn test_empty_book() {
    let book = OrderBook::new("TEST".to_string());
    
    assert!(book.get_best_bid().is_none());
    assert!(book.get_best_ask().is_none());
    assert!(book.get_spread().is_none());
    
    let snapshot = book.get_depth(10);
    assert_eq!(snapshot.bids.len(), 0);
    assert_eq!(snapshot.asks.len(), 0);
}

#[test]
fn test_high_volume_stress() {
    let mut book = OrderBook::new("TEST".to_string());
    
    // Add 10k orders
    for i in 0..10000 {
        let side = if i % 2 == 0 { Side::Bid } else { Side::Ask };
        let price = if side == Side::Bid {
            100.0 - ((i / 2) as f64) * 0.01
        } else {
            100.0 + ((i / 2) as f64) * 0.01
        };
        
        book.add_order(
            format!("order{}", i),
            price,
            10,
            side
        ).unwrap();
    }
    
    assert_eq!(book.order_count(), 10000);
    assert!(book.validate_invariants().is_ok());
    
    // Delete half the orders
    for i in (0..10000).step_by(2) {
        book.delete_order(&format!("order{}", i)).unwrap();
    }
    
    assert_eq!(book.order_count(), 5000);
    assert!(book.validate_invariants().is_ok());
}

#[test]
fn test_concurrent_access() {
    use std::sync::Arc;
    use parking_lot::RwLock;
    use std::thread;
    
    let book = Arc::new(RwLock::new(OrderBook::new("TEST".to_string())));
    
    let mut handles = vec![];
    
    // Spawn 10 threads adding orders
    for i in 0..10 {
        let book_clone = book.clone();
        let handle = thread::spawn(move || {
            for j in 0..100 {
                let order_id = format!("order_{}_{}", i, j);
                let price = 100.0 + (j as f64) * 0.1;
                let side = if i % 2 == 0 { Side::Bid } else { Side::Ask };
                
                let mut b = book_clone.write();
                let _ = b.add_order(order_id, price, 10, side);
            }
        });
        handles.push(handle);
    }
    
    for handle in handles {
        handle.join().unwrap();
    }
    
    let final_book = book.read();
    assert_eq!(final_book.order_count(), 1000);
    assert!(final_book.validate_invariants().is_ok());
}

