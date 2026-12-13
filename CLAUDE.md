# CLAUDE.md

**rgb-sequencer** is a `no_std` Rust library that animates single RGB LEDs on embedded targets. It favors stability over features: change working code only for a reason, keep new features within lightweight single-LED control, and propose a significant change in an issue before implementing it.

## Where Things Are Explained

Each fact has one home. Correct it there rather than restating it elsewhere, this file included.

| Source | Holds | Read it before |
|--------|-------|----------------|
| [README.md](README.md) | Getting started, headline numbers | |
| [docs/FEATURES.md](docs/FEATURES.md) | How the API is used | writing example or user-facing code |
| [docs/DESIGN.md](docs/DESIGN.md) | The animation mechanism, and reasons that span several declarations | changing behavior |
| rustdoc | The reason behind a single declaration | changing that declaration |
| `reports/` | Measured flash, RAM and `service()` cycles | making a performance claim |
| [CHANGELOG.md](CHANGELOG.md) | User-visible changes, under `[Unreleased]` until a release | finishing a change |

## Invariants of `src/`

DESIGN.md gives the reason for each.

- `no_std` with no heap and no `unsafe` (`#![forbid(unsafe_code)]`). The only dependency is the optional `defmt` feature, which derives `defmt::Format`.
- Integer arithmetic only: no `f32` and no 64-bit divide. `tools/binary-analyzer/analyze.sh` fails if a soft-float or 64-bit-divide helper is linked.
- Every intermediate fits a `u32`, apart from additions, subtractions and comparisons on clock values. Clock arithmetic wraps, so no value of `now` can make a call panic.
- Two scales, never unified: channel values and `scale`/brightness factors run to `FULL` = 65535; progress, easing and `lerp` factors are Q0.15 and run to `ONE` = 32768. Build on the primitives in `src/fixed.rs`.
- Channels are `u16`, interpolated per channel on the values as given, with no gamma conversion.
- Every builder method is a `const fn`, so a constant sequence can be a `static`.
- The library reads no clock and touches no hardware: `now` is a `u64` of milliseconds passed in, durations are `u32` milliseconds, and `service()` returns the color for the application to write.

## Writing Code Against the API

FEATURES.md is the reference. The mistakes most easily made:

- Channels run `0..=65535`. `Rgb::from_u8(255, 128, 0)` takes 8-bit values; `Rgb::new(255, 128, 0)` is almost black.
- A constant sequence is a `static` ending in `build_const()`, played with `RgbSequencer::new()` and `load(&SEQUENCE)`. Owned storage (`RgbSequencer<RgbSequenceBuf<N>>`, `with_storage`, `load_owned`) is for sequences built at run time.
- `N` is a maximum, written once on the `static` or `let`; the builder infers it. `SequenceBuilder::<N>::new()` is only for a builder nothing else names. Function-based sequences use `N = 0`.
- Only `TransitionStyle::Step` may take zero duration.
- A control call changes only the state. The LED changes when the application writes what the next `service()` returns.
- `now` comes from a counter kept 64 bits wide. A 32-bit counter cast to `u64` wraps every 49.7 days.
- An effect function may use `f32` and `libm`; the integer-only rule is for `src/`.

## Performance Guidance

Quote numbers from `reports/` rather than estimating, and measure on a non-FPU target (thumbv6m, RP2040) as well as an FPU one. When advising users:

- Choose a transition style for its look. The four interpolating curves are within about 15 cycles of each other, and interpolating costs about 140 cycles more than `Step` on RP2040 (55 on RP2350), about 1 µs.
- Size `N` for the animation. The step search walks only the steps in use, at about 11 cycles per step on RP2040 (7 on RP2350), so unused capacity costs no `service()` time.

## Testing

- Tests live in `tests/`, one file per area, and use the public API only. `src/` holds no `#[cfg(test)]`.
- The `compile_fail` doctest on `build_const()` is the only doctest, because nothing in `tests/` can observe a compile error. Each rule's panic message is tested from `tests/` by calling `build_const()` at run time under `#[should_panic(expected = "...")]`.
- Reach private internals through the public API rather than exposing them. Easing is read back through one black-to-white step of 32768 ms, where the red channel is the eased Q0.15 progress at every millisecond. The loop remainder is checked through an endless sequence evaluated around 2^32, 2^40 and `u64::MAX` against a host-side `%`.
- Tests run in debug, so overflow checks catch any non-wrapping operation on a clock value.
- Tests have no clock: they keep a `let mut now: u64` and advance it. Shared helpers are in `tests/common/mod.rs`.
- New behavior needs tests. Table-driven tests suit evaluations at many times.

## Commands

`scripts/ci-local` runs what CI runs: formatting, clippy, tests, docs, `no_std` builds for thumbv6m and thumbv7em, the examples, the benchmarks and the binary analyzer. Run it before committing.

```bash
cargo test
cargo clippy --lib --all-features -- -D warnings
cargo fmt
cd tools/binary-analyzer && ./analyze.sh   # flash size and forbidden symbols
```

The examples under `examples/` and the tools under `tools/` are separate crates; [tools/README.md](tools/README.md) describes each tool.

## Documentation Standards

- Concise and technical: tables and lists over prose, and the performance implications for embedded users.
- Document what exists, not what might.
- Write each markdown paragraph as one line and let editors soft-wrap it. Hard wrapping makes every one-word edit reflow the rest of the paragraph.

## Terminology

- "step-based sequence" and "function-based sequence"
- "clock reading", and `now` for the `u64` passed in
- "control call" for `start()`, `pause()`, `stop()` and the rest; "timing hint" for the `ServiceTiming` returned
- `Rgb` for the color type, not "RGB" or "sRGB" in code context
- "rgb-sequencer" for the project
