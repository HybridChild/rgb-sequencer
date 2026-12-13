# CLAUDE.md

This file provides guidance to Claude Code when working with this repository.

## Development Approach

**rgb-sequencer** is an embedded RGB LED animation library.

**Maintenance Philosophy:**
- **Stability over features** - Avoid unnecessary changes to working code
- **Lean documentation** - Keep docs concise and professional; eliminate redundancy
- **Follow established patterns** - See [docs/DESIGN.md](docs/DESIGN.md)
- **Test thoroughly** - All tests must pass, test coverage for new features required
- **Performance-conscious** - Profile on non-FPU targets, prefer efficiency

**Before adding features:** Consider if it fits the library's scope (lightweight embedded RGB control). Propose significant changes via issue discussion before implementation.

---

## Documentation Standards

This repository maintains **professional, lean documentation**:

- **No redundancy** - Each concept explained once, in the right place
- **No verbosity** - Concise language, respect reader's time
- **No speculation** - Document what exists, not future possibilities
- **Proper distribution** - README for getting started, [docs/FEATURES.md](docs/FEATURES.md) for usage, [docs/DESIGN.md](docs/DESIGN.md) for reasons that span several declarations, code comments for implementation details
- **No hard-wrapping** - Write each markdown paragraph as one long line and let editors soft-wrap it. Never reflow prose to a fixed column. Hard wrapping produces noisy diffs, since changing one word re-wraps every following line of the paragraph.

**When updating docs:**
1. Remove redundant explanations across files
2. Use tables/lists instead of verbose prose
3. Keep README.md focused on quick start and core concepts
4. Include performance implications for embedded users

---

## Usage Patterns

[docs/FEATURES.md](docs/FEATURES.md) is the reference for how the API is used: step-based and function-based sequences, transition styles, capacity, colors, the state machine, servicing, brightness, multi-LED and command-based control. Read it before writing example code, and correct it there rather than restating it here.

Points that are easy to get wrong and that the feature guide does not spell out:

- Clock readings are `u64` milliseconds passed in as `now`; durations are `u32` milliseconds. The sequencer never reads a clock, and nothing in the API takes a time type.
- Function-based sequences use `N = 0`; there is no step storage to size.
- Capacity `N` is a maximum, not an exact count. `step()` never fails: `build()` returns `SequenceError::CapacityExceeded` when more than `N` steps were added, and `build_const()` turns that into a compile error.
- The builder infers `N` from the destination type, so it is written once, on the `static` or `let`. `SequenceBuilder::<N>::new()` is only for a builder nothing else names.
- Constant sequences are `static`s built with `build_const()` and played by `RgbSequencer::new()` with `load(&STATIC)`. Owned storage (`RgbSequencer<RgbSequenceBuf<N>>`, `with_storage`, `load_owned`) is for sequences built at run time.
- The library itself is float-free. A user-supplied effect function may use `f32` and `libm` - the constraint applies to `src/`.

---

## Critical Constraints

### `no_std` Environment
- **No heap allocation** - A sequence stores its steps in a fixed array, `RgbSequenceBuf<N>`; the library depends on nothing but `core`
- **Fixed capacity at compile time** - Specify `N` in `RgbSequenceBuf<N>`
- **Core dependencies only** - Check `default-features = false` for dependencies
- **Tests are also `no_std`** - Maintain consistency across library and tests

### Performance Characteristics

All color math is fixed-point integer arithmetic (Q0.15 for progress and easing, `u16` per channel). No soft-float emulation and no 64-bit divide is linked in on any target; `tools/binary-analyzer/analyze.sh` fails if either appears.

Flash footprint measured with `tools/binary-analyzer` (`reports/binary_report.md`):
- **Non-FPU (thumbv6m, Cortex-M0/M0+)**: 3528 B
- **FPU (thumbv7em, Cortex-M4F/M7)**: 3056 B

`service()` cycles measured with `tools/benchmark/` on RP2040 (Cortex-M0+) and RP2350 (Cortex-M33F): `reports/rp2040_benchmarks.md` and `reports/rp2350_benchmarks.md`. RP2040 Step costs 557 cycles at N=4 and 872 at N=32.

