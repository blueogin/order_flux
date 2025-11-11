//! Performance benchmarks for order book operations
//!
//! Target: <50ms p99 latency for updates

use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use order_flux::order_book::{OrderBook, Side};

fn bench_add_order(c: &mut Criterion) {
    let mut group = c.benchmark_group("add_order");
    
    for size in [100, 1000, 10000].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            b.iter(|| {
                let mut book = OrderBook::new("TEST".to_string());
                for i in 0..size {
                    let _ = book.add_order(
                        format!("order{}", i),
                        100.0 + (i as f64) * 0.01,
                        100,
                        if i % 2 == 0 { Side::Bid } else { Side::Ask },
                    );
                }
                black_box(book);
            });
        });
    }
    
    group.finish();
}

fn bench_modify_order(c: &mut Criterion) {
    let mut book = OrderBook::new("TEST".to_string());
    for i in 0..1000 {
        book.add_order(format!("order{}", i), 100.0, 100, Side::Bid).unwrap();
    }
    
    c.bench_function("modify_order", |b| {
        b.iter(|| {
            let _ = book.modify_order("order500", black_box(150));
        });
    });
}

fn bench_delete_order(c: &mut Criterion) {
    c.bench_function("delete_order", |b| {
        b.iter_batched(
            || {
                let mut book = OrderBook::new("TEST".to_string());
                for i in 0..1000 {
                    book.add_order(format!("order{}", i), 100.0, 100, Side::Bid).unwrap();
                }
                book
            },
            |mut book| {
                let _ = book.delete_order("order500");
                black_box(book);
            },
            criterion::BatchSize::SmallInput,
        );
    });
}

fn bench_execute_order(c: &mut Criterion) {
    let mut book = OrderBook::new("TEST".to_string());
    book.add_order("order1".to_string(), 100.0, 1000, Side::Bid).unwrap();
    
    c.bench_function("execute_order", |b| {
        b.iter(|| {
            let _ = book.execute_order("order1", black_box(10));
        });
    });
}

fn bench_get_depth(c: &mut Criterion) {
    let mut book = OrderBook::new("TEST".to_string());
    for i in 0..1000 {
        book.add_order(
            format!("bid{}", i),
            100.0 - (i as f64) * 0.01,
            100,
            Side::Bid,
        ).unwrap();
        book.add_order(
            format!("ask{}", i),
            101.0 + (i as f64) * 0.01,
            100,
            Side::Ask,
        ).unwrap();
    }
    
    c.bench_function("get_depth_10", |b| {
        b.iter(|| {
            black_box(book.get_depth(10));
        });
    });
    
    c.bench_function("get_depth_100", |b| {
        b.iter(|| {
            black_box(book.get_depth(100));
        });
    });
}

fn bench_mixed_operations(c: &mut Criterion) {
    c.bench_function("mixed_operations_1000", |b| {
        b.iter(|| {
            let mut book = OrderBook::new("TEST".to_string());
            
            // Simulate realistic workload
            for i in 0..1000 {
                match i % 10 {
                    0..=6 => {
                        // 70% adds
                        let _ = book.add_order(
                            format!("order{}", i),
                            100.0 + ((i % 100) as f64) * 0.1,
                            100,
                            if i % 2 == 0 { Side::Bid } else { Side::Ask },
                        );
                    }
                    7..=8 => {
                        // 20% deletes
                        if i > 10 {
                            let _ = book.delete_order(&format!("order{}", i - 10));
                        }
                    }
                    _ => {
                        // 10% executes
                        if i > 5 {
                            let _ = book.execute_order(&format!("order{}", i - 5), 50);
                        }
                    }
                }
            }
            
            black_box(book);
        });
    });
}

fn bench_throughput(c: &mut Criterion) {
    let mut group = c.benchmark_group("throughput");
    group.sample_size(10);
    
    group.bench_function("10k_messages", |b| {
        b.iter(|| {
            let mut book = OrderBook::new("TEST".to_string());
            for i in 0..10000 {
                let _ = book.add_order(
                    format!("order{}", i),
                    100.0 + ((i % 100) as f64) * 0.1,
                    100,
                    if i % 2 == 0 { Side::Bid } else { Side::Ask },
                );
            }
            black_box(book);
        });
    });
    
    group.finish();
}

criterion_group!(
    benches,
    bench_add_order,
    bench_modify_order,
    bench_delete_order,
    bench_execute_order,
    bench_get_depth,
    bench_mixed_operations,
    bench_throughput
);

criterion_main!(benches);
