# Development Tools

Each tool is a separate crate and writes its report to [`reports/`](../reports/).

| Tool | Measures | Runs on | Report |
|------|----------|---------|--------|
| [sizeof-calculator](sizeof-calculator/) | `size_of` for sequences, sequencers and commands, by capacity | Host, measuring a thumbv6m build | `sizeof_report.md` |
| [binary-analyzer](binary-analyzer/) | Flash of a reference firmware; fails if a 64-bit divide or soft-float helper is linked | Cortex-M0 and M4F builds | `binary_report.md` |
| [benchmark](benchmark/) | `service()` cycles by transition style and capacity | RP2040 and RP2350 hardware | `rp2040_benchmarks.md`, `rp2350_benchmarks.md` |

```bash
cd tools/sizeof-calculator && cargo run --release
cd tools/binary-analyzer && ./analyze.sh
cd tools/benchmark/rp2040 && ./run_benchmark.sh   # or rp2350; needs a connected board
```
