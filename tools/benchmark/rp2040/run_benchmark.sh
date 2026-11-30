#!/bin/bash
set -e

cd "$(dirname "$0")"

echo "Running RP2040 benchmark..."
echo "Make sure RP2040 hardware is connected and probe-rs is configured."
echo ""

OUTPUT_FILE="../../../reports/rp2040_benchmarks.md"
TEMP_FILE=$(mktemp)
trap "rm -f $TEMP_FILE" EXIT

# Run cargo in background, capture to temp file
cargo run --release > "$TEMP_FILE" 2>&1 &
CARGO_PID=$!

# Wait for benchmark to complete
sleep 10

# Kill the process
kill $CARGO_PID 2>/dev/null || true
wait $CARGO_PID 2>/dev/null || true

# Generate output file, filtering out termination messages
{
    echo "# RP2040 Benchmark Results"
    echo ""
    echo "**Last Updated:** $(date '+%Y-%m-%d %H:%M:%S')  "
    echo "**Toolchain:** $(rustc --version)  "
    echo "**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  "
    echo "**Optimization:** --release"
    echo ""
    echo "## Results"
    echo ""
    echo '```'

    # probe-rs colors its output even when redirected, so strip escape sequences.
    sed $'s/\033\[[0-9;]*m//g' "$TEMP_FILE" |
        grep -v "Received SIGTERM" |
        grep -v "Exited by user request" |
        grep -v "Benchmark complete" |
        grep -v "future-incompat" |
        grep -v "will be rejected by a future version"

    echo '```'
} > "$OUTPUT_FILE"

echo ""
echo "Results saved to $OUTPUT_FILE"
