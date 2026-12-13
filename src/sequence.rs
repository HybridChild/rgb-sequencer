//! RGB color sequence definitions and evaluation.

use crate::BLACK;
use crate::color::Rgb;
use crate::fixed::{HALF, ONE, SHIFT, div_rem, mul_q15, progress_q15, remainder};
use crate::types::{LoopCount, SequenceError, SequenceStep, ServiceTiming, TransitionStyle};
use core::num::NonZeroU32;
use core::ops::Deref;

/// Longest loop a sequence may have, in milliseconds.
///
/// The loop position is found by [`remainder`], whose running remainder is doubled in a
/// `u32` and so must stay below 2^31.
const MAX_LOOP_DURATION_MS: u32 = 1 << 31;

/// Fills the step slots a sequence does not use. Never read: every lookup stops at the
/// step count.
const UNUSED_STEP: SequenceStep = SequenceStep::new(BLACK, 0, TransitionStyle::Step);

/// Applies easing curve to linear progress, both as Q0.15 fractions (`0..=ONE`).
///
/// Uses quadratic easing for balance between visual smoothness and computational
/// efficiency on embedded targets. More complex curves (cubic, sinusoidal) can be
/// implemented via function-based sequences if needed.
///
/// Every coefficient is a power of two, and the widest intermediate is `2^31`, so
/// every step stays a 32-bit integer operation.
#[inline]
const fn apply_easing(t: u16, transition: TransitionStyle) -> u16 {
    let t32 = t as u32;
    let one = ONE as u32;

    match transition {
        TransitionStyle::Step => t,
        TransitionStyle::Linear => t,
        // t * t
        TransitionStyle::EaseIn => mul_q15(t, t),
        // t * (2 - t)
        TransitionStyle::EaseOut => ((t32 * (2 * one - t32)) >> SHIFT) as u16,
        TransitionStyle::EaseInOut => {
            if t < HALF {
                // 2 * t * t
                ((t32 * t32) >> (SHIFT - 1)) as u16
            } else {
                // -1 + (4 - 2 * t) * t
                ((((4 * one - 2 * t32) * t32) >> SHIFT) - one) as u16
            }
        }
    }
}

/// Position within a sequence.
#[derive(Debug, Clone, Copy)]
pub struct StepPosition {
    /// Current step index.
    pub step_index: usize,
    /// Milliseconds elapsed in the current step.
    pub time_in_step_ms: u32,
    /// Milliseconds remaining until the current step ends.
    pub time_until_step_end_ms: u32,
    /// Whether sequence is complete.
    pub is_complete: bool,
    /// Current loop index, saturating at `u32::MAX`.
    pub loop_index: u32,
}

/// Where an elapsed time falls on a step-based sequence's timeline.
///
/// Carries whether playback is on its first loop rather than the loop index, which
/// costs a division that only [`RgbSequence::find_step_position`] reports.
enum Lookup {
    /// Within the step at `step_index`.
    Step {
        step_index: usize,
        time_in_step_ms: u32,
        time_until_step_end_ms: u32,
        first_loop: bool,
    },
    /// Past the end of the timeline.
    Complete,
}

/// An RGB color sequence.
///
/// The type comes in two forms, as an array and a slice do. [`RgbSequenceBuf<N>`] holds
/// up to `N` steps: the builder makes one, and a `static` or an owning sequencer stores
/// one. `RgbSequence`, with its default parameter, is the same sequence with the capacity
/// left out of its type, and is what playback reads. A `&RgbSequenceBuf<N>` coerces to
/// `&RgbSequence`, and every method of `RgbSequence` can be called on an
/// `RgbSequenceBuf<N>` directly.
#[derive(Debug, Clone)]
pub struct RgbSequence<S: ?Sized = [SequenceStep]> {
    len: usize,
    loop_count: LoopCount,
    start_color: Option<Rgb>,
    landing_color: Option<Rgb>,
    loop_duration_ms: u32,

    color_fn: Option<fn(Rgb, u64) -> Rgb>,
    timing_fn: Option<fn(u64) -> ServiceTiming>,

    /// The first `len` entries are the steps. Last, so that it can be unsized.
    steps: S,
}

