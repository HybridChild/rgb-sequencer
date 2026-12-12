# Development Tools

## [sizeof-calculator](sizeof-calculator/)

Calculates RAM usage for `RgbSequence` and `RgbSequencer` instances using `sizeof`. Generates `reports/sizeof_report.md` with component sizes, step costs, and memory tables for borrowing sequencers and for owning ones of capacities 4-64.

```bash
cd tools/sizeof-calculator
cargo run --release
cat ../../reports/sizeof_report.md
```

**Use for:** Capacity planning, memory budgeting during design.

## [binary-analyzer](binary-analyzer/)

Analyzes compiled binaries for Flash/RAM overhead on embedded ARM targets. Builds minimal reference binary for Cortex-M0/M4F targets and generates `reports/binary_report.md` with section breakdown and symbol-level analysis.

```bash
cd tools/binary-analyzer
./analyze.sh
cat ../../reports/binary_report.md
```

**Use for:** Binary footprint measurement, architecture comparison, release optimization.

## [benchmark](benchmark/)

On-device performance benchmarking tool measuring absolute CPU cycles for `service()` method. Tests every transition style and capacities N=4, 8, 16 and 32 on an RP2040 and an RP2350, timing each call with the chip's 1 MHz system timer and converting to CPU cycles.

```bash
cd tools/benchmark/rp2040   # or rp2350
cargo run --release         # Requires a connected Pico (or Pico 2)
```

**Use for:** Performance measurement, transition style comparison, cross-target timing.

---

## Tool Comparison

| Tool | Purpose | Speed | Output |
|------|---------|-------|--------|
| **sizeof-calculator** | RAM planning (host, sizeof) | Instant | Component/sequence sizes |
| **binary-analyzer** | Flash/RAM measurement (target, compiled) | Slow (cross-compile) | Binary sections, symbols |
| **benchmark** | Performance measurement (on-device, cycles) | Moderate (requires hardware) | Cycle counts, statistics |
