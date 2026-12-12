# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Time is a plain `u64` of milliseconds, passed as `now` into each call that depends on it, and every duration is a `u32` of milliseconds. Applications no longer write adapter types for their clock. A sequencer has no lifetime, so it can live in a `static`, and one clock reading per frame keeps several LEDs exactly in sync. `service()` no longer converts each step's duration through the platform's time type, which cost a 64-bit division per step for any tick that is not a millisecond, and no 64-bit divide is linked whatever clock the application has. [docs/DESIGN.md](docs/DESIGN.md) gives the reasons.

Flash, measured with `tools/binary-analyzer` (a finite and an endless sequence, opaque clock reading, rustc 1.100.0):

| Target | Before, `u32` ms clock | Before, `u64` ms clock | After |
|--------|------------------------|------------------------|-------|
| `thumbv6m-none-eabi` (Cortex-M0/M0+) | 3720 B | 5000 B | **3256 B** |
| `thumbv7em-none-eabihf` (Cortex-M4F/M7) | 3212 B | 4460 B | **2756 B** |

The 64-bit clock builds linked `__aeabi_uldivmod` and `u64_div_rem`; no build links them now.

`service()` cycles at the last step's midpoint, measured with `tools/benchmark`. The earlier numbers used a `u64` microsecond clock, as the rp-pico example did, and rustc 1.97.1:

| Core | Transition | N=4 | N=8 | N=16 | N=32 |
|------|------------|-----|-----|------|------|
| RP2040 (Cortex-M0+) | Step | 3185 → 595 | 5360 → 650 | 9716 → 738 | 18420 → 915 |
| RP2040 (Cortex-M0+) | Linear | 3767 → 745 | 5940 → 799 | 10739 → 889 | 19005 → 1065 |
| RP2350 (Cortex-M33F) | Step | 1705 → 391 | 2898 → 419 | 5280 → 474 | 10053 → 581 |
| RP2350 (Cortex-M33F) | Linear | 1989 → 450 | 3180 → 478 | 5565 → 534 | 10337 → 640 |

Each step the search visits costs about 11 cycles on RP2040 and 7 on RP2350, down from about 540 and 300.

RAM, from `tools/sizeof-calculator` on a 64-bit host, against a `u64` clock. Against a `u32` clock, steps and sequences are the same size as before.

| Type | Before | After |
|------|--------|-------|
| `SequenceStep` | 16 B | 12 B |
| 4-step sequence, `RgbSequenceBuf<4>` | 120 B | 104 B |
| Sequencer owning a 4-step sequence, `RgbSequencer<RgbSequenceBuf<4>>` | 176 B, with a 3 B LED | 128 B |

