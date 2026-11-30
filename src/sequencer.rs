//! RGB LED sequencer with state management.

use crate::color::Rgb;
use crate::command::SequencerAction;
use crate::sequence::RgbSequence;
use crate::types::ServiceTiming;
use crate::{BLACK, FULL};

/// Trait for abstracting RGB LED hardware.
pub trait RgbLed {
    /// Sets LED to specified color.
    ///
    /// Color channels are in the `0..=65535` range. Convert to your hardware's native
    /// format in your implementation ([`Rgb::to_u8`] covers 8-bit drivers).
    fn set_color(&mut self, color: Rgb);
}

/// RGB sequencer state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum SequencerState {
    /// No sequence loaded.
    Idle,
    /// Sequence loaded.
    Loaded,
    /// Sequence running.
    Running,
    /// Sequence paused.
    Paused,
    /// Sequence complete.
    Complete,
}

/// Current playback position within a sequence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Position {
    /// Current step index (0-based).
    pub step_index: usize,
    /// Current loop number (0-based).
    pub loop_number: u32,
}

/// Errors that can occur during sequencer operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub enum SequencerError {
    /// Invalid state.
    InvalidState {
        /// Expected state description.
        expected: &'static str,
        /// Actual current state.
        actual: SequencerState,
    },
    /// No sequence loaded.
    NoSequenceLoaded,
}

impl core::fmt::Display for SequencerError {
    /// Formats the error for display.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SequencerError::InvalidState { expected, actual } => {
                write!(
                    f,
                    "invalid state: expected {}, but sequencer is in {:?}",
                    expected, actual
                )
            }
            SequencerError::NoSequenceLoaded => {
                write!(f, "no sequence loaded")
            }
        }
    }
}

/// Controls a single RGB LED through sequences.
///
/// Methods that depend on time take `now`, the application's clock reading in
/// milliseconds. The sequencer never reads a clock itself, so passing the same `now` to
/// every sequencer serviced in a frame keeps them exactly in sync. Clock arithmetic
/// wraps, so no value of `now` can make a call panic.
pub struct RgbSequencer<L: RgbLed, const N: usize> {
    led: L,
    playback: Playback,
    sequence: Option<RgbSequence<N>>,
    current_color: Rgb,
    color_epsilon: u16,
    brightness: u16,
}

/// Lifecycle state, carrying the time each state needs.
///
/// A running sequencer has an origin and a paused one has a position, by construction,
/// so neither is ever unwrapped or left stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Playback {
    Idle,
    Loaded,
    /// Elapsed time is `now - origin`, wrapping.
    Running {
        origin: u64,
    },
    /// Elapsed time when playback paused, which is where it resumes.
    Paused {
        position: u64,
    },
    Complete,
}

/// Default per-channel threshold below which a color change is not written to the LED.
pub const DEFAULT_COLOR_EPSILON: u16 = 64;

impl<L: RgbLed, const N: usize> RgbSequencer<L, N> {
    /// Creates sequencer with LED off and default color epsilon.
    pub fn new(led: L) -> Self {
        Self::with_epsilon(led, DEFAULT_COLOR_EPSILON)
    }

    /// Creates sequencer with custom color epsilon threshold.
    pub fn with_epsilon(mut led: L, epsilon: u16) -> Self {
        led.set_color(BLACK);

        Self {
            led,
            playback: Playback::Idle,
            sequence: None,
            current_color: BLACK,
            color_epsilon: epsilon,
            brightness: FULL,
        }
    }

    /// Dispatches action to appropriate method.
    ///
    /// `now` is used by `Start`, `Pause`, `Resume` and `Restart`, and ignored by the rest.
    pub fn handle_action(
        &mut self,
        action: SequencerAction<N>,
        now: u64,
    ) -> Result<(), SequencerError> {
        match action {
            SequencerAction::Load(sequence) => {
                self.load(sequence);
                Ok(())
            }
            SequencerAction::Start => self.start(now),
            SequencerAction::Stop => self.stop(),
            SequencerAction::Pause => self.pause(now),
            SequencerAction::Resume => self.resume(now),
            SequencerAction::Restart => self.restart(now),
            SequencerAction::Clear => {
                self.clear();
                Ok(())
            }
            SequencerAction::SetBrightness(brightness) => {
                self.set_brightness(brightness);
                Ok(())
            }
        }
    }

