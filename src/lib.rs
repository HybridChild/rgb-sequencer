#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

//! `no_std` RGB LED animation library for embedded systems.
//!
//! Provides step-based and function-based color sequences with a trait abstraction for
//! LED hardware.
//! Zero heap allocation, platform-independent, and entirely free of floating-point math.
//!
//! The library never reads a clock: each call that depends on time takes `now`, a `u64`
//! clock reading in milliseconds, and every duration is a `u32` of milliseconds.
//!
//! # Core Types
//!
//! - **`Rgb`** - 16-bit-per-channel color (`0..=65535`)
//! - **`RgbSequence`** - Defines an animation (steps, loops, transitions, colors)
//! - **`RgbSequenceBuf<N>`** - Stores a sequence of up to `N` steps; built at compile
//!   time into a `static`, or at run time
//! - **`SequenceBuilder`** - Builds step-based sequences, in a `const` context too
//! - **`RgbSequencer`** - Controls a single LED through sequences with state management,
//!   borrowing a `&'static` sequence or owning one
//! - **`RgbLed`** - Trait for LED hardware abstraction
//! - **`TransitionStyle`** - How to animate between colors (Step, Linear, EaseIn/Out)
//!
//! # Color Helpers
//!
//! - **`colors`** module - HSV color space helpers for intuitive color creation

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
pub use sequencer::{
    DEFAULT_COLOR_EPSILON, NoStorage, Position, RgbLed, RgbSequencer, SequencerError,
    SequencerState,
};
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
