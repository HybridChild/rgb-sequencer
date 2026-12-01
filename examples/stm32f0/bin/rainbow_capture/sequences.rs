use rgb_sequencer::{
    BLACK, BLUE, GREEN, LoopCount, RED, RgbSequenceBuf, SequenceBuilder, TransitionStyle,
};

/// Rainbow sequence that cycles through the full color spectrum
///
/// The sequence smoothly transitions through red -> green -> blue over 12 seconds,
/// then loops infinitely.
pub static RAINBOW: RgbSequenceBuf<3> = SequenceBuilder::new()
    .step(RED, 4000, TransitionStyle::Linear)
    .step(GREEN, 4000, TransitionStyle::Linear)
    .step(BLUE, 4000, TransitionStyle::Linear)
    .loop_count(LoopCount::Infinite)
    .build_const();

/// LED off, until a color is captured
pub static OFF: RgbSequenceBuf<1> = SequenceBuilder::new()
    .step(BLACK, 0, TransitionStyle::Step)
    .build_const();
