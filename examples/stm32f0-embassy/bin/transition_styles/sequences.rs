use rgb_sequencer::{
    BLACK, BLUE, CYAN, GREEN, LoopCount, MAGENTA, RED, RgbSequence16, TransitionStyle, WHITE,
    YELLOW,
};

/// Create a sequence cycling through colors with the specified transition style
pub fn create_transition_sequence(transition: TransitionStyle) -> RgbSequence16 {
    let duration_ms = 1000;

    RgbSequence16::builder()
        .step(RED, duration_ms, transition)
        .unwrap()
        .step(BLACK, duration_ms, transition)
        .unwrap()
        .step(GREEN, duration_ms, transition)
        .unwrap()
        .step(BLACK, duration_ms, transition)
        .unwrap()
        .step(BLUE, duration_ms, transition)
        .unwrap()
        .step(BLACK, duration_ms, transition)
        .unwrap()
        .step(WHITE, duration_ms, transition)
        .unwrap()
        .step(BLACK, duration_ms, transition)
        .unwrap()
        .step(YELLOW, duration_ms, transition)
        .unwrap()
        .step(BLACK, duration_ms, transition)
        .unwrap()
        .step(CYAN, duration_ms, transition)
        .unwrap()
        .step(BLACK, duration_ms, transition)
        .unwrap()
        .step(MAGENTA, duration_ms, transition)
        .unwrap()
        .step(BLACK, duration_ms, transition)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap()
}