    /// Loads a sequence, replacing any current one, and transitions to `Loaded` state.
    pub fn load(&mut self, sequence: RgbSequence<N>) {
        self.sequence = Some(sequence);
        self.playback = Playback::Loaded;
    }

    /// Starts sequence playback, with elapsed time measured from `now`.
    ///
    /// Transitions from `Loaded` to `Running` state.
    pub fn start(&mut self, now: u64) -> Result<(), SequencerError> {
        if self.playback != Playback::Loaded {
            return Err(self.invalid_state("Loaded"));
        }

        if self.sequence.is_none() {
            return Err(SequencerError::NoSequenceLoaded);
        }

        self.playback = Playback::Running { origin: now };
        Ok(())
    }

    /// Loads and immediately starts a sequence.
    ///
    /// Convenience method that combines `load()` and `start()`.
    pub fn load_and_start(
        &mut self,
        sequence: RgbSequence<N>,
        now: u64,
    ) -> Result<(), SequencerError> {
        self.load(sequence);
        self.start(now)
    }

    /// Restarts sequence from beginning, with elapsed time measured from `now`.
    ///
    /// Transitions from `Running`, `Paused` or `Complete` to `Running` state.
    pub fn restart(&mut self, now: u64) -> Result<(), SequencerError> {
        match self.playback {
            Playback::Running { .. } | Playback::Paused { .. } | Playback::Complete => {
                if self.sequence.is_none() {
                    return Err(SequencerError::NoSequenceLoaded);
                }

                self.playback = Playback::Running { origin: now };
                Ok(())
            }
            _ => Err(self.invalid_state("Running, Paused, or Complete")),
        }
    }

    /// Services sequencer at `now`, updating LED if color changed.
    ///
    /// Must be called from `Running` state. Returns timing hint for next service call.
    #[inline]
    pub fn service(&mut self, now: u64) -> Result<ServiceTiming, SequencerError> {
        let (new_color, timing) = self.evaluate(now)?;

        // Apply brightness to the evaluated color. Full brightness is the common case,
        // so skip the scaling entirely rather than multiplying by unity.
        let dimmed_color = if self.brightness == FULL {
            new_color
        } else {
            new_color.scale(self.brightness)
        };

        // Update LED only if the color changed by more than the epsilon threshold.
        // This avoids unnecessary hardware writes during static holds and suppresses
        // sub-perceptual churn during slow fades. Particularly valuable for slow
        // I2C/SPI LED drivers.
        if !dimmed_color.approx_eq(self.current_color, self.color_epsilon) {
            self.led.set_color(dimmed_color);
            self.current_color = dimmed_color;
        }

        if timing == ServiceTiming::Complete {
            self.playback = Playback::Complete;
        }

        Ok(timing)
    }

    /// Peeks at the timing hint for `now` without updating LED or advancing state.
    ///
    /// Returns `SequencerError::InvalidState` if not in `Running` state.
    #[inline]
    pub fn peek_next_timing(&self, now: u64) -> Result<ServiceTiming, SequencerError> {
        let (_color, timing) = self.evaluate(now)?;
        Ok(timing)
    }

    /// Looks up the sequence's color and timing hint at `now`, before brightness.
    #[inline]
    fn evaluate(&self, now: u64) -> Result<(Rgb, ServiceTiming), SequencerError> {
        let Playback::Running { origin } = self.playback else {
            return Err(self.invalid_state("Running"));
        };
        let Some(sequence) = &self.sequence else {
            return Err(SequencerError::NoSequenceLoaded);
        };

        Ok(sequence.evaluate(now.wrapping_sub(origin)))
    }

    /// Stops sequence and turns LED off.
    ///
    /// Transitions from `Running`, `Paused` or `Complete` to `Loaded` state.
    pub fn stop(&mut self) -> Result<(), SequencerError> {
        match self.playback {
            Playback::Running { .. } | Playback::Paused { .. } | Playback::Complete => {
                self.playback = Playback::Loaded;

                self.led.set_color(BLACK);
                self.current_color = BLACK;

                Ok(())
            }
            _ => Err(self.invalid_state("Running, Paused, or Complete")),
        }
    }

