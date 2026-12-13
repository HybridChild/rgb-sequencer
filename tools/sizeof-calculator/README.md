# Sizeof Calculator

Writes `size_of` for the library's types to `reports/sizeof_report.md`: the components, `RgbSequenceBuf<N>`, borrowing and owning sequencers, and commands, for capacities up to 64.

```bash
cd tools/sizeof-calculator
cargo run --release
```

The sizes are a 32-bit target's, not the host's. The calculator builds the `no_std` crate in `probe/` for `thumbv6m-none-eabi`, where `size_of` is evaluated into a `static`, and reads that `static` back out of the compiled library. It needs the target installed: `rustup target add thumbv6m-none-eabi`.
