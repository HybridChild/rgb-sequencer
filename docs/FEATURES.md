# Features

## Sequences and Sequencers

An `RgbSequence` describes an animation: a list of color waypoints with durations and transition styles, or a function that computes color from elapsed time. It holds no state and touches no hardware. It is built as an `RgbSequenceBuf<N>`, with room for `N` steps (see [Choosing Sequence Capacity](#choosing-sequence-capacity)), and one known at compile time is a `static` in flash.

An `RgbSequencer` runs one. It holds the state machine and the global brightness, and each time you call `service(now)` it returns the color the LED should show, which your code writes to the LED. It borrows a `static` sequence, so several sequencers driving different LEDs can play the same one, or owns a sequence built at run time; see [Loading Sequences](#loading-sequences).

## Table of Contents

- [Time](#time)
- [Step-Based Sequences](#step-based-sequences)
- [Choosing Sequence Capacity](#choosing-sequence-capacity)
- [Function-Based Sequences](#function-based-sequences)
- [Loading Sequences](#loading-sequences)
- [Colors](#colors)
- [Predefined Colors](#predefined-colors)
- [State Machine](#state-machine)
- [Servicing the Sequencer](#servicing-the-sequencer)
- [Pause and Resume](#pause-and-resume)
- [Global Brightness Control](#global-brightness-control)
- [Multi-LED Control](#multi-led-control)
- [Command-Based Control](#command-based-control)
- [Querying Sequencer State](#querying-sequencer-state)

## Time

The sequencer never reads a clock. Every call that depends on time takes `now`, a `u64` clock reading in milliseconds from whatever clock the platform has. The examples below call `millis()` for that reading:

| Platform | `now` |
|----------|-------|
| Embassy | `Instant::now().as_millis()` |
| RP2040 HAL | `timer.get_counter().ticks() / 1000` |
| SysTick |  a `u64` counter you keep: increment it in the SysTick interrupt |

Keep the reading 64 bits wide all the way from the hardware. A 32-bit counter cast to `u64` wraps every 49.7 days, and a sequence playing across the wrap jumps; [DESIGN.md](DESIGN.md#time) says exactly how.

Durations are `u32` milliseconds. One loop of a sequence, and so any one step, lasts at most 2^31 ms (24.8 days); `build()` returns `SequenceError::LoopTooLong` beyond that.

## Step-Based Sequences

Step-based sequences define animations as a series of color waypoints with explicit durations and transition styles.

### Basic Step Construction

To make a sequence a `static`, end the builder with `build_const()`. This works because every builder method is a `const fn`: the compiler builds the sequence, it sits in flash, and no code runs at start-up to create it:

```rust
static RED_THEN_GREEN: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(RED, 1000, TransitionStyle::Step)
    .step(GREEN, 500, TransitionStyle::Linear)
    .build_const();
```

A sequence that breaks a rule fails to compile, and the rule is the error:

```text
error[E0080]: evaluation panicked: zero-duration steps must use Step transition (interpolating transitions require non-zero duration)
```

A sequence built from values known only at run time, such as user configuration or input, uses `build()`, which returns a broken rule as a `SequenceError`:

```rust
let my_blink: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(picked_color, on_ms, TransitionStyle::Step)
    .step(BLACK, off_ms, TransitionStyle::Step)
    .build()?;
```

`step()` never panics. Every rule, including [capacity](#choosing-sequence-capacity), is checked when the sequence is built.

### Transition Styles

- `TransitionStyle::Step`: Instantly jumps to the target color and holds it for the duration. Perfect for discrete animations like blinking or status indicators.
- `TransitionStyle::Linear`: Smoothly interpolates from the previous color to the target color over the step's duration using linear RGB interpolation. Ideal for smooth fades and color transitions.
- `TransitionStyle::EaseIn`: Starts slowly and accelerates toward the target color using quadratic interpolation. Creates smooth, natural-looking entries into color transitions.
- `TransitionStyle::EaseOut`: Starts quickly and decelerates toward the target color using quadratic interpolation. Creates smooth, natural-looking exits from color transitions.
- `TransitionStyle::EaseInOut`: Starts slowly, accelerates in the middle, and decelerates at the end using quadratic interpolation. Creates the smoothest transitions with gentle starts and stops.

**Performance Note:** All transition styles use fixed-point integer math. Easing costs at most 14 cycles per `service()` over `Linear` on RP2040 (Cortex-M0+), so there is no need to avoid it on non-FPU targets; the [README](../README.md#timing) has the measurements.

### Zero-Duration Steps

For steps with `TransitionStyle::Step`, setting zero-duration is allowed and serves as a color waypoint:

```rust
static YELLOW_FLASH: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(YELLOW, 0, TransitionStyle::Step)       // Yellow waypoint
    .step(BLACK, 1000, TransitionStyle::Linear)   // Fade to black
    .loop_count(LoopCount::Infinite)
    .build_const();
```

This creates a sequence that on each loop iteration, will jump to yellow and then smoothly transition to black (off).

Zero-duration steps with `TransitionStyle != Step` are invalid and are rejected when the sequence is built.

### Start Color for Smooth Entry

The `start_color()` method allows you to define a color to interpolate from at the very beginning of the sequence.

```rust
static RED_BLUE: RgbSequenceBuf<2> = SequenceBuilder::new()
    .start_color(BLACK)  // Start from black
    .step(RED, 2000, TransitionStyle::Linear)  // Fade to red
    .step(BLUE, 2000, TransitionStyle::Linear)  // Fade to blue
    .loop_count(LoopCount::Infinite)
    .build_const();
```

**Behavior:**
- **First loop**: Uses `start_color` for interpolation to first step (black → red)
- **Subsequent loops**: Uses last step's color for interpolation to first step (blue → red)

Useful for creating smooth entry animations from current color into new looping sequence without affecting loop-to-loop transitions.

**Validation:** As a guard against mistakes, the builder rejects sequences where `start_color` is set but the first step uses `TransitionStyle::Step`. In such a case `start_color` would serve no purpose and be silently ignored.

### Landing Color for Completion

For finite sequences, you can specify a `landing_color` to display after all loops complete:

```rust
static BLINK_THEN_BLUE: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(RED, 500, TransitionStyle::Step)
    .step(GREEN, 500, TransitionStyle::Step)
    .loop_count(LoopCount::Finite(3))
    .landing_color(BLUE)  // Turn blue when done
    .build_const();
```

**Behavior:** The sequence blinks red/green 3 times then turns blue and stays blue.

If no `landing_color` is specified, the LED holds the last step's color.

**Validation:** The builder rejects sequences where `landing_color` is set with `LoopCount::Infinite`, since infinite sequences never complete and thus never reach the landing color.

### Loop Count

Control how many times a sequence repeats:

```rust
// Run once and stop (default)
.loop_count(LoopCount::Finite(1))

// Run 5 times and stop
.loop_count(LoopCount::Finite(5))

// Run forever
.loop_count(LoopCount::Infinite)
```

## Choosing Sequence Capacity

`RgbSequenceBuf<N>` has room for `N` steps, at 12 bytes each, and `N` is a maximum. For a `static`, write the exact count, since every slot is flash. A sequence built at run time needs `N` large enough for the most steps it can be given; `build()` returns `SequenceError::CapacityExceeded` if more are added. [Function-based sequences](#function-based-sequences) have no steps and use `N = 0`.

The builder takes its capacity from the destination's type, so `N` is written once. Name it on the builder only where nothing else does:

```rust
static RAINBOW: RgbSequenceBuf<3> = SequenceBuilder::new()  // N from the static
    .step(RED, 4000, TransitionStyle::Linear)
    .step(GREEN, 4000, TransitionStyle::Linear)
    .step(BLUE, 4000, TransitionStyle::Linear)
    .loop_count(LoopCount::Infinite)
    .build_const();

let mut builder = SequenceBuilder::<32>::new();  // N named on the builder
for (color, duration_ms) in waypoints {
    builder = builder.step(color, duration_ms, TransitionStyle::Linear);
}
let sequence = builder.build()?;
```

Unused capacity costs no `service()` time: the step search walks only the steps in use.

## Function-Based Sequences

Function-based sequences use custom functions to compute colors algorithmically based on elapsed time. This enables mathematical animations, procedural patterns, and dynamic effects that would be difficult to express with discrete steps.

### Creating a Function-Based Sequence

```rust
// Define color function
fn breathing_effect(base_color: Rgb, elapsed_ms: u64) -> Rgb {
    // Calculate breathing cycle (4 seconds), narrowed to u32 as explained below
    let time_in_cycle = (elapsed_ms as u32 % 4000) as f32 / 4000.0;
    let angle = time_in_cycle * 2.0 * core::f32::consts::PI;
    
    // Sine wave brightness (10% to 100%)
    let brightness = 0.1 + 0.45 * (1.0 + libm::sinf(angle));
    
    // The library is float-free; an effect function may still use f32 if it
    // wants to, then hand back a 16-bit scale factor.
    base_color.scale((brightness * 65535.0) as u16)
}

// Define timing function
fn continuous_timing(_elapsed_ms: u64) -> ServiceTiming {
    ServiceTiming::Continuous  // Update every frame
}

// Create sequence: from_function is a const fn, so this is a static too
static BREATHING: RgbSequenceBuf<0> =
    RgbSequenceBuf::from_function(WHITE, breathing_effect, continuous_timing);
```

### The Two Functions

Function-based sequences require two custom function definitions:

#### 1. Color Function: `fn(Rgb, u64) -> Rgb`

Computes the LED color for a given elapsed time:
- **First parameter**: The base color
- **Second parameter**: Milliseconds elapsed since the sequence started
- **Returns**: The color to display at this time

This design allows the same function to be reused with different base colors:

```rust
// Same function, different colors
static RED_PULSE: RgbSequenceBuf<0> =
    RgbSequenceBuf::from_function(RED, breathing_effect, continuous_timing);

static BLUE_PULSE: RgbSequenceBuf<0> =
    RgbSequenceBuf::from_function(BLUE, breathing_effect, continuous_timing);
```

#### 2. Timing Function: `fn(u64) -> ServiceTiming`

Tells the sequencer when it needs to be serviced again:
- **Parameter**: Milliseconds elapsed since the sequence started
- **Returns**: When to service next, which `service()` returns unchanged
  - `ServiceTiming::Continuous` - Continuous animation, call `service()` at your desired frame rate
  - `ServiceTiming::Delay(ms)` - Static color period - the LED needs updating after `ms` milliseconds, a `NonZeroU32` (a zero delay is `Continuous`)
  - `ServiceTiming::Forever` - Sequence is done - the color holds, and the sequencer moves to `Complete`

Example with completion:

```rust
fn timed_pulse(elapsed_ms: u64) -> ServiceTiming {
    if elapsed_ms < 5000 {
        ServiceTiming::Continuous  // Animate for 5 seconds
    } else {
        ServiceTiming::Forever  // Then complete
    }
}
```

#### Elapsed Time Is 64 Bits

Both functions receive the elapsed time as a `u64`, so an effect is correct at any uptime. On a 32-bit target, dividing a `u64` links a 64-bit divide helper (about 900 B on Cortex-M0). An effect that can accept one glitch every 49.7 days can narrow to `u32` first, as `breathing_effect` above does.

### Role of Base Color

For function-based sequences, the "base color" passed to `from_function()` serves as the color that gets passed to your color function and is available for your function to modulate, blend, use as a reference or ignore.

This allows for flexible color-agnostic functions:

```rust
// Organic fire flicker using multiple sine waves
fn fire_flicker(base: Rgb, elapsed_ms: u64) -> Rgb {
    // Restart the time base hourly: an f32 holds whole milliseconds only up to
    // 2^24 (4.7 hours), and the seam is lost in the flicker.
    let t = (elapsed_ms as u32 % 3_600_000) as f32 / 1000.0;
    
    // Combine multiple frequencies for organic look
    let flicker1 = libm::sinf(t * 7.0);
    let flicker2 = libm::sinf(t * 13.0) * 0.5;
    let flicker3 = libm::sinf(t * 23.0) * 0.25;
    
    let combined = (flicker1 + flicker2 + flicker3) / 1.75;
    let brightness = 0.7 + 0.3 * combined;
    
    base.scale((brightness * 65535.0) as u16)
}

const ORANGE: Rgb = Rgb::from_u8(255, 102, 0);

static FLAME: RgbSequenceBuf<0> =
    RgbSequenceBuf::from_function(ORANGE, fire_flicker, continuous_timing);
```

### Step-based vs. Function-based Sequences

Use step-based sequences when:
- Simple sequences like setting static colors or blinking
- You have a fixed set of color waypoints
- Your animation fits naturally into discrete stages

Use function-based sequences when:
- Your color patterns don't fit into discrete steps
- Your animation depends on complex calculations

## Loading Sequences

A sequencer plays a sequence it borrows or one it owns.

**Borrowed.** `load(&'static RgbSequence)` takes a reference, usually to a `static`. `RgbSequence` is `RgbSequenceBuf<N>` with the capacity erased, and `&RgbSequenceBuf<N>` coerces to it, so one sequencer borrows sequences of any capacity. The sequencer stores only the reference, so any number of sequencers can share and play the same `static` sequence:

```rust
let mut sequencer = RgbSequencer::new();
sequencer.load_and_start(&RAINBOW, millis())?;
```

**Owned.** A sequence built at run time cannot be a `static`, so the sequencer holds it by value, in storage named by its type parameter. `with_storage` creates a sequencer with that room, and `load_owned` moves a sequence of exactly that type into it:

```rust
let mut sequencer: RgbSequencer<RgbSequenceBuf<1>> = RgbSequencer::with_storage();

let now = millis();
let fade = SequenceBuilder::new()
    .start_color(sequencer.peek(now).0)  // From the color it shows now
    .step(picked, 1000, TransitionStyle::Linear)
    .build()?;
sequencer.load_owned_and_start(fade, now)?;

sequencer.load(&RAINBOW);  // An owning sequencer can still borrow
```

## Colors

The `Rgb` type holds three `u16` channels running `0..=65535`. This is a normalized value rather than a hardware value: the application scales each channel to whatever its hardware wants, where it writes the color. Sixteen bits doubles as a natural PWM duty, and keeps interpolation fine enough that slow fades show no banding on 8-bit hardware.

```rust
use rgb_sequencer::{BLACK, Rgb};

let orange = Rgb::from_u8(255, 128, 0);   // 255 maps to exactly 65535
let dim    = orange.scale(16384);         // 25% - scale factor, 65535 leaves it unchanged
let blend  = orange.lerp(BLACK, 16384);   // Q0.15 factor, 32768 = fully BLACK
let (r, g, b) = orange.to_u8();           // for WS2812 and other 8-bit drivers
```

All of `new`, `from_u8`, `to_u8`, `lerp` and `scale` are `const`, so palettes can be built at compile time.

### HSV

The `colors` module converts from HSV, using integer math only:

```rust
use rgb_sequencer::colors::{degrees, hsv, hue};

let red    = hue(0);
let green  = hue(degrees(120));
let pastel = hsv(degrees(200), 32768, 65535);  // half saturation, full value
```

Hue spans the full color wheel across the whole `u16` range, so rotating is plain addition and wraps for free:

```rust
current_hue = current_hue.wrapping_add(512);  // no range check needed
let color = hue(current_hue);
```

`saturation` and `value` run `0..=65535`. Because a sixth of 65536 is not an integer, only red and cyan sit exactly on a sector boundary, and `degrees()` puts the other primaries and secondaries up to 3 parts from the exact color — invisible at 8 bits, but worth knowing if you assert on exact values.

## Predefined Colors

The library provides constants for common colors:

```rust
use rgb_sequencer::{RED, GREEN, BLUE};

static RGB_CYCLE: RgbSequenceBuf<3> = SequenceBuilder::new()
    .step(RED, 500, TransitionStyle::Step)
    .step(GREEN, 500, TransitionStyle::Step)
    .step(BLUE, 500, TransitionStyle::Step)
    .build_const();
```

**Available Constants:**

| Constant | Value |
|----------|-------|
| `BLACK` | `Rgb::new(0, 0, 0)` |
| `RED` | `Rgb::new(FULL, 0, 0)` |
| `GREEN` | `Rgb::new(0, FULL, 0)` |
| `BLUE` | `Rgb::new(0, 0, FULL)` |
| `WHITE` | `Rgb::new(FULL, FULL, FULL)` |
| `YELLOW` | `Rgb::new(FULL, FULL, 0)` |
| `CYAN` | `Rgb::new(0, FULL, FULL)` |
| `MAGENTA` | `Rgb::new(FULL, 0, FULL)` |

`FULL` is also exported, and equals `u16::MAX` (65535).

## State Machine

The sequencer implements a state machine that validates operation preconditions and prevents invalid state transitions.

### States

- `Idle`: No sequence loaded; `service()` returns black
- `Loaded`: Sequence loaded but not started; `service()` returns black
- `Running`: Sequence playing; `service()` returns its color at `now`
- `Paused`: Sequence frozen; `service()` returns the color where it paused
- `Complete`: Sequence finished; `service()` returns the color it finished on, for a [step-based sequence](#step-based-sequences) the [landing color](#landing-color-for-completion) or last step's color

### Control Calls and Resulting States

| Method         | Required State                     | Result State | `service()` then returns    |
|----------------|------------------------------------|--------------|-----------------------------|
| `load()`, `load_owned()` | Any                      | `Loaded`     | Black                       |
| `start(now)`   | `Loaded`                           | `Running`    | The sequence from its start |
| `pause(now)`   | `Running`                          | `Paused`     | The color where it paused   |
| `resume(now)`  | `Paused`                           | `Running`    | The sequence from the pause |
| `restart(now)` | `Running`, `Paused`, or `Complete` | `Running`    | The sequence from its start |
| `stop()`       | `Running`, `Paused`, or `Complete` | `Loaded`     | Black                       |
| `clear()`      | Any                                | `Idle`       | Black                       |

Calling a method from an invalid state returns `SequencerError::InvalidState`, which names the expected and the actual state. `service(now)` is accepted in every state, and changes state only when a running sequence finishes, moving it to `Complete`.

### Control Calls vs. `service()`

Control calls only change state, and `service()` turns the state into a color for you to write. This separation provides:

1. **Consistency** - Every control call works the same way
2. **Flexibility** - Start multiple sequencers, then service them together
3. **Control** - You decide when hardware I/O occurs

So a control call shows on the LED once you write what the next `service()` returns: after `stop()`, that is black.

### Checking State

```rust
match sequencer.state() {
    SequencerState::Running => {
        // Safe to call pause(), stop(), restart()
    }
    SequencerState::Paused => {
        // Safe to call resume(), stop(), restart()
    }
    SequencerState::Complete => {
        // Sequence finished, safe to call restart(), stop(), clear()
    }
    _ => {
        // ... handle other states
    }
}

// Convenience methods
if sequencer.is_paused() {
    sequencer.resume(now)?;
}
```

## Servicing the Sequencer

The `service()` method is the heart of the sequencer. It calculates the color for the current time and returns it, with a hint for when to call again. It answers in every state and cannot fail.

### Understanding the Return Value

```rust
let mut led = MyLed::new();
let mut sequencer = RgbSequencer::new();

sequencer.load(&TRAFFIC_LIGHT);
sequencer.start(millis()).unwrap();

loop {
    let (color, timing) = sequencer.service(millis());
    led.set_color(color);  // Your conversion and write

    match timing {
        ServiceTiming::Continuous => {
            // Continuous color change in progress
            // Sleep for your desired frame rate (e.g., 16ms for ~60fps)
            sleep_ms(16);
        }
        ServiceTiming::Delay(ms) => {
            // Holding a static color
            // Sleep for this exact number of milliseconds
            sleep_ms(ms.get());
        }
        ServiceTiming::Forever => {
            // Nothing changes until a control call
            // Here, the finite sequence has finished
            break;
        }
    }
}
```

`Forever` says only when to call again: nothing changes until a control call. A running sequence that has finished returns it and moves the sequencer to `Complete`, and an idle, loaded or paused sequencer returns it too, so read `state()` to know whether the sequence finished.

For [function-based sequences](#function-based-sequences), `service()` calls the [timing function](#2-timing-function-fnu64---servicetiming) internally and forwards its hint.

### Timing Accuracy and Drift Prevention

The color shown is the color for `now`, so `service()` needs no precise schedule:

- **No drift**: A late `service()` shows the color for the current time, not a frame behind
- **Jitter resistant**: Variations in your main loop timing don't accumulate
- **Synchronization**: Sequencers started and serviced with the same `now` stay exactly in sync

[The core idea](DESIGN.md#the-core-idea) in DESIGN.md explains why this holds.

### Writing the Color

Convert the color where you write it: a multiply and a shift for a PWM duty of any depth, or `to_u8()` for 8-bit drivers such as the WS2812.

```rust
fn set_color(&mut self, color: Rgb) {
    let duty = |channel: u16| (channel as u32 * self.max_duty as u32 / 65535) as u16;
    self.red.set_duty(duty(color.r));
    self.green.set_duty(duty(color.g));
    self.blue.set_duty(duty(color.b));
}
```

Which writes to skip is yours to decide, since you know what a write costs. Rewriting an unchanged PWM duty has no visible effect, so writing on every call is fine. An LED behind an I2C or SPI driver can skip unchanged colors with `!=`, or near-identical ones with `Rgb::approx_eq`:

```rust
let (color, timing) = sequencer.service(now);
if !color.approx_eq(last_written, 64) {  // Some channel moved a quarter of an 8-bit step
    driver.write(color)?;
    last_written = color;
}
```

An async driver is awaited where the color is written, and a bus error is handled there. Several LEDs behind one bus can go out in one transaction, as [Multi-LED Servicing](#multi-led-servicing) shows.

## Pause and Resume

Pausing freezes the playback position, and resuming continues from it, as if the pause never occurred. Time spent paused is not counted in elapsed time, which is what a function-based sequence's functions receive and what `elapsed_ms()` returns.

```rust
sequencer.load(&RAINBOW);
sequencer.start(millis())?;

loop {
    let now = millis();

    // Pause on button press
    if button_pressed() && sequencer.state() == SequencerState::Running {
        sequencer.pause(now)?;
    }

    // Resume on button release
    if button_released() && sequencer.state() == SequencerState::Paused {
        sequencer.resume(now)?;  // Continues from where it paused
    }

    let (color, _) = sequencer.service(now);  // The frozen color while paused
    led.set_color(color);
}
```

Useful for interactive color UI.

## Global Brightness Control

A global `brightness` can be set for each individual sequencer, which allows you to dim or brighten all colors without modifying the sequence itself.

### Basic Usage

```rust
let mut sequencer = RgbSequencer::new();
sequencer.load(&RAINBOW);

// Set brightness to 50%
sequencer.set_brightness(32768);

sequencer.start(millis())?;
```

**Brightness range:**
- `65535` (default, the `FULL` constant): Full brightness
- `0`: LED off (black)

The `u16` bounds the range, so there is nothing to clamp.

```rust
// Query current brightness
let current = sequencer.brightness();  // Returns 0..=65535
```

The factor is 16-bit so that dimming stays smooth at the bottom of the range, where the eye is most sensitive: adjacent low factors differ by one channel count rather than jumping in steps of 257.

Full brightness is skipped rather than multiplied through, so leaving it at the default costs nothing per `service()` call.

Brightness can be changed at any time and shows at the next `service()`, whatever the state: a paused or completed sequencer returns its color at the new brightness.

Brightness affects all sequences uniformly both step-based and function-based and any `TransitionStyle`.

Use cases:
- Night Mode
- Battery Saving
- Ambient Light Adaptation
- Fade In/Out Effects

## Multi-LED Control

A sequencer holds no LED, so its type is the same whatever LED it serves, and sequencers playing the same `static` share one copy of it. Read the clock once per frame and pass the same `now` to every sequencer, so they stay exactly in sync.

`ServiceTiming` orders by urgency, `Continuous` < `Delay` (shortest first) < `Forever`, so the hint for several LEDs is the `min` of theirs.

### Separate Sequencers

The simplest approach—create a sequencer for each LED, and write each color to its LED, whatever its type:

```rust
let mut sequencer_1 = RgbSequencer::new();
let mut sequencer_2 = RgbSequencer::new();

sequencer_1.load(&RAINBOW);
sequencer_2.load(&RED_PULSE);

let now = millis();
sequencer_1.start(now)?;
sequencer_2.start(now)?;

loop {
    let now = millis();  // One reading for both

    let (color_1, timing_1) = sequencer_1.service(now);
    led_1.set_color(color_1);

    let (color_2, timing_2) = sequencer_2.service(now);
    led_2.set_color(color_2);

    match timing_1.min(timing_2) {
        ServiceTiming::Continuous => sleep_ms(16),      // Either has continuous animation
        ServiceTiming::Delay(ms) => sleep_ms(ms.get()), // Sleep until first change
        ServiceTiming::Forever => break,                // Both done
    }
}
```

### Multi-LED Servicing

Sequencers for any LEDs sit in one array. `RgbSequencer::new()` is a `const fn` and a sequencer that only borrows is `Copy`, so `[RgbSequencer::new(); 3]` builds one. Zip the sequencers with their LEDs, or with a pixel buffer that goes to the driver in one transaction, and fold the returned [`ServiceTiming`](#understanding-the-return-value) values with `min`, starting from `Forever`:

```rust
use rgb_sequencer::{BLACK, RgbSequencer, ServiceTiming};

let mut sequencers = [RgbSequencer::new(); 3];
let mut frame = [BLACK; 3];

// ... load and start the sequencers ...

let now = millis();
let mut timing = ServiceTiming::Forever;

for (pixel, sequencer) in frame.iter_mut().zip(&mut sequencers) {
    let (color, hint) = sequencer.service(now);
    *pixel = color;
    timing = timing.min(hint);  // Most urgent so far
}
driver.write(&frame)?;  // All three in one bus transaction

match timing {
    ServiceTiming::Continuous => sleep_ms(16),      // Sleep for desired frame rate
    ServiceTiming::Delay(ms) => sleep_ms(ms.get()), // Sleep until next step change
    ServiceTiming::Forever => break,                // All sequences done
}
```

LEDs of different types, such as one on TIM1 and another on TIM3, are written each by name beside the array. See the [Embassy Rainbow Capture example](../examples/stm32f0-embassy/README.md#rainbow_capture) for a complete implementation.

## Command-Based Control

For task-based systems (Embassy, RTOS, async runtimes), you can use the command-based control pattern to route commands to sequencers. This decouples control logic from LED servicing by using message passing.

Use `Id` in multi-LED scenarios. `Id` is a generic so you can use any identifier type (`u8`, `&'static str`, enums, etc.).

### Core Concept

The `SequencerCommand<Id, S>` type packages an action with a target identifier:

```rust
pub struct SequencerCommand<Id, S = NoStorage> {
    pub led_id: Id,
    pub action: SequencerAction<S>,
}

pub enum SequencerAction<S = NoStorage> {
    Load(&'static RgbSequence),
    LoadOwned(S),
    Start,
    Stop,
    Pause,
    Resume,
    Restart,
    Clear,
    SetBrightness(u16),
}

// Send a command from wherever the decision is made
COMMAND_CHANNEL.send(SequencerCommand::new(0, SequencerAction::Load(&RAINBOW))).await;

// Receive command, dispatch action to sequencer, and show the result
let command = COMMAND_CHANNEL.receive().await;
let now = Instant::now().as_millis();
if let Err(e) = sequencer.handle_action(command.action, now) {
    // Handle error
}
let (color, timing) = sequencer.service(now);
led.set_color(color);
```

`handle_action` takes `now` because `Start`, `Pause`, `Resume` and `Restart` need it; the other actions ignore it. Read the clock when the command is handled, not when it is sent, so time spent in the channel does not count. Like every control call, it changes only state, so service the sequencer right after it and the LED shows the result without waiting for the next frame.

`Load` sends a reference to a `static`, so with the default storage, `NoStorage`, a command is small: 16 B for `SequencerCommand<u8>` on a 32-bit target. `LoadOwned` hands a sequence built at run time to a sequencer that owns its sequences. It needs the sequencer's storage type on the command, `SequencerCommand<Id, RgbSequenceBuf<N>>`, and every command then grows to that sequence's size: 140 B for `SequencerCommand<u8, RgbSequenceBuf<8>>`. With `NoStorage`, `LoadOwned` cannot be constructed.

See [Embassy examples](../examples/stm32f0-embassy/README.md) for complete implementations: `mode_switcher` sends statics, and `rainbow_capture` also sends a sequence built from a captured color.

## Querying Sequencer State

Beyond checking the state machine, you can query other aspects of a sequencer:

```rust
let now = millis();

// What service(now) would return, without changing state
let (color, timing) = sequencer.peek(now);

// Get elapsed time, frozen while paused. None in any other state.
if let Some(elapsed_ms) = sequencer.elapsed_ms(now) {
    println!("Sequence is {} ms in", elapsed_ms);
}

// Get a reference to the loaded sequence
if let Some(sequence) = sequencer.current_sequence() {
    let steps = sequence.step_count();
    let loop_ms = sequence.loop_duration_ms();
    // ... inspect sequence properties

    // Check if a finite sequence has completed at a given elapsed time
    if sequence.has_completed(30_000) {
        // Done within 30 seconds
    }
}
```

### Event Detection with Position Tracking

For step-based sequences, you can detect when the sequencer enters a new step or starts a new loop iteration:

```rust
// Simple event detection using current_position()
let mut last_position = None;

loop {
    let now = millis();
    let (color, _) = sequencer.service(now);
    led.set_color(color);

    let current = sequencer.current_position(now);
    if current != last_position {
        if let Some(position) = current {
            println!("Entered step {} in loop {}", position.step_index, position.loop_index);
            // Trigger event, play sound, update UI, etc.
        }
        last_position = current;
    }

    sleep_ms(16);
}

// Detailed timing using find_step_position()
if let (Some(sequence), Some(elapsed_ms)) =
    (sequencer.current_sequence(), sequencer.elapsed_ms(now))
{
    if let Some(pos) = sequence.find_step_position(elapsed_ms) {
        println!("Step {}: {} ms in, {} ms remaining",
            pos.step_index,
            pos.time_in_step_ms,
            pos.time_until_step_end_ms
        );
    }
}
```

Use cases:
- **Event detection**: Trigger actions when entering specific steps (play sounds, update UI, log events)
- **Debugging**: Inspecting sequence state during development

Note: `current_position(now)` returns `None` for function-based sequences since they don't have discrete steps, and once the sequencer is `Complete`.
