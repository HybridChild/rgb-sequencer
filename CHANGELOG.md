# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0] - 2026-12-13

The API is reshaped around three changes; [docs/DESIGN.md](docs/DESIGN.md) gives the reasons for each.

- **Time is a `u64` of milliseconds**, passed as `now` into each call that depends on it, and durations are `u32` milliseconds. A sequencer reads no clock, has no lifetime and can live in a `static`, and no 64-bit divide is linked whatever clock the application has.
- **Sequences can be built at compile time.** Every builder method is a `const fn`, so a constant sequence is a `static` in flash and a rule it breaks is a compile error. A sequencer borrows a `&'static RgbSequence`, or owns a sequence built at run time.
- **A sequencer returns the color, and the application writes it.** `service(now)` returns `(Rgb, ServiceTiming)` in every state and cannot fail. The library never touches hardware, so sequencers for LEDs of any type share an array.

Flash against 0.3.0, measured with `tools/binary-analyzer` and rustc 1.100.0 on the same reference firmware:

| Target | 0.3.0, `u32` ms clock | 0.3.0, `u64` ms clock | 0.4.0 |
|--------|-----------------------|-----------------------|-------|
| `thumbv6m-none-eabi` (Cortex-M0/M0+) | 4560 B | 6120 B | **3528 B** |
| `thumbv7em-none-eabihf` (Cortex-M4F/M7) | 4096 B | 5536 B | **3056 B** |

`service()` cycles at the last step's midpoint, measured with `tools/benchmark`. The 0.3.0 numbers used a `u64` microsecond clock, as the rp-pico example did, and rustc 1.97.1; the 0.4.0 ones rustc 1.100.0. Each step the search visits costs about 11 cycles on RP2040 and 7 on RP2350, down from about 540 and 300.

| Core | Transition | N=4 | N=32 |
|------|------------|-----|------|
| RP2040 (Cortex-M0+) | Step | 3185 → 557 | 18420 → 872 |
| RP2040 (Cortex-M0+) | Linear | 3767 → 699 | 19005 → 1010 |
| RP2350 (Cortex-M33F) | Step | 1705 → 333 | 10053 → 524 |
| RP2350 (Cortex-M33F) | Linear | 1989 → 390 | 10337 → 582 |

RAM on `thumbv6m-none-eabi`. A step is 12 B, as in 0.3.0 against a `u32` clock; against a `u64` clock it was 16 B.

| | 0.3.0 | 0.4.0 |
|-|-------|-------|
| Sequencer, 8 steps | `RgbSequencer8<L>` with a 3 B LED: 168 B | borrowing `RgbSequencer`: 32 B; owning `RgbSequencer<RgbSequenceBuf<8>>`: 160 B |
| Command, 8 steps | `SequencerCommand8<u8>`: 140 B | `SequencerCommand<u8>`: 16 B; with `RgbSequenceBuf<8>`: 140 B |
| Constant 2-step sequence | `RgbSequence<2>` in RAM: 64 B | `static RgbSequenceBuf<2>` in flash: 64 B |

### Breaking

- **Creating and loading a sequencer.** `RgbSequencer::new()` takes neither a clock nor an LED. `load` and `load_and_start` borrow a `&'static RgbSequence`; a sequence built at run time goes to a sequencer with storage for it, through `load_owned` and `load_owned_and_start`.

  ```rust
  // Before
  let mut sequencer = RgbSequencer8::new(led, &timer);
  sequencer.load_and_start(sequence)?;
  // After, borrowing a static
  let mut sequencer = RgbSequencer::new();
  sequencer.load_and_start(&SEQUENCE, millis())?;
  // After, owning a sequence built at run time
  let mut sequencer: RgbSequencer<RgbSequenceBuf<8>> = RgbSequencer::with_storage();
  sequencer.load_owned_and_start(sequence, millis())?;
  ```

- **Type parameters.** `RgbSequencer<'t, I, L, T, N>`, `SequencerAction<D, N>` and `SequencerCommand<Id, D, N>` are `RgbSequencer<S>`, `SequencerAction<S>` and `SequencerCommand<Id, S>`, where `S` is the storage for an owned sequence and defaults to `NoStorage`. `SequencerAction::Load` carries a `&'static RgbSequence`, and `LoadOwned` a sequence by value. `SequenceStep` and `StepPosition` lose their time parameter, and the capacity aliases `RgbSequence4/8/16`, `RgbSequencer4/8/16`, `SequencerAction4/8/16` and `SequencerCommand4/8/16` are removed.

