# Multi-stage build for minimal production image
FROM rust:1.75-slim as builder

WORKDIR /app

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*

# Copy manifests
COPY Cargo.toml Cargo.lock ./

# Copy source code
COPY src ./src
COPY benches ./benches

# Build with release optimizations
RUN cargo build --release --bin order_flux

# Runtime stage
FROM debian:bookworm-slim

WORKDIR /app

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Copy binary from builder
COPY --from=builder /app/target/release/order_flux /usr/local/bin/order_flux
COPY --from=builder /app/target/release/dbn_to_json /usr/local/bin/dbn_to_json

# Create data directory
RUN mkdir -p /app/data

# Expose ports
EXPOSE 9000 8000 9090

# Set environment variables
ENV RUST_LOG=info
ENV LOG_FORMAT=json
ENV TCP_PORT=9000
ENV WS_PORT=8000
ENV METRICS_PORT=9090

# Run the binary
CMD ["order_flux"]
