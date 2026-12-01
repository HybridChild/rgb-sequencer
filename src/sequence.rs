//! RGB color sequence definitions and evaluation.

use crate::BLACK;
use crate::color::Rgb;
use crate::fixed::{HALF, ONE, SHIFT, div_rem, mul_q15, progress_q15, remainder};
use crate::types::{LoopCount, SequenceError, SequenceStep, ServiceTiming, TransitionStyle};
use core::num::NonZeroU32;
use heapless::Vec;

/// Longest loop a sequence may have, in milliseconds.
///
/// The loop position is found by [`remainder`], whose running remainder is doubled in a
/// `u32` and so must stay below 2^31.
const MAX_LOOP_DURATION_MS: u32 = 1 << 31;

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
#[derive(Debug, Clone)]
pub struct RgbSequence<const N: usize> {
    steps: Vec<SequenceStep, N>,
    loop_count: LoopCount,
    start_color: Option<Rgb>,
    landing_color: Option<Rgb>,
    loop_duration_ms: u32,

    color_fn: Option<fn(Rgb, u64) -> Rgb>,
    timing_fn: Option<fn(u64) -> ServiceTiming>,
}

impl<const N: usize> RgbSequence<N> {
    /// Creates a new sequence builder for step-based sequences.
    pub fn builder() -> SequenceBuilder<N> {
        SequenceBuilder::new()
    }

    /// Creates a function-based sequence for algorithmic animations.
    ///
    /// The `color_fn` receives the base color and the elapsed milliseconds, returning the
    /// current color. The `timing_fn` receives the elapsed milliseconds and returns when
    /// to service next, which reaches the caller of `service()` unchanged.
    pub fn from_function(
        base_color: Rgb,
        color_fn: fn(Rgb, u64) -> Rgb,
        timing_fn: fn(u64) -> ServiceTiming,
    ) -> Self {
        Self {
            steps: Vec::new(),
            loop_count: LoopCount::Finite(1),
            landing_color: None,
            loop_duration_ms: 0,
            start_color: Some(base_color),
            color_fn: Some(color_fn),
            timing_fn: Some(timing_fn),
        }
    }

    /// Creates a simple solid color sequence with zero duration.
    ///
    /// Returns `SequenceError::CapacityExceeded` if `N < 1`.
    pub fn solid(color: Rgb) -> Result<Self, SequenceError> {
        Self::builder()
            .step(color, 0, TransitionStyle::Step)?
            .build()
    }