**When providing guidance:**
- Don't warn about easing costing more than Linear - the four interpolating curves are within about 15 cycles of each other
- Don't suggest Step transitions for performance - interpolating adds about 140 cycles on RP2040 and 55 on RP2350, about 1 µs
- Capacity is free at run time - the step search walks only the steps in use, at about 11 cycles per step on RP2040 (7 on RP2350), so 32 steps cost about 1.5x 4 steps. Size `N` for the sequence, not for speed
- Avoid speculative performance claims; the files in `reports/` hold real numbers, use them

### Static Allocation & Zero-Copy

- **One struct, two forms** - `RgbSequenceBuf<N>` holds up to `N` steps in an array; `RgbSequence` is the same struct unsized, and everything downstream takes `&RgbSequence`
- **Statics in flash** - Every builder method is a `const fn`, so a constant sequence is a `static` and nothing builds it at start-up
- **Borrowed or owned** - `RgbSequencer` borrows a `&'static RgbSequence`; `RgbSequencer<RgbSequenceBuf<N>>` can also own a sequence built at run time
- **Function-based**: Zero storage (`N=0`), generates colors on-demand

### Color Handling

- **Color type**: Always `Rgb` - three `u16` channels, `0..=65535`
- **Construction**: `Rgb::from_u8(255, 128, 0)` for 8-bit sources, `Rgb::new` for 16-bit. Both are `const`
- **Hardware conversion**: The application converts the color `service()` returns to native format where it writes it; `Rgb::to_u8()` for 8-bit drivers
- **Interpolation**: Per-channel linear interpolation on the channel values as given. Do not introduce gamma conversion
- **Fixed-point helpers**: `src/fixed.rs` holds `ONE`/`HALF`/`mul_q15`/ `progress_q15`/`lerp_channel`/`scale_channel`/`div_65535`. Keep every intermediate inside a `u32`
- **Two scales, not one**: channel values and `scale` factors run to 65535 (`FULL`); interpolation and easing factors are Q0.15 and run to 32768 (`ONE`). Do not unify them

The reasons for these rules are in the Color and Arithmetic sections of [docs/DESIGN.md](docs/DESIGN.md).

---

## Design

[docs/DESIGN.md](docs/DESIGN.md) holds the reasoning behind the crate: the animation mechanism first, then the decisions involved in building it as a `no_std` Rust crate. Read it before changing behavior, and keep each reason there rather than restating it in this file. A reason that governs a single declaration belongs in that declaration's rustdoc.

---

## Common Pitfalls

### ❌ Using std Types in `no_std`
```rust
// WRONG
fn create_sequence() -> Vec<SequenceStep> { }

// RIGHT - a fixed capacity, built at compile time where the steps are constant
static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new() /* ... */ .build_const();
fn create_sequence(color: Rgb) -> Result<RgbSequenceBuf<8>, SequenceError> { }
```

### ❌ Mismatched Capacity
```rust
// WRONG - compile error here; build() would return SequenceError::CapacityExceeded
static SEQUENCE: RgbSequenceBuf<3> = SequenceBuilder::new()
    .step(color1, dur1, TransitionStyle::Step)
    .step(color2, dur2, TransitionStyle::Step)
    .step(color3, dur3, TransitionStyle::Step)
    .step(color4, dur4, TransitionStyle::Step)  // 4 steps, capacity 3!
    .build_const();

// RIGHT
static SEQUENCE: RgbSequenceBuf<4> = SequenceBuilder::new()  // Capacity covers the steps added
    .step(color1, dur1, TransitionStyle::Step)
    .step(color2, dur2, TransitionStyle::Step)
    .step(color3, dur3, TransitionStyle::Step)
    .step(color4, dur4, TransitionStyle::Step)
    .build_const();
```

### ❌ Zero-Duration with Interpolating Transitions
```rust
// WRONG - Validation error (all interpolating transitions require non-zero duration)
.step(color, 0, TransitionStyle::Linear)    // Invalid!
.step(color, 0, TransitionStyle::EaseIn)    // Invalid!
.step(color, 0, TransitionStyle::EaseOut)   // Invalid!
.step(color, 0, TransitionStyle::EaseInOut) // Invalid!

// RIGHT
.step(color, 0, TransitionStyle::Step)  // OK - only Step allows zero duration
```

### ❌ Casting a 32-bit Tick Counter to `u64`
```rust
// WRONG - wraps every 49.7 days; a sequence playing across the wrap jumps
let now = systick_ms_u32() as u64;

// RIGHT - keep the counter 64 bits wide, extended in the timer interrupt
let now = systick_ms_u64();
```

docs/DESIGN.md's Time section says exactly what the wrap does.