    /// Pauses sequence at its position at `now`.
    ///
    /// The LED keeps its current color, and `resume()` continues from the same position
    /// however long the pause lasts.
    pub fn pause(&mut self, now: u64) -> Result<(), SequencerError> {
        let Playback::Running { origin } = self.playback else {
            return Err(self.invalid_state("Running"));
        };

        self.playback = Playback::Paused {
            position: now.wrapping_sub(origin),
        };
        Ok(())
    }

    /// Resumes paused sequence at `now` from the position where it paused.
    pub fn resume(&mut self, now: u64) -> Result<(), SequencerError> {
        let Playback::Paused { position } = self.playback else {
            return Err(self.invalid_state("Paused"));
        };

        self.playback = Playback::Running {
            origin: now.wrapping_sub(position),
        };
        Ok(())
    }

    /// Clears sequence and turns LED off.
    pub fn clear(&mut self) {
        self.sequence = None;
        self.playback = Playback::Idle;

        self.led.set_color(BLACK);
        self.current_color = BLACK;
    }

    /// Returns current state.
    #[inline]
    pub fn state(&self) -> SequencerState {
        match self.playback {
            Playback::Idle => SequencerState::Idle,
            Playback::Loaded => SequencerState::Loaded,
            Playback::Running { .. } => SequencerState::Running,
            Playback::Paused { .. } => SequencerState::Paused,
            Playback::Complete => SequencerState::Complete,
        }
    }

    /// Returns current color.
    #[inline]
    pub fn current_color(&self) -> Rgb {
        self.current_color
    }

    /// Returns true if paused.
    #[inline]
    pub fn is_paused(&self) -> bool {
        matches!(self.playback, Playback::Paused { .. })
    }

    /// Returns true if running.
    #[inline]
    pub fn is_running(&self) -> bool {
        matches!(self.playback, Playback::Running { .. })
    }

    /// Returns current sequence reference.
    #[inline]
    pub fn current_sequence(&self) -> Option<&RgbSequence<N>> {
        self.sequence.as_ref()
    }

    /// Returns elapsed time in milliseconds at `now`.
    ///
    /// When running, returns the time since start, less any time spent paused. When
    /// paused, returns the frozen position where playback will resume, whatever `now` is.
    /// Returns `None` in any other state.
    pub fn elapsed_ms(&self, now: u64) -> Option<u64> {
        match self.playback {
            Playback::Running { origin } => Some(now.wrapping_sub(origin)),
            Playback::Paused { position } => Some(position),
            _ => None,
        }
    }

    /// Returns the current color epsilon threshold.
    #[inline]
    pub fn color_epsilon(&self) -> u16 {
        self.color_epsilon
    }

    /// Sets the color epsilon threshold.
    ///
    /// Controls the sensitivity of color change detection.
    #[inline]
    pub fn set_color_epsilon(&mut self, epsilon: u16) {
        self.color_epsilon = epsilon;
    }

    /// Returns current brightness multiplier, where 65535 is full brightness.
    #[inline]
    pub fn brightness(&self) -> u16 {
        self.brightness
    }

    /// Sets global brightness multiplier, where 65535 is full brightness and 0 is off.
    #[inline]
    pub fn set_brightness(&mut self, brightness: u16) {
        self.brightness = brightness;
    }

    /// Returns playback position at `now`.
    ///
    /// When running, returns the position at `now`, which is the end of the last step once
    /// a finite sequence has run its course but not yet been serviced. When paused, returns
    /// the frozen position where the sequence will resume from. Returns `None` in any other
    /// state, or if the sequence is function-based.
    #[inline]
    pub fn current_position(&self, now: u64) -> Option<Position> {
        let elapsed = self.elapsed_ms(now)?;
        let step_position = self.sequence.as_ref()?.find_step_position(elapsed)?;

        Some(Position {
            step_index: step_position.step_index,
            loop_number: step_position.current_loop,
        })
    }

    /// Consumes the sequencer and returns the LED.
    #[inline]
    pub fn into_led(self) -> L {
        self.led
    }

    /// Consumes the sequencer and returns the LED and current sequence.
    #[inline]
    pub fn into_parts(self) -> (L, Option<RgbSequence<N>>) {
        (self.led, self.sequence)
    }

    /// The error for an operation not allowed in the current state.
    fn invalid_state(&self, expected: &'static str) -> SequencerError {
        SequencerError::InvalidState {
            expected,
            actual: self.state(),
        }
    }
}