Sequences can be built at compile time. Every builder method is a `const fn`, so a constant sequence is a `static` in flash, with no RAM and no code at start-up to build it, and a rule it breaks is a compile error. A sequencer borrows a `&'static RgbSequence`, so several sequencers playing one animation share one copy. A sequence built at run time is owned by a sequencer given storage for it. Capacity is chosen per sequence, and evaluation is compiled once for every capacity. [docs/DESIGN.md](docs/DESIGN.md#sequences-in-rust) gives the reasons.

Flash, measured with `tools/binary-analyzer` (rustc 1.100.0). The firmware's endless sequence becomes a `static`, and its finite one is still built at run time:

| Target | Before | Same firmware, after | Endless sequence a `static` |
|--------|--------|----------------------|-----------------------------|
| `thumbv6m-none-eabi` (Cortex-M0/M0+) | 3256 B | 3032 B | **2948 B** |
| `thumbv7em-none-eabihf` (Cortex-M4F/M7) | 2756 B | 2528 B | **2448 B** |

`service()` is 13–40 cycles faster on RP2040 and 41–55 on RP2350, measured with `tools/benchmark` at the last step's midpoint: `Step` at N=4 goes from 595 to 582 cycles and from 391 to 350.

RAM on `thumbv6m-none-eabi`. Borrowing sequencers cost a reference, and owning ones their sequence. The sequencer before held a 3 B LED, and the sequencers after hold none:

| | Before | After |
|-|--------|-------|
| Sequencer, 8 steps | `RgbSequencer8<L>`: 168 B | borrowing `RgbSequencer`: 32 B; owning `RgbSequencer<RgbSequenceBuf<8>>`: 160 B |
| Command, 8 steps | `SequencerCommand8<u8>`: 140 B | `SequencerCommand<u8>`: 16 B; with `RgbSequenceBuf<8>`: 140 B |
| Constant 2-step sequence | `RgbSequence<2>` in RAM: 64 B | `static RgbSequenceBuf<2>` in flash: 64 B |

A sequencer returns the color its LED should show, and the application writes it. `service(now)` returns `(Rgb, ServiceTiming)` in every state and cannot fail, and the `RgbLed` trait is removed, so the library never touches hardware. Conversion, gamma, skipping unchanged writes, batching several LEDs into one bus transaction, async drivers and bus errors are handled where the application writes the color, by the code that knows what a write costs. A sequencer's type no longer depends on its LED, so sequencers for LEDs of any types share an array, and a borrowing sequencer is `Copy` with `const` constructors. [docs/DESIGN.md](docs/DESIGN.md#output) gives the reasons.

Flash, measured with `tools/binary-analyzer` (rustc 1.100.0). `Rgb::approx_eq` is no longer linked:

| Target | Before | After |
|--------|--------|-------|
| `thumbv6m-none-eabi` (Cortex-M0/M0+) | 2948 B | **2888 B** |
| `thumbv7em-none-eabihf` (Cortex-M4F/M7) | 2448 B | **2376 B** |

`service()` no longer compares against the last color written or stores it, and is 13–29 cycles faster on RP2040 and 8–20 on RP2350, measured with `tools/benchmark` at the last step's midpoint: `Step` at N=4 goes from 582 to 557 cycles and from 350 to 333. A sequencer holds no LED, so on `thumbv6m-none-eabi` it is 8 B smaller than with a 3 B LED.

### Breaking

- **Constructing a sequencer** takes no arguments: neither a clock nor an LED.

  ```rust
  // Before
  let mut sequencer = RgbSequencer8::new(led, &timer);
  // After
  let mut sequencer = RgbSequencer::new();
  ```

- **Step durations** are `u32` milliseconds.

  ```rust
  // Before
  .step(RED, Duration::from_millis(500), TransitionStyle::Linear)?
  // After
  .step(RED, 500, TransitionStyle::Linear)
  ```

- **`start`, `pause`, `resume`, `restart`, `load_and_start`, `service` and `current_position`** take `now`, a `u64` clock reading in milliseconds.

  ```rust
  // Before
  sequencer.start()?;
  sequencer.service()?;
  // After
  sequencer.start(millis())?;
  let (color, timing) = sequencer.service(millis());
  ```

- **`handle_action`** takes `now` too, used by `Start`, `Pause`, `Resume` and `Restart`.

  ```rust
  // Before
  sequencer.handle_action(command.action)?;
  // After
  sequencer.handle_action(command.action, millis())?;
  ```

- **`elapsed_time()`** is `elapsed_ms(now)`, returning an `Option<u64>` of milliseconds.

  ```rust
  // Before
  let elapsed = sequencer.elapsed_time();
  // After
  let elapsed_ms = sequencer.elapsed_ms(millis());
  ```

- **`ServiceTiming::Delay`** holds a `NonZeroU32` of milliseconds.

  ```rust
  // Before
  ServiceTiming::Delay(d) => sleep_ms(d.as_millis()),
  // After
  ServiceTiming::Delay(ms) => sleep_ms(ms.get()),
  ```

- **Function-based sequences** take `fn(Rgb, u64) -> Rgb` and `fn(u64) -> ServiceTiming`. The timing function returns the hint `service()` returns.

  ```rust
  // Before
  fn timing(_elapsed: Duration) -> Option<Duration> { Some(Duration::ZERO) }
  // After
  fn timing(_elapsed_ms: u64) -> ServiceTiming { ServiceTiming::Continuous }
  ```

- **Generic parameters** for time are gone from every type: `RgbSequencer`, `RgbSequence`, `SequenceStep`, `StepPosition`, `SequencerAction` and `SequencerCommand`.

  ```rust
  // Before
  RgbSequencer8<'static, Instant, Led, Timer>
  // After
  RgbSequencer
  ```

- **Durations in the API** are `u32` milliseconds named `_ms`: `SequenceStep::duration_ms`, `StepPosition::time_in_step_ms` and `time_until_step_end_ms`, `RgbSequence::loop_duration_ms()`.

- **`StepPosition::current_loop` and `Position::loop_number`** are both `loop_index`, 0-based like `step_index`.

- **`RgbSequence::evaluate`, `find_step_position` and `has_completed`** take the elapsed time as a `u64` of milliseconds, and `evaluate` returns `(Rgb, ServiceTiming)`.

- **The clock** must be a `u64` of milliseconds. A 32-bit tick counter has to be widened to 64 bits where it is counted, not cast at the call: cast, it wraps every 49.7 days and a sequence playing across the wrap jumps.

- **`TimeSource`, `TimeInstant`, `TimeDuration`** and the `time` module are removed. `ServiceTiming` is exported from the crate root and `types`, not from `sequencer`.

- **`SequencerError::NoSequenceLoaded`** is removed. No call could return it: every state but `Idle` holds a sequence, each control call that needs one refuses `Idle` with `InvalidState`, and `service()` returns black there.

- **Building a sequence** starts from `SequenceBuilder::new()`, which takes its capacity from the destination's type. `step()` returns the builder, and `build()` checks every rule, `CapacityExceeded` first. `RgbSequence::builder()` is removed.

  ```rust
  // Before
  let sequence = RgbSequence8::builder()
      .step(RED, 500, TransitionStyle::Step)?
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

- **`RgbSequence<N>`** is `RgbSequenceBuf<N>`. `RgbSequence` is the same struct without the capacity, taken as `&RgbSequence` by everything that plays a sequence, and `current_sequence()` returns `Option<&RgbSequence>`. `from_function` and `solid` are `const fn` on `RgbSequenceBuf<N>`.

  ```rust
  // Before
  let breathing = RgbSequence::<0>::from_function(WHITE, breathe, continuous);
  // After
  static BREATHING: RgbSequenceBuf<0> = RgbSequenceBuf::from_function(WHITE, breathe, continuous);
  ```

- **`load` and `load_and_start`** borrow a `&'static RgbSequence`. A sequence built at run time goes to a sequencer with storage for it, through `load_owned` and `load_owned_and_start`.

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

- **`RgbSequencer<L, N>`, `SequencerAction<N>` and `SequencerCommand<Id, N>`** are `RgbSequencer<S>`, `SequencerAction<S>` and `SequencerCommand<Id, S>`, where `S` is the storage for an owned sequence and defaults to `NoStorage`. `SequencerAction::Load` carries a `&'static RgbSequence`, and `LoadOwned` carries a sequence by value.

- **The aliases** `RgbSequence4/8/16`, `RgbSequencer4/8/16<L>`, `SequencerAction4/8/16` and `SequencerCommand4/8/16<Id>` are removed. Capacity is written per sequence, as `RgbSequenceBuf<N>`.

- **`RgbLed`** is removed. A sequencer holds no LED: the application writes the color `service()` returns, converting it there.

  ```rust
  // Before
  impl RgbLed for MyLed {
      fn set_color(&mut self, color: Rgb) { /* ... */ }
  }
  // After
  impl MyLed {
      fn set_color(&mut self, color: Rgb) { /* ... */ }
  }
  ```

- **`service()`** returns `(Rgb, ServiceTiming)` in every state, and cannot fail. When `Idle` or `Loaded` the color is black, when `Paused` the color where playback paused, and when `Complete` the color the sequence finished on, each with `ServiceTiming::Forever`. Brightness applies in every state. `stop()` and `clear()` write nothing, and the next `service()` returns black.

  ```rust
  // Before
  match sequencer.service()? {
  // After
  let (color, timing) = sequencer.service(millis());
  led.set_color(color);
  match timing {
  ```

- **`ServiceTiming::Complete`** is `ServiceTiming::Forever`: nothing changes until a control call. Idle, loaded and paused sequencers return it too, so completion is read with `state()`. A timing function returns `Forever` when its sequence is done.

  ```rust
  // Before
  ServiceTiming::Complete => break,
  // After
  ServiceTiming::Forever => break,
  ```

- **`current_color()` and `peek_next_timing()`** are replaced by `peek(now)`, which returns what `service(now)` would without changing state.

  ```rust
  // Before
  let color = sequencer.current_color();
  let timing = sequencer.peek_next_timing()?;
  // After
  let (color, timing) = sequencer.peek(millis());
  ```

- **`DEFAULT_COLOR_EPSILON`, `with_epsilon()`, `color_epsilon()` and `set_color_epsilon()`** are removed. The application decides which writes to skip, and `Rgb::approx_eq` compares two colors within a threshold.

  ```rust
  // Before
  let mut sequencer = RgbSequencer8::with_epsilon(led, &timer, 128);
  // After
  let (color, timing) = sequencer.service(millis());
  if !color.approx_eq(last_written, 128) {
      led.set_color(color);
      last_written = color;
  }
  ```

- **`into_led()` and `into_parts()`** are removed. The application keeps its LED, and `current_sequence()` reads the loaded sequence.

### Added

- `SequenceError::LoopTooLong`, returned by `build()` when a loop lasts more than 2^31 ms (24.8 days).
- `PartialOrd` and `Ord` on `ServiceTiming`, ordered by urgency, so the hint for several LEDs is the `min` of theirs.
- `docs/DESIGN.md`, the animation mechanism and the reasons behind the design.
- `SequenceBuilder::build_const()`, which builds a `static` and turns a broken rule into a compile error, and `SequenceError::message()`, the rule's sentence as a `const fn`.
- `RgbSequencer::with_storage`, `load_owned`, `load_owned_and_start`, `SequencerAction::LoadOwned` and `NoStorage`.
- `SequenceStep::new` is a `const fn`.
- `RgbSequencer` derives `Clone`, `Copy` where its storage is `Copy`, and `Debug`, and implements `Default`. `new()` and `with_storage()` are `const fn`.

### Changed

- `elapsed_ms` while paused reports the paused position, where playback will resume. It and `current_position` return `None` once the sequencer is `Complete`.
- A pause long enough to overflow the old instant type no longer makes `resume` jump forward. Clock arithmetic wraps, so no value of `now` can make a call panic.
- The binary analyzer fails if a 64-bit divide or soft-float routine is linked, and CI builds the benchmarks. Tool reports are tracked in `reports/`.
- `examples/rp-pico` no longer depends on `fugit`.
- The library no longer depends on `heapless`.
- The examples build their constant sequences as `static`s, and the Embassy examples send references to them through their channels.
- The examples write the color `service()` returns, servicing in every state, and `stm32f0-embassy` no longer depends on `heapless`.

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

[Unreleased]: https://github.com/HybridChild/rgb-sequencer/compare/v0.3.0...HEAD
[0.3.0]: https://github.com/HybridChild/rgb-sequencer/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/HybridChild/rgb-sequencer/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/HybridChild/rgb-sequencer/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/HybridChild/rgb-sequencer/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/HybridChild/rgb-sequencer/releases/tag/v0.1.0