    /// Evaluates color and next service time at `elapsed_ms` milliseconds.
    ///
    /// Returns `(color, timing)`, where timing is [`ServiceTiming::Continuous`] while the
    /// color is changing, [`ServiceTiming::Delay`] while it holds, and
    /// [`ServiceTiming::Complete`] once the sequence has finished.
    #[inline]
    pub fn evaluate(&self, elapsed_ms: u64) -> (Rgb, ServiceTiming) {
        if let (Some(color_fn), Some(timing_fn)) = (self.color_fn, self.timing_fn) {
            let base = self.start_color.unwrap_or(BLACK);
            return (color_fn(base, elapsed_ms), timing_fn(elapsed_ms));
        }

        // Validation rejects empty step-based sequences, so this is never taken.
        if self.steps.is_empty() {
            return (BLACK, ServiceTiming::Complete);
        }

        match self.lookup(elapsed_ms) {
            Lookup::Complete => (self.final_color(), ServiceTiming::Complete),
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

        for (step_index, step) in self.steps.iter().enumerate() {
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

        let last_index = self.steps.len() - 1;
        Lookup::Step {
            step_index: last_index,
            time_in_step_ms: self.steps()[last_index].duration_ms,
            time_until_step_end_ms: 0,
            first_loop,
        }
    }

    /// The steps as a slice, which is what to index.
    ///
    /// Never index the `Vec` itself: heapless implements `Index` on `Vec` as a trait call
    /// that size-optimised builds keep out of line, one copy per `N`, while indexing a
    /// slice is built into the language. Always inlined, so the code is the same as
    /// indexing the slice in place.
    #[inline(always)]
    fn steps(&self) -> &[SequenceStep] {
        self.steps.as_slice()
    }

    /// Returns the color shown once the sequence is complete.
    #[inline]
    fn final_color(&self) -> Rgb {
        self.landing_color
            .unwrap_or(self.steps.last().unwrap().color)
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
            (0, _) => self.steps.last().unwrap().color,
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
        let last_index = self.steps.len().checked_sub(1)?;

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
    #[inline]
    pub fn has_completed(&self, elapsed_ms: u64) -> bool {
        if let Some(timing_fn) = self.timing_fn {
            timing_fn(elapsed_ms) == ServiceTiming::Complete
        } else {
            self.is_complete_step_based(elapsed_ms)
        }
    }

    /// Returns loop duration in milliseconds.
    #[inline]
    pub fn loop_duration_ms(&self) -> u32 {
        self.loop_duration_ms
    }

    /// Returns step count.
    #[inline]
    pub fn step_count(&self) -> usize {
        self.steps.len()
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
        self.steps.get(index)
    }

    /// Returns true if function-based.
    #[inline]
    pub fn is_function_based(&self) -> bool {
        self.color_fn.is_some()
    }
}

/// Builder for RGB sequences.
#[derive(Debug)]
pub struct SequenceBuilder<const N: usize> {
    steps: Vec<SequenceStep, N>,
    loop_count: LoopCount,
    landing_color: Option<Rgb>,
    start_color: Option<Rgb>,
}

impl<const N: usize> SequenceBuilder<N> {
    /// Creates a new sequence builder.
    pub fn new() -> Self {
        Self {
            steps: Vec::new(),
            loop_count: LoopCount::default(),
            landing_color: None,
            start_color: None,
        }
    }

    /// Adds a step lasting `duration_ms` milliseconds to the sequence.
    ///
    /// Returns `SequenceError::CapacityExceeded` once `N` steps have been added.
    pub fn step(
        mut self,
        color: Rgb,
        duration_ms: u32,
        transition: TransitionStyle,
    ) -> Result<Self, SequenceError> {
        self.steps
            .push(SequenceStep::new(color, duration_ms, transition))
            .map_err(|_| SequenceError::CapacityExceeded)?;
        Ok(self)
    }

    /// Sets loop count (default: `Finite(1)`).
    pub fn loop_count(mut self, count: LoopCount) -> Self {
        self.loop_count = count;
        self
    }

    /// Sets landing color shown after sequence completes (finite sequences only).
    pub fn landing_color(mut self, color: Rgb) -> Self {
        self.landing_color = Some(color);
        self
    }

    /// Sets the color the first step fades in from on the first loop.
    ///
    /// The first step must fade; `build()` rejects a start color before a `Step`.
    pub fn start_color(mut self, color: Rgb) -> Self {
        self.start_color = Some(color);
        self
    }

    /// Builds and validates sequence.
    ///
    /// Returns error if:
    /// - Sequence is empty
    /// - Has zero-duration steps with TransitionStyle != Step
    /// - Has start_color and first step is Step transition
    /// - Has landing_color with infinite loop
    /// - Step durations add up to more than 2^31 ms
    pub fn build(self) -> Result<RgbSequence<N>, SequenceError> {
        if self.steps.is_empty() {
            return Err(SequenceError::EmptySequence);
        }

        for step in &self.steps {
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
        }

        // Validate start_color is only set when first sequence step has TransitionStyle != Step
        if self.start_color.is_some()
            && let Some(first_step) = self.steps.first()
            && matches!(first_step.transition, TransitionStyle::Step)
        {
            return Err(SequenceError::StartColorWithStepTransition);
        }

        // Validate landing_color is only set with finite loop count
        if self.landing_color.is_some() && matches!(self.loop_count, LoopCount::Infinite) {
            return Err(SequenceError::LandingColorWithInfiniteLoop);
        }

        // Cache the loop duration so evaluation never sums the steps. A sum that
        // overflows a `u32` is past the cap too.
        let mut loop_duration_ms = 0u32;
        for step in &self.steps {
            loop_duration_ms = loop_duration_ms
                .checked_add(step.duration_ms)
                .filter(|&total| total <= MAX_LOOP_DURATION_MS)
                .ok_or(SequenceError::LoopTooLong)?;
        }

        Ok(RgbSequence {
            steps: self.steps,
            loop_count: self.loop_count,
            landing_color: self.landing_color,
            loop_duration_ms,
            start_color: self.start_color,
            color_fn: None,
            timing_fn: None,
        })
    }
}

impl<const N: usize> Default for SequenceBuilder<N> {
    /// Returns a new default sequence builder.
    fn default() -> Self {
        Self::new()
    }
}
