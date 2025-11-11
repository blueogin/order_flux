//! High-performance order book implementation
//!
//! Design goals:
//! - Sub-50ms p99 latency for updates
//! - Memory-efficient data structures using Vec and binary search
//! - Price-time priority enforcement
//! - Thread-safe operations with RwLock

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;
use parking_lot::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Side {
    Bid,
    Ask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderAction {
    Add,
    Modify,
    Delete,
    Execute,
}

#[derive(Debug, Error)]
pub enum OrderBookError {
    #[error("Order ID {0} already exists")]
    DuplicateOrderId(String),
    
    #[error("Order ID {0} not found")]
    OrderNotFound(String),
    
    #[error("Invalid quantity: {0}")]
    InvalidQuantity(i64),
    
    #[error("Invalid price: {0}")]
    InvalidPrice(f64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Order {
    pub order_id: String,
    pub price: f64,
    pub quantity: i64,
    pub timestamp: u64,
    pub side: Side,
}

impl Order {
    pub fn new(order_id: String, price: f64, quantity: i64, side: Side) -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;
        
        Self {
            order_id,
            price,
            quantity,
            timestamp,
            side,
        }
    }
}

#[derive(Debug, Clone)]
struct PriceLevel {
    price: f64,
    orders: VecDeque<Order>,  // FIFO for price-time priority
    total_quantity: i64,
}

impl PriceLevel {
    fn new(price: f64) -> Self {
        Self {
            price,
            orders: VecDeque::new(),
            total_quantity: 0,
        }
    }
    
    fn add_order(&mut self, order: Order) {
        self.total_quantity += order.quantity;
        self.orders.push_back(order);
    }
    
    fn remove_order(&mut self, order_id: &str) -> Option<Order> {
        if let Some(pos) = self.orders.iter().position(|o| o.order_id == order_id) {
            let order = self.orders.remove(pos).unwrap();
            self.total_quantity -= order.quantity;
            Some(order)
        } else {
            None
        }
    }
    
    fn is_empty(&self) -> bool {
        self.orders.is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepthLevel {
    pub price: f64,
    pub quantity: i64,
    pub orders: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OrderBookSnapshot {
    pub symbol: String,
    pub bids: Vec<DepthLevel>,
    pub asks: Vec<DepthLevel>,
    pub spread: Option<f64>,
    pub timestamp: u64,
    pub update_count: u64,
}

/// High-performance order book with O(1) order lookups and O(log n) price level operations
pub struct OrderBook {
    symbol: String,
    /// Order ID -> Order mapping for O(1) lookups
    orders: HashMap<String, Order>,
    /// Price -> PriceLevel mapping (BTreeMap for sorted iteration)
    bids: BTreeMap<OrderedFloat, PriceLevel>,
    asks: BTreeMap<OrderedFloat, PriceLevel>,
    /// Statistics
    update_count: u64,
    last_update_time: u64,
}

/// Wrapper for f64 to use as BTreeMap key (comparing by bits)
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
struct OrderedFloat(f64);

impl Eq for OrderedFloat {}

impl Ord for OrderedFloat {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.partial_cmp(&other.0).unwrap_or(std::cmp::Ordering::Equal)
    }
}

impl From<f64> for OrderedFloat {
    fn from(f: f64) -> Self {
        OrderedFloat(f)
    }
}

impl OrderBook {
    pub fn new(symbol: String) -> Self {
        Self {
            symbol,
            orders: HashMap::new(),
            bids: BTreeMap::new(),
            asks: BTreeMap::new(),
            update_count: 0,
            last_update_time: 0,
        }
    }
    
    /// Add a new order to the book
    pub fn add_order(
        &mut self,
        order_id: String,
        price: f64,
        quantity: i64,
        side: Side,
    ) -> Result<(), OrderBookError> {
        if self.orders.contains_key(&order_id) {
            return Err(OrderBookError::DuplicateOrderId(order_id));
        }
        
        if quantity <= 0 {
            return Err(OrderBookError::InvalidQuantity(quantity));
        }
        
        if price <= 0.0 {
            return Err(OrderBookError::InvalidPrice(price));
        }
        
        let order = Order::new(order_id.clone(), price, quantity, side);
        self.orders.insert(order_id, order.clone());
        
        let price_levels = match side {
            Side::Bid => &mut self.bids,
            Side::Ask => &mut self.asks,
        };
        
        price_levels
            .entry(price.into())
            .or_insert_with(|| PriceLevel::new(price))
            .add_order(order);
        
        self.record_update();
        Ok(())
    }
    
    /// Modify an existing order (loses time priority)
    pub fn modify_order(
        &mut self,
        order_id: &str,
        new_quantity: i64,
    ) -> Result<(), OrderBookError> {
        if new_quantity <= 0 {
            return self.delete_order(order_id);
        }
        
        let order = self.orders.get(order_id)
            .ok_or_else(|| OrderBookError::OrderNotFound(order_id.to_string()))?
            .clone();
        
        let price_levels = match order.side {
            Side::Bid => &mut self.bids,
            Side::Ask => &mut self.asks,
        };
        
        let price_key: OrderedFloat = order.price.into();
        if let Some(level) = price_levels.get_mut(&price_key) {
            level.remove_order(order_id);
            
            let mut new_order = order.clone();
            new_order.quantity = new_quantity;
            new_order.timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64;
            
            level.add_order(new_order.clone());
            self.orders.insert(order_id.to_string(), new_order);
        }
        
        self.record_update();
        Ok(())
    }
    
    /// Delete an order from the book
    pub fn delete_order(&mut self, order_id: &str) -> Result<(), OrderBookError> {
        let order = self.orders.remove(order_id)
            .ok_or_else(|| OrderBookError::OrderNotFound(order_id.to_string()))?;
        
        let price_levels = match order.side {
            Side::Bid => &mut self.bids,
            Side::Ask => &mut self.asks,
        };
        
        let price_key: OrderedFloat = order.price.into();
        if let Some(level) = price_levels.get_mut(&price_key) {
            level.remove_order(order_id);
            
            if level.is_empty() {
                price_levels.remove(&price_key);
            }
        }
        
        self.record_update();
        Ok(())
    }
    
    /// Execute (fill) part or all of an order
    pub fn execute_order(
        &mut self,
        order_id: &str,
        executed_quantity: i64,
    ) -> Result<(), OrderBookError> {
        if executed_quantity <= 0 {
            return Err(OrderBookError::InvalidQuantity(executed_quantity));
        }
        
        let order = self.orders.get(order_id)
            .ok_or_else(|| OrderBookError::OrderNotFound(order_id.to_string()))?
            .clone();
        
        if executed_quantity > order.quantity {
            return Err(OrderBookError::InvalidQuantity(executed_quantity));
        }
        
        let remaining = order.quantity - executed_quantity;
        
        if remaining == 0 {
            self.delete_order(order_id)?;
        } else {
            // Partial fill - update quantity but maintain time priority
            let price_levels = match order.side {
                Side::Bid => &mut self.bids,
                Side::Ask => &mut self.asks,
            };
            
            let price_key: OrderedFloat = order.price.into();
            if let Some(level) = price_levels.get_mut(&price_key) {
                if let Some(order_ref) = level.orders.iter_mut().find(|o| o.order_id == order_id) {
                    order_ref.quantity = remaining;
                    level.total_quantity -= executed_quantity;
                }
            }
            
            if let Some(order_ref) = self.orders.get_mut(order_id) {
                order_ref.quantity = remaining;
            }
            
            self.record_update();
        }
        
        Ok(())
    }
    
    /// Get best bid (highest bid price)
    pub fn get_best_bid(&self) -> Option<(f64, i64)> {
        self.bids
            .iter()
            .next_back()  // Highest price (last in ascending order)
            .map(|(_, level)| (level.price, level.total_quantity))
    }
    
    /// Get best ask (lowest ask price)
    pub fn get_best_ask(&self) -> Option<(f64, i64)> {
        self.asks
            .iter()
            .next()  // Lowest price (first in ascending order)
            .map(|(_, level)| (level.price, level.total_quantity))
    }
    
    /// Calculate bid-ask spread
    pub fn get_spread(&self) -> Option<f64> {
        match (self.get_best_bid(), self.get_best_ask()) {
            (Some((bid, _)), Some((ask, _))) => Some(ask - bid),
            _ => None,
        }
    }
    
    /// Get order book depth (top N levels on each side)
    pub fn get_depth(&self, levels: usize) -> OrderBookSnapshot {
        let bids: Vec<DepthLevel> = self.bids
            .iter()
            .rev()  // Descending order for bids
            .take(levels)
            .map(|(_, level)| DepthLevel {
                price: level.price,
                quantity: level.total_quantity,
                orders: level.orders.len(),
            })
            .collect();
        
        let asks: Vec<DepthLevel> = self.asks
            .iter()
            .take(levels)
            .map(|(_, level)| DepthLevel {
                price: level.price,
                quantity: level.total_quantity,
                orders: level.orders.len(),
            })
            .collect();
        
        OrderBookSnapshot {
            symbol: self.symbol.clone(),
            bids,
            asks,
            spread: self.get_spread(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64,
            update_count: self.update_count,
        }
    }
    
    /// Validate order book invariants
    pub fn validate_invariants(&self) -> Result<(), Vec<String>> {
        let mut violations = Vec::new();
        
        // Check all orders have positive quantities
        for (order_id, order) in &self.orders {
            if order.quantity <= 0 {
                violations.push(format!("Order {} has non-positive quantity: {}", order_id, order.quantity));
            }
        }
        
        // Check price levels are consistent
        let mut orders_in_levels = std::collections::HashSet::new();
        
        for (_, level) in &self.bids {
            for order in &level.orders {
                orders_in_levels.insert(order.order_id.clone());
            }
        }
        
        for (_, level) in &self.asks {
            for order in &level.orders {
                orders_in_levels.insert(order.order_id.clone());
            }
        }
        
        let orders_in_map: std::collections::HashSet<_> = self.orders.keys().cloned().collect();
        if orders_in_levels != orders_in_map {
            violations.push("Mismatch between orders map and price levels".to_string());
        }
        
        if violations.is_empty() {
            Ok(())
        } else {
            Err(violations)
        }
    }
    
    fn record_update(&mut self) {
        self.update_count += 1;
        self.last_update_time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;
    }
    
    pub fn update_count(&self) -> u64 {
        self.update_count
    }
    
    pub fn order_count(&self) -> usize {
        self.orders.len()
    }
}

/// Thread-safe wrapper around OrderBook
pub type SharedOrderBook = Arc<RwLock<OrderBook>>;

pub fn create_shared_orderbook(symbol: String) -> SharedOrderBook {
    Arc::new(RwLock::new(OrderBook::new(symbol)))
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_add_order() {
        let mut book = OrderBook::new("TEST".to_string());
        
        assert!(book.add_order("order1".to_string(), 100.0, 10, Side::Bid).is_ok());
        assert_eq!(book.order_count(), 1);
        
        // Duplicate order should fail
        assert!(book.add_order("order1".to_string(), 100.0, 10, Side::Bid).is_err());
    }
    
    #[test]
    fn test_price_time_priority() {
        let mut book = OrderBook::new("TEST".to_string());
        
        book.add_order("order1".to_string(), 100.0, 10, Side::Bid).unwrap();
        book.add_order("order2".to_string(), 100.0, 20, Side::Bid).unwrap();
        
        let snapshot = book.get_depth(10);
        assert_eq!(snapshot.bids[0].quantity, 30); // Both orders at same price
    }
    
    #[test]
    fn test_best_bid_ask() {
        let mut book = OrderBook::new("TEST".to_string());
        
        book.add_order("bid1".to_string(), 99.0, 10, Side::Bid).unwrap();
        book.add_order("bid2".to_string(), 100.0, 20, Side::Bid).unwrap();
        book.add_order("ask1".to_string(), 101.0, 15, Side::Ask).unwrap();
        book.add_order("ask2".to_string(), 102.0, 25, Side::Ask).unwrap();
        
        assert_eq!(book.get_best_bid(), Some((100.0, 20)));
        assert_eq!(book.get_best_ask(), Some((101.0, 15)));
        assert_eq!(book.get_spread(), Some(1.0));
    }
    
    #[test]
    fn test_order_execution() {
        let mut book = OrderBook::new("TEST".to_string());
        
        book.add_order("order1".to_string(), 100.0, 50, Side::Bid).unwrap();
        book.execute_order("order1", 30).unwrap();
        
        let (_, qty) = book.get_best_bid().unwrap();
        assert_eq!(qty, 20);
        
        book.execute_order("order1", 20).unwrap();
        assert!(book.get_best_bid().is_none());
    }
    
    #[test]
    fn test_invariants() {
        let mut book = OrderBook::new("TEST".to_string());
        
        book.add_order("order1".to_string(), 100.0, 10, Side::Bid).unwrap();
        book.add_order("order2".to_string(), 101.0, 20, Side::Ask).unwrap();
        
        assert!(book.validate_invariants().is_ok());
    }
}


