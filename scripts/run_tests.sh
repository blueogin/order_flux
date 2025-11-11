#!/bin/bash
# Run comprehensive test suite

set -e

echo "╔════════════════════════════════════════╗"
echo "║   Order Flux Test Suite                ║"
echo "╚════════════════════════════════════════╝"
echo ""

# Unit tests
echo "→ Running unit tests..."
cargo test --lib
echo "✓ Unit tests passed"
echo ""

# Integration tests
echo "→ Running integration tests..."
cargo test --test integration_test
echo "✓ Integration tests passed"
echo ""

# Benchmarks (quick run)
echo "→ Running performance benchmarks..."
cargo bench --no-run
echo "✓ Benchmarks compiled"
echo ""

# Check formatting
echo "→ Checking code formatting..."
cargo fmt -- --check
echo "✓ Code formatting OK"
echo ""

# Clippy lints
echo "→ Running clippy lints..."
cargo clippy -- -D warnings
echo "✓ No clippy warnings"
echo ""

echo "╔════════════════════════════════════════╗"
echo "║   All tests passed! ✓                  ║"
echo "╚════════════════════════════════════════╝"

