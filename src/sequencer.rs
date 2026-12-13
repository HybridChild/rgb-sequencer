//! RGB LED sequencer with state management.

use crate::color::Rgb;
use crate::command::SequencerAction;
use crate::sequence::RgbSequence;
use crate::types::ServiceTiming;
use crate::{BLACK, FULL};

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
    /// Current loop index (0-based).
    pub loop_index: u32,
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
        }
    }
}

/// Plays sequences for a single RGB LED and works out the color it should show.
///
/// [`service()`](Self::service) returns the color at `now` with a hint for when to call
/// again, and the application writes the color to its LED, converting it to the LED's
/// format there. The sequencer holds no LED, so it is plain data: one type serves LEDs of
/// any kind, and a borrowing sequencer is `Copy` and can be a `const`.
///
/// The sequencer plays a sequence it borrows or one it owns. [`load()`](Self::load)
/// borrows a `&'static` sequence, such as a `static` built at compile time, and costs
/// nothing beyond the reference. [`load_owned()`](Self::load_owned) takes a sequence by
/// value, for one built at run time, and needs room for it: the storage type `S`,
/// usually an [`RgbSequenceBuf<N>`](crate::RgbSequenceBuf). With the default,
/// [`NoStorage`], the sequencer only borrows.
///
/// Methods that depend on time take `now`, the application's clock reading in
/// milliseconds. The sequencer never reads a clock itself, so passing the same `now` to
/// every sequencer serviced in a frame keeps them exactly in sync. Clock arithmetic
/// wraps, so no value of `now` can make a call panic.
#[derive(Debug, Clone, Copy)]
pub struct RgbSequencer<S = NoStorage> {
    playback: Playback,
    slot: Slot<S>,
    brightness: u16,
}

/// Storage for a sequencer that only borrows its sequences.
///
/// Has no values, so a sequencer with this storage has no room for an owned sequence
/// and pays nothing for one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoStorage {}

impl AsRef<RgbSequence> for NoStorage {
    fn as_ref(&self) -> &RgbSequence {
        match *self {}
    }
}

/// The sequence a sequencer plays, if any.
#[derive(Debug, Clone, Copy)]
enum Slot<S> {
    Empty,
    Borrowed(&'static RgbSequence),
    Owned(S),
}

/// Lifecycle state, carrying the time each state needs.
///
/// A running sequencer has an origin, and a paused or complete one a position, by
/// construction, so none is ever unwrapped or left stale.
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
    /// Elapsed time at which `service()` found the sequence finished, whose color it
    /// shows from then on.
    Complete {
        position: u64,
    },
}

impl RgbSequencer {
    /// Creates a sequencer that borrows its sequences, with nothing loaded and full
    /// brightness.
    pub const fn new() -> Self {
        Self::with_storage()
    }
}

impl<S: AsRef<RgbSequence>> Default for RgbSequencer<S> {
    /// Returns a sequencer with nothing loaded and full brightness, as
    /// [`with_storage()`](Self::with_storage) does.
    fn default() -> Self {
        Self::with_storage()
    }
}

impl<S: AsRef<RgbSequence>> RgbSequencer<S> {
    /// Creates a sequencer that can also own a sequence of type `S`, with nothing loaded
    /// and full brightness.
    ///
    /// `S` is usually an [`RgbSequenceBuf<N>`](crate::RgbSequenceBuf), and is named in the
    /// sequencer's type: `RgbSequencer<RgbSequenceBuf<8>>`.
    pub const fn with_storage() -> Self {
        Self {
            playback: Playback::Idle,
            slot: Slot::Empty,
            brightness: FULL,
        }
    }