### ❌ Reintroducing Floating Point into the Library
```rust
// WRONG - drags __divsf3/__addsf3/__mulsf3 back into every no_std build
fn interpolate(a: Rgb, b: Rgb, t: f32) -> Rgb { /* ... */ }

// RIGHT - Q0.15 integer factor
fn interpolate(a: Rgb, b: Rgb, t: u16) -> Rgb { a.lerp(b, t) }
```

User-authored effect functions may still use `f32` and `libm` - that is their choice. The constraint applies to `src/`.

### ❌ Forgetting to Service Sequencer
```rust
// WRONG - LED never updates!
sequencer.start(now)?;
// ... no service() calls ...

// RIGHT - Regular service() calls in main loop, writing the color they return
loop {
    let (color, timing) = sequencer.service(millis());
    led.set_color(color);
    match timing {
        ServiceTiming::Delay(ms) => delay_ms(ms.get()),
        ServiceTiming::Forever => break,
        _ => {}
    }
}
```

### ❌ Expecting a Control Call to Change the LED
```rust
// WRONG - the LED keeps its last color: stop() changes only the state
sequencer.stop()?;
wait_for_button();

// RIGHT - service after a control call and write what it returns, here black
sequencer.stop()?;
led.set_color(sequencer.service(millis()).0);
wait_for_button();
```

### ❌ Incorrect Color Range
```rust
// WRONG - channels are 0..=65535, not 0..=255
Rgb::new(255, 128, 64)   // almost black

// RIGHT
Rgb::from_u8(255, 128, 64)
Rgb::new(65535, 32896, 16448)
```

---

## Testing Approach

### Test Organization

Tests are organized as **integration tests** in the `tests/` directory:
- `tests/sequence_tests.rs`: Tests for sequence building at run time and compile time, validation, evaluation, looping
- `tests/sequencer_tests.rs`: Tests for state machine, timing, operations
- `tests/color_tests.rs`: Tests for the `Rgb` color type
- `tests/colors_tests.rs`: Tests for HSV color conversion helpers
- `tests/easing_tests.rs`: Tests for transition curves and within-step progress
- `tests/common/mod.rs`: Shared test infrastructure (helpers, constants)

This organization keeps source files clean and provides true black-box testing of the public API. **`src/` contains no `#[cfg(test)]` blocks, and none should be added.**

The one exception to `tests/` is a `compile_fail` doctest on `build_const()`, which checks that a `static` breaking a rule does not compile; nothing in `tests/` can observe a compile error. Each rule's panic sentence is tested from `tests/` by calling `build_const()` at run time with `#[should_panic(expected = "...")]`. Doc examples are not otherwise doctests.

Private internals are still covered, by reaching them through the public API rather than by exposing them. Easing is driven through one black-to-white step of 32768 ms, so the red channel reads back the eased Q0.15 progress at every millisecond. The loop remainder is driven through an endless sequence evaluated at elapsed times around 2^32, 2^40 and `u64::MAX`, against a host-side `%`. Reach for that pattern before concluding something "can only be unit-tested in-file".

Tests run in debug, so overflow checks act as a sanitiser: every intermediate a test reaches is checked, and a non-wrapping operation on a clock value fails a test rather than shipping.

### Shared Test Infrastructure

The `tests/common/` module provides reusable test utilities:
- **Color constants** - `RED`, `GREEN`, `BLUE`, `BLACK`
- **`colors_equal()`**, **`colors_equal_epsilon()`** - Per-channel color comparison with epsilon tolerance
- **`channel()`**, **`rgb_f()`**, **`factor()`**, **`bright()`** - Channel values, colors, Q0.15 factors and brightness from `0.0..=1.0` fractions
- **`BRIGHTNESS_EPSILON`** - Tolerance for colors that have been through brightness scaling
- **`delay(ms)`** - Builds a `ServiceTiming::Delay` for expected values

Tests have no clock: they keep a `let mut now: u64` and advance it with `+=`. They read colors from what `service()` and `peek()` return.

### Key Testing Patterns

**Table-driven tests** for comprehensive coverage:
```rust
let test_cases = [
    (elapsed_ms, expected_color, "description"),
    // ...
];

for (elapsed_ms, expected, desc) in test_cases {
    let (result, _) = sequence.evaluate(elapsed_ms);
    assert_eq!(result, expected, "{}", desc);
}
```

