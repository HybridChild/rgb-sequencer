#!/bin/bash
set -e

# Memory footprint analysis script for rgb-sequencer
# Builds minimal reference binary for multiple targets and generates a comparative size report.
# Exits non-zero if any target links a forbidden symbol.
#
# Arguments are passed to cargo.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
MINIMAL_DIR="$SCRIPT_DIR/minimal"
REPORT="$SCRIPT_DIR/../../reports/binary_report.md"
BINARY_NAME="minimal"
CARGO_ARGS=(--release --no-default-features "$@")

# Symbols that must never be linked: 64-bit division helpers and soft-float routines
FORBIDDEN_SYMBOLS='__aeabi_u?ldivmod|__u?divmoddi4|__u?divdi3|__u?moddi3|[ui]64_div_rem|__aeabi_[fd]|__aeabi_u?[il]2[fd]|__(add|sub|mul|div|neg|pow[a-z]*|cmp|eq|ne|lt|le|gt|ge|unord)[sd]f[0-9]|__(float|fix|extend|trunc)[a-z]*[sd]f'

# Define targets to analyze (space-separated pairs of "target|description")
TARGETS=(
    "thumbv6m-none-eabi|ARMv6-M, Cortex-M0/M0+ (no FPU)"
    "thumbv7em-none-eabihf|ARMv7E-M, Cortex-M4F/M7 (with FPU)"
)

# Color output
GREEN='\033[0;32m'
BLUE='\033[0;34m'
RED='\033[0;31m'
NC='\033[0m' # No Color

printf "${BLUE}=== rgb-sequencer Memory Footprint Analysis ===${NC}\n"
printf "\n"

# Check for required tools
echo "Checking for required tools..."
if ! command -v cargo &> /dev/null; then
    echo "Error: cargo not found"
    exit 1
fi

if ! command -v cargo-bloat &> /dev/null; then
    echo "Installing cargo-bloat..."
    cargo install cargo-bloat
fi

if ! command -v cargo-size &> /dev/null || ! command -v cargo-nm &> /dev/null; then
    echo "Installing cargo-binutils..."
    cargo install cargo-binutils
fi

if ! rustup component list --installed | grep -q "^llvm-tools"; then
    echo "Installing llvm-tools..."
    rustup component add llvm-tools
fi

# Check if all targets are installed
for TARGET_PAIR in "${TARGETS[@]}"; do
    TARGET="${TARGET_PAIR%%|*}"
    if ! rustup target list | grep -q "$TARGET (installed)"; then
        echo "Installing target $TARGET..."
        rustup target add $TARGET
    fi
done

# Navigate to minimal directory
cd "$MINIMAL_DIR"

# Remove old report to start fresh
rm -f "$REPORT"

# Verify required files exist
if [ ! -f "memory.x" ]; then
    echo "  Warning: memory.x not found - linking may fail"
fi

if [ ! -f ".cargo/config.toml" ]; then
    echo "  Warning: .cargo/config.toml not found - rustflags will not be applied"
fi

# Temporary directory for storing results
TMP_DIR=$(mktemp -d)
trap "rm -rf $TMP_DIR" EXIT

