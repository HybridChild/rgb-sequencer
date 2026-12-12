#![no_std]
#![no_main]

use core::hint::black_box;
use cortex_m_rt::entry;
use panic_halt as _;
use rgb_sequencer::{
    BLACK, BLUE, GREEN, LoopCount, RED, RgbSequenceBuf, RgbSequencer, SequenceBuilder,
    SequencerAction, TransitionStyle, WHITE,
};

/// Clock reading in milliseconds, opaque to the optimizer so LTO cannot fold evaluation away.
fn now() -> u64 {
    black_box(0)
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
        let mut sequencer: RgbSequencer<RgbSequenceBuf<4>> = RgbSequencer::with_storage();

        // Load and start
        sequencer.load_owned(seq);
        let _ = sequencer.start(now());

        // A brightness the optimizer cannot see, so the scaling is kept
        sequencer.set_brightness(black_box(32768));

        // Service and peek, keeping the returned color and hint so evaluation is not
        // optimized away. The state is hidden first, as in a main loop, so the path of
        // every state is linked rather than only the one these calls leave it in.
        black_box(black_box(&mut sequencer).service(now()));
        black_box(sequencer.peek(now()));

        // Pause and resume
        let _ = sequencer.pause(now());
        let _ = sequencer.resume(now());

        // Restart and stop
        let _ = sequencer.restart(now());
        let _ = sequencer.stop();

        // Query state
        let _ = sequencer.state();

        // Clear
        sequencer.clear();

        black_box(sequencer);
    }

    // Endless sequence on a sequencer that borrows it, so the loop-position path is linked
    let mut sequencer = RgbSequencer::new();
    sequencer.load(&ENDLESS);
    let _ = sequencer.start(now());
    black_box(black_box(&mut sequencer).service(now()));

    // A command the optimizer cannot see, so every action a command can carry is linked
    let _ = sequencer.handle_action(black_box(SequencerAction::Pause), now());
    black_box(sequencer);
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