    /// Dispatches action to appropriate method.
    ///
    /// `now` is used by `Start`, `Pause`, `Resume` and `Restart`, and ignored by the rest.
    pub fn handle_action(
        &mut self,
        action: SequencerAction<S>,
        now: u64,
    ) -> Result<(), SequencerError> {
        match action {
            SequencerAction::Load(sequence) => {
                self.load(sequence);
                Ok(())
            }
            SequencerAction::LoadOwned(sequence) => {
                self.load_owned(sequence);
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

    /// Loads a borrowed sequence, replacing any current one, and transitions to `Loaded`
    /// state.
    ///
    /// Takes a sequence of any capacity: a `&'static RgbSequenceBuf<N>` coerces to
    /// `&'static RgbSequence`.
    pub fn load(&mut self, sequence: &'static RgbSequence) {
        self.slot = Slot::Borrowed(sequence);
        self.playback = Playback::Loaded;
    }

    /// Loads a sequence by value, replacing any current one, and transitions to `Loaded`
    /// state.
    pub fn load_owned(&mut self, sequence: S) {
        self.slot = Slot::Owned(sequence);
        self.playback = Playback::Loaded;
    }

    /// Starts sequence playback, with elapsed time measured from `now`.
    ///
    /// Transitions from `Loaded` to `Running` state.
    pub fn start(&mut self, now: u64) -> Result<(), SequencerError> {
        if self.playback != Playback::Loaded {
            return Err(self.invalid_state("Loaded"));
        }

        self.playback = Playback::Running { origin: now };
        Ok(())
    }

    /// Loads and immediately starts a borrowed sequence.
    ///
    /// Convenience method that combines `load()` and `start()`.
    pub fn load_and_start(
        &mut self,
        sequence: &'static RgbSequence,
        now: u64,
    ) -> Result<(), SequencerError> {
        self.load(sequence);
        self.start(now)
    }

    /// Loads and immediately starts a sequence by value.
    ///
    /// Convenience method that combines `load_owned()` and `start()`.
    pub fn load_owned_and_start(&mut self, sequence: S, now: u64) -> Result<(), SequencerError> {
        self.load_owned(sequence);
        self.start(now)
    }

    /// Restarts sequence from beginning, with elapsed time measured from `now`.
    ///
    /// Transitions from `Running`, `Paused` or `Complete` to `Running` state.
    pub fn restart(&mut self, now: u64) -> Result<(), SequencerError> {
        match self.playback {
            Playback::Running { .. } | Playback::Paused { .. } | Playback::Complete { .. } => {
                self.playback = Playback::Running { origin: now };
                Ok(())
            }
            _ => Err(self.invalid_state("Running, Paused, or Complete")),
        }
    }

    /// Returns the color the LED should show at `now`, and when to call again.
    ///
    /// Answers in every state, with brightness applied:
    ///
    /// | State | Color | Hint |
    /// |---|---|---|
    /// | `Idle`, `Loaded` | black | `Forever` |
    /// | `Running` | the sequence's color at `now` | the sequence's hint at `now` |
    /// | `Paused` | the color where playback paused | `Forever` |
    /// | `Complete` | the color the sequence finished on | `Forever` |
    ///
    /// A running sequence whose hint is [`ServiceTiming::Forever`] has finished, and moves
    /// to `Complete`.
    #[must_use = "the returned color is what the LED should show"]
    #[inline]
    pub fn service(&mut self, now: u64) -> (Rgb, ServiceTiming) {
        let (color, timing) = self.peek(now);

        if let (Playback::Running { origin }, ServiceTiming::Forever) = (self.playback, timing) {
            self.playback = Playback::Complete {
                position: now.wrapping_sub(origin),
            };
        }

        (color, timing)
    }

    /// Returns what [`service()`](Self::service) would return at `now`, without changing
    /// state.
    ///
    /// A running sequence peeked past its end stays `Running`.
    #[must_use]
    #[inline]
    pub fn peek(&self, now: u64) -> (Rgb, ServiceTiming) {
        let (color, timing) = self.lookup(now);

        // Full brightness is the common case, so skip the scaling entirely rather than
        // multiplying by unity.
        let color = if self.brightness == FULL {
            color
        } else {
            color.scale(self.brightness)
        };

        (color, timing)
    }

    /// Looks up the color and timing hint at `now` for the current state, before
    /// brightness.
    #[inline]
    fn lookup(&self, now: u64) -> (Rgb, ServiceTiming) {
        // Every state but `Idle` holds a sequence.
        let (playback, Some(sequence)) = (self.playback, self.current_sequence()) else {
            return (BLACK, ServiceTiming::Forever);
        };

        match playback {
            Playback::Running { origin } => sequence.evaluate(now.wrapping_sub(origin)),
            Playback::Paused { position } | Playback::Complete { position } => {
                (sequence.evaluate(position).0, ServiceTiming::Forever)
            }
            Playback::Idle | Playback::Loaded => (BLACK, ServiceTiming::Forever),
        }
    }

    /// Stops sequence, keeping it loaded; the next `service()` returns black.
    ///
    /// Transitions from `Running`, `Paused` or `Complete` to `Loaded` state.
    pub fn stop(&mut self) -> Result<(), SequencerError> {
        match self.playback {
            Playback::Running { .. } | Playback::Paused { .. } | Playback::Complete { .. } => {
                self.playback = Playback::Loaded;
                Ok(())
            }
            _ => Err(self.invalid_state("Running, Paused, or Complete")),
        }
    }

    /// Pauses sequence at its position at `now`.
    ///
    /// `service()` returns the color at that position until a control call, and `resume()`
    /// continues from it however long the pause lasts.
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

    /// Clears sequence and transitions to `Idle` state; the next `service()` returns black.
    pub fn clear(&mut self) {
        self.slot = Slot::Empty;
        self.playback = Playback::Idle;
    }

    /// Returns current state.
    #[inline]
    pub fn state(&self) -> SequencerState {
        match self.playback {
            Playback::Idle => SequencerState::Idle,
            Playback::Loaded => SequencerState::Loaded,
            Playback::Running { .. } => SequencerState::Running,
            Playback::Paused { .. } => SequencerState::Paused,
            Playback::Complete { .. } => SequencerState::Complete,
        }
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

    /// Returns the loaded sequence, borrowed or owned.
    #[inline]
    pub fn current_sequence(&self) -> Option<&RgbSequence> {
        match &self.slot {
            Slot::Empty => None,
            Slot::Borrowed(sequence) => Some(sequence),
            Slot::Owned(sequence) => Some(sequence.as_ref()),
        }
    }

    /// Returns elapsed time in milliseconds at `now`.
    ///
    /// When running, returns the time since start, not counting time spent paused.
    /// When paused, returns the frozen position where playback will resume, whatever
    /// `now` is. Returns `None` in any other state, `Complete` included.
    pub fn elapsed_ms(&self, now: u64) -> Option<u64> {
        match self.playback {
            Playback::Running { origin } => Some(now.wrapping_sub(origin)),
            Playback::Paused { position } => Some(position),
            _ => None,
        }
    }

    /// Returns the milliseconds from `now` until a step-based sequence completes.
    ///
    /// When running, counts from the position at `now`; when paused, from the frozen
    /// position, whatever `now` is. Returns `Some(0)` once `Complete`, and `None` when
    /// `Idle` or `Loaded`, or where [`RgbSequence::remaining_ms`] does: for an `Infinite`
    /// loop count or a function-based sequence.
    pub fn remaining_ms(&self, now: u64) -> Option<u64> {
        let elapsed = match self.playback {
            Playback::Running { origin } => now.wrapping_sub(origin),
            Playback::Paused { position } | Playback::Complete { position } => position,
            Playback::Idle | Playback::Loaded => return None,
        };

        self.current_sequence()?.remaining_ms(elapsed)
    }

    /// Returns current brightness multiplier, where 65535 is full brightness.
    #[inline]
    pub fn brightness(&self) -> u16 {
        self.brightness
    }

    /// Sets global brightness multiplier, where 65535 is full brightness and 0 is off.
    ///
    /// Scales the color `service()` returns in every state, from the next call on.
    #[inline]
    pub fn set_brightness(&mut self, brightness: u16) {
        self.brightness = brightness;
    }

    /// Returns playback position at `now`.
    ///
    /// When running, returns the position at `now`, which is the end of the last step once
    /// a finite sequence has run its course but not yet been serviced. When paused, returns
    /// the frozen position where the sequence will resume from. Returns `None` in any other
    /// state, `Complete` included, or if the sequence is function-based.
    #[inline]
    pub fn current_position(&self, now: u64) -> Option<Position> {
        let elapsed = self.elapsed_ms(now)?;
        let step_position = self.current_sequence()?.find_step_position(elapsed)?;

        Some(Position {
            step_index: step_position.step_index,
            loop_index: step_position.loop_index,
        })
    }

    /// The error for an operation not allowed in the current state.
    fn invalid_state(&self, expected: &'static str) -> SequencerError {
        SequencerError::InvalidState {
            expected,
            actual: self.state(),
        }
    }
}
