# RGB Sequencer Memory Footprint Analysis

**Generated:** 2026-12-01 07:05:01  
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

## LED Implementation Sizes

| Implementation | Size | Description |
|----------------|------|-------------|
| Small | 3 B | Minimal GPIO (3× u8 pins) |
| Medium | 16 B | PWM (3× u32 channels + u16 duty) |
| Large | 44 B | Complex (PWM + gamma table + calibration) |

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

A sequencer that only borrows holds a reference to a `static` sequence. One that owns has room for a sequence of up to `N` steps. Sequencer overhead includes the LED, the playback state with its clock value, the color, epsilon and brightness, and the slot that holds the sequence or the reference.

### `RgbSequencer<L>`, borrowing

| LED | Total Size |
|-----|------------|
| Small | 48 B |
| Medium | 64 B |
| Large | 88 B |

### `RgbSequencer<Small, RgbSequenceBuf<N>>`, owning

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 136 B | 104 B | 32 B |
| 8 | 184 B | 152 B | 32 B |
| 16 | 280 B | 248 B | 32 B |
| 32 | 472 B | 440 B | 32 B |
| 64 | 856 B | 824 B | 32 B |

### `RgbSequencer<Medium, RgbSequenceBuf<N>>`, owning

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 152 B | 104 B | 48 B |
| 8 | 200 B | 152 B | 48 B |
| 16 | 296 B | 248 B | 48 B |
| 32 | 488 B | 440 B | 48 B |
| 64 | 872 B | 824 B | 48 B |

### `RgbSequencer<Large, RgbSequenceBuf<N>>`, owning

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 176 B | 104 B | 72 B |
| 8 | 224 B | 152 B | 72 B |
| 16 | 320 B | 248 B | 72 B |
| 32 | 512 B | 440 B | 72 B |
| 64 | 896 B | 824 B | 72 B |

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
- Sequencer adds fixed overhead for LED + state tracking
- LED implementation size directly affects total sequencer size

## Architecture Note

Analysis performed on 64-bit host architecture. Embedded 32-bit targets are smaller wherever a type holds a pointer or `usize` (4 B rather than 8 B), which includes the function pointers, the step count and the `&'static RgbSequence` reference. A `SequenceStep` is the same size on both.
