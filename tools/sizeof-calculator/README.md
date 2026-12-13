# Sizeof Calculator

Writes `size_of` for the library's types to `reports/sizeof_report.md`: the components, `RgbSequenceBuf<N>`, borrowing and owning sequencers, and commands, for capacities up to 64.

```bash
cd tools/sizeof-calculator
cargo run --release
```

It runs on the host, where a reference, a function pointer and `usize` take 8 B. A 32-bit target gives them 4 B, so every size that holds one comes out smaller there; a `SequenceStep` is 12 B on both.
