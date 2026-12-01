#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;
use rgb_sequencer::{
    BLACK, BLUE, GREEN, LoopCount, RED, Rgb, RgbLed, RgbSequenceBuf, RgbSequencer, SequenceBuilder,
    TransitionStyle, WHITE,
};

/// Clock reading in milliseconds, opaque to the optimizer so LTO cannot fold evaluation away.
fn now() -> u64 {
    core::hint::black_box(0)
}

// ============================================================================
// Minimal LED Implementation
// ============================================================================

/// Zero-size LED implementation for measuring library overhead
pub struct MinimalLed;

impl RgbLed for MinimalLed {
    fn set_color(&mut self, _color: Rgb) {
        // Minimal no-op implementation
        core::hint::black_box(());
    }
}

// ============================================================================
// Test Sequence
// ============================================================================

/// Endless sequence built at compile time, so it sits in flash and is borrowed.
static ENDLESS: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(RED, 500, TransitionStyle::EaseInOut)
    .step(BLUE, 700, TransitionStyle::Linear)
    .loop_count(LoopCount::Infinite)
    .build_const();

// This function uses the library to prevent optimizer from removing code
#[inline(never)]
fn test_sequence() {
    let led = MinimalLed;

    // Single 4-step sequence built at run time and owned by its sequencer, with all features:
    // - Linear transitions
    // - start_color (smooth entry from black)
    // - landing_color (smooth exit to black on completion)
    // - Finite loop count
    let sequence = SequenceBuilder::<4>::new()
        .step(
            RED, // Red
            1000,
            TransitionStyle::Linear,
        )
        .step(
            GREEN, // Green
            1000,
            TransitionStyle::Linear,
        )
        .step(
            BLUE, // Blue
            1000,
            TransitionStyle::Step,
        )
        .step(
            WHITE, // White
            1000,
            TransitionStyle::Step,
        )
        .start_color(BLACK) // Start from black
        .landing_color(BLACK) // End on black
        .loop_count(LoopCount::Finite(3))
        .build();

    // Exercise all API methods on a single sequencer
    if let Ok(seq) = sequence {
        let mut sequencer: RgbSequencer<_, RgbSequenceBuf<4>> = RgbSequencer::with_storage(led);

        // Load and start
        sequencer.load_owned(seq);
        let _ = sequencer.start(now());

        // Service (updates LED)
        let _ = sequencer.service(now());

        // Pause and resume
        let _ = sequencer.pause(now());
        let _ = sequencer.resume(now());

        // Restart
        let _ = sequencer.restart(now());

        // Query state
        let _ = sequencer.state();

        // Clear
        sequencer.clear();

        core::hint::black_box(sequencer);
    }

    // Endless sequence on a sequencer that borrows it, so the loop-position path is linked
    let mut sequencer = RgbSequencer::new(MinimalLed);
    sequencer.load(&ENDLESS);
    let _ = sequencer.start(now());
    let _ = sequencer.service(now());
    core::hint::black_box(sequencer);
}

#[entry]
fn main() -> ! {
    // Call test function to ensure all code is included
    test_sequence();

    // Halt - this is a size analysis binary, not meant to run
    loop {
        cortex_m::asm::nop();
    }
}
