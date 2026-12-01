# Sizeof Calculator

Calculates RAM usage for `RgbSequenceBuf<N>`, `RgbSequencer` and `SequencerAction` instances using `sizeof`.

```bash
cd tools/sizeof-calculator
cargo run --release
cat ../../reports/sizeof_report.md
```

## Output

- **Component Sizes:** Individual type sizes (`Rgb`, `TransitionStyle`, `LoopCount`, `ServiceTiming`, `SequenceStep`, function pointers)
- **Sequence Table:** Size by capacity (N=0,4,8,16,32,64): flash for a `static`, RAM for one built at run time
- **Sequencer Tables:** Total RAM for a borrowing sequencer, and for an owning one by capacity, including LED implementation overhead
- **Command Table:** `SequencerAction` and `SequencerCommand` sizes for borrowing and owning sequencers

## Key Insights

- A borrowed `static` sequence costs no RAM; an owning sequencer and its actions carry a whole sequence
- Sequence overhead is constant; only step storage scales with N
- LED implementation size directly affects sequencer total
- Host sizes shown (64-bit); embedded 32-bit targets are smaller wherever a type holds a pointer or `usize`
- A step is 12 B on every architecture

## Complementary Tool

Use [binary-analyzer](../binary-analyzer/) for Flash/RAM binary measurements on embedded targets.