/// An RGB color sequence with room for `N` steps.
///
/// Build one with [`SequenceBuilder`], in a `const` or `static` initializer as well as at
/// run time. Function-based sequences have no steps and use `N = 0`.
pub type RgbSequenceBuf<const N: usize> = RgbSequence<[SequenceStep; N]>;

impl<const N: usize> RgbSequenceBuf<N> {
    /// Creates a function-based sequence for algorithmic animations.
    ///
    /// The `color_fn` receives the base color and the elapsed milliseconds, returning the
    /// current color. The `timing_fn` receives the elapsed milliseconds and returns when
    /// to service next, which a running sequencer passes to the caller of `service()`
    /// unchanged. It returns [`ServiceTiming::Forever`] when the sequence is done, and the
    /// sequencer then shows the color at that time until a control call.
    pub const fn from_function(
        base_color: Rgb,
        color_fn: fn(Rgb, u64) -> Rgb,
        timing_fn: fn(u64) -> ServiceTiming,
    ) -> Self {
        Self {
            len: 0,
            loop_count: LoopCount::Finite(1),
            landing_color: None,
            loop_duration_ms: 0,
            start_color: Some(base_color),
            color_fn: Some(color_fn),
            timing_fn: Some(timing_fn),
            steps: [UNUSED_STEP; N],
        }
    }
}

impl<const N: usize> Deref for RgbSequenceBuf<N> {
    type Target = RgbSequence;

    #[inline(always)]
    fn deref(&self) -> &RgbSequence {
        self
    }
}

impl<const N: usize> AsRef<RgbSequence> for RgbSequenceBuf<N> {
    #[inline(always)]
    fn as_ref(&self) -> &RgbSequence {
        self
    }
}

// Playback is implemented once, on the form without a capacity, so a program that uses
// sequences of several capacities carries one copy of it.
impl RgbSequence {
    /// Evaluates color and next service time at `elapsed_ms` milliseconds.
    ///
    /// Returns `(color, timing)`, where timing is [`ServiceTiming::Continuous`] while the
    /// color is changing, [`ServiceTiming::Delay`] while it holds, and
    /// [`ServiceTiming::Forever`] once the sequence has finished.
    #[inline]
    pub fn evaluate(&self, elapsed_ms: u64) -> (Rgb, ServiceTiming) {
        if let (Some(color_fn), Some(timing_fn)) = (self.color_fn, self.timing_fn) {
            let base = self.start_color.unwrap_or(BLACK);
            return (color_fn(base, elapsed_ms), timing_fn(elapsed_ms));
        }

        // Validation rejects empty step-based sequences, so this is never taken.
        if self.steps().is_empty() {
            return (BLACK, ServiceTiming::Forever);
        }

        match self.lookup(elapsed_ms) {
            Lookup::Complete => (self.final_color(), ServiceTiming::Forever),
            Lookup::Step {
                step_index,
                time_in_step_ms,
                time_until_step_end_ms,
                first_loop,
            } => {
                let step = &self.steps()[step_index];
                match step.transition {
                    // A zero-length sequence holds for no time at all, so it asks to be
                    // serviced again at once.
                    TransitionStyle::Step => (
                        step.color,
                        NonZeroU32::new(time_until_step_end_ms)
                            .map_or(ServiceTiming::Continuous, ServiceTiming::Delay),
                    ),
                    TransitionStyle::Linear
                    | TransitionStyle::EaseIn
                    | TransitionStyle::EaseOut
                    | TransitionStyle::EaseInOut => (
                        self.interpolate_color(step_index, time_in_step_ms, first_loop),
                        ServiceTiming::Continuous,
                    ),
                }
            }
        }
    }

    /// Returns true if a step-based sequence has finished at `elapsed_ms`.
    ///
    /// A sequence with no length completes as soon as any time has passed, whatever its
    /// loop count. A finite one completes at `loop × count`, which is below 2^63 because
    /// `build()` caps the loop at 2^31 ms.
    #[inline]
    fn is_complete_step_based(&self, elapsed_ms: u64) -> bool {
        if self.loop_duration_ms == 0 {
            return elapsed_ms > 0;
        }

        match self.loop_count {
            LoopCount::Finite(count) => elapsed_ms >= self.loop_duration_ms as u64 * count as u64,
            LoopCount::Infinite => false,
        }
    }

