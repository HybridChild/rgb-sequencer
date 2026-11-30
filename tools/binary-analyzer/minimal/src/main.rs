#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;
use rgb_sequencer::{
    BLACK, BLUE, GREEN, LoopCount, RED, Rgb, RgbLed, RgbSequence, RgbSequencer, TimeDuration,
    TimeInstant, TimeSource, TransitionStyle, WHITE,
};

// ============================================================================
// Minimal Time Types
// ============================================================================

/// Width of a clock reading: 32-bit milliseconds by default, 64-bit with the `clock64` feature
/// (as Embassy, fugit and the RP2040 timer hand out).
#[cfg(not(feature = "clock64"))]
type Ticks = u32;
#[cfg(feature = "clock64")]
type Ticks = u64;

/// Minimal millisecond duration
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Millis(Ticks);

impl Millis {
    const fn new(millis: Ticks) -> Self {
        Millis(millis)
    }
}

impl TimeDuration for Millis {
    const ZERO: Self = Millis(0);

    fn as_millis(&self) -> u64 {
        u64::from(self.0)
    }

    fn from_millis(millis: u64) -> Self {
        Millis(millis as Ticks)
    }

    fn saturating_sub(self, other: Self) -> Self {
        Millis(self.0.saturating_sub(other.0))
    }
}

/// Minimal millisecond instant
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instant(Ticks);

impl TimeInstant for Instant {
    type Duration = Millis;

    fn duration_since(&self, earlier: Self) -> Self::Duration {
        Millis(self.0.saturating_sub(earlier.0))
    }

    fn checked_add(self, duration: Self::Duration) -> Option<Self> {
        self.0.checked_add(duration.0).map(Instant)
    }

    fn checked_sub(self, duration: Self::Duration) -> Option<Self> {
        self.0.checked_sub(duration.0).map(Instant)
    }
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
// Minimal TimeSource Implementation
// ============================================================================

pub struct MinimalTimeSource;

impl TimeSource<Instant> for MinimalTimeSource {
    /// Opaque to the optimizer, so LTO cannot fold evaluation away.
    fn now(&self) -> Instant {
        Instant(core::hint::black_box(0))
    }
}

// ============================================================================
// Test Sequence
// ============================================================================

// This function uses the library to prevent optimizer from removing code
#[inline(never)]
fn test_sequence() {
    let time_source = MinimalTimeSource;
    let led = MinimalLed;

    // Single 4-step sequence with all features:
    // - Linear transitions
    // - start_color (smooth entry from black)
    // - landing_color (smooth exit to black on completion)
    // - Finite loop count
    let sequence = RgbSequence::<Millis, 4>::builder()
        .step(
            RED, // Red
            Millis::new(1000),
            TransitionStyle::Linear,
        )
        .unwrap()
        .step(
            GREEN, // Green
            Millis::new(1000),
            TransitionStyle::Linear,
        )
        .unwrap()
        .step(
            BLUE, // Blue
            Millis::new(1000),
            TransitionStyle::Step,
        )
        .unwrap()
        .step(
            WHITE, // White
            Millis::new(1000),
            TransitionStyle::Step,
        )
        .unwrap()
        .start_color(BLACK) // Start from black
        .landing_color(BLACK) // End on black
        .loop_count(LoopCount::Finite(3))
        .build();

    // Exercise all API methods on a single sequencer
    if let Ok(seq) = sequence {
        let mut sequencer = RgbSequencer::new(led, &time_source);

        // Load and start
        sequencer.load(seq);
        let _ = sequencer.start();

        // Service (updates LED)
        let _ = sequencer.service();

        // Pause and resume
        let _ = sequencer.pause();
        let _ = sequencer.resume();

        // Restart
        let _ = sequencer.restart();

        // Query state
        let _ = sequencer.state();

        // Clear
        sequencer.clear();

        core::hint::black_box(sequencer);
    }

    // Endless sequence, so the loop-position path is linked
    let endless = RgbSequence::<Millis, 2>::builder()
        .step(RED, Millis::new(500), TransitionStyle::EaseInOut)
        .unwrap()
        .step(BLUE, Millis::new(700), TransitionStyle::Linear)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build();

    if let Ok(seq) = endless {
        let mut sequencer = RgbSequencer::new(MinimalLed, &time_source);
        sequencer.load(seq);
        let _ = sequencer.start();
        let _ = sequencer.service();
        core::hint::black_box(sequencer);
    }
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
