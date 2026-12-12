# rgb-sequencer

A lightweight Rust library for animating individual RGB LEDs in embedded systems through programmable color sequences.

[![Platform](https://img.shields.io/badge/platform-no__std-blue)](https://github.com/HybridChild/rgb-sequencer)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](https://github.com/HybridChild/rgb-sequencer)

---

## Overview

**rgb-sequencer** provides a framework for creating and executing RGB LED animations on resource-constrained embedded devices. Define high-level sequences and let the library work out the color at every moment, with interpolation and timing hints. Your code writes the color to the LED.

**Key features:**
- **Smooth color transitions** - Linear interpolation and quadratic easing
- **Cortex-M0 friendly** - No floating point: all color math is fixed-point integer arithmetic
- **Flash or RAM** - Build sequences at compile time into flash, or at run time into RAM
- **Compile-time validation** - A broken static sequence fails to compile.
- **Platform independent** - The library returns the color and your code writes the LED, in whatever format and over whatever bus it uses
- **No unnecessary polling** - Service hints allow efficient wake schedules
- **Brightness control** - Global brightness adjustment without recreating sequences
- **Pause/resume** - Playback continues exactly where it paused
- **Drift-free timing** - Sequencers given the same clock stay in sync
- **Multi-LED support** - Independent sequencers, command-based control

## Quick Start

### Add Dependency
```toml
[dependencies]
rgb-sequencer = "0.3"
```

### Minimal Example
```rust
use rgb_sequencer::{
    Rgb, RgbSequenceBuf, RgbSequencer, SequenceBuilder, ServiceTiming,
    TransitionStyle, LoopCount, WHITE, BLACK
};

// 1. Write a color to your hardware
struct MyLed {
    // Your GPIO pins, PWM channels, etc.
}

impl MyLed {
    fn set_color(&mut self, color: Rgb) {
        // Channels are 0..=65535. Scale to your hardware's format:
        //   PWM:    (color.r as u32 * max_duty as u32 / 65535) as u16
        //   8-bit:  let (r, g, b) = color.to_u8();
    }
}

// 2. Define a blinking sequence. Durations are milliseconds, and the 2 is the
//    number of steps. It is built at compile time and sits in flash; a broken
//    rule, such as a fade with no duration, is a compile error.
static BLINK: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(WHITE, 500, TransitionStyle::Step)    // Snap to white and hold
    .step(BLACK, 500, TransitionStyle::Linear)  // Fade out to off
    .loop_count(LoopCount::Infinite)            // Loop indefinitely
    .build_const();

// 3. Create sequencer and start. It borrows the static sequence. The sequencer
//    reads no clock: pass it the time as a u64 count of milliseconds, here millis().
let mut led = MyLed { /* ... */ };
let mut sequencer = RgbSequencer::new();

sequencer.load_and_start(&BLINK, millis()).unwrap();

// 4. Service in your main loop, write the color it returns, and use the timing
//    hint for optimal sleep duration
loop {
    let (color, timing) = sequencer.service(millis());
    led.set_color(color);

    match timing {
        ServiceTiming::Continuous => {
            // Color is changing - sleep for desired frame rate
            sleep_ms(16);  // ~60 FPS
        }
        ServiceTiming::Delay(ms) => {
            // Color is holding - sleep until it next changes
            sleep_ms(ms.get());
        }
        ServiceTiming::Forever => {
            // Nothing changes until a control call
            break;
        }
    }
}
```

## Documentation

- **[FEATURES.md](docs/FEATURES.md)** - Complete feature guide with examples
- **[DESIGN.md](docs/DESIGN.md)** - How the animation mechanism works, and the reasons behind the design

## Colors

Colors are `Rgb`, three `u16` channels running `0..=65535`:

```rust
use rgb_sequencer::{Rgb, RED};

let orange = Rgb::from_u8(255, 128, 0);  // const-friendly, 255 maps to 65535 exactly
let half    = RED.scale(32768);          // 50% brightness - scale factor, 65535 = unchanged
let blend   = RED.lerp(orange, 16384);   // 50% toward orange - Q0.15 factor, 32768 = fully orange
let (r, g, b) = orange.to_u8();          // for WS2812 and other 8-bit drivers
```

Sixteen bits per channel is both a normalized value and a natural 16-bit PWM duty, so most hardware needs only a multiply and a shift. Interpolation happens at full 16-bit precision, so slow fades show no banding on 8-bit hardware.

Two scales are in play above, and they are not interchangeable. Channel values and scaling factors run to 65535, so `scale` takes a factor where 65535 leaves a color unchanged. Interpolation factors are Q0.15 and run to 32768, which is why `lerp` reaches its target at 32768 rather than 65535 — squaring a Q0.15 value keeps the easing curves inside a `u32`.

## Performance

### No Floating Point

All color math — progress, easing, interpolation, and brightness — is fixed-point integer arithmetic. Nothing in the library links soft-float emulation, so Cortex-M0/M0+ pays no penalty for `Linear` or easing transitions, and every transition style is practical on any target.

### Memory

A sequence built at compile time is a `static` in flash, and a sequencer that plays it holds only a reference. A sequence built at run time is owned by its sequencer, which reserves RAM for the largest one it can hold. Sizes on a 32-bit target (thumbv6m):

| Type | Size |
|------|------|
| `RgbSequenceBuf<N>` | 40 B + 12 B per step |
| `RgbSequencer`, borrows only | 32 B |
| `RgbSequencer<RgbSequenceBuf<4>>` | 112 B |
| `RgbSequencer<RgbSequenceBuf<8>>` | 160 B |

The [sizeof-calculator](tools/sizeof-calculator/README.md) estimates them for other capacities, on your host machine.

Flash used by the library, measured with [binary-analyzer](tools/binary-analyzer/README.md) against a minimal reference binary (`opt-level = "z"`, LTO):

| Target | Flash |
|--------|-------|
| `thumbv6m-none-eabi` (Cortex-M0/M0+, no FPU) | 2888 B |
| `thumbv7em-none-eabihf` (Cortex-M4F/M7, FPU) | 2376 B |

The reference binary drives a finite sequence built at run time and an endless one built at compile time through every API method, with the clock reading hidden from the optimizer. Neither target links a soft-float routine or a 64-bit divide. Full report, with a per-symbol breakdown, in [binary_report.md](reports/binary_report.md).

### Timing

CPU cycles per `service()` call, measured with the [benchmark tool](tools/benchmark/) at 50% through the last step — the worst case for the step search, which is linear in the number of steps `N`:

| Transition | M0+ N=4 | M0+ N=32 | M33F N=4 | M33F N=32 |
|------------|--------:|---------:|---------:|----------:|
| Step       |     557 |      872 |      333 |       524 |
| Linear     |     699 |     1010 |      390 |       582 |
| EaseIn     |     704 |     1015 |      400 |       588 |
| EaseOut    |     708 |     1019 |      399 |       590 |
| EaseInOut  |     713 |     1024 |      402 |       594 |

RP2040 (Cortex-M0+, 125 MHz) and RP2350 (Cortex-M33F, 150 MHz). Full results in [rp2040_benchmarks.md](reports/rp2040_benchmarks.md) and [rp2350_benchmarks.md](reports/rp2350_benchmarks.md).

Choose a transition style for how it looks, not what it costs: interpolating adds about 140 cycles over `Step` on the M0+ and about 55 on the M33F, and the four interpolating curves are within about 15 cycles of each other. Choose the number of steps for the animation, not for speed: each step costs the search about 11 cycles on the M0+ and 7 on the M33F, so `N=32` costs about 1.5× `N=4`, and unused capacity costs nothing.

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
