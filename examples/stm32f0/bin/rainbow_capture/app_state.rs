use rtt_target::rprintln;
use stm32f0xx_hal::prelude::*;

use rgb_sequencer::{
    RgbSequenceBuf, RgbSequencer, SequenceBuilder, SequencerState, ServiceTiming, TransitionStyle,
};
use stm32f0::clock;

use crate::button::ButtonDebouncer;
use crate::hardware_setup::{HardwareContext, Led1, Led2};
use crate::sequences::RAINBOW;

/// LED 1 only plays the rainbow, which it borrows
type Sequencer1 = RgbSequencer;
/// LED 2 also owns the one-step transitions it builds from captured colors
type Sequencer2 = RgbSequencer<RgbSequenceBuf<1>>;

/// Interval between button polls, which bounds every sleep
const BUTTON_POLL_MS: u64 = 10;

/// Interval between frames while a color is changing (~60 fps)
const FRAME_MS: u64 = 16;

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
        // LED 1 plays the rainbow. LED 2 stays idle, which shows black, until a color is
        // captured.
        let mut sequencer_1: Sequencer1 = RgbSequencer::new();
        sequencer_1.load_and_start(&RAINBOW, clock::now()).unwrap();

        rprintln!("LED 1: Rainbow animation (red -> green -> blue)");
        rprintln!("LED 2: Off (will capture colors when button pressed)");
        rprintln!("Press the user button to pause LED 1 and capture color to LED 2");

        Self {
            led_1: hw.led_1,
            led_2: hw.led_2,
            sequencer_1,
            sequencer_2: Sequencer2::with_storage(),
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

                // Capture color and fade LED 2 to it from what it shows now, black at first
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

    /// Service both sequencers, write their colors to their LEDs, and return the most
    /// urgent timing
    fn service_sequencers(&mut self, now: u64) -> ServiceTiming {
        let (color_1, timing_1) = self.sequencer_1.service(now);
        self.led_1.set_color(color_1);

        let (color_2, timing_2) = self.sequencer_2.service(now);
        self.led_2.set_color(color_2);

        timing_1.min(timing_2)
    }

    /// Check for button press and handle it
    fn is_button_pressed(&mut self, now: u64) -> bool {
        let button_is_low = self.button.is_low().unwrap();
        self.button_debouncer.check_press(button_is_low, now)
    }

    /// Run the main application loop
    pub fn run(&mut self) -> ! {
        rprintln!("=== System Ready ===");

        // Service on the first pass
        let mut next_service = 0;

        loop {
            // One clock reading per pass keeps both LEDs on the same timeline
            let now = clock::now();

            // A control call changes only state, so service right after one
            let pressed = self.is_button_pressed(now);
            if pressed {
                self.handle_button_press(now);
            }

            if pressed || now >= next_service {
                let timing = self.service_sequencers(now);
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
