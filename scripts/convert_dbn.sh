#!/bin/bash
# Convert DBN file to JSON order book snapshot

set -e

DBN_FILE="${1:-./data/CLX5_mbo (2).dbn}"
OUTPUT_FILE="${2:-./output/orderbook.json}"

echo "Converting DBN file to JSON order book..."
echo "Input:  $DBN_FILE"
echo "Output: $OUTPUT_FILE"
echo ""

# Create output directory
mkdir -p "$(dirname "$OUTPUT_FILE")"

# Build if needed
if [ ! -f "target/release/dbn_to_json" ]; then
    echo "Building dbn_to_json binary..."
    cargo build --release --bin dbn_to_json
fi

# Run conversion
./target/release/dbn_to_json "$DBN_FILE" "$OUTPUT_FILE"

echo ""
echo "✓ Conversion complete!"
echo "✓ Output saved to: $OUTPUT_FILE"

