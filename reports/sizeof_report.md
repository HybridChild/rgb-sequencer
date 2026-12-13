# RGB Sequencer Memory Footprint Analysis

**Generated:** 2026-12-13 14:13:20  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Target:** thumbv6m-none-eabi (32-bit)

## Component Sizes

| Component | Size |
|-----------|------|
| `Rgb` | 6 B |
| `Option<Rgb>` | 8 B |
| `TransitionStyle` | 1 B |
| `LoopCount` | 8 B |
| `ServiceTiming` | 8 B |
| `SequenceStep` | 12 B |
| Color function pointer | 4 B |
| Timing function pointer | 4 B |
| `&'static RgbSequence` | 8 B |

## Sequence Memory Usage

### `RgbSequenceBuf<N>`

A sequence built into a `static` occupies this much flash and no RAM. Function-based sequences have no steps and use `N = 0`.

| Capacity | Total Size | Storage Cost | Overhead |
|----------|------------|--------------|----------|
| 0 | 40 B | 0 B | 40 B |
| 4 | 88 B | 48 B | 40 B |
| 8 | 136 B | 96 B | 40 B |
| 16 | 232 B | 192 B | 40 B |
| 32 | 424 B | 384 B | 40 B |
| 64 | 808 B | 768 B | 40 B |

## Sequencer Memory Usage

A sequencer that only borrows holds a reference to a `static` sequence. One that owns has room for a sequence of up to `N` steps. Sequencer overhead covers the playback state with its clock value, the brightness, and the slot that holds the sequence or the reference.

### `RgbSequencer`, borrowing

| Total Size |
|------------|
| 32 B |

### `RgbSequencer<RgbSequenceBuf<N>>`, owning

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 112 B | 88 B | 24 B |
| 8 | 160 B | 136 B | 24 B |
| 16 | 256 B | 232 B | 24 B |
| 32 | 448 B | 424 B | 24 B |
| 64 | 832 B | 808 B | 24 B |

## Command Memory Usage

An action that borrows carries a reference; one for owning sequencers has room for a whole sequence. A command channel holds one per slot.

| Storage | `SequencerAction<S>` | `SequencerCommand<u8, S>` |
|---------|----------------------|---------------------------|
| `NoStorage` (borrowing) | 12 B | 16 B |
| `RgbSequenceBuf<4>` | 88 B | 92 B |
| `RgbSequenceBuf<8>` | 136 B | 140 B |
| `RgbSequenceBuf<16>` | 232 B | 236 B |

## Key Insights

- A sequence built into a `static` and borrowed costs no RAM; the sequencer and each action hold a reference
- An owning sequencer, and each action for one, carries a whole sequence of its capacity
- Sequence overhead is constant regardless of capacity
- A sequencer adds a fixed overhead for its playback state and brightness

## Architecture Note

Sizes are measured by compiling for thumbv6m-none-eabi, where a reference, a function pointer and `usize` take 4 B and a `u64` is aligned to 8 B. A 64-bit host gives every type that holds a pointer or `usize` a larger size.
