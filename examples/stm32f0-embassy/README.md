# STM32 NUCLEO-F072RB Embassy Examples

Embassy async examples for STM32F NUCLEO-F072RB board.

- **[mode_switcher](#mode_switcher)** - Example demonstrating single-LED control with mode switching using async tasks and channels. Features a **function-based breathing sequence** using sine wave animation.
- **[rainbow_capture](#rainbow_capture)** - Example demonstrating smooth rainbow transitions with interactive color capture using async tasks, channels, and signals. Shows **individual LED control** of two LEDs of different types, whose sequencers share one array.
- **[transition_styles](#transition_styles)** - Example demonstrating all five TransitionStyle variants (Step, Linear, EaseIn, EaseOut, EaseInOut) with visual mode indication using the onboard LED.
- **[brightness_control](#brightness_control)** - Example demonstrating **global brightness control** with runtime adjustment. Button press cycles through brightness levels while maintaining the same rainbow sequence.

The hardware the examples share is in `src/`: the PWM RGB LED driver, the debounced user button, the onboard LED's blink pattern and the clock configuration. Each example's `rgb_task` owns its sequencers and LEDs, and handles the commands its `app_logic_task` sends.

## Hardware Setup

### RGB LED Connections

These examples use **one or two external RGB LEDs** depending on the example. Connect them to the following pins with appropriate current-limiting resistors:

**LED 1 (used by all examples):**
- **Red**: PA6 (TIM3_CH1)
- **Green**: PA7 (TIM3_CH2)
- **Blue**: PB0 (TIM3_CH3)
- **Common**: 3.3V (for common anode) or GND (for common cathode)

**LED 2 (only used by rainbow_capture):**
- **Red**: PA8 (TIM1_CH1)
- **Green**: PA9 (TIM1_CH2)
- **Blue**: PA10 (TIM1_CH3)
- **Common**: 3.3V (for common anode) or GND (for common cathode)

### User Button

All examples use the onboard user button on PC13 (blue button on Nucleo board).

### Viewing logs
All examples use `defmt` for logging. Logs appear automatically when running with `probe-rs`.

## Common Anode vs Common Cathode

The examples assume a **common anode** RGB LED (common pin connected to 3.3V).

If you have a **common cathode** LED (common pin connected to GND), change the last parameter in `EmbassyPwmRgbLed::new()` to `false`:
```rust
let led = EmbassyPwmRgbLed::new(pwm, false);
```

## Examples

### mode_switcher

Single-LED controller demonstrating Embassy async architecture with mode switching and function-based sequences.

**Features:**
- Four modes: Rainbow, Police, Flame and Breathing
- Function-based sequences for breathing and flame (algorithmic animation)
- Four async tasks: button, blink pattern, app_logic, rgb
- Inter-task communication via channels and signals
- Sequences are `static`s, so a command carries only a reference to one
- Onboard LED blink pattern indicates current mode
- Embassy time driver for precise async timing

**Behavior:**
1. On startup, LED begins rainbow animation, onboard LED blinks once per cycle
2. Press button → switches to police mode (red/blue alternating), onboard LED blinks twice per cycle
3. Press again → switches to flame mode (flickering orange/yellow fire effect), onboard LED blinks three times per cycle
4. Press again → switches to breathing mode (gentle white fade using sine wave), onboard LED blinks four times per cycle
5. Press again → back to rainbow mode (cycle repeats)

**Run:**
```bash
cargo run --release --bin mode_switcher
```

### rainbow_capture

Smooth rainbow animation with interactive color capture using two independent RGB LEDs and async tasks.

**Features:**
- LED 1: Continuous red → green → blue rainbow cycle
- LED 2: Captures and displays current color from LED 1 on button press with smooth 2s transition
- The TIM3 and TIM1 LEDs have different types and are each written by name, while their sequencers share one type and sit in an array that commands index by LED
- The rainbow is a `static` sent by reference; the transition built from the captured color is sent by value
- LED 2 stays idle, which shows black, until the first capture
- Pause/resume control, continuing from the paused position
- Query-response pattern using channels and signals
- Embassy async tasks for coordinated control

**Behavior:**
1. On startup, LED 1 begins rainbow animation, LED 2 is off
2. Press button → LED 1 pauses at current color, LED 2 smoothly transitions to that color (over 2 seconds)
3. Press button again → LED 1 resumes animation, LED 2 continues holding the captured color
4. Repeat to capture different colors from the rainbow cycle
5. Onboard LED indicates state: high when LED 1 running, low when paused

**Run:**
```bash
cargo run --release --bin rainbow_capture
```

### transition_styles

Demonstrates all five TransitionStyle variants using a single RGB LED with visual mode indication.

**Features:**
- All five TransitionStyle variants: Step, Linear, EaseIn, EaseOut, EaseInOut
- Same color sequence (red, green, blue, white, yellow, cyan, magenta) with different transitions
- One `static` per style, built at compile time by a `const fn`
- Onboard LED blink pattern indicates current mode (solid/1/2/3/4 blinks)
- Button-controlled mode cycling
- Four async tasks: button, blink pattern, app logic, RGB control
- Embassy time driver for precise async timing

**Behavior:**
1. On startup, LED begins with Step transitions (instant color changes), onboard LED solid ON
2. Press button → switches to Linear transitions (constant-speed), onboard LED blinks once per cycle
3. Press again → switches to EaseIn transitions (slow start), onboard LED blinks twice per cycle
4. Press again → switches to EaseOut transitions (slow end), onboard LED blinks three times per cycle
5. Press again → switches to EaseInOut transitions (slow ends, fast middle), onboard LED blinks four times per cycle
6. Press again → back to Step mode (cycle repeats)

**Run:**
```bash
cargo run --release --bin transition_styles
```

### brightness_control

Demonstrates global brightness control with a continuously running rainbow sequence.

**Features:**
- Continuous rainbow color cycle with runtime brightness adjustment, from a `static` sequence
- 5 brightness levels: Full (100%), High (75%), Medium (50%), Low (25%), Dim (10%)
- Button cycles through brightness levels
- Brightness changes immediately without rebuilding sequence
- Four async tasks: button, blink pattern, app logic, RGB control
- Onboard LED blink pattern indicates current brightness level
- Embassy time driver for precise async timing

**Behavior:**
1. On startup, LED begins rainbow animation at full brightness (100%), onboard LED solid ON
2. Press button → brightness reduces to 75% (High), onboard LED blinks once per cycle
3. Press again → brightness reduces to 50% (Medium), onboard LED blinks twice per cycle
4. Press again → brightness reduces to 25% (Low), onboard LED blinks three times per cycle
5. Press again → brightness reduces to 10% (Dim), onboard LED blinks four times per cycle
6. Press again → brightness returns to 100% (Full), onboard LED solid ON (cycle repeats)
7. The rainbow sequence continues running throughout - only brightness changes

**Run:**
```bash
cargo run --release --bin brightness_control
```
