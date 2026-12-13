#!/bin/bash

# format.sh - Run cargo fmt for all subprojects

set -e

# Every path below is relative to the repository root
cd "$(dirname "$0")/.."

echo "Formatting rgb-sequencer workspace..."

# Root project
echo "  [1/9] Root project"
cargo fmt

# Examples
echo "  [2/9] examples/stm32f0"
(cd examples/stm32f0 && cargo fmt)

echo "  [3/9] examples/stm32f0-embassy"
(cd examples/stm32f0-embassy && cargo fmt)

echo "  [4/9] examples/rp-pico"
(cd examples/rp-pico && cargo fmt)

# Tools
echo "  [5/9] tools/sizeof-calculator"
(cd tools/sizeof-calculator && cargo fmt)

echo "  [6/9] tools/sizeof-calculator/probe"
(cd tools/sizeof-calculator/probe && cargo fmt)

echo "  [7/9] tools/binary-analyzer/minimal"
(cd tools/binary-analyzer/minimal && cargo fmt)

echo "  [8/9] tools/benchmark/rp2040"
(cd tools/benchmark/rp2040 && cargo fmt)

echo "  [9/9] tools/benchmark/rp2350"
(cd tools/benchmark/rp2350 && cargo fmt)

echo ""
echo "Format complete!"