# Function to analyze a single target
analyze_target() {
    local TARGET=$1
    local DESCRIPTION=$2
    local RESULT_FILE="$TMP_DIR/${TARGET}.result"

    printf "${GREEN}Building and analyzing $TARGET...${NC}\n"

    # Build with no default features (baseline)
    echo "  Building..."
    if ! cargo build --target $TARGET "${CARGO_ARGS[@]}" > /dev/null 2>&1; then
        echo "  Error: Build failed for $TARGET"
        return 1
    fi

    # Get binary path
    BINARY_PATH="target/$TARGET/release/$BINARY_NAME"

    if [ ! -f "$BINARY_PATH" ]; then
        echo "  Error: Binary not found at $BINARY_PATH"
        return 1
    fi

    # Extract size information using detailed section breakdown
    echo "  Running size analysis..."

    # Get detailed section breakdown using -A format
    SIZE_DETAIL=$(cargo size --target $TARGET "${CARGO_ARGS[@]}" -- -A 2>/dev/null) || true

    # Extract individual sections
    TEXT=$(echo "$SIZE_DETAIL" | grep "^\.text" | awk '{print $2}' || echo "0")
    RODATA=$(echo "$SIZE_DETAIL" | grep "^\.rodata" | awk '{print $2}' || echo "0")
    DATA=$(echo "$SIZE_DETAIL" | grep "^\.data" | awk '{print $2}' || echo "0")
    BSS=$(echo "$SIZE_DETAIL" | grep "^\.bss" | awk '{print $2}' || echo "0")

    # Validate we got numeric values
    if ! [[ "$TEXT" =~ ^[0-9]+$ ]]; then
        TEXT=0
    fi
    if ! [[ "$RODATA" =~ ^[0-9]+$ ]]; then
        RODATA=0
    fi
    if ! [[ "$DATA" =~ ^[0-9]+$ ]]; then
        DATA=0
    fi
    if ! [[ "$BSS" =~ ^[0-9]+$ ]]; then
        BSS=0
    fi

    # Warn if binary has no loadable sections
    if [ "$TEXT" = "0" ] && [ "$RODATA" = "0" ] && [ "$DATA" = "0" ] && [ "$BSS" = "0" ]; then
        echo "  Warning: Binary has no loadable sections (check .cargo/config.toml and memory.x)"
    fi

    # Calculate total flash: .text + .rodata + .data
    TOTAL_FLASH=$((TEXT + RODATA + DATA))

    # List forbidden symbols
    echo "  Checking for forbidden symbols..."
    cargo nm --target $TARGET "${CARGO_ARGS[@]}" -- --defined-only --demangle 2>/dev/null \
        | awk '{ $1 = ""; $2 = ""; sub(/^  /, ""); print }' \
        | grep -E "$FORBIDDEN_SYMBOLS" | sort -u > "$TMP_DIR/${TARGET}.forbidden" || true
    FORBIDDEN=$(wc -l < "$TMP_DIR/${TARGET}.forbidden" | tr -d ' ')
    if [ "$FORBIDDEN" != "0" ]; then
        printf "  ${RED}Forbidden symbols linked:${NC}\n"
        sed 's/^/    /' "$TMP_DIR/${TARGET}.forbidden"
    fi

    # Store results in file
    cat > "$RESULT_FILE" <<EOF
TEXT=$TEXT
RODATA=$RODATA
DATA=$DATA
BSS=$BSS
TOTAL_FLASH=$TOTAL_FLASH
FORBIDDEN=$FORBIDDEN
EOF

    # Cargo's progress lines carry build times, which would change the committed report on every run
    # Get Berkeley format size output
    cargo size --target $TARGET "${CARGO_ARGS[@]}" 2>&1 | grep -v "Finished" > "$TMP_DIR/${TARGET}.size.berkeley" || true

    # Get detailed size output
    cargo size --target $TARGET "${CARGO_ARGS[@]}" -- -A 2>&1 | grep -v "Finished" > "$TMP_DIR/${TARGET}.size.detail" || true

    # Get bloat output
    cargo bloat --target $TARGET "${CARGO_ARGS[@]}" -n 20 -w 2>&1 | grep -v "Finished" > "$TMP_DIR/${TARGET}.bloat" || echo "Symbol analysis not available (binary may be stripped)" > "$TMP_DIR/${TARGET}.bloat"

    echo "  ✓ Complete"
}

# Analyze all targets
for TARGET_PAIR in "${TARGETS[@]}"; do
    TARGET="${TARGET_PAIR%%|*}"
    DESCRIPTION="${TARGET_PAIR#*|}"
    analyze_target "$TARGET" "$DESCRIPTION"
    printf "\n"
done

# Generate comparative report
printf "${GREEN}Generating comparative report...${NC}\n"

cat > "$REPORT" <<EOF
# rgb-sequencer Memory Footprint Analysis

