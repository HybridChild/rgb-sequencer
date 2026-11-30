# rgb-sequencer Benchmark tool

On-device performance benchmarking tool for measuring `service()` method execution time across different transition styles and sequence capacities.

## Purpose

Measures **absolute CPU cycles** on real ARM Cortex-M hardware to:
- Compare transition style performance
- Show O(N) capacity scaling behavior
- Identify worst-case performance
- Compare the same integer workload across ARM cores

## Target Hardware

### RP2040 (Raspberry Pi Pico)
- **CPU**: Cortex-M0+ at 125 MHz
- **Target**: `thumbv6m-none-eabi`
- **Shows**: The floor - no hardware multiply-accumulate, no barrel shifter on every operand

### RP2350 (Raspberry Pi Pico 2)
- **CPU**: Cortex-M33F at **150 MHz** (default, 20% faster than RP2040)
- **Target**: `thumbv8m.main-none-eabihf`
- **Shows**: A richer instruction set on the same integer code

The library contains no floating point, so neither target exercises an FPU. The pair is a core-and-clock comparison, not an FPU comparison.

## Running Benchmarks

### Manual

```bash
# RP2040 (Pico)
cd tools/benchmark/rp2040
cargo run --release
```

```bash
# RP2350 (Pico 2)
cd tools/benchmark/rp2350
cargo run --release
```

### Report generator scripts

Use the provided scripts to run benchmarks and save results to markdown files:

```bash
# RP2040 (Pico)
cd tools/benchmark/rp2040
./run_benchmark.sh
# Saves results to `tools/benchmark/rp2040_benchmarks.md`
```

```bash
# RP2350 (Pico 2)
cd tools/benchmark/rp2350
./run_benchmark.sh
# Saves results to `tools/benchmark/rp2350_benchmarks.md`
```

Generated markdown reports include timestamp and toolchain metadata. Results can be committed to track performance over time.

## Interpreting Results

### What is Measured

The benchmark measures **worst-case performance** for all transition styles by:
1. Creating an endless sequence with N one-second steps, started at `now = 0`
2. Passing a `now` **50% through the LAST step**
3. Measuring `service()` execution time in CPU cycles

This reveals the O(N) search cost in `find_step_at_time()`.

### What the Current Results Show

A call has a fixed cost, and each step the search passes adds a little to it. On Cortex-M0+ a `Step` hold at N=4 costs about 600 cycles and each further step about 11, so N=32 costs about 1.5× N=4. Interpolating rather than holding adds about 150 cycles. The easing curves sit within about 30 cycles of `Linear`. Cortex-M33F shows the same shape at smaller numbers: about 390 cycles at N=4, about 7 per further step, and about 60 for interpolating.

Run-to-run variation is usually a few cycles, and occasionally about 25 on Cortex-M0+, which is as wide as the gap between `Linear` and the easing curves. Pick a transition style for its appearance and size `N` to the sequence you actually need.

## License

Same as parent project (MIT/Apache-2.0).
