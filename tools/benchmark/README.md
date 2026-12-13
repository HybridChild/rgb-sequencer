# Benchmark

Measures the CPU cycles of one `service()` call on real hardware, for every transition style at capacities N = 4, 8, 16 and 32.

| Crate | Board | Core | Target |
|-------|-------|------|--------|
| `rp2040/` | Raspberry Pi Pico | Cortex-M0+ at 125 MHz | `thumbv6m-none-eabi` |
| `rp2350/` | Raspberry Pi Pico 2 | Cortex-M33F at 150 MHz | `thumbv8m.main-none-eabihf` |

The library has no floating point, so the pair compares two cores on the same integer code, not FPUs. Cortex-M0+ is the floor: no multiply-accumulate and no shifted operands.

## Running

Both need probe-rs and a connected board.

```bash
cd tools/benchmark/rp2040   # or rp2350
cargo run --release         # print the results over RTT
./run_benchmark.sh          # write them to reports/rp2040_benchmarks.md (or rp2350)
```

## What Is Measured

Each run builds an endless sequence of N one-second steps, starts it at `now = 0`, and calls `service()` at the midpoint of the last step, where the step search walks every step: the worst case for that capacity. A figure is the mean of 1000 calls after 100 warm-up calls, each timed with the chip's 1 MHz timer and converted to CPU cycles.

Run-to-run variation is usually a few cycles and occasionally about 25 on Cortex-M0+, wider than the gap between `Linear` and the easing curves.