**Generated:** $(date)  
**Toolchain:** $(rustc --version)  
**Optimization:** \`opt-level = "z"\`, LTO enabled  
**Cargo arguments:** \`${CARGO_ARGS[*]}\`

This analysis uses a minimal reference binary to measure the baseline overhead of rgb-sequencer across different ARM Cortex-M targets.

## Target Comparison

EOF

# Add comparison table
echo "| Target | Architecture | .text | .rodata | .data | .bss | Total Flash | Forbidden symbols |" >> "$REPORT"
echo "|--------|--------------|-------|---------|-------|------|-------------|-------------------|" >> "$REPORT"

for TARGET_PAIR in "${TARGETS[@]}"; do
    TARGET="${TARGET_PAIR%%|*}"
    DESCRIPTION="${TARGET_PAIR#*|}"

    # Load results
    source "$TMP_DIR/${TARGET}.result"

    echo "| \`$TARGET\` | $DESCRIPTION | ${TEXT}B | ${RODATA}B | ${DATA}B | ${BSS}B | **${TOTAL_FLASH}B** | ${FORBIDDEN} |" >> "$REPORT"
done

cat >> "$REPORT" <<EOF

---

EOF

# Add detailed sections for each target
for TARGET_PAIR in "${TARGETS[@]}"; do
    TARGET="${TARGET_PAIR%%|*}"
    DESCRIPTION="${TARGET_PAIR#*|}"

    cat >> "$REPORT" <<EOF
## $TARGET ($DESCRIPTION)

### Binary Size Breakdown

\`\`\`
EOF

    cat "$TMP_DIR/${TARGET}.size.berkeley" >> "$REPORT"

    cat >> "$REPORT" <<EOF


Detailed sections:
EOF

    cat "$TMP_DIR/${TARGET}.size.detail" >> "$REPORT"

    cat >> "$REPORT" <<EOF
\`\`\`

### Forbidden Symbols

\`\`\`
EOF

    if [ -s "$TMP_DIR/${TARGET}.forbidden" ]; then
        cat "$TMP_DIR/${TARGET}.forbidden" >> "$REPORT"
    else
        echo "none" >> "$REPORT"
    fi

    cat >> "$REPORT" <<EOF
\`\`\`

### Top 20 Largest Symbols

\`\`\`
EOF

    cat "$TMP_DIR/${TARGET}.bloat" >> "$REPORT"

    cat >> "$REPORT" <<EOF
\`\`\`

---

EOF
done

# Add interpretation section
cat >> "$REPORT" <<EOF

## Interpretation Guide

**Build configuration:** Release build with \`opt-level = "z"\`, LTO enabled (production-grade size optimization).

### Test Scenario

A 4-step finite sequence (Red → Green → Blue → White), built at run time and owned by its sequencer, with:
- Linear and Step transitions
- \`start_color\` and \`landing_color\`
- Finite loop count (3 iterations)
- All API methods exercised: load, load_owned, start, service, peek, pause, resume, restart, stop, state, clear, set_brightness

A 2-step endless sequence (EaseInOut and Linear), built at compile time into a \`static\` and borrowed by a second sequencer, started and serviced, so the loop-position path is linked, and then sent an action through \`handle_action\`. The static is in \`.rodata\`, so \`.data\` stays at 0 B: the sequence costs no RAM and no start-up copy.

There is no LED: the color and hint each \`service()\` call returns go to \`core::hint::black_box\`, so the optimizer cannot discard the evaluation. The clock reading is a \`u64\` of milliseconds returned through \`core::hint::black_box\`, so the optimizer cannot evaluate the sequences at compile time. The brightness and the action pass through it too, so the scaling and every action are linked, and so does each sequencer before \`service()\`, as in a main loop, so the path of every state is linked rather than only the one the calls before it leave.

### Binary Sections

- **.text**: Executable code (Flash)
- **.rodata**: Constants and string literals (Flash)
- **.data**: Initialized variables (Flash → RAM at startup)
- **.bss**: Zero-initialized variables (RAM only, no Flash cost)

**Total Flash** = .text + .rodata + .data  
**Total RAM** = .data + .bss + stack

### Understanding Symbol Analysis

**compiler_builtins symbols** are support routines the compiler emits for operations the target has no instruction for. Expect integer helpers such as \`u32_div_rem\` and \`memcpy\`; ARMv6-M carries more of them than ARMv7E-M because it lacks a hardware divide.

**Forbidden symbols** are the 64-bit division helpers (\`__aeabi_uldivmod\`, \`__aeabi_ldivmod\`, \`u64_div_rem\` and their kin) and soft-float routines (\`__divsf3\`, \`__addsf3\`, \`__aeabi_f*\` and their kin). All color math is fixed-point integer arithmetic that fits in 32 bits, and the loop position is computed without a 64-bit divide, so any symbol listed here is a cost the library should not impose. The analysis fails if one is linked.

**rgb_sequencer crate symbols** - Library code:
- \`RgbSequence::evaluate\` - Playback, one copy whatever the sequences' capacities
- \`RgbSequencer::service\` - State machine and brightness, often inlined into the caller
- \`SequenceBuilder\` - Construction at run time; a sequence built at compile time adds no code, only its steps in \`.rodata\`

**Your binary size** = Measured baseline + your implementations + your sequence data:
- Writing the color to your LED: PWM/SPI drivers
- Reading the clock
- Additional sequencers and sequences

EOF

printf "\n"
printf "${GREEN}✓ Analysis complete!${NC}\n"
printf "Report generated at: ${BLUE}%s${NC}\n" "$REPORT"
printf "\n"
echo "To view the report:"
echo "  cat $REPORT"
echo "  or open $REPORT in your editor"

# Clean up build artifacts
printf "\n"
printf "${GREEN}Cleaning up build artifacts...${NC}\n"
cargo clean --quiet
cd ..

# Fail if any target linked a forbidden symbol
FAILED=0
for TARGET_PAIR in "${TARGETS[@]}"; do
    TARGET="${TARGET_PAIR%%|*}"
    if [ -s "$TMP_DIR/${TARGET}.forbidden" ]; then
        printf "${RED}✗ $TARGET links forbidden symbols:${NC}\n"
        sed 's/^/    /' "$TMP_DIR/${TARGET}.forbidden"
        FAILED=1
    fi
done
exit $FAILED
