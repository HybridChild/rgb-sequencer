//! Command-based control for sequencers.

use crate::sequence::RgbSequenceBuf;

/// Actions for controlling sequencers.
///
/// Each variant corresponds to a method on `RgbSequencer`. Use with `SequencerCommand`
/// for routing in multi-LED systems.
#[derive(Debug, Clone)]
pub enum SequencerAction<const N: usize> {
    /// Load sequence (transitions to `Loaded` state).
    Load(RgbSequenceBuf<N>),
    /// Start loaded sequence (requires `Loaded` state).
    Start,
    /// Stop and turn off LED (keeps sequence loaded).
    Stop,
    /// Pause at current color (requires `Running` state).
    Pause,
    /// Resume from the paused position (requires `Paused` state).
    Resume,
    /// Restart from beginning (from `Running`, `Paused`, or `Complete`).
    Restart,
    /// Clear sequence and turn off LED.
    Clear,
    /// Set brightness multiplier (`0..=65535`, where 65535 is full brightness).
    SetBrightness(u16),
}

/// Command targeting a specific LED.
#[derive(Debug, Clone)]
pub struct SequencerCommand<Id, const N: usize> {
    /// LED identifier.
    pub led_id: Id,
    /// Action to execute.
    pub action: SequencerAction<N>,
}

impl<Id, const N: usize> SequencerCommand<Id, N> {
    /// Creates command.
    pub fn new(led_id: Id, action: SequencerAction<N>) -> Self {
        Self { led_id, action }
    }
}
