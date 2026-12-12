//! Core types for sequence construction.

use crate::color::Rgb;
use core::num::NonZeroU32;

/// How to transition to a step's target color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionStyle {
    /// Instantly jump to target color, hold for duration. Works with zero duration.
    Step,

    /// Linear interpolation over duration. Requires non-zero duration.
    Linear,

    /// Quadratic ease-in: slow start, accelerating toward end. Requires non-zero duration.
    EaseIn,

    /// Quadratic ease-out: fast start, decelerating toward end. Requires non-zero duration.
    EaseOut,

    /// Quadratic ease-in-out: slow start and end, fast middle. Requires non-zero duration.
    EaseInOut,
}

/// How many times a sequence should repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopCount {
    /// Repeat a specific number of times.
    Finite(u32),

    /// Repeat indefinitely.
    Infinite,
}

impl Default for LoopCount {
    /// Returns the default loop count (one iteration).
    fn default() -> Self {
        LoopCount::Finite(1)
    }
}

/// A single step in an RGB sequence.
#[derive(Debug, Clone, Copy)]
pub struct SequenceStep {
    /// Target color.
    pub color: Rgb,

    /// Step duration in milliseconds (how long to hold for Step, or interpolate over for
    /// Linear/easing).
    pub duration_ms: u32,

    /// Transition style (how to animate to this color).
    pub transition: TransitionStyle,
}

impl SequenceStep {
    /// Creates a new sequence step.
    #[inline]
    pub const fn new(color: Rgb, duration_ms: u32, transition: TransitionStyle) -> Self {
        Self {
            color,
            duration_ms,
            transition,
        }
    }
}

/// When a sequence next needs servicing.
///
/// Variants are declared in order of urgency, so the derived `Ord` gives
/// `Continuous < Delay(1) < Delay(2) < ... < Forever`, and the hint for several LEDs
/// is the `min` of theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum ServiceTiming {
    /// Continuous animation - service again at your target frame rate (e.g., 16-33ms for 30-60 FPS).
    Continuous,
    /// Static hold - the color stays unchanged for this many milliseconds.
    ///
    /// Non-zero because a zero delay is a request to service now, which is `Continuous`.
    Delay(NonZeroU32),
    /// Nothing changes until a control call - service again after the next one.
    ///
    /// The hint says only when to call again. Whether the sequence has finished is the
    /// sequencer's state, read with [`RgbSequencer::state()`](crate::RgbSequencer::state).
    Forever,
}

/// Sequence validation errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SequenceError {
    /// No steps provided.
    EmptySequence,

    /// Zero duration with interpolating transition.
    ZeroDurationWithInterpolation,

    /// More steps added than the builder's capacity `N`.
    CapacityExceeded,

    /// Start color set with first step using Step transition.
    StartColorWithStepTransition,

    /// Landing color set with infinite loop count.
    LandingColorWithInfiniteLoop,

    /// Step durations add up to more than 2^31 ms (about 24.8 days).
    LoopTooLong,
}

impl SequenceError {
    /// Describes the error in one sentence.
    ///
    /// A `const fn`, so that [`SequenceBuilder::build_const`](crate::SequenceBuilder::build_const)
    /// can turn the error into a compile error that says what is wrong.
    pub const fn message(&self) -> &'static str {
        match self {
            SequenceError::EmptySequence => "sequence must have at least one step",
            SequenceError::ZeroDurationWithInterpolation => {
                "zero-duration steps must use Step transition (interpolating transitions require non-zero duration)"
            }
            SequenceError::CapacityExceeded => "sequence capacity exceeded",
            SequenceError::StartColorWithStepTransition => {
                "start_color only applies when first sequence step has TransitionStyle != Step"
            }
            SequenceError::LandingColorWithInfiniteLoop => {
                "landing_color only applies to finite sequences (infinite loops never complete)"
            }
            SequenceError::LoopTooLong => {
                "sequence loop must last at most 2^31 ms (step durations add up to more)"
            }
        }
    }
}

impl core::fmt::Display for SequenceError {
    /// Formats the error for display.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}
