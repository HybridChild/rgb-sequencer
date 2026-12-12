use rtt_target::rprintln;
use stm32f0xx_hal::prelude::*;

use rgb_sequencer::{
    RgbSequenceBuf, RgbSequencer, SequenceBuilder, SequencerState, ServiceTiming, TransitionStyle,
};
use stm32f0::clock;

use crate::button::ButtonDebouncer;
use crate::hardware_setup::{HardwareContext, Led1, Led2};
use crate::sequences::{OFF, RAINBOW};

/// LED 1 only plays the rainbow, which it borrows
type Sequencer1 = RgbSequencer;
/// LED 2 also owns the one-step transitions it builds from captured colors
type Sequencer2 = RgbSequencer<RgbSequenceBuf<1>>;

/// Application state containing all runtime data
pub struct AppState {
    led_1: Led1,
    led_2: Led2,
    sequencer_1: Sequencer1,
    sequencer_2: Sequencer2,
    button: crate::hardware_setup::Button,
    button_debouncer: ButtonDebouncer,
}

impl AppState {
    /// Initialize the application with hardware and sequences
    pub fn new(hw: HardwareContext) -> Self {
        // Create sequencers
        let mut sequencer_1: Sequencer1 = RgbSequencer::new();
        let mut sequencer_2: Sequencer2 = RgbSequencer::with_storage();

        // Both start from one clock reading, so they share a time origin
        let now = clock::now();
        sequencer_1.load_and_start(&RAINBOW, now).unwrap();
        sequencer_2.load_and_start(&OFF, now).unwrap();

        rprintln!("Both sequences started!");
        rprintln!("LED 1: Rainbow animation (red -> green -> blue)");
        rprintln!("LED 2: Off (will capture colors when button pressed)");
        rprintln!("Press the user button to pause LED 1 and capture color to LED 2");

        Self {
            led_1: hw.led_1,
            led_2: hw.led_2,
            sequencer_1,
            sequencer_2,
            button: hw.button,
            button_debouncer: ButtonDebouncer::new(200),
        }
    }

    /// Handle button press - toggle pause/resume and color capture
    fn handle_button_press(&mut self, now: u64) {
        match self.sequencer_1.state() {
            SequencerState::Running => {
                rprintln!("Pausing LED 1 and capturing color to LED 2");

                if let Err(e) = self.sequencer_1.pause(now) {
                    rprintln!("Pause error LED 1: {:?}", e);
                    return;
                }

                // Capture color and create smooth transition
                let old_color = self.sequencer_2.peek(now).0;
                let captured_color = self.sequencer_1.peek(now).0;

                let (r, g, b) = captured_color.to_u8();
                rprintln!("Captured: R={} G={} B={}", r, g, b);

                // Built at run time from the captured color, so LED 2 owns it
                let transition_sequence = SequenceBuilder::new()
                    .start_color(old_color)
                    .step(captured_color, 2000, TransitionStyle::Linear)
                    .build()
                    .unwrap();

                self.sequencer_2
                    .load_owned_and_start(transition_sequence, now)
                    .unwrap();
            }
            SequencerState::Paused => {
                rprintln!("Resuming LED 1 animation");

                if let Err(e) = self.sequencer_1.resume(now) {
                    rprintln!("Resume error LED 1: {:?}", e);
                }
            }
            _ => {
                rprintln!(
                    "Cannot pause/resume from state: {:?}",
                    self.sequencer_1.state()
                );
            }
        }
    }

    /// Service both sequencers and return the most urgent timing
    fn service_sequencers(&mut self, now: u64) -> ServiceTiming {
        let state_1 = self.sequencer_1.state();
        let state_2 = self.sequencer_2.state();

        let mut result = ServiceTiming::Forever;

        // Service LED 1
        if state_1 == SequencerState::Running {
            let (color, timing) = self.sequencer_1.service(now);
            self.led_1.set_color(color);
            result = result.min(timing);
            if timing == ServiceTiming::Forever {
                rprintln!("LED 1 sequence completed");
            }
        }

        // Service LED 2
        if state_2 == SequencerState::Running {
            let (color, timing) = self.sequencer_2.service(now);
            self.led_2.set_color(color);
            result = result.min(timing);
            if timing == ServiceTiming::Forever {
                rprintln!("LED 2 sequence completed");
            }
        }

        result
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
            ServiceTiming::Delay(_) => {
                // Step transition - use WFI (interrupt will wake us for next step)
                cortex_m::asm::wfi();
            }
            ServiceTiming::Forever => {
                // Both paused or complete - just sleep and let interrupts wake us
                cortex_m::asm::wfi();
            }
        }
    }

    /// Run the main application loop
    pub fn run(&mut self) -> ! {
        rprintln!("=== System Ready ===");

        loop {
            // One clock reading per pass keeps both LEDs on the same timeline
            let now = clock::now();

            // Check for button press
            if self.is_button_pressed(now) {
                self.handle_button_press(now);
            }

            // Service sequencers
            let timing = self.service_sequencers(now);

            // Sleep until next service needed
            self.sleep_until_next_service(timing, now);
        }
    }
}