    /// Finds where `elapsed_ms` falls on a non-empty step-based sequence's timeline.
    #[inline]
    fn lookup(&self, elapsed_ms: u64) -> Lookup {
        if self.is_complete_step_based(elapsed_ms) {
            return Lookup::Complete;
        }

        if self.loop_duration_ms == 0 {
            // Not complete, so no time has passed: the first step is showing.
            return Lookup::Step {
                step_index: 0,
                time_in_step_ms: 0,
                time_until_step_end_ms: 0,
                first_loop: true,
            };
        }

        let time_in_loop_ms = remainder(elapsed_ms, self.loop_duration_ms);
        let first_loop = elapsed_ms < self.loop_duration_ms as u64;
        self.find_step_at_time(time_in_loop_ms, first_loop)
    }

    /// Finds the step covering `time_in_loop_ms`, which must be less than the loop duration.
    #[inline]
    fn find_step_at_time(&self, time_in_loop_ms: u32, first_loop: bool) -> Lookup {
        // Step ends never exceed the loop duration, which `build()` caps at 2^31 ms.
        let mut step_start_ms = 0u32;

        for (step_index, step) in self.steps().iter().enumerate() {
            let step_end_ms = step_start_ms + step.duration_ms;

            if time_in_loop_ms < step_end_ms {
                return Lookup::Step {
                    step_index,
                    time_in_step_ms: time_in_loop_ms - step_start_ms,
                    time_until_step_end_ms: step_end_ms - time_in_loop_ms,
                    first_loop,
                };
            }

            step_start_ms = step_end_ms;
        }

        let last_index = self.steps().len() - 1;
        Lookup::Step {
            step_index: last_index,
            time_in_step_ms: self.steps()[last_index].duration_ms,
            time_until_step_end_ms: 0,
            first_loop,
        }
    }

    /// The steps in use, without the unused slots after them.
    ///
    /// The step count never exceeds the storage, so the fallback is never taken. It links
    /// in less code than the panic that slicing with `[..self.len]` would.
    #[inline(always)]
    fn steps(&self) -> &[SequenceStep] {
        self.steps.get(..self.len).unwrap_or_default()
    }

    /// Returns the color shown once the sequence is complete.
    #[inline]
    fn final_color(&self) -> Rgb {
        self.landing_color
            .unwrap_or(self.steps().last().unwrap().color)
    }

    /// Interpolates color within an interpolating step, with easing applied.
    ///
    /// Each channel moves linearly on its stored value, with no conversion to linear
    /// light; the Color section of docs/DESIGN.md gives the reason.
    #[inline]
    fn interpolate_color(&self, step_index: usize, time_in_step_ms: u32, first_loop: bool) -> Rgb {
        let step = &self.steps()[step_index];

        // Step 0 fades in from the start color on the first loop, if there is one, and
        // from the last step's color otherwise.
        let previous_color = match (step_index, self.start_color) {
            (0, Some(start_color)) if first_loop => start_color,
            (0, _) => self.steps().last().unwrap().color,
            _ => self.steps()[step_index - 1].color,
        };

        let progress = progress_q15(time_in_step_ms, step.duration_ms);
        let eased = apply_easing(progress, step.transition);

        previous_color.lerp(step.color, eased)
    }

    /// Returns the current position within the sequence at `elapsed_ms` milliseconds.
    ///
    /// Includes step index, loop index, and timing information within the current step.
    /// Returns `None` if the sequence is empty or function-based.
    pub fn find_step_position(&self, elapsed_ms: u64) -> Option<StepPosition> {
        let last_index = self.steps().len().checked_sub(1)?;

        let position = match self.lookup(elapsed_ms) {
            Lookup::Complete => {
                let loop_index = match self.loop_count {
                    LoopCount::Finite(count) if self.loop_duration_ms != 0 => {
                        count.saturating_sub(1)
                    }
                    _ => 0,
                };

                StepPosition {
                    step_index: last_index,
                    time_in_step_ms: self.steps()[last_index].duration_ms,
                    time_until_step_end_ms: 0,
                    is_complete: true,
                    loop_index,
                }
            }
            Lookup::Step {
                step_index,
                time_in_step_ms,
                time_until_step_end_ms,
                ..
            } => {
                let loop_index = if self.loop_duration_ms == 0 {
                    0
                } else {
                    div_rem(elapsed_ms, self.loop_duration_ms).0
                };

                StepPosition {
                    step_index,
                    time_in_step_ms,
                    time_until_step_end_ms,
                    is_complete: false,
                    loop_index,
                }
            }
        };

        Some(position)
    }

