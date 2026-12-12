# RGB Sequencer Memory Footprint Analysis

**Generated:** 2026-12-12 11:46:49  
**Architecture:** 64-bit host

## Component Sizes

| Component | Size |
|-----------|------|
| `Rgb` | 6 B |
| `Option<Rgb>` | 8 B |
| `TransitionStyle` | 1 B |
| `LoopCount` | 8 B |
| `ServiceTiming` | 8 B |
| `SequenceStep` | 12 B |
| Color function pointer | 8 B |
| Timing function pointer | 8 B |
| `&'static RgbSequence` | 16 B |

## Sequence Memory Usage

### `RgbSequenceBuf<N>`

A sequence built into a `static` occupies this much flash and no RAM. Function-based sequences have no steps and use `N = 0`.

| Capacity | Total Size | Storage Cost | Overhead |
|----------|------------|--------------|----------|
| 0 | 56 B | 0 B | 56 B |
| 4 | 104 B | 48 B | 56 B |
| 8 | 152 B | 96 B | 56 B |
| 16 | 248 B | 192 B | 56 B |
| 32 | 440 B | 384 B | 56 B |
| 64 | 824 B | 768 B | 56 B |

## Sequencer Memory Usage

A sequencer that only borrows holds a reference to a `static` sequence. One that owns has room for a sequence of up to `N` steps. Sequencer overhead covers the playback state with its clock value, the brightness, and the slot that holds the sequence or the reference.

### `RgbSequencer`, borrowing

| Total Size |
|------------|
| 40 B |

### `RgbSequencer<RgbSequenceBuf<N>>`, owning

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 128 B | 104 B | 24 B |
| 8 | 176 B | 152 B | 24 B |
| 16 | 272 B | 248 B | 24 B |
| 32 | 464 B | 440 B | 24 B |
| 64 | 848 B | 824 B | 24 B |

## Command Memory Usage

An action that borrows carries a reference; one for owning sequencers has room for a whole sequence. A command channel holds one per slot.

| Storage | `SequencerAction<S>` | `SequencerCommand<u8, S>` |
|---------|----------------------|---------------------------|
| `NoStorage` (borrowing) | 24 B | 32 B |
| `RgbSequenceBuf<4>` | 104 B | 112 B |
| `RgbSequenceBuf<8>` | 152 B | 160 B |
| `RgbSequenceBuf<16>` | 248 B | 256 B |

## Key Insights

- A sequence built into a `static` and borrowed costs no RAM; the sequencer and each action hold a reference
- An owning sequencer, and each action for one, carries a whole sequence of its capacity
- Sequence overhead is constant regardless of capacity
- A sequencer adds a fixed overhead for its playback state and brightness

## Architecture Note

Analysis performed on 64-bit host architecture. Embedded 32-bit targets are smaller wherever a type holds a pointer or `usize` (4 B rather than 8 B), which includes the function pointers, the step count and the `&'static RgbSequence` reference. A `SequenceStep` is the same size on both.
