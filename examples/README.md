# Examples

Platform-specific examples demonstrating `rgb-sequencer` usage on embedded hardware.

## Available Platforms

### [STM32F0 (Bare-Metal)](stm32f0/)
Bare-metal examples for STM32F NUCLEO-F072RB using `stm32f0xx-hal` and SysTick timing.

**Examples:**
- `blinky` - Simple blocking RGB LED sequencing
- `mode_switcher` - Mode switching with 4 sequences (rainbow, police, flame, breathing)
- `rainbow_capture` - Multi-LED color capture with pause/resume

### [STM32F0-Embassy (Async)](stm32f0-embassy/)
Async examples for STM32F NUCLEO-F072RB using Embassy runtime and async tasks.

**Examples:**
- `mode_switcher` - Single-LED with 4 sequences (rainbow, police, flame, breathing)
- `rainbow_capture` - Multi-LED color capture through commands, with one array of sequencers for LEDs of different types
- `transition_styles` - Single-LED demonstrating all 5 TransitionStyle variants
- `brightness_control` - Single-LED demonstrating global brightness control

### [RP Pico (Bare-Metal)](rp-pico/)
Bare-metal examples for Raspberry Pi Pico using `rp-pico` HAL and PWM-based RGB LED control.

**Examples:**
- `blinky` - Simple RGB LED sequencing with color fading (yellow, cyan, purple)
- `breathing` - Function-based sequence generating a white breathing effect from a sine wave
- `fade_check` - Diagnostic for banding: full 16-bit PWM and per-frame step sizes over RTT