    /// Returns true if sequence has completed at `elapsed_ms` milliseconds.
    ///
    /// A function-based sequence has completed when its timing function returns
    /// [`ServiceTiming::Forever`].
    #[inline]
    pub fn has_completed(&self, elapsed_ms: u64) -> bool {
        if let Some(timing_fn) = self.timing_fn {
            timing_fn(elapsed_ms) == ServiceTiming::Forever
        } else {
            self.is_complete_step_based(elapsed_ms)
        }
    }

    /// Returns the milliseconds from `elapsed_ms` until a step-based sequence completes,
    /// and `Some(0)` once it has.
    ///
    /// Returns `None` for an `Infinite` loop count and for a function-based sequence,
    /// whose end only its timing function knows. A sequence with no length completes as
    /// soon as any time has passed, so it has `Some(0)` left whatever its loop count.
    #[inline]
    pub fn remaining_ms(&self, elapsed_ms: u64) -> Option<u64> {
        if self.is_function_based() {
            return None;
        }

        // Below 2^63, because `build()` caps the loop at 2^31 ms.
        let total_ms = match self.loop_count {
            _ if self.loop_duration_ms == 0 => 0,
            LoopCount::Finite(count) => self.loop_duration_ms as u64 * count as u64,
            LoopCount::Infinite => return None,
        };

        Some(total_ms.saturating_sub(elapsed_ms))
    }

    /// Returns loop duration in milliseconds.
    #[inline]
    pub fn loop_duration_ms(&self) -> u32 {
        self.loop_duration_ms
    }

    /// Returns step count.
    #[inline]
    pub fn step_count(&self) -> usize {
        self.len
    }

    /// Returns loop count.
    #[inline]
    pub fn loop_count(&self) -> LoopCount {
        self.loop_count
    }

    /// Returns landing color.
    #[inline]
    pub fn landing_color(&self) -> Option<Rgb> {
        self.landing_color
    }

    /// Returns start color.
    #[inline]
    pub fn start_color(&self) -> Option<Rgb> {
        self.start_color
    }

    /// Returns step at index.
    #[inline]
    pub fn get_step(&self, index: usize) -> Option<&SequenceStep> {
        self.steps().get(index)
    }

    /// Returns true if function-based.
    #[inline]
    pub fn is_function_based(&self) -> bool {
        self.color_fn.is_some()
    }
}

/// Builder for step-based RGB sequences with room for `N` steps.
///
/// Every method is a `const fn`, so a sequence can be built in a `static` initializer and
/// sit in flash. [`build()`](Self::build) returns any error, and
/// [`build_const()`](Self::build_const) turns one into a compile error when the sequence
/// is built in a `const` or `static`.
#[derive(Debug, Clone)]
pub struct SequenceBuilder<const N: usize> {
    steps: [SequenceStep; N],
    /// Steps added, which is more than `N` once one did not fit.
    len: usize,
    loop_count: LoopCount,
    landing_color: Option<Rgb>,
    start_color: Option<Rgb>,
}

impl<const N: usize> SequenceBuilder<N> {
    /// Creates a new sequence builder.
    pub const fn new() -> Self {
        Self {
            steps: [UNUSED_STEP; N],
            len: 0,
            loop_count: LoopCount::Finite(1),
            landing_color: None,
            start_color: None,
        }
    }

    /// Adds a step lasting `duration_ms` milliseconds to the sequence.
    ///
    /// A step beyond the capacity `N` is not stored, and `build()` then returns
    /// `SequenceError::CapacityExceeded`.
    pub const fn step(mut self, color: Rgb, duration_ms: u32, transition: TransitionStyle) -> Self {
        if self.len < N {
            self.steps[self.len] = SequenceStep::new(color, duration_ms, transition);
        }
        self.len = self.len.saturating_add(1);
        self
    }