**State transition tests** for state machine validation:
```rust
assert_eq!(sequencer.state(), SequencerState::Loaded);
sequencer.start(now)?;
assert_eq!(sequencer.state(), SequencerState::Running);

// Test invalid transitions
assert!(matches!(sequencer.resume(now), Err(SequencerError::InvalidState { .. })));
```

**Edge case coverage:**
- Zero-duration sequences
- Clock readings that wrap or step backwards
- Capacity limits
- Pause/resume timing accuracy

### Running Tests

```bash
cargo test                        # Run all tests
cargo test --test sequence_tests  # Run sequence tests only
cargo test --test sequencer_tests # Run sequencer tests only
cargo test --test color_tests     # Run Rgb color type tests only
cargo test --test colors_tests    # Run HSV helper tests only
cargo test --test easing_tests    # Run transition curve tests only
cargo test --doc                  # Run the build_const() compile_fail doctest only
```

---

## Build Commands

```bash
# Fast check
cargo check

# Run tests
cargo test                         # All tests
cargo test --test '*'              # Integration tests only

# Lint
cargo clippy --all-features -- -D warnings

# Format
cargo fmt

# Build examples
cd examples/stm32f0 && cargo build --release
cd examples/stm32f0-embassy && cargo build --release
cd examples/rp-pico && cargo build --release

# Memory analysis tools
cd tools/binary-analyzer && ./analyze.sh           # Binary size analysis (Flash/RAM)
cd tools/sizeof-calculator && cargo run --release  # Sizeof calculator (planning tool)
```

---

## Feature Flags

| Feature | Description | Dependencies |
|---------|-------------|--------------|
| `defmt` | Enable defmt logging support | Adds `defmt` dependency |

```toml
# Minimal (default)
rgb-sequencer = "0.3"

# With defmt
rgb-sequencer = { version = "0.3", features = ["defmt"] }
```

---

## Project Structure

```
src/
├── lib.rs          # Public API, module declarations, documentation
├── color.rs        # Rgb color type (u16 per channel)
├── colors.rs       # Integer HSV helpers
├── fixed.rs        # Q0.15 fixed-point primitives (private)
├── types.rs        # TransitionStyle, LoopCount, SequenceStep, errors
├── sequence.rs     # RgbSequence, RgbSequenceBuf, const fn SequenceBuilder, evaluation logic
├── sequencer.rs    # RgbSequencer, NoStorage, state machine, service() and peek()
└── command.rs      # SequencerAction, SequencerCommand for routing

docs/
├── DESIGN.md       # Animation mechanism and the reasons behind the design
└── FEATURES.md     # Feature guide and API usage

reports/            # Generated tool reports (binary size, sizeof, benchmarks)

examples/
├── stm32f0/            # STM32F0 bare-metal examples
├── stm32f0-embassy/    # STM32F0 Embassy async examples
└── rp-pico/            # Raspberry Pi Pico examples

tools/
├── sizeof-calculator/  # Sizeof calculator for planning capacity/types
├── binary-analyzer/    # Binary analyzer for embedded targets
└── benchmark/          # service() cycle counts on RP2040 and RP2350
```

---

## Contributing Workflow

**For contributions:**
1. Follow existing architectural patterns (see [docs/DESIGN.md](docs/DESIGN.md))
2. Write comprehensive tests for new features
3. Run `cargo test` to verify all tests pass
4. Run `cargo fmt` and `cargo clippy` before committing
5. Update documentation for API changes
6. Consider performance on non-FPU targets

**Documentation updates:**
- Keep explanations concise and technical
- Use code examples to demonstrate patterns
- Document performance implications
- Avoid redundancy across files

---

## Terminology Conventions

**Always use consistent terminology:**

- **Patterns:** "builder pattern", "state machine pattern"
- **Compound adjectives:** "step-based sequence", "function-based sequence", "zero-allocation design"
- **Code identifiers:** `RgbSequencer`, `RgbSequence`, `no_std`, `TransitionStyle::Linear`
- **Project name:** "rgb-sequencer" (kebab-case)
- **Feature names:** `std`, `defmt` (lowercase)
- **Color type:** "`Rgb`" (not "RGB" or "sRGB" in code context)
- **Timing:** "time system" (not "timer" - encompasses SysTick, HAL timers, Embassy time driver, etc.) for the platform's facility; "clock reading" and `now` for the `u64` millisecond value passed into the library

---

**This repository is maintained as a professional library for embedded RGB LED control. Efficiency, clarity, and reliability are priorities.**
