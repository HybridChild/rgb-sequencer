use rtt_target::rprintln;
use stm32f0xx_hal::prelude::*;

use rgb_sequencer::{RgbSequenceBuf, RgbSequencer, ServiceTiming};
use stm32f0::clock;

use crate::button::ButtonDebouncer;
use crate::hardware_setup::{HardwareContext, Led1};
use crate::sequences::{
    create_breathing_sequence, create_flame_sequence, create_police_sequence,
    create_rainbow_sequence,
};

/// Type alias for the sequencer
type Sequencer = RgbSequencer<Led1, RgbSequenceBuf<16>>;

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
    sequencer: Sequencer,
    button: crate::hardware_setup::Button,
    onboard_led: crate::hardware_setup::OnboardLed,
    button_debouncer: ButtonDebouncer,
    current_mode: Mode,
}

impl AppState {
    /// Initialize the application with hardware and initial mode
    pub fn new(hw: HardwareContext) -> Self {
        // Create sequencer
        let mut sequencer = RgbSequencer::with_storage(hw.led_1);

        // Start with Rainbow mode
        let initial_mode = Mode::Rainbow;
        let sequence = create_rainbow_sequence();

        sequencer
            .load_owned_and_start(sequence, clock::now())
            .unwrap();

        rprintln!("Initial mode: {:?}", initial_mode);

        Self {
            sequencer,
            button: hw.button,
            onboard_led: hw.onboard_led,
            button_debouncer: ButtonDebouncer::new(200),
            current_mode: initial_mode,
        }
    }

    /// Load a new mode to the sequencer
    fn load_mode(&mut self, mode: Mode, now: u64) {
        rprintln!("Switching to mode: {:?}", mode);

        let sequence = match mode {
            Mode::Breathing => create_breathing_sequence(),
            Mode::Rainbow => create_rainbow_sequence(),
            Mode::Police => create_police_sequence(),
            Mode::Flame => create_flame_sequence(),
        };

        // Load and start the sequencer
        self.sequencer.load_owned_and_start(sequence, now).unwrap();

        // Update onboard LED indicator
        self.update_mode_indicator(mode);

        self.current_mode = mode;
    }

    /// Update the onboard LED to indicate the current mode
    fn update_mode_indicator(&mut self, mode: Mode) {
        match mode {
            Mode::Breathing => {
                // Mode 1: LED off
                self.onboard_led.set_low().unwrap();
            }
            Mode::Rainbow => {
                // Mode 2: LED on
                self.onboard_led.set_high().unwrap();
            }
            Mode::Police => {
                // Mode 3: LED off
                self.onboard_led.set_low().unwrap();
            }
            Mode::Flame => {
                // Mode 4: LED on
                self.onboard_led.set_high().unwrap();
            }
        }
    }

    /// Handle button press - cycle to next mode
    fn handle_button_press(&mut self, now: u64) {
        rprintln!("Button press detected - cycling mode");
        let next_mode = self.current_mode.next();
        self.load_mode(next_mode, now);
    }

    /// Service sequencer and return timing
    fn service_sequencer(&mut self, now: u64) -> ServiceTiming {
        if self.sequencer.is_running() {
            match self.sequencer.service(now) {
                Ok(timing) => timing,
                Err(e) => {
                    rprintln!("RGB LED sequencer error: {:?}", e);
                    ServiceTiming::Complete
                }
            }
        } else {
            ServiceTiming::Complete
        }
    }

    /// Check for button press and handle it
    fn is_button_pressed(&mut self, now: u64) -> bool {
        let button_is_low = self.button.is_low().unwrap();
        self.button_debouncer.check_press(button_is_low, now)
    }

    /// Sleep until next service time is needed
    fn sleep_until_next_service(&self, timing: ServiceTiming, now: u64) {
        match timing {
            ServiceTiming::Continuous => {
                // Continuous animation - target ~60fps (16ms)
                let target = now + 16;
                while clock::now() < target {
                    cortex_m::asm::wfi();
                }
            }
            ServiceTiming::Delay(_delay) => {
                // Step transition - use WFI (interrupt will wake us for next step)
                cortex_m::asm::wfi();
            }
            ServiceTiming::Complete => {
                // RGB LED paused or completed - just sleep and let interrupts wake us
                cortex_m::asm::wfi();
            }
        }
    }

    /// Run the main application loop
    pub fn run(&mut self) -> ! {
        loop {
            // One clock reading per pass, shared by everything in it
            let now = clock::now();

            // Check for button press
            if self.is_button_pressed(now) {
                self.handle_button_press(now);
            }

            // Service sequencer and sleep until next service needed
            let timing = self.service_sequencer(now);
            self.sleep_until_next_service(timing, now);
        }
    }
}
