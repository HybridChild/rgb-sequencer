#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! A lightweight Rust library for animating individual RGB LEDs in embedded systems
//! through programmable color sequences.
//!
//! Describe an animation once, as color steps or as a function of time. A sequencer
//! returns the color an LED should show at any moment, with a hint for when to ask again,
//! and the application writes the color to the hardware. The crate is `no_std`, with no
//! heap, no floating point and no `unsafe`.
//!
//! The library never reads a clock: each call that depends on time takes `now`, a `u64`
//! clock reading in milliseconds, and every duration is a `u32` of milliseconds.
//!
//! # Core Types
//!
//! - [`Rgb`] - A color: three `u16` channels running `0..=65535`
//! - [`RgbSequence`] - An animation: steps and a loop count, or a function of time
//! - [`RgbSequenceBuf<N>`](RgbSequenceBuf) - A sequence with room for `N` steps, built
//!   into a `static` at compile time or at run time
//! - [`SequenceBuilder`] - Builds step-based sequences, in a `const` context too
//! - [`RgbSequencer`] - Plays a sequence for one LED, borrowing a `&'static` sequence or
//!   owning one, and returns the color with a [`ServiceTiming`] hint
//! - [`TransitionStyle`] - How a step reaches its color: `Step`, `Linear`, `EaseIn`,
//!   `EaseOut` or `EaseInOut`
//! - [`colors`] - HSV helpers
//!
//! The [feature guide](https://github.com/HybridChild/rgb-sequencer/blob/main/docs/FEATURES.md)
//! shows how to use them, and the
//! [design document](https://github.com/HybridChild/rgb-sequencer/blob/main/docs/DESIGN.md)
//! gives the reasons behind them.

pub mod color;
pub mod colors;
pub mod command;
mod fixed;
pub mod sequence;
pub mod sequencer;
pub mod types;

pub use color::Rgb;

pub use command::{SequencerAction, SequencerCommand};
pub use sequence::{RgbSequence, RgbSequenceBuf, SequenceBuilder, StepPosition};
pub use sequencer::{NoStorage, Position, RgbSequencer, SequencerError, SequencerState};
pub use types::{LoopCount, SequenceError, SequenceStep, ServiceTiming, TransitionStyle};

/// Full-scale channel value.
pub const FULL: u16 = u16::MAX;

/// Black color (all channels off).
pub const BLACK: Rgb = Rgb::new(0, 0, 0);

/// Red color (full red channel).
pub const RED: Rgb = Rgb::new(FULL, 0, 0);

/// Green color (full green channel).
pub const GREEN: Rgb = Rgb::new(0, FULL, 0);

/// Blue color (full blue channel).
pub const BLUE: Rgb = Rgb::new(0, 0, FULL);

/// White color (all channels full).
pub const WHITE: Rgb = Rgb::new(FULL, FULL, FULL);

/// Yellow color (red + green).
pub const YELLOW: Rgb = Rgb::new(FULL, FULL, 0);

/// Cyan color (green + blue).
pub const CYAN: Rgb = Rgb::new(0, FULL, FULL);

/// Magenta color (red + blue).
pub const MAGENTA: Rgb = Rgb::new(FULL, 0, FULL);