- **Building a sequence** starts from `SequenceBuilder::new()`, which takes its capacity from the destination's type; `RgbSequence::builder()` is removed. `step()` returns the builder, and `build()` checks every rule, `CapacityExceeded` first. `RgbSequence<D, N>` is `RgbSequenceBuf<N>`, and `RgbSequence` is the same struct without the capacity, taken as `&RgbSequence` by everything that plays a sequence, `current_sequence()` included. `RgbSequence::solid()` is removed: a solid color is a single zero-duration `Step`.

  ```rust
  // Before
  let sequence = RgbSequence8::builder()
      .step(RED, Duration::from_millis(500), TransitionStyle::Step)?
      .build()?;
  // After, at compile time
  static SEQUENCE: RgbSequenceBuf<1> = SequenceBuilder::new()
      .step(RED, 500, TransitionStyle::Step)
      .build_const();
  // After, at run time
  let sequence: RgbSequenceBuf<8> = SequenceBuilder::new()
      .step(RED, 500, TransitionStyle::Step)
      .build()?;
  ```

- **Function-based sequences** take `fn(Rgb, u64) -> Rgb` and `fn(u64) -> ServiceTiming`, and `from_function` is a `const fn` on `RgbSequenceBuf<N>`. The timing function returns the hint `service()` returns, and `Forever` when its sequence is done.

  ```rust
  // Before
  fn continuous(_elapsed: Duration) -> Option<Duration> { Some(Duration::ZERO) }
  let breathing = RgbSequence::<0>::from_function(WHITE, breathe, continuous);
  // After
  fn continuous(_elapsed_ms: u64) -> ServiceTiming { ServiceTiming::Continuous }
  static BREATHING: RgbSequenceBuf<0> = RgbSequenceBuf::from_function(WHITE, breathe, continuous);
  ```

- **The clock** is a `u64` of milliseconds, passed as `now` to `start`, `pause`, `resume`, `restart`, `load_and_start`, `service`, `current_position` and `handle_action`. `TimeSource`, `TimeInstant`, `TimeDuration` and the `time` module are removed. Widen a 32-bit tick counter to 64 bits where it is counted: cast at the call, it wraps every 49.7 days and a sequence playing across the wrap jumps.

  ```rust
  // Before
  sequencer.start()?;
  sequencer.handle_action(command.action)?;
  // After
  sequencer.start(millis())?;
  sequencer.handle_action(command.action, millis())?;
  ```

- **Durations** are `u32` milliseconds named `_ms`: step durations, `SequenceStep::duration_ms`, `StepPosition::time_in_step_ms` and `time_until_step_end_ms`, and `RgbSequence::loop_duration_ms()`. `RgbSequence::evaluate`, `find_step_position` and `has_completed` take a `u64` of elapsed milliseconds, and `elapsed_time()` is `elapsed_ms(now)`, an `Option<u64>`.

- **`StepPosition::current_loop` and `Position::loop_number`** are both `loop_index`, 0-based like `step_index`.

- **`RgbLed`, `into_led()` and `into_parts()`** are removed. The application keeps its LED and writes the color `service()` returns, which it does in every state: black when `Idle` or `Loaded`, the paused color when `Paused` and the final color when `Complete`, each with `ServiceTiming::Forever`. Brightness applies in every state. `stop()` and `clear()` write nothing, and the next `service()` returns black.

  ```rust
  // Before
  impl RgbLed for MyLed { fn set_color(&mut self, color: Rgb) { /* ... */ } }
  match sequencer.service()? {
  // After
  let (color, timing) = sequencer.service(millis());
  led.set_color(color);
  match timing {
  ```

- **`ServiceTiming`** is exported from the crate root and `types`, not from `sequencer`. `Complete` is `Forever`: nothing changes until a control call. Idle, loaded and paused sequencers return it too, so completion is read with `state()`. `Delay` holds a `NonZeroU32` of milliseconds.

- **`current_color()` and `peek_next_timing()`** are replaced by `peek(now)`, which returns what `service(now)` would without changing state.

