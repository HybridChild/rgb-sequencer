# Examples

Each directory is a separate crate for one board. Run an example from its directory, with a debug probe and probe-rs:

```bash
cargo run --release --bin <example>
```

| Directory | Board | Approach |
|-----------|-------|----------|
| [stm32f0/](stm32f0/) | NUCLEO-F072RB | Bare metal, `stm32f0xx-hal`, SysTick clock |
| [stm32f0-embassy/](stm32f0-embassy/) | NUCLEO-F072RB | Embassy tasks exchanging commands over channels |
| [rp-pico/](rp-pico/) | Raspberry Pi Pico | Bare metal, `rp-pico` HAL, 64-bit hardware timer |

| Example | In | Shows |
|---------|----|-------|
| `blinky` | stm32f0, rp-pico | A `static` sequence serviced with blocking delays |
| `breathing` | rp-pico | A function-based sequence: white breathing on a sine |
| `mode_switcher` | stm32f0, stm32f0-embassy | Four `static` sequences, two of them function-based, switched by a button |
| `rainbow_capture` | stm32f0, stm32f0-embassy | Two LEDs: pause one and fade the other to its color with a sequence built at run time |
| `transition_styles` | stm32f0-embassy | The five transition styles on one sequence |
| `brightness_control` | stm32f0-embassy | Brightness changed while a sequence plays |
| `fade_check` | rp-pico | A banding diagnostic: full 16-bit PWM and per-frame step sizes over RTT |

The examples drive common-anode RGB LEDs through PWM. Each board's README gives the wiring and the change for common-cathode LEDs.
