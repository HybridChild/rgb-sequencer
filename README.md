# rgb-sequencer

A lightweight Rust library for animating individual RGB LEDs in embedded systems through programmable color sequences.

[![Platform](https://img.shields.io/badge/platform-no__std-blue)](https://github.com/HybridChild/rgb-sequencer)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-green)](https://github.com/HybridChild/rgb-sequencer)

---

## Overview

**rgb-sequencer** is a library for creating and playing RGB LED animations on resource-constrained embedded devices. Define high-level sequences and let the library work out the color at every moment, with interpolation and timing hints.

**Key features:**
- **Smooth color transitions** - Linear interpolation and quadratic easing
- **Cortex-M0 friendly** - No floating point: all color math is fixed-point integer arithmetic
- **Flash or RAM** - Build sequences at compile time into flash, or at run time into RAM
- **Function-based sequences** - Compute the color from elapsed time, for effects such as breathing or a rainbow
- **Compile-time validation** - A broken static sequence fails to compile
- **Platform independent** - The library returns the color and your code writes the LED
- **No unnecessary polling** - Service hints allow efficient wake schedules
- **Brightness control** - Global brightness adjustment without recreating sequences
- **Pause/resume** - Playback continues exactly where it paused
- **Drift-free timing** - Sequencers given the same clock are guaranteed to stay in sync
- **Multi-LED support** - Independent sequencers, command-based control

## Quick Start

### Add Dependency
```toml
[dependencies]
rgb-sequencer = "0.4"
```

### Minimal Example
```rust
use rgb_sequencer::{
    Rgb, RgbSequenceBuf, RgbSequencer, SequenceBuilder, ServiceTiming,
    TransitionStyle, LoopCount, WHITE, BLACK
};

// 1. Define how your code writes a color to the LED
struct MyLed {
    // Your GPIO pins, PWM channels, etc.
}

impl MyLed {
    fn set_color(&mut self, color: Rgb) {
        // Channels are 0..=65535. Scale to your hardware's format before writing.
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

## Colors

Colors are `Rgb`, three `u16` channels running `0..=65535`. `Rgb::from_u8(255, 128, 0)` builds one from 8-bit values, and `to_u8()` converts back for 8-bit drivers such as the WS2812. [FEATURES.md](docs/FEATURES.md#colors) covers scaling, blending, HSV and the predefined colors.

## Performance

- **Flash**: 3.5 KB on Cortex-M0/M0+, 3.1 KB on Cortex-M4F/M7 ([report](reports/binary_report.md))
- **RAM**: 32 B for a sequencer that plays `static` sequences; one that owns a run-time sequence takes 64 B + 12 B per step
- **CPU**: 560–1020 cycles per `service()` on an RP2040, 4–8 µs at 125 MHz ([RP2040](reports/rp2040_benchmarks.md), [RP2350](reports/rp2350_benchmarks.md))

## Documentation

- **[FEATURES.md](docs/FEATURES.md)** - Complete feature guide with examples
- **[DESIGN.md](docs/DESIGN.md)** - How the animation mechanism works, and the reasons behind the design
- **[API reference](https://docs.rs/rgb-sequencer)** - Every public type and method on docs.rs
- **[examples/](examples/)** - Runnable programs for STM32F0 (bare metal and Embassy) and Raspberry Pi Pico

## License

Licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or http://www.apache.org/licenses/LICENSE-2.0)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or http://opensource.org/licenses/MIT)

at your option.

## Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
