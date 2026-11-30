# RGB Sequencer Memory Footprint Analysis

**Generated:** 2026-11-30 21:27:29  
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

## LED Implementation Sizes

| Implementation | Size | Description |
|----------------|------|-------------|
| Small | 3 B | Minimal GPIO (3× u8 pins) |
| Medium | 16 B | PWM (3× u32 channels + u16 duty) |
| Large | 44 B | Complex (PWM + gamma table + calibration) |

## Sequence Memory Usage

### `RgbSequence<N>`

| Capacity | Total Size | Storage Cost | Overhead |
|----------|------------|--------------|----------|
| 4 | 104 B | 48 B | 56 B |
| 8 | 152 B | 96 B | 56 B |
| 16 | 248 B | 192 B | 56 B |
| 32 | 440 B | 384 B | 56 B |
| 64 | 824 B | 768 B | 56 B |

## Sequencer Memory Usage

Sequencer overhead includes the LED, the playback state with its clock value, the color, epsilon and brightness, and the `Option` around the owned sequence.

### `RgbSequencer<Small, N>`

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 136 B | 104 B | 32 B |
| 8 | 184 B | 152 B | 32 B |
| 16 | 280 B | 248 B | 32 B |
| 32 | 472 B | 440 B | 32 B |
| 64 | 856 B | 824 B | 32 B |

### `RgbSequencer<Medium, N>`

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 152 B | 104 B | 48 B |
| 8 | 200 B | 152 B | 48 B |
| 16 | 296 B | 248 B | 48 B |
| 32 | 488 B | 440 B | 48 B |
| 64 | 872 B | 824 B | 48 B |

### `RgbSequencer<Large, N>`

| Capacity | Total Size | Sequence Size | Sequencer OH |
|----------|------------|---------------|--------------|
| 4 | 176 B | 104 B | 72 B |
| 8 | 224 B | 152 B | 72 B |
| 16 | 320 B | 248 B | 72 B |
| 32 | 512 B | 440 B | 72 B |
| 64 | 896 B | 824 B | 72 B |

## Key Insights

- Sequence overhead is constant regardless of capacity
- Sequencer adds fixed overhead for LED + state tracking
- LED implementation size directly affects total sequencer size

## Architecture Note

Analysis performed on 64-bit host architecture. Embedded 32-bit targets are smaller wherever a type holds a pointer or `usize` (4 B rather than 8 B), which includes the function pointers and the step count. A `SequenceStep` is the same size on both.
