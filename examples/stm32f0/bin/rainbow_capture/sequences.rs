use rgb_sequencer::{
    BLUE, GREEN, LoopCount, RED, RgbSequenceBuf, SequenceBuilder, TransitionStyle,
};

/// Create a rainbow sequence that cycles through the full color spectrum
///
/// The sequence smoothly transitions through red -> green -> blue over 12 seconds,
/// then loops infinitely.
pub fn create_rainbow_sequence() -> RgbSequenceBuf<8> {
    SequenceBuilder::<8>::new()
        .step(RED, 4000, TransitionStyle::Linear)
        .step(GREEN, 4000, TransitionStyle::Linear)
        .step(BLUE, 4000, TransitionStyle::Linear)
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap()
}
