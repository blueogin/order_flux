#!/bin/bash
# Quick start script for Order Flux

set -e

echo "╔════════════════════════════════════════╗"
echo "║   Order Flux - Quick Start             ║"
echo "╚════════════════════════════════════════╝"
echo ""

# Check for Docker
if command -v docker &> /dev/null && command -v docker-compose &> /dev/null; then
    echo "→ Docker detected, using Docker deployment..."
    echo ""
    
    # Check for DBN file
    if [ ! -f "data/CLX5_mbo (2).dbn" ]; then
        echo "⚠  DBN file not found in data/ directory"
        echo "   Please place your MBO data file there first"
        exit 1
    fi
    
    echo "→ Building Docker image..."
    docker-compose build
    
    echo ""
    echo "→ Starting services..."
    docker-compose up -d
    
    echo ""
    echo "✓ Services started!"
    echo ""
    echo "Access points:"
    echo "  - TCP streaming:  localhost:9000"
    echo "  - WebSocket API:  ws://localhost:8000"
    echo "  - Metrics:        http://localhost:9090/metrics"
    echo "  - Prometheus:     http://localhost:9091"
    echo "  - Grafana:        http://localhost:3000 (admin/admin)"
    echo ""
    echo "View logs:"
    echo "  docker-compose logs -f order_flux"
    echo ""
    echo "Stop services:"
    echo "  docker-compose down"
    
elif command -v cargo &> /dev/null; then
    echo "→ Cargo detected, using native build..."
    echo ""
    
    # Check for DBN file
    if [ ! -f "data/CLX5_mbo (2).dbn" ]; then
        echo "⚠  DBN file not found in data/ directory"
        echo "   Please place your MBO data file there first"
        exit 1
    fi
    
    # Create .env if it doesn't exist
    if [ ! -f ".env" ]; then
        cp .env.example .env
        echo "→ Created .env file from template"
    fi
    
    echo "→ Building release binary..."
    cargo build --release
    
    echo ""
    echo "→ Starting Order Flux..."
    echo ""
    export MBO_FILE_PATH="./data/CLX5_mbo (2).dbn"
    ./target/release/order_flux
    
else
    echo "✗ Neither Docker nor Cargo found!"
    echo ""
    echo "Please install one of:"
    echo "  - Docker & docker-compose: https://docs.docker.com/get-docker/"
    echo "  - Rust & Cargo: https://rustup.rs/"
    exit 1
fi

