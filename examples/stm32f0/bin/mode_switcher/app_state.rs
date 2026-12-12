use rtt_target::rprintln;
use stm32f0xx_hal::prelude::*;

use rgb_sequencer::{RgbSequence, RgbSequencer, ServiceTiming};
use stm32f0::clock;

use crate::button::ButtonDebouncer;
use crate::hardware_setup::{HardwareContext, Led1};
use crate::sequences::{BREATHING, FLAME, POLICE, RAINBOW};

/// Interval between button polls, which bounds every sleep
const BUTTON_POLL_MS: u64 = 10;

/// Interval between frames while a color is changing (~60 fps)
const FRAME_MS: u64 = 16;

/// Operating modes for the RGB LED
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Slow breathing white effect (using sine wave function)
    Breathing,
    /// Rainbow color cycle
    Rainbow,
    /// Red/Blue alternating police lights effect
    Police,
    /// Flickering flame effect
    Flame,
}

impl Mode {
    /// Get the next mode in the cycle
    pub fn next(&self) -> Self {
        match self {
            Mode::Breathing => Mode::Rainbow,
            Mode::Rainbow => Mode::Police,
            Mode::Police => Mode::Flame,
            Mode::Flame => Mode::Breathing,
        }
    }
}

/// Application state containing all runtime data
pub struct AppState {
    led: Led1,
    /// Borrows the static sequence for the current mode
    sequencer: RgbSequencer,
    button: crate::hardware_setup::Button,
    onboard_led: crate::hardware_setup::OnboardLed,
    button_debouncer: ButtonDebouncer,
    current_mode: Mode,
}

impl AppState {
    /// Initialize the application with hardware and initial mode
    pub fn new(hw: HardwareContext) -> Self {
        let mut app = Self {
            led: hw.led_1,
            sequencer: RgbSequencer::new(),
            button: hw.button,
            onboard_led: hw.onboard_led,
            button_debouncer: ButtonDebouncer::new(200),
            current_mode: Mode::Rainbow,
        };

        // Start in rainbow mode, through the same path as every mode switch
        app.load_mode(Mode::Rainbow, clock::now());
        app
    }

    /// Load a new mode to the sequencer
    fn load_mode(&mut self, mode: Mode, now: u64) {
        rprintln!("Switching to mode: {:?}", mode);

        let sequence: &'static RgbSequence = match mode {
            Mode::Breathing => &BREATHING,
            Mode::Rainbow => &RAINBOW,
            Mode::Police => &POLICE,
            Mode::Flame => &FLAME,
        };

        // Load and start the sequencer
        self.sequencer.load_and_start(sequence, now).unwrap();

        // Update onboard LED indicator
        self.update_mode_indicator(mode);

        self.current_mode = mode;
    }

    /// Update the onboard LED: on for rainbow and flame, off for police and breathing, so
    /// it toggles with every press
    fn update_mode_indicator(&mut self, mode: Mode) {
        match mode {
            Mode::Rainbow | Mode::Flame => self.onboard_led.set_high().unwrap(),
            Mode::Police | Mode::Breathing => self.onboard_led.set_low().unwrap(),
        }
    }

    /// Handle button press - cycle to next mode
    fn handle_button_press(&mut self, now: u64) {
        rprintln!("Button press detected - cycling mode");
        let next_mode = self.current_mode.next();
        self.load_mode(next_mode, now);
    }

    /// Service sequencer, write its color to the LED, and return timing
    fn service_sequencer(&mut self, now: u64) -> ServiceTiming {
        let (color, timing) = self.sequencer.service(now);
        self.led.set_color(color);
        timing
    }

    /// Check for button press and handle it
    fn is_button_pressed(&mut self, now: u64) -> bool {
        let button_is_low = self.button.is_low().unwrap();
        self.button_debouncer.check_press(button_is_low, now)
    }

    /// Run the main application loop
    pub fn run(&mut self) -> ! {
        // Service on the first pass
        let mut next_service = 0;

        loop {
            // One clock reading per pass, shared by everything in it
            let now = clock::now();

            // A control call changes only state, so service right after one
            let pressed = self.is_button_pressed(now);
            if pressed {
                self.handle_button_press(now);
            }

            if pressed || now >= next_service {
                let timing = self.service_sequencer(now);
                next_service = next_service_at(timing, now);
            }

            // Sleep until the next service or button poll, whichever comes first. SysTick
            // wakes the core every millisecond to advance the clock.
            let wake = next_service.min(now + BUTTON_POLL_MS);
            while clock::now() < wake {
                cortex_m::asm::wfi();
            }
        }
    }
}

/// When to service next, from the timing hint `service()` returned at `now`
fn next_service_at(timing: ServiceTiming, now: u64) -> u64 {
    match timing {
        // The color is changing: come back at the frame rate
        ServiceTiming::Continuous => now + FRAME_MS,
        // The color holds: come back when it changes
        ServiceTiming::Delay(ms) => now + u64::from(ms.get()),
        // Nothing changes until a control call, here a button press
        ServiceTiming::Forever => u64::MAX,
    }
}
