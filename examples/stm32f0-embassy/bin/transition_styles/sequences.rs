use rgb_sequencer::{
    BLACK, BLUE, CYAN, GREEN, LoopCount, MAGENTA, RED, RgbSequenceBuf, SequenceBuilder,
    TransitionStyle, WHITE, YELLOW,
};

/// Create a sequence cycling through colors with the specified transition style
pub fn create_transition_sequence(transition: TransitionStyle) -> RgbSequenceBuf<16> {
    let duration_ms = 1000;

    SequenceBuilder::<16>::new()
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
        .build()
        .unwrap()
}
