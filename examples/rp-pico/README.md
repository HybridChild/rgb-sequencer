# Raspberry Pi Pico Examples

Bare-metal examples for the Raspberry Pi Pico. Each reads `now` from the RP2040's 64-bit microsecond timer, divided by 1000.

Without a debug probe, build an example and copy it to the Pico in bootloader mode:

```bash
cargo build --release --bin blinky
elf2uf2-rs target/thumbv6m-none-eabi/release/blinky blinky.uf2
# Copy blinky.uf2 to the RPI-RP2 drive
```

## Hardware

One RGB LED:
- Red   : GPIO2 (PWM1 A)
- Green : GPIO3 (PWM1 B)
- Blue  : GPIO4 (PWM2 A)

Put a current-limiting resistor on each channel and connect the common pin to 3.3 V. For a common-cathode LED, connect the common pin to GND and pass `false` as the last argument:

```rust
let led = PwmRgbLed::new(red_channel, green_channel, blue_channel, false);
```

## Examples

### blinky

Flashes yellow, cyan and purple in turn, each fading to black over a second, forever. The sequence is a `static` the sequencer borrows: a zero-duration `Step` sets each color and a `Linear` step fades it. The loop waits with the Cortex-M `Delay` for as long as the timing hint says. PWM runs phase-correct with `top = 1000`, at about 500 Hz.

### breathing

White breathing between 10 % and 100 % brightness on a 4-second sine. The sequence is function-based and held in a `static`: its color function computes the brightness with `f32` and `libm`, and its timing function asks for continuous servicing, at 16 ms frames.

### fade_check

Checks slow fades for banding; a diagnostic rather than a demonstration of the API.

At `top = 1000`, as in the other examples, each PWM duty step covers about 65 channel counts, 32× coarser than the Q0.15 progress behind a fade, so banding from the library would vanish into the PWM's own quantization. This binary runs PWM at `top = 65535` with no divider, so `max_duty_cycle` is 65535, the driver's scaling is the identity, and the carrier is 1.9 kHz.

It plays ten-second `Linear` fades from black to red and from black to amber, writes every color `service()` returns, and reports each ramp's step sizes over RTT:

```
ramp 0: 623 frames, 622 updates, step 104@3..112@20
```

That is about 625 frames at 16 ms, each moving about 105 counts; frame overhead makes the real count slightly lower. `@n` is the frame the extreme landed on, which tells an artifact at a ramp boundary from one inside the fade. **A minimum step of 0 means a frame produced no change, which is banding.**

PWM duty is linear in light while channel values are gamma-encoded, so a linear ramp appears fastest at the start: watch the first second out of black, where the eye best resolves single steps. Setting `top` back to 1000 does produce visible stepping, from the PWM rather than the color math. `FADE_MS` and `VERBOSE`, for per-frame CSV output, are constants at the top of the file.