- **`DEFAULT_COLOR_EPSILON`, `with_epsilon()`, `color_epsilon()` and `set_color_epsilon()`** are removed. The application decides which writes to skip, and `Rgb::approx_eq` compares two colors within a threshold.

  ```rust
  if !color.approx_eq(last_written, 128) {
      led.set_color(color);
      last_written = color;
  }
  ```

- **`SequencerError::NoSequenceLoaded`** is removed; no call could return it.

### Added

- `SequenceBuilder::build_const()`, which builds a `static` and turns a broken rule into a compile error, and `SequenceError::message()`, the rule's sentence as a `const fn`.
- `RgbSequencer::with_storage`, `load_owned`, `load_owned_and_start`, `SequencerAction::LoadOwned` and `NoStorage`.
- `RgbSequence::remaining_ms(elapsed_ms)` and `RgbSequencer::remaining_ms(now)`, the time until a finite step-based sequence completes.
- `SequenceError::LoopTooLong`, returned by `build()` when a loop lasts more than 2^31 ms (24.8 days).
- `PartialOrd` and `Ord` on `ServiceTiming`, ordered by urgency, so the hint for several LEDs is the `min` of theirs.
- `RgbSequencer` derives `Clone`, `Copy` where its storage is `Copy`, and `Debug`, and implements `Default`. `RgbSequencer::new()`, `with_storage()` and `SequenceStep::new` are `const fn`.
- `docs/DESIGN.md`, the animation mechanism and the reasons behind the design.

### Changed

- `elapsed_ms` while paused reports the paused position, where playback will resume. It and `current_position` return `None` once the sequencer is `Complete`.
- Clock arithmetic wraps, so no value of `now` can make a call panic, and a long pause no longer makes `resume` jump forward.
- The library no longer depends on `heapless`.
- The examples build their constant sequences as `static`s and write the color `service()` returns. `rp-pico` drops `fugit` and its direct `rp2040-hal` dependency, and `stm32f0-embassy` drops `heapless`.

## [0.3.0] - 2026-08-01

Replaces all floating-point color math with fixed-point integer arithmetic and drops the `palette` dependency. On Cortex-M0/M0+ this removes the software float emulation routines (`__divsf3`, `__addsf3`, `__mulsf3`) entirely.

Measured with `tools/binary-analyzer` against a minimal reference binary:

| Target | 0.2.1 | 0.3.0 | Change |
|--------|-------|-------|--------|
| `thumbv6m-none-eabi` (Cortex-M0/M0+, no FPU) | 3784 B | 2104 B | **-44.4%** |
| `thumbv7em-none-eabihf` (Cortex-M4F/M7, FPU) | 1996 B | 1828 B | **-8.4%** |

RAM per sequence drops too — `SequenceStep<u32>` goes from 20 B to 12 B, and `RgbSequence<u32, 32>` from 712 B to 440 B.

### Breaking

- **Color type** — `palette::Srgb` is replaced by `rgb_sequencer::Rgb`, three `u16` channels running `0..=65535`. `palette` is no longer a dependency, so it can be removed from your `Cargo.toml` unless you use it directly.

  ```rust
  // Before
  Srgb::new(1.0, 0.5, 0.0)
  // After
  Rgb::from_u8(255, 128, 0)   // or Rgb::new(65535, 32768, 0)
  ```

- **`RgbLed::set_color`** now receives an `Rgb`. Convert to your hardware format with integer math:

  ```rust
  // Before
  let duty = (color.red.clamp(0.0, 1.0) * max_duty as f32) as u16;
  // After
  let duty = (color.r as u32 * max_duty as u32 / 65535) as u16;
  // ...or, for 8-bit drivers
  let (r, g, b) = color.to_u8();
  ```

- **Channel fields** are `r`, `g`, `b` rather than `red`, `green`, `blue`.

- **Brightness** is a `u16` where 65535 is full brightness: `set_brightness`, `brightness()` and `SequencerAction::SetBrightness` all changed, as did `Rgb::scale`. The type bounds the range, so out-of-range values are no longer clamped — they cannot be expressed. `0.5` becomes `32768`, `1.0` becomes `65535`. Sixteen bits keep dimming smooth at the bottom of the range, where adjacent factors differ by a single channel count.

- **`colors::hsv` and `colors::hue`** take `u16` arguments. Hue spans the full color wheel across the whole `u16` range, so rotation wraps by plain addition. Use the new `colors::degrees()` helper to convert: `hue(60.0)` becomes `hue(degrees(60))`.

