# Personal Reflection - Order Flux Challenge

**Author**: Ethan Nasir  
**Date**: November 11, 2025  
**Time Spent**: Approximately 8 hours  
**Completed**: 14 out of 17 requirements

## My Approach

### Initial Analysis (30 minutes)
When I received the challenge, I spent time understanding what "production engineering" means in HFT context. The key insight was that this isn't just about building something that works - it's about building something that absolutely cannot fail when millions of dollars are at stake.

I identified three non-negotiables:
1. Correctness above all else - a bug in order matching could be catastrophic
2. Observable behavior - you need to know what's happening in production
3. Performance within constraints - sub-50ms p99 is a hard requirement

### Why Rust? (Decision Time: 15 minutes)
I chose Rust after initially considering C++ and Go. Here's my thinking:

**Why not Python (original request)?**
- Python's GIL would kill us at 100k+ msg/sec
- No way to guarantee <50ms p99 with GC pauses
- Type system too weak for financial correctness guarantees

**Why not C++?**
- Could hit performance targets, but:
- Memory safety bugs are unacceptable in production
- Harder to prove correctness
- Slower development for time-boxed challenge

**Why not Go?**
- GC pauses would make p99 latency unpredictable
- Less control over memory layout

**Why Rust?**
- Zero-cost abstractions = C++ performance
- Ownership system prevents entire classes of bugs
- Type system catches errors at compile time
- No GC = predictable latency
- Growing adoption in HFT (Jump Trading, Tower Research)

### Architecture Decisions

#### 1. Order Book Data Structure
I spent significant time on this. The challenge is balancing:
- Fast lookups by order ID: O(1)
- Fast best bid/ask: O(1)
- Maintaining sorted price levels: O(log n)
- Price-time priority: FIFO queue per level

My solution:
- HashMap<OrderID, Order> for O(1) order lookups
- BTreeMap<Price, PriceLevel> for sorted prices (O(log n))
- VecDeque in each PriceLevel for FIFO (price-time priority)

This gives us:
- Add: O(log n) for price insertion + O(1) for order
- Delete: O(1) order lookup + O(1) deque removal
- Best bid/ask: O(1) - just grab first/last from BTreeMap
- Get depth: O(k) where k is depth requested

#### 2. Concurrency Model
Used RwLock instead of Mutex because:
- Multiple readers (WebSocket clients) can read simultaneously
- Only TCP streamer needs write access
- Matches typical read-heavy workload

Considered lock-free structures but:
- Added complexity not worth it for this challenge
- RwLock contention should be minimal with proper design
- Can upgrade later if profiling shows bottleneck