    /// Sets loop count (default: `Finite(1)`).
    pub const fn loop_count(mut self, count: LoopCount) -> Self {
        self.loop_count = count;
        self
    }

    /// Sets landing color shown after sequence completes (finite sequences only).
    pub const fn landing_color(mut self, color: Rgb) -> Self {
        self.landing_color = Some(color);
        self
    }

    /// Sets the color the first step fades in from on the first loop.
    ///
    /// The first step must fade; `build()` rejects a start color before a `Step`.
    pub const fn start_color(mut self, color: Rgb) -> Self {
        self.start_color = Some(color);
        self
    }

    /// Builds and validates sequence.
    ///
    /// Returns error if:
    /// - More than `N` steps were added
    /// - Sequence is empty
    /// - Has zero-duration steps with TransitionStyle != Step
    /// - Has start_color and first step is Step transition
    /// - Has landing_color with infinite loop
    /// - Step durations add up to more than 2^31 ms
    pub const fn build(self) -> Result<RgbSequenceBuf<N>, SequenceError> {
        if self.len > N {
            return Err(SequenceError::CapacityExceeded);
        }

        if self.len == 0 {
            return Err(SequenceError::EmptySequence);
        }

        // `for` is not available in a `const fn`, so the steps are walked by index.
        let mut index = 0;
        while index < self.len {
            let step = &self.steps[index];
            if step.duration_ms == 0
                && matches!(
                    step.transition,
                    TransitionStyle::Linear
                        | TransitionStyle::EaseIn
                        | TransitionStyle::EaseOut
                        | TransitionStyle::EaseInOut
                )
            {
                return Err(SequenceError::ZeroDurationWithInterpolation);
            }
            index += 1;
        }

        // Validate start_color is only set when first sequence step has TransitionStyle != Step
        if self.start_color.is_some() && matches!(self.steps[0].transition, TransitionStyle::Step) {
            return Err(SequenceError::StartColorWithStepTransition);
        }

        // Validate landing_color is only set with finite loop count
        if self.landing_color.is_some() && matches!(self.loop_count, LoopCount::Infinite) {
            return Err(SequenceError::LandingColorWithInfiniteLoop);
        }

        // Cache the loop duration so evaluation never sums the steps. A sum that
        // overflows a `u32` is past the cap too.
        let mut loop_duration_ms = 0u32;
        let mut index = 0;
        while index < self.len {
            loop_duration_ms = match loop_duration_ms.checked_add(self.steps[index].duration_ms) {
                Some(total) if total <= MAX_LOOP_DURATION_MS => total,
                _ => return Err(SequenceError::LoopTooLong),
            };
            index += 1;
        }

        Ok(RgbSequence {
            len: self.len,
            loop_count: self.loop_count,
            landing_color: self.landing_color,
            loop_duration_ms,
            start_color: self.start_color,
            color_fn: None,
            timing_fn: None,
            steps: self.steps,
        })
    }

    /// Builds and validates the sequence, panicking with the error's message if it is
    /// invalid.
    ///
    /// Meant for `const` and `static` initializers, where the panic is a compile error,
    /// so an invalid sequence never reaches the firmware:
    ///
    /// ```compile_fail
    /// use rgb_sequencer::{RED, RgbSequenceBuf, SequenceBuilder, TransitionStyle};
    ///
    /// // error: zero-duration steps must use Step transition ...
    /// static FADE: RgbSequenceBuf<1> = SequenceBuilder::new()
    ///     .step(RED, 0, TransitionStyle::Linear)
    ///     .build_const();
    /// ```
    ///
    /// At run time, use [`build()`](Self::build) and handle the error instead.
    pub const fn build_const(self) -> RgbSequenceBuf<N> {
        match self.build() {
            Ok(sequence) => sequence,
            Err(error) => panic!("{}", error.message()),
        }
    }
}

impl<const N: usize> Default for SequenceBuilder<N> {
    /// Returns a new default sequence builder.
    fn default() -> Self {
        Self::new()
    }
}