- **`TransitionStyle::EaseOutIn`** is removed. The fast-slow-fast curve saw no use, and its match arm cost every build 56 B on Cortex-M0/M0+ and 32 B on Cortex-M4F/M7 whether or not the variant was named. `EaseInOut` is the nearest replacement; a function-based sequence can reproduce the original curve exactly.

- **`DEFAULT_COLOR_EPSILON`**, `with_epsilon`, `color_epsilon()` and `set_color_epsilon()` use `u16` per-channel thresholds instead of `f32`. The default is 64 out of 65535 (~0.1%), matching the previous `0.001`.

### Added

- `Rgb` with `new`, `from_u8`, `to_u8`, `lerp`, `scale` and `approx_eq` — all `const`, so palettes can be built at compile time.
- `colors::degrees()` for converting degrees to the `u16` hue wheel.
- `FULL` (`u16::MAX`) constant, serving as both the full-scale channel value and the unity brightness factor.
- Coverage for the fixed-point path, including a sweep of every easing curve across the whole Q0.15 progress range against an `f32` reference. 117 integration tests, up from 88.
- `fade_check` example for the RP Pico. It runs PWM at the full 16-bit range, so a channel value maps 1:1 onto a duty cycle and the LED shows exactly what the library computed, and reports the per-frame step size over RTT — the setup used to check the pipeline for banding.

### Changed

- Progress, easing and interpolation use Q0.15 fixed point. Every intermediate fits in 32 bits, so no 64-bit multiply or divide helper is linked in.
- HSV conversion is integer sector math and needs no `libm`.
- CI now runs the integration test suite, which `cargo test --lib` had been skipping, and lints `--all-targets` rather than `--lib` alone.
- Example and tool dependencies updated. `stm32f0-embassy` moves to `embassy-stm32` 0.6.0, which brings `embassy-executor` 0.10.0 and `embassy-sync` 0.8.0 with it: the executor's arch features are renamed `platform-*`, `#[task]` returns a `Result` so `.unwrap()` sits on the token rather than the spawn call, and `ExtiInput` gained a mode parameter. Semver-compatible bumps elsewhere pick up `heapless` 0.9.3, `cortex-m-rt` 0.7.6, `defmt-rtt` 1.3.0 and `embassy-time` 0.5.1. The library's own dependency requirements are unchanged apart from dropping `palette`.
- Lockfiles for the examples and tools are tracked, pinning the dependency set behind the size and cycle measurements and giving users a known-good combination to copy. The library's lockfile stays untracked so CI resolves dependencies the way a downstream consumer does.

### Removed

- The `palette` dependency, and with it `libm` and `fast-srgb8`.

### Notes

Interpolation behaviour is unchanged. `palette::Srgb` was gamma-encoded and its `Mix` was a naive per-channel lerp, so the integer lerp is equivalent — no gamma conversion was introduced.

Measured on hardware against 0.2.1, `service()` is 25-43% faster on RP2040 (Cortex-M0+) and 5-8% faster on RP2350 (Cortex-M33F) at `N=4`. The margin narrows as capacity grows, to 5-13% and around 1% at `N=32`, because the O(N) step search was already integer work. The gap between `Linear` and the most expensive easing curve on Cortex-M0+ fell from 582 cycles to about 15.

## [0.2.1] - 2026-03-11

### Changed
- Updated dependencies in `stm32f0` and `rp-pico` examples
- Updated `stm32f0-embassy` examples for `embassy-stm32` 0.5.0 breaking API changes

### Added
- Dependabot configuration for automated dependency updates
- `documentation` and `readme` fields in `Cargo.toml` for crates.io metadata

## [0.2.0] - 2025-12-16