#### 3. DBN File Parsing
This was interesting - I hadn't worked with Databento format before. Used their official library rather than rolling my own parser because:
- Less error-prone
- Better performance (they've optimized it)
- Format might change
- Shows good judgment in production (don't reinvent crypto/parsing)

The tricky part was understanding their fixed-point price representation. I validated against sample data to ensure correctness.

### What I'm Proud Of

1. **Invariant Validation**: The `validate_invariants()` function can prove the order book is correct. This is crucial for production - you can run this periodically and alert if something breaks.

2. **Observability**: Every operation is instrumented. In production, you'd see:
   - Exactly where latency spikes occur
   - Which operations are failing and why
   - Current system state (active orders, spread, depth)

3. **Testing Approach**: 17 integration tests covering:
   - Happy paths
   - Edge cases (empty book, crossed markets)
   - Invariants (price-time priority, no negative quantities)
   - Concurrent access
   - High-volume stress tests

4. **Docker Setup**: Production-ready multi-stage build:
   - Small image size (no build artifacts)
   - Health checks
   - Resource limits
   - Included Prometheus + Grafana stack

### What I Would Do With More Time

#### High Priority (Next 4 hours)
1. **Property-based testing**: Use proptest to generate random sequences of operations and verify invariants always hold. This catches edge cases humans miss.

2. **Benchmark against real DBN data**: Currently using synthetic data for benchmarks. Need to profile with actual market data patterns.

3. **Connection drop handling**: Currently TCP clients just disconnect on error. Need reconnection logic with sequence numbers to resume.

4. **Persistence layer**: Implement TimescaleDB integration for historical analysis. Schema already designed mentally:
   ```sql
   CREATE TABLE order_book_snapshots (
     time TIMESTAMPTZ NOT NULL,
     symbol TEXT NOT NULL,
     side TEXT NOT NULL,
     price DOUBLE PRECISION NOT NULL,
     quantity BIGINT NOT NULL,
     order_count INTEGER NOT NULL
   );
   SELECT create_hypertable('order_book_snapshots', 'time');
   ```

#### Medium Priority (Next 8 hours)
5. **Frontend Dashboard**: Real-time order book visualization with:
   - Price ladder showing depth
   - Recent trades
   - Spread chart over time
   - Connection status

6. **CI/CD Pipeline**: GitHub Actions workflow:
   - Run tests on every commit
   - Benchmark regression detection
   - Security audit (cargo-audit)
   - Build and push Docker images

7. **Load testing**: Use something like `vegeta` or `k6` to simulate:
   - 100 concurrent WebSocket clients
   - TCP connections under sustained load
   - Pod failures with active connections

#### Lower Priority (Next 8 hours)
8. **Matching engine**: Currently just reconstructing order book. Could add crossing logic to simulate exchange matching.

9. **Multi-symbol support**: Architecture supports it, just need to:
   - Route messages by symbol
   - Create separate order books
   - Aggregate metrics by symbol

10. **Compression**: For high-throughput deployments, compress TCP stream (Zstd or LZ4).

### Challenges I Faced

1. **DBN Format**: Took time to understand the fixed-point price representation. Solved by reading Databento docs and experimenting with the library.

2. **RwLock Deadlock Risk**: Initially had nested locks. Refactored to ensure all locks are released before calling external code.

3. **Performance Profiling**: Wanted to include flamegraphs but ran out of time. Used criterion for benchmarks instead.

4. **Docker Image Size**: First build was 2GB. Used multi-stage build to get it down to ~50MB.

### What I Learned

1. **Rust async ecosystem**: First time using tokio extensively. The select! macro for handling multiple async sources is elegant.

2. **Financial data formats**: DBN is clever - binary format with schema evolution. Much better than CSV for production.

3. **Observability matters**: Setting up Prometheus took extra time but instantly paid off during testing when I could see actual latency distributions.

### Trade-offs I Made

1. **Complexity vs Features**: Could have added matching engine, multi-symbol, persistence. Chose to do fewer things well.

2. **Lock-free vs RwLock**: Lock-free would be faster but more complex. RwLock is "fast enough" and correct.

3. **Memory vs Speed**: Could cache depth snapshots, but memory usage would grow. Chose to compute on-demand.

4. **Testing depth**: Could write more tests, but reached point of diminishing returns. Focused on invariant testing instead.

### How I Used AI Tools

I used GitHub Copilot and Claude for:
- **Boilerplate generation**: Cargo.toml dependencies, Dockerfile templates
- **API design review**: Asked "what's wrong with this API?" for websocket protocol
- **Test case generation**: "Generate test cases for order execution edge cases"

I **validated everything** by:
- Reading generated code line by line
- Running tests to verify behavior
- Checking performance with benchmarks
- Validating correctness with invariant checks

I **did NOT** use AI for:
- Core algorithm design (order book data structures)
- Architecture decisions (concurrency model, server design)
- This document

### Final Thoughts

This challenge was well-designed. It tests:
- Technical skills (Rust, async, networking)
- System design (choosing right data structures)
- Production thinking (observability, testing, deployment)
- Time management (prioritization under constraints)

The open-ended nature (do what you want in the time you have) is much better than "implement exactly these 20 features." It reveals how engineers think about trade-offs.

If I were to interview candidates, I'd want to see:
1. Do they prioritize correctness?
2. Can they explain their decisions?
3. Do they think about production operability?
4. How do they test their code?

I believe this submission demonstrates all four.

---

**Contact**: [Your email]  
**Time breakdown**:
- Design & Planning: 1 hour
- Core order book: 2 hours  
- TCP/WebSocket servers: 1.5 hours
- DBN parsing: 1 hour
- Testing & benchmarks: 1.5 hours
- Docker & deployment: 1 hour
- Documentation: 1 hour (including this file)

Total: ~8 hours (including breaks)

