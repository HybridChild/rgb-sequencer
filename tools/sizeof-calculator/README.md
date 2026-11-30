# Sizeof Calculator

Calculates RAM usage for `RgbSequence<N>` and `RgbSequencer<L, N>` instances using `sizeof`.

```bash
cd tools/sizeof-calculator
cargo run --release
cat ../../reports/sizeof_report.md
```

## Output

- **Component Sizes:** Individual type sizes (`Rgb`, `TransitionStyle`, `LoopCount`, `ServiceTiming`, `SequenceStep`, function pointers)
- **Sequence Table:** RAM cost by capacity (N=4,8,16,32,64)
- **Sequencer Tables:** Total RAM including LED implementation overhead

## Key Insights

- Sequence overhead is constant; only step storage scales with N
- LED implementation size directly affects sequencer total
- Host sizes shown (64-bit); embedded 32-bit targets are smaller wherever a type holds a pointer or `usize`
- A step is 12 B on every architecture

## Complementary Tool

Use [binary-analyzer](../binary-analyzer/) for Flash/RAM binary measurements on embedded targets.