### Changed
- **BREAKING**: Color constants renamed from `COLOR_*` prefix to simple names (`RED`, `GREEN`, `BLUE`, `WHITE`, `YELLOW`, `CYAN`, `MAGENTA`). `COLOR_OFF` renamed to `BLACK`
- **BREAKING**: `RgbSequencer::current_position()` now returns `Option<Position>` instead of `Option<(usize, u32)>`
- `RgbSequencer::current_position()` now returns the frozen position when paused (previously returned `None`)
- **BREAKING**: Renamed `RgbSequencer::get_state()` to `state()` to follow Rust API naming conventions
- **BREAKING**: `SequenceBuilder::step()` now returns `Result<Self, SequenceError>` instead of panicking when capacity is exceeded
- **BREAKING**: `RgbSequence::solid()` signature changed to remove duration parameter (holds indefinitely)
- **BREAKING**: State transition methods (`start()`, `resume()`, `restart()`) no longer call `service()` internally - applications must explicitly call `service()` to update LED after state changes
- **BREAKING**: `SequenceError::ZeroDurationWithLinear` renamed to `ZeroDurationWithInterpolation` to reflect all interpolating transition styles
- License changed from MIT to dual MIT/Apache-2.0
- README updates for clarity and structure
- Test suite reorganized into dedicated `tests/` directory with integration tests
- Memory analysis tools consolidated and moved to `tools/` directory
- `.gitignore` updated to track `.cargo/config.toml` for examples and ignore `tmp/` directory
- Examples updated to use new convenience methods and type aliases

### Added
- Global brightness control via `RgbSequencer::brightness()`, `set_brightness()` and `SequencerAction::SetBrightness`
- Configurable color epsilon via `RgbSequencer::with_epsilon()`, `color_epsilon()`, and `set_color_epsilon()` for customizable color change detection sensitivity
- `DEFAULT_COLOR_EPSILON` constant for the default threshold value
- `Position` struct for representing playback position with named fields (`step_index`, `loop_number`)
- `colors` module with HSV color space helpers (`hsv()` and `hue()`) for more intuitive color creation
- `RgbSequencer::into_led()` and `into_parts()` methods for extracting LED from sequencer
- `RgbSequence::solid()` convenience method for creating single-color sequences
- `RgbSequencer::peek_next_timing()` method for checking timing hints without state mutation
- `#[inline]` attributes on all simple getter methods for better optimization
- Introduce CHANGELOG.md (this file)
- `CLAUDE.md` file for AI assistant guidance
- Comprehensive CI workflow for automated testing
- ci-local script for verifying CI workflow locally
- Size analysis script for tracking binary size impact
- Benchmark tool (`tools/benchmark/`) for profiling performance on embedded targets (RP2040, RP2350)
- Common color constants: `RED`, `GREEN`, `BLUE`, `WHITE`, `YELLOW`, `CYAN`, `MAGENTA`, `BLACK`
- `load_and_start()` convenience method for `RgbSequencer`
- Type aliases for common capacities: `RgbSequencer4/8/16`, `RgbSequence4/8/16`, `SequencerCommand4/8/16` and `SequencerAction4/8/16`
- `SequenceError::CapacityExceeded` variant for robust error handling
- Easing functions: `TransitionStyle::EaseIn`, `EaseOut`, `EaseInOut`, and `EaseOutIn` for smoother, more natural transitions using quadratic interpolation
- Example projects demonstrating transition styles and breathing effects
- `RgbSequencer::current_position()` method for event detection - enables tracking step and loop changes without callbacks
- `RgbSequence::find_step_position()` is now public for advanced use cases
- Builder validation: `start_color` is rejected with `TransitionStyle::Step`, `landing_color` is rejected with infinite loops
- Development helper scripts: `format.sh` and `cleanup.sh`

### Fixed
- Removed unintended `std` dependency to maintain full `no_std` compatibility
- Color updates now use epsilon-based f32 comparison to prevent spurious LED updates from floating-point rounding errors
- Flame flicker sequences in mode_switcher examples corrected

## [0.1.1] - 2025-11-20

### Changed
- Updated `heapless` dependency version

## [0.1.0] - 2025-11-08

Initial release of rgb-sequencer, a `no_std` embedded RGB LED animation library.

### Added
- Step-based and function-based RGB sequences with linear interpolation
- State machine control (load, start, pause, resume, restart, clear)
- Builder pattern API with loop support and timing compensation
- Trait-based hardware abstraction (`RgbLed`, `TimeSource`)
- Optional `defmt` logging support
- Example projects for STM32F0 and RP Pico

[Unreleased]: https://github.com/HybridChild/rgb-sequencer/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/HybridChild/rgb-sequencer/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/HybridChild/rgb-sequencer/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/HybridChild/rgb-sequencer/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/HybridChild/rgb-sequencer/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/HybridChild/rgb-sequencer/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/HybridChild/rgb-sequencer/releases/tag/v0.1.0
