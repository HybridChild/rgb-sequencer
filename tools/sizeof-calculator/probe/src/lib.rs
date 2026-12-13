//! The types the sizeof report measures, and their sizes as the compiler lays them out
//!
//! The calculator builds this crate for the target and reads [`SIZES`] out of the compiled
//! object, so every size is the target's own rather than the host's.

#![no_std]

use core::mem::size_of;
use rgb_sequencer::{
    LoopCount, NoStorage, Rgb, RgbSequence, RgbSequenceBuf, RgbSequencer, SequenceStep,
    SequencerAction, SequencerCommand, ServiceTiming, TransitionStyle,
};

macro_rules! sizes {
    ($($field:ident: $ty:ty,)*) => {
        /// `size_of` in bytes for each type the report gives
        #[repr(C)]
        pub struct Sizes {
            $(pub $field: u32,)*
        }

        /// The sizes on the target this crate is compiled for
        #[unsafe(no_mangle)]
        pub static SIZES: Sizes = Sizes {
            $($field: size_of::<$ty>() as u32,)*
        };

        impl Sizes {
            /// Reads the bytes of [`SIZES`] as compiled for a little-endian target
            pub fn from_le_bytes(bytes: &[u8]) -> Option<Self> {
                if bytes.len() != size_of::<Self>() {
                    return None;
                }
                let mut words = bytes
                    .chunks_exact(4)
                    .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
                Some(Self {
                    $($field: words.next()?,)*
                })
            }
        }
    };
}

sizes! {
    rgb: Rgb,
    option_rgb: Option<Rgb>,
    transition_style: TransitionStyle,
    loop_count: LoopCount,
    service_timing: ServiceTiming,
    sequence_step: SequenceStep,
    color_fn: Option<fn(Rgb, u64) -> Rgb>,
    timing_fn: Option<fn(u64) -> ServiceTiming>,
    sequence_ref: &'static RgbSequence,
    buf_0: RgbSequenceBuf<0>,
    buf_4: RgbSequenceBuf<4>,
    buf_8: RgbSequenceBuf<8>,
    buf_16: RgbSequenceBuf<16>,
    buf_32: RgbSequenceBuf<32>,
    buf_64: RgbSequenceBuf<64>,
    sequencer: RgbSequencer,
    sequencer_4: RgbSequencer<RgbSequenceBuf<4>>,
    sequencer_8: RgbSequencer<RgbSequenceBuf<8>>,
    sequencer_16: RgbSequencer<RgbSequenceBuf<16>>,
    sequencer_32: RgbSequencer<RgbSequenceBuf<32>>,
    sequencer_64: RgbSequencer<RgbSequenceBuf<64>>,
    action_borrowing: SequencerAction<NoStorage>,
    command_borrowing: SequencerCommand<u8, NoStorage>,
    action_4: SequencerAction<RgbSequenceBuf<4>>,
    command_4: SequencerCommand<u8, RgbSequenceBuf<4>>,
    action_8: SequencerAction<RgbSequenceBuf<8>>,
    command_8: SequencerCommand<u8, RgbSequenceBuf<8>>,
    action_16: SequencerAction<RgbSequenceBuf<16>>,
    command_16: SequencerCommand<u8, RgbSequenceBuf<16>>,
}
