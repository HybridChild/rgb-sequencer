//! Command-based control for sequencers.

use crate::sequence::RgbSequence;
use crate::sequencer::NoStorage;

/// Actions for controlling sequencers.
///
/// Each variant corresponds to a method on `RgbSequencer`. Use with `SequencerCommand`
/// for routing in multi-LED systems.
///
/// `S` is the storage of the sequencers the action is for. With the default,
/// [`NoStorage`], an action carries at most a reference, and `LoadOwned` cannot be built.
#[derive(Debug, Clone)]
pub enum SequencerAction<S = NoStorage> {
    /// Load a borrowed sequence (transitions to `Loaded` state).
    Load(&'static RgbSequence),
    /// Load a sequence by value (transitions to `Loaded` state).
    LoadOwned(S),
    /// Start loaded sequence (requires `Loaded` state).
    Start,
    /// Stop, keeping the sequence loaded; the next `service()` returns black.
    Stop,
    /// Pause at current color (requires `Running` state).
    Pause,
    /// Resume from the paused position (requires `Paused` state).
    Resume,
    /// Restart from beginning (from `Running`, `Paused`, or `Complete`).
    Restart,
    /// Clear sequence; the next `service()` returns black.
    Clear,
    /// Set brightness multiplier (`0..=65535`, where 65535 is full brightness).
    SetBrightness(u16),
}

/// Command targeting a specific LED.
#[derive(Debug, Clone)]
pub struct SequencerCommand<Id, S = NoStorage> {
    /// LED identifier.
    pub led_id: Id,
    /// Action to execute.
    pub action: SequencerAction<S>,
}

impl<Id, S> SequencerCommand<Id, S> {
    /// Creates command.
    pub fn new(led_id: Id, action: SequencerAction<S>) -> Self {
        Self { led_id, action }
    }
}
