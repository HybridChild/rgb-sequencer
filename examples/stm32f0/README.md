# STM32F0 Examples

Bare-metal examples for the NUCLEO-F072RB. Each loop services its sequencers when their timing hints say and sleeps in between.

## Hardware

LED 1, used by every example:
- Red   : PA6 (TIM3_CH1)
- Green : PA7 (TIM3_CH2)
- Blue  : PB0 (TIM3_CH3)

LED 2, used by `rainbow_capture`:
- Red   : PA8 (TIM1_CH1)
- Green : PA9 (TIM1_CH2)
- Blue  : PA10 (TIM1_CH3)

Put a current-limiting resistor on each channel and connect each LED's common pin to 3.3 V. For a common-cathode LED, connect the common pin to GND and pass `false` as the last argument:

```rust
let led = PwmRgbLed::new(red_pwm, green_pwm, blue_pwm, false);
```

`mode_switcher` and `rainbow_capture` read the blue user button on PC13, and `mode_switcher` shows its mode on the onboard LED, PA5.

## Examples

### blinky

Flashes yellow, cyan and purple in turn, each fading to black over a second, forever. The sequence is a `static` the sequencer borrows: a zero-duration `Step` sets each color and a `Linear` step fades it. The loop waits with HAL's blocking `Delay` and keeps its own clock by adding each delay to `now`, so it needs no interrupt.

### mode_switcher

The button cycles four modes, each a `static` the sequencer borrows: rainbow and police (red and blue alternating) are step-based, flame (flickering orange) and breathing (white on a sine) are function-based. The onboard LED toggles with each press. The loop polls the button every 10 ms and sleeps with `wfi` until the next service or poll; SysTick advances the clock every millisecond.

### rainbow_capture

LED 1 cycles a red → green → blue rainbow from a `static`. A button press pauses it, and LED 2 fades to the captured color over 2 seconds, through a sequence built at run time and owned by LED 2's sequencer. The next press resumes LED 1 where it paused, and LED 2 holds its color. Servicing and sleep work as in `mode_switcher`.
