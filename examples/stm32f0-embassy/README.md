# STM32F0 Embassy Examples

Embassy examples for the NUCLEO-F072RB. In each, `app_logic_task` turns button presses into commands, and `rgb_task` owns the sequencers and LEDs, handles the commands and services the sequencers. The hardware the examples share, the PWM RGB LED driver, the debounced user button, the onboard LED's blink pattern and the clock configuration, is in `src/`. Logs are `defmt`, shown by probe-rs.

## Hardware

Wiring is the same as for the [bare-metal examples](../stm32f0/README.md#hardware), and every example uses the user button. For a common-cathode LED, pass `false` as the last argument:

```rust
let led = EmbassyPwmRgbLed::new(pwm, false);
```

## Examples

### mode_switcher

The button cycles rainbow, police, flame and breathing, as in the bare-metal `mode_switcher`. Each mode is a `static`, so a command carries only a reference to it. The onboard LED blinks once per cycle for rainbow, twice for police, three times for flame and four times for breathing.

### rainbow_capture

LED 1 cycles a red → green → blue rainbow. A button press pauses it, and LED 2 fades to the captured color over 2 seconds; the next press resumes LED 1 where it paused, and LED 2 holds its color.

- The LEDs on TIM3 and TIM1 have different types, so `rgb_task` writes each by name, while their sequencers share one type and sit in an array that commands index by LED.
- The rainbow is a `static` sent by reference; the fade built from the captured color is sent by value.
- To capture, `app_logic_task` asks `rgb_task` for LED 1's color and awaits the reply on a signal.
- LED 2 stays idle, which shows black, until the first capture.
- The onboard LED is on while LED 1 runs and off while it is paused.

### transition_styles

One sequence alternates red, green, blue, white, yellow, cyan and magenta with black, a second per step. A `const fn` builds it into one `static` per transition style, and the button cycles `Step`, `Linear`, `EaseIn`, `EaseOut` and `EaseInOut`. The onboard LED is solid for `Step` and blinks one to four times per cycle for the others.

### brightness_control

A rainbow plays throughout while the button steps the brightness through 100, 75, 50, 25 and 10 %, with `SetBrightness` commands and no change to the sequence. The onboard LED is solid at 100 % and blinks one to four times per cycle for the lower levels.
