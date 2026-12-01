use rgb_sequencer::{
    BLACK, BLUE, CYAN, GREEN, LoopCount, MAGENTA, RED, RgbSequence, RgbSequenceBuf,
    SequenceBuilder, TransitionStyle, WHITE, YELLOW,
};

/// One sequence per transition style, built at compile time so each sits in flash
static STEP: RgbSequenceBuf<14> = transition_sequence(TransitionStyle::Step);
static LINEAR: RgbSequenceBuf<14> = transition_sequence(TransitionStyle::Linear);
static EASE_IN: RgbSequenceBuf<14> = transition_sequence(TransitionStyle::EaseIn);
static EASE_OUT: RgbSequenceBuf<14> = transition_sequence(TransitionStyle::EaseOut);
static EASE_IN_OUT: RgbSequenceBuf<14> = transition_sequence(TransitionStyle::EaseInOut);

/// Build a sequence cycling through colors with the specified transition style
const fn transition_sequence(transition: TransitionStyle) -> RgbSequenceBuf<14> {
    let duration_ms = 1000;

    SequenceBuilder::new()
        .step(RED, duration_ms, transition)
        .step(BLACK, duration_ms, transition)
        .step(GREEN, duration_ms, transition)
        .step(BLACK, duration_ms, transition)
        .step(BLUE, duration_ms, transition)
        .step(BLACK, duration_ms, transition)
        .step(WHITE, duration_ms, transition)
        .step(BLACK, duration_ms, transition)
        .step(YELLOW, duration_ms, transition)
        .step(BLACK, duration_ms, transition)
        .step(CYAN, duration_ms, transition)
        .step(BLACK, duration_ms, transition)
        .step(MAGENTA, duration_ms, transition)
        .step(BLACK, duration_ms, transition)
        .loop_count(LoopCount::Infinite)
        .build_const()
}

/// The sequence cycling through colors with the specified transition style
pub fn transition_sequence_for(transition: TransitionStyle) -> &'static RgbSequence {
    match transition {
        TransitionStyle::Step => &STEP,
        TransitionStyle::Linear => &LINEAR,
        TransitionStyle::EaseIn => &EASE_IN,
        TransitionStyle::EaseOut => &EASE_OUT,
        TransitionStyle::EaseInOut => &EASE_IN_OUT,
    }
}
