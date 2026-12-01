//! Integration tests for RgbSequencer

mod common;
use common::*;

use rgb_sequencer::sequence::{RgbSequence, RgbSequenceBuf, SequenceBuilder};
use rgb_sequencer::types::{LoopCount, TransitionStyle};
use rgb_sequencer::{
    DEFAULT_COLOR_EPSILON, Position, Rgb, RgbSequencer, SequencerAction, SequencerError,
    SequencerState, ServiceTiming, WHITE,
};

#[test]
fn start_requires_loaded_state() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    // Try to start from Idle state (no sequence loaded)
    let result = sequencer.start(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));
}

#[test]
fn pause_requires_running_state() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);

    // Try to pause from Loaded state
    let result = sequencer.pause(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));
}

#[test]
fn resume_requires_paused_state() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);

    // Try to resume from Loaded state
    let result = sequencer.resume(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));

    // Try to resume from Running state
    sequencer.start(now).unwrap();
    let result = sequencer.resume(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));
}

#[test]
fn service_requires_running_state() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);

    // Try to service from Loaded state
    let result = sequencer.service(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));
}

#[test]
fn loading_and_starting_sequence_updates_led_color() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    assert_eq!(sequencer.state(), SequencerState::Loaded);

    sequencer.start(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);

    sequencer.service(now).unwrap();
    // LED should now be RED
    assert!(colors_equal(sequencer.current_color(), RED));
}

#[test]
fn service_correctly_progresses_through_multiple_steps() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // At start - RED
    assert!(colors_equal(sequencer.current_color(), RED));

    // Advance to middle of first step
    now += 50;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));

    // Advance to second step
    now += 60;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), GREEN));

    // Advance to third step
    now += 100;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), BLUE));
}

#[test]
fn function_based_sequence_computes_colors_correctly() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    fn brightness_pulse(base: Rgb, elapsed: u64) -> Rgb {
        if elapsed < 500 {
            Rgb::new(base.r / 2, base.g / 2, base.b / 2)
        } else {
            base
        }
    }

    fn continuous(_elapsed: u64) -> ServiceTiming {
        ServiceTiming::Continuous
    }

    static SEQUENCE: RgbSequenceBuf<0> =
        RgbSequenceBuf::from_function(RED, brightness_pulse, continuous);

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // At start - 50% brightness
    assert!(colors_equal(
        sequencer.current_color(),
        rgb_f(0.5, 0.0, 0.0)
    ));

    // After 500ms - full brightness
    now += 500;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));
}

#[test]
fn pause_resume_maintains_position() {
    // BEHAVIOR: Resume continues from the paused position, however long the pause lasted
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance 500ms into first step
    now += 500;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));

    // Pause
    sequencer.pause(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Paused);

    // Advance time while paused (simulating delay)
    now += 3000;

    // Resume - should still be in RED step
    sequencer.resume(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    assert!(colors_equal(sequencer.current_color(), RED));

    // Advance 500ms more - should transition to GREEN (total 1000ms in RED)
    now += 500;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), GREEN));
}

#[test]
fn stop_turns_off_led_and_returns_to_loaded() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));

    sequencer.stop().unwrap();
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert!(colors_equal(sequencer.current_color(), BLACK));
}

#[test]
fn clear_removes_sequence_and_returns_to_idle() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));

    sequencer.clear();
    assert_eq!(sequencer.state(), SequencerState::Idle);
    assert!(colors_equal(sequencer.current_color(), BLACK));
}

#[test]
fn service_returns_continuous_timing_for_linear_transition() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Linear)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance into the linear transition step
    now += 150;
    let timing = sequencer.service(now).unwrap();

    // Should return Continuous for linear transitions
    assert_eq!(timing, ServiceTiming::Continuous);
}

#[test]
fn finite_sequence_completes_and_transitions_to_complete_state() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .landing_color(BLUE)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance past the sequence duration
    now += 200;
    let timing = sequencer.service(now).unwrap();

    // Should return Complete to indicate completion
    assert_eq!(timing, ServiceTiming::Complete);
    assert_eq!(sequencer.state(), SequencerState::Complete);
    assert!(colors_equal(sequencer.current_color(), BLUE));
}

#[test]
fn peek_next_timing_returns_timing_without_state_changes() {
    // BEHAVIOR: peek_next_timing() returns timing without updating LED or changing state
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Peek returns timing but doesn't change LED color
    let initial_color = sequencer.current_color();
    let peek_timing = sequencer.peek_next_timing(now).unwrap();
    assert_eq!(peek_timing, delay(1000));
    assert!(colors_equal(sequencer.current_color(), initial_color));

    // Advance to completion and verify peek doesn't change state
    now += 1100;
    assert_eq!(
        sequencer.peek_next_timing(now).unwrap(),
        ServiceTiming::Complete
    );
    assert_eq!(sequencer.state(), SequencerState::Running); // State unchanged

    sequencer.service(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Complete); // service() changes state
}

#[test]
fn peek_next_timing_requires_running_state() {
    let led = MockLed::new();
    let now = 0;
    let sequencer = RgbSequencer::new(led);

    // Should fail when not running
    let result = sequencer.peek_next_timing(now);
    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        SequencerError::InvalidState { .. }
    ));
}

#[test]
fn restart_from_running_state() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance into the sequence
    now += 1500;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), GREEN));

    // Restart should reset to beginning
    let restart_result = sequencer.restart(now);
    assert!(restart_result.is_ok());
    assert_eq!(sequencer.state(), SequencerState::Running);
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));
}

#[test]
fn restart_from_paused_state() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    now += 1500;
    sequencer.service(now).unwrap();
    sequencer.pause(now).unwrap();

    // Restart from paused should reset and run
    sequencer.restart(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));
}

#[test]
fn restart_from_complete_state() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .landing_color(BLUE)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    now += 200;
    sequencer.service(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Complete);

    // Restart should reset and run from beginning
    sequencer.restart(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));
}

#[test]
fn restart_from_invalid_state_fails() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    // Try restart from Idle
    let result = sequencer.restart(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));

    // Try restart from Loaded
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .build_const();
    sequencer.load(&SEQUENCE);

    let result = sequencer.restart(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));
}

#[test]
fn query_methods_return_correct_state_and_timing_info() {
    // BEHAVIOR: Query methods reflect current state without side effects
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .build_const();

    // Idle state
    assert_eq!(sequencer.state(), SequencerState::Idle);
    assert!(sequencer.elapsed_ms(now).is_none());

    // Running state
    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    assert!(sequencer.is_running());
    assert!(!sequencer.is_paused());

    now += 50;
    sequencer.service(now).unwrap();
    assert_eq!(sequencer.elapsed_ms(now), Some(50));
}

#[test]
fn stop_from_paused_state() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.pause(now).unwrap();

    // Stop from paused should work
    let result = sequencer.stop();
    assert!(result.is_ok());
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert!(colors_equal(sequencer.current_color(), BLACK));
}

#[test]
fn stop_from_complete_state() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    now += 200;
    sequencer.service(now).unwrap();

    assert_eq!(sequencer.state(), SequencerState::Complete);

    let result = sequencer.stop();
    assert!(result.is_ok());
    assert_eq!(sequencer.state(), SequencerState::Loaded);
}

#[test]
fn led_only_updates_when_color_changes() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // After start + first service, LED should be set to RED (plus initial BLACK from new())
    // Color history should have: [BLACK (from new), RED (from first service)]

    // Service multiple times without time advancing - color history shouldn't change
    now += 100;
    sequencer.service(now).unwrap();
    sequencer.service(now).unwrap();
    sequencer.service(now).unwrap();

    // Extract LED to check write count
    let (led, _) = sequencer.into_parts();
    let history = led.color_history();

    // Should have exactly 2 writes: BLACK (from new) and RED (from first service)
    assert_eq!(
        history.len(),
        2,
        "LED should only be written to when color changes"
    );
    assert!(colors_equal(history[0], BLACK));
    assert!(colors_equal(history[1], RED));
}

#[test]
fn multiple_service_calls_without_time_advancement_are_safe() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Multiple service calls without time advancement should be safe
    for _ in 0..10 {
        let result = sequencer.service(now);
        assert!(result.is_ok());
        assert!(colors_equal(sequencer.current_color(), RED));
    }
}

#[test]
fn loading_new_sequence_replaces_existing_and_resets_state() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE1: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .build_const();

    static SEQUENCE2: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(GREEN, 200, TransitionStyle::Step)
        .build_const();

    // Load first sequence and start
    sequencer.load(&SEQUENCE1);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));

    // Load second sequence should stop the first and transition to Loaded
    sequencer.load(&SEQUENCE2);
    assert_eq!(sequencer.state(), SequencerState::Loaded);

    // Start second sequence
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), GREEN));
}

#[test]
fn load_and_start_convenience_method_works() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .build_const();

    // Should go from Idle -> Loaded -> Running in one call
    sequencer.load_and_start(&SEQUENCE, now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), RED));

    // Advance and verify it progresses through sequence
    now += 1100;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), GREEN));
}

#[test]
fn sequence_with_mixed_zero_and_nonzero_durations_works_correctly() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 0, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 0, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(2))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // At time 0, zero-duration steps are skipped, so we're at GREEN (second step)
    assert!(colors_equal(sequencer.current_color(), GREEN));

    // After 50ms, still in GREEN (second step)
    now += 50;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), GREEN));

    // At 100ms, loop wraps around - back to GREEN (RED is skipped)
    now += 50;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), GREEN));

    // At 200ms, sequence completes and shows BLUE (last step fallback)
    now += 100;
    sequencer.service(now).unwrap();
    assert!(colors_equal(sequencer.current_color(), BLUE));
}

#[test]
fn current_position_returns_none_when_not_running() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    // Idle state - no position
    assert_eq!(sequencer.current_position(now), None);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .build_const();

    // Loaded state - no position
    sequencer.load(&SEQUENCE);
    assert_eq!(sequencer.current_position(now), None);

    // Running state - should have position
    sequencer.start(now).unwrap();
    now += 500;
    let running_position = sequencer.current_position(now);
    assert!(running_position.is_some());

    // Paused state - should return frozen position
    sequencer.pause(now).unwrap();
    now += 1000;
    let paused_position = sequencer.current_position(now);
    assert!(paused_position.is_some());
    assert_eq!(paused_position, running_position);
}

#[test]
fn current_position_tracks_step_changes() {
    // BEHAVIOR: current_position() tracks step_index as sequence progresses
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    assert_eq!(sequencer.current_position(now).unwrap().step_index, 0);

    now += 100;
    sequencer.service(now).unwrap();
    assert_eq!(sequencer.current_position(now).unwrap().step_index, 1);

    now += 100;
    sequencer.service(now).unwrap();
    assert_eq!(sequencer.current_position(now), None); // Complete
}

#[test]
fn current_position_tracks_loop_changes() {
    // BEHAVIOR: current_position() tracks loop_index as sequence loops
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(3))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    assert_eq!(sequencer.current_position(now).unwrap().loop_index, 0);

    now += 200;
    sequencer.service(now).unwrap();
    assert_eq!(sequencer.current_position(now).unwrap().loop_index, 1);

    now += 200;
    sequencer.service(now).unwrap();
    assert_eq!(sequencer.current_position(now).unwrap().loop_index, 2);
}

#[test]
fn current_position_returns_frozen_position_when_paused() {
    // BEHAVIOR: current_position() returns frozen position during pause
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(2))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance to middle of second step
    now += 150;
    sequencer.service(now).unwrap();

    let position_before_pause = sequencer.current_position(now).unwrap();
    assert_eq!(position_before_pause.step_index, 1);
    assert_eq!(position_before_pause.loop_index, 0);

    // Pause and verify position is frozen
    sequencer.pause(now).unwrap();
    let position_while_paused = sequencer.current_position(now).unwrap();
    assert_eq!(position_while_paused, position_before_pause);

    // Advance time while paused - position should remain frozen
    now += 5000;
    let position_still_paused = sequencer.current_position(now).unwrap();
    assert_eq!(position_still_paused, position_before_pause);

    // Resume and verify we continue from the frozen position
    sequencer.resume(now).unwrap();
    sequencer.service(now).unwrap();
    let position_after_resume = sequencer.current_position(now).unwrap();
    assert_eq!(position_after_resume, position_before_pause);
}

#[test]
fn current_position_returns_none_for_function_based_sequences() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    fn color_fn(base: Rgb, _elapsed: u64) -> Rgb {
        base
    }

    fn timing_fn(_elapsed: u64) -> ServiceTiming {
        ServiceTiming::Continuous
    }

    static SEQUENCE: RgbSequenceBuf<0> = RgbSequenceBuf::from_function(RED, color_fn, timing_fn);

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Function-based sequences don't have step positions
    assert_eq!(sequencer.current_position(now), None);
}

#[test]
fn into_led_preserves_current_color() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // Verify color is RED before extraction
    assert!(colors_equal(sequencer.current_color(), RED));

    // Extract LED - it should have the color displayed
    let extracted_led = sequencer.into_led();
    assert!(colors_equal(extracted_led.get_last_color(), RED));
}

#[test]
fn into_parts_extracts_led_and_owned_sequence() {
    let led = MockLed::new();
    let mut sequencer = RgbSequencer::<MockLed, RgbSequenceBuf<8>>::with_storage(led);

    let sequence = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .build()
        .unwrap();

    sequencer.load_owned(sequence);

    // Extract both LED and sequence
    let (extracted_led, extracted_sequence) = sequencer.into_parts();

    // LED should be extractable
    let _ = extracted_led;

    // Sequence should be present
    assert!(extracted_sequence.is_some());
    let seq = extracted_sequence.unwrap();
    assert_eq!(seq.step_count(), 2);
}

#[test]
fn into_parts_returns_no_sequence_when_it_was_borrowed() {
    // BEHAVIOR: a borrowed sequence stays with whoever lent it
    static SEQUENCE: RgbSequenceBuf<1> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    let mut sequencer = RgbSequencer::<MockLed, RgbSequenceBuf<8>>::with_storage(MockLed::new());
    sequencer.load(&SEQUENCE);

    let (_led, sequence) = sequencer.into_parts();
    assert!(sequence.is_none());
}

#[test]
fn into_parts_returns_none_when_no_sequence_loaded() {
    let led = MockLed::new();
    let sequencer = RgbSequencer::new(led);

    // Extract without loading a sequence
    let (_led, sequence) = sequencer.into_parts();

    // Sequence should be None
    assert!(sequence.is_none());
}

#[test]
fn color_epsilon_is_configurable() {
    let led = MockLed::new();

    // Test default epsilon
    let sequencer = RgbSequencer::new(led);
    assert_eq!(sequencer.color_epsilon(), DEFAULT_COLOR_EPSILON);

    // Test with_epsilon constructor
    let led = MockLed::new();
    let custom_epsilon = 1; // Write on any single-LSB change
    let sequencer = RgbSequencer::with_epsilon(led, custom_epsilon);
    assert_eq!(sequencer.color_epsilon(), custom_epsilon);

    // Test set_color_epsilon
    let led = MockLed::new();
    let mut sequencer = RgbSequencer::new(led);
    let new_epsilon = 655; // ~1% of full scale
    sequencer.set_color_epsilon(new_epsilon);
    assert_eq!(sequencer.color_epsilon(), new_epsilon);
}

#[test]
fn brightness_defaults_to_full() {
    let led = MockLed::new();
    let sequencer = RgbSequencer::new(led);
    assert_eq!(sequencer.brightness(), bright(1.0));
}

#[test]
fn set_brightness_applies_to_led_output() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    // Set brightness to 50%
    sequencer.set_brightness(bright(0.5));
    assert_eq!(sequencer.brightness(), bright(0.5));

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // LED should be at 50% brightness (RED at 50%)
    let expected = rgb_f(0.5, 0.0, 0.0);
    assert!(colors_equal_epsilon(
        sequencer.current_color(),
        expected,
        BRIGHTNESS_EPSILON
    ));
}

#[test]
fn brightness_round_trips_across_its_whole_range() {
    // Brightness is a u16, so the type itself bounds the range - there is no
    // out-of-range value to clamp, unlike the f32 API this replaced.
    let led = MockLed::new();
    let mut sequencer = RgbSequencer::new(led);

    for value in [0u16, 1, 16384, 32768, 49151, 65534, 65535] {
        sequencer.set_brightness(value);
        assert_eq!(sequencer.brightness(), value);
    }
}

#[test]
fn set_brightness_action_reaches_the_sequencer() {
    // The command-routing path is how the embassy example sets brightness, and it is
    // otherwise untested - handle_action must land on the same state as the setter.
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    sequencer
        .handle_action(SequencerAction::SetBrightness(bright(0.25)), now)
        .unwrap();

    assert_eq!(sequencer.brightness(), bright(0.25));
}

#[test]
fn brightness_can_be_changed_during_playback() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // Initially at full brightness
    assert!(colors_equal(sequencer.current_color(), RED));

    // Change brightness to 25% during playback
    sequencer.set_brightness(bright(0.25));
    now += 100;
    sequencer.service(now).unwrap();

    // LED should now be at 25% brightness
    let expected = rgb_f(0.25, 0.0, 0.0);
    assert!(colors_equal_epsilon(
        sequencer.current_color(),
        expected,
        BRIGHTNESS_EPSILON
    ));
}

#[test]
fn zero_brightness_turns_led_off() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.set_brightness(bright(0.0));
    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // LED should be completely off (black)
    assert!(colors_equal(sequencer.current_color(), BLACK));
}

#[test]
fn brightness_applies_to_all_color_channels() {
    let led = MockLed::new();
    let now = 0;
    let mut sequencer = RgbSequencer::<MockLed, RgbSequenceBuf<1>>::with_storage(led);

    // White color, built at run time
    let white = rgb_f(1.0, 1.0, 1.0);

    let sequence = SequenceBuilder::new()
        .step(white, 1000, TransitionStyle::Step)
        .build()
        .unwrap();

    sequencer.set_brightness(bright(0.3));
    sequencer.load_owned(sequence);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // All channels should be at 30%
    let expected = rgb_f(0.3, 0.3, 0.3);
    assert!(colors_equal_epsilon(
        sequencer.current_color(),
        expected,
        BRIGHTNESS_EPSILON
    ));
}

#[test]
fn brightness_works_with_linear_transitions() {
    let led = MockLed::new();
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new(led);

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Linear)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.set_brightness(bright(0.5));
    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    sequencer.service(now).unwrap();

    // Start at RED at 50%
    assert!(colors_equal_epsilon(
        sequencer.current_color(),
        rgb_f(0.5, 0.0, 0.0),
        BRIGHTNESS_EPSILON
    ));

    // Advance into linear transition
    now += 600; // 500ms into linear transition
    sequencer.service(now).unwrap();

    // Should be half way transitioning from RED to GREEN, at 50% brightness
    let current = sequencer.current_color();
    assert!(colors_equal_epsilon(
        current,
        rgb_f(0.25, 0.25, 0.0),
        BRIGHTNESS_EPSILON
    ));
}

/// An endless fade whose color differs at every millisecond of its 3000 ms loop, so a
/// color pins down a position.
static ENDLESS_FADE: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(BLACK, 0, TransitionStyle::Step)
    .step(WHITE, 3000, TransitionStyle::Linear)
    .loop_count(LoopCount::Infinite)
    .build_const();

#[test]
fn sequencers_started_with_the_same_now_stay_in_sync() {
    // BEHAVIOR: two sequencers started at one clock reading show the same color at every later
    // reading, however differently often each is serviced
    let mut every_frame = RgbSequencer::with_epsilon(MockLed::new(), 0);
    let mut now_and_then = RgbSequencer::with_epsilon(MockLed::new(), 0);

    let mut now: u64 = (1 << 40) + 123;
    every_frame.load_and_start(&ENDLESS_FADE, now).unwrap();
    now_and_then.load_and_start(&ENDLESS_FADE, now).unwrap();

    for frame in 0..2000u64 {
        now += 7;
        every_frame.service(now).unwrap();
        if frame % 13 == 0 {
            now_and_then.service(now).unwrap();
            assert_eq!(
                now_and_then.current_color(),
                every_frame.current_color(),
                "frame {frame}"
            );
        }
    }
}

#[test]
fn pause_and_resume_keep_the_position_however_long_the_pause() {
    // BEHAVIOR: playback resumes exactly where it paused, for pauses from none at all to 2^63 ms,
    // including when the clock passes the end of u64 between start and pause

    for start in [1000, u64::MAX - 1000] {
        for pause in [0, 1, 1 << 32, 1 << 63] {
            let mut sequencer = RgbSequencer::with_epsilon(MockLed::new(), 0);
            let mut now = start;
            sequencer.load_and_start(&ENDLESS_FADE, now).unwrap();

            now = now.wrapping_add(1150);
            sequencer.service(now).unwrap();
            let color_before = sequencer.current_color();
            assert_eq!(color_before, ENDLESS_FADE.evaluate(1150).0);

            sequencer.pause(now).unwrap();
            now = now.wrapping_add(pause);
            sequencer.resume(now).unwrap();

            assert_eq!(
                sequencer.elapsed_ms(now),
                Some(1150),
                "start {start}, pause {pause}"
            );
            sequencer.service(now).unwrap();
            assert_eq!(
                sequencer.current_color(),
                color_before,
                "start {start}, pause {pause}"
            );

            now = now.wrapping_add(400);
            sequencer.service(now).unwrap();
            assert_eq!(
                sequencer.current_color(),
                ENDLESS_FADE.evaluate(1550).0,
                "start {start}, pause {pause}"
            );
        }
    }
}

#[test]
fn clock_wrapping_past_u64_max_keeps_elapsed_time() {
    // BEHAVIOR: elapsed time is the wrapping difference, so crossing the end of u64 changes nothing
    let mut sequencer = RgbSequencer::with_epsilon(MockLed::new(), 0);

    sequencer
        .load_and_start(&ENDLESS_FADE, u64::MAX - 500)
        .unwrap();

    let now = 499;
    assert_eq!(sequencer.elapsed_ms(now), Some(1000));
    sequencer.service(now).unwrap();
    assert_eq!(sequencer.current_color(), ENDLESS_FADE.evaluate(1000).0);
}

#[test]
fn clock_stepping_back_moves_the_animation_back() {
    // BEHAVIOR: a clock that steps back by b ms, staying ahead of the origin, moves the animation
    // back by b ms
    let mut sequencer = RgbSequencer::with_epsilon(MockLed::new(), 0);
    sequencer.load_and_start(&ENDLESS_FADE, 10_000).unwrap();

    sequencer.service(11_500).unwrap();
    assert_eq!(sequencer.current_color(), ENDLESS_FADE.evaluate(1500).0);

    sequencer.service(11_200).unwrap();
    assert_eq!(sequencer.current_color(), ENDLESS_FADE.evaluate(1200).0);
    assert_eq!(sequencer.state(), SequencerState::Running);
}

#[test]
fn clock_stepping_behind_the_origin_completes_a_finite_sequence() {
    // BEHAVIOR: behind the origin, elapsed time wraps to just under 2^64, past the end of any
    // finite sequence
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Linear)
        .landing_color(BLUE)
        .build_const();
    let mut sequencer = RgbSequencer::new(MockLed::new());
    sequencer.load_and_start(&SEQUENCE, 10_000).unwrap();
    let behind_origin = 9_000;

    // Until serviced the sequencer is still running, at the end of the last step.
    assert_eq!(
        sequencer.current_position(behind_origin),
        Some(Position {
            step_index: 1,
            loop_index: 0
        })
    );
    assert_eq!(
        sequencer.peek_next_timing(behind_origin),
        Ok(ServiceTiming::Complete)
    );

    assert_eq!(
        sequencer.service(behind_origin),
        Ok(ServiceTiming::Complete)
    );
    assert_eq!(sequencer.state(), SequencerState::Complete);
    assert_eq!(sequencer.current_color(), BLUE);
}

#[test]
fn clock_stepping_behind_the_origin_leaves_an_endless_sequence_running() {
    // BEHAVIOR: behind the origin, an endless sequence shows the point of its loop that the
    // wrapped elapsed time falls on
    let mut sequencer = RgbSequencer::with_epsilon(MockLed::new(), 0);
    sequencer.load_and_start(&ENDLESS_FADE, 10_000).unwrap();

    let behind_origin = 9_000u64;
    let wrapped = behind_origin.wrapping_sub(10_000);
    assert_eq!(sequencer.elapsed_ms(behind_origin), Some(wrapped));

    sequencer.service(behind_origin).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    assert_eq!(sequencer.current_color(), ENDLESS_FADE.evaluate(wrapped).0);
}

/// A 32-bit millisecond counter wraps after 2^32 ms.
const COUNTER_WRAP: u64 = 1 << 32;

#[test]
fn widened_32_bit_counter_finishes_a_finite_sequence_early_at_its_wrap() {
    // BEHAVIOR: a 32-bit counter cast to u64 steps back 2^32 ms at its wrap, which takes it behind
    // the origin
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 2000, TransitionStyle::Step)
        .landing_color(BLUE)
        .build_const();
    let start = COUNTER_WRAP - 1000;
    let mut sequencer = RgbSequencer::new(MockLed::new());
    sequencer.load_and_start(&SEQUENCE, start).unwrap();

    let counter = |elapsed: u64| (start + elapsed) % COUNTER_WRAP;

    assert_eq!(sequencer.service(counter(999)), Ok(delay(1001)));
    assert_eq!(sequencer.current_color(), RED);

    assert_eq!(
        sequencer.service(counter(1000)),
        Ok(ServiceTiming::Complete)
    );
    assert_eq!(sequencer.current_color(), BLUE);
}

#[test]
fn widened_32_bit_counter_jumps_an_endless_sequence_twice_per_wrap() {
    // BEHAVIOR: against a true 64-bit clock, a widened 32-bit counter jumps phase once at its wrap
    // and again when it passes the origin, holding each shift in between
    const LOOP: u64 = 3000;
    let start = COUNTER_WRAP - 1000;

    let mut true_clock = RgbSequencer::with_epsilon(MockLed::new(), 0);
    let mut widened = RgbSequencer::with_epsilon(MockLed::new(), 0);
    true_clock.load_and_start(&ENDLESS_FADE, start).unwrap();
    widened.load_and_start(&ENDLESS_FADE, start).unwrap();

    // How far ahead in the loop the widened counter is, `elapsed` ms after the start, having
    // checked that each LED shows its own loop position.
    let mut phase_shift = |elapsed: u64| {
        let now = start + elapsed;
        let counter = now % COUNTER_WRAP;

        true_clock.service(now).unwrap();
        widened.service(counter).unwrap();
        let true_position = true_clock.elapsed_ms(now).unwrap() % LOOP;
        let widened_position = widened.elapsed_ms(counter).unwrap() % LOOP;
        assert_eq!(
            true_clock.current_color(),
            ENDLESS_FADE.evaluate(true_position).0
        );
        assert_eq!(
            widened.current_color(),
            ENDLESS_FADE.evaluate(widened_position).0
        );

        (widened_position + LOOP - true_position) % LOOP
    };

    for elapsed in [0, 500, 999] {
        assert_eq!(phase_shift(elapsed), 0, "before the wrap, at {elapsed}");
    }

    let after_wrap = phase_shift(1000);
    assert_ne!(after_wrap, 0);
    for elapsed in [1001, 1 << 31, COUNTER_WRAP - 1] {
        assert_eq!(
            phase_shift(elapsed),
            after_wrap,
            "after the wrap, at {elapsed}"
        );
    }

    let past_origin = phase_shift(COUNTER_WRAP);
    assert_ne!(past_origin, after_wrap);
    assert_ne!(past_origin, 0);
    for elapsed in [COUNTER_WRAP + 1, COUNTER_WRAP + 999] {
        assert_eq!(
            phase_shift(elapsed),
            past_origin,
            "past the origin, at {elapsed}"
        );
    }
}

#[test]
fn elapsed_ms_follows_the_playback_state() {
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();
    let mut sequencer = RgbSequencer::new(MockLed::new());

    assert_eq!(sequencer.elapsed_ms(0), None);
    sequencer.load(&SEQUENCE);
    assert_eq!(sequencer.elapsed_ms(0), None);

    sequencer.start(1000).unwrap();
    assert_eq!(sequencer.elapsed_ms(1300), Some(300));

    sequencer.pause(1300).unwrap();
    assert_eq!(sequencer.elapsed_ms(1300), Some(300));
    assert_eq!(sequencer.elapsed_ms(9000), Some(300));

    sequencer.resume(9000).unwrap();
    assert_eq!(sequencer.elapsed_ms(9100), Some(400));

    sequencer.service(9700).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Complete);
    assert_eq!(sequencer.elapsed_ms(9700), None);
}

#[test]
fn handle_action_passes_now_to_time_dependent_actions() {
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .build_const();
    let mut sequencer = RgbSequencer::new(MockLed::new());

    sequencer
        .handle_action(SequencerAction::Load(&SEQUENCE), 0)
        .unwrap();
    sequencer
        .handle_action(SequencerAction::Start, 500)
        .unwrap();
    sequencer
        .handle_action(SequencerAction::Pause, 800)
        .unwrap();
    assert_eq!(sequencer.elapsed_ms(5000), Some(300));

    sequencer
        .handle_action(SequencerAction::Resume, 2000)
        .unwrap();
    assert_eq!(sequencer.elapsed_ms(2100), Some(400));

    sequencer
        .handle_action(SequencerAction::Restart, 3000)
        .unwrap();
    assert_eq!(sequencer.elapsed_ms(3250), Some(250));
}

// Borrowed and owned sequences.

static RED_THEN_GREEN: RgbSequenceBuf<2> = SequenceBuilder::new()
    .step(RED, 100, TransitionStyle::Step)
    .step(GREEN, 100, TransitionStyle::Step)
    .build_const();

/// The sequence `RED_THEN_GREEN` holds, built at run time.
fn red_then_green() -> RgbSequenceBuf<2> {
    SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .build()
        .unwrap()
}

/// An owning sequencer with room for `red_then_green()`.
fn owning_sequencer() -> RgbSequencer<MockLed, RgbSequenceBuf<2>> {
    RgbSequencer::with_storage(MockLed::new())
}

/// Drives a sequencer with `RED_THEN_GREEN` loaded, borrowed or owned, through every state.
fn assert_red_then_green_plays_through_every_state<S: AsRef<RgbSequence>>(
    mut sequencer: RgbSequencer<MockLed, S>,
) {
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert_eq!(sequencer.current_sequence().unwrap().step_count(), 2);

    sequencer.start(0).unwrap();
    assert_eq!(sequencer.service(0).unwrap(), delay(100));
    assert_eq!(sequencer.current_color(), RED);

    sequencer.pause(150).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Paused);
    sequencer.resume(1000).unwrap();
    assert_eq!(sequencer.service(1020).unwrap(), delay(30));
    assert_eq!(sequencer.current_color(), GREEN);
    assert_eq!(
        sequencer.current_position(1020),
        Some(Position {
            step_index: 1,
            loop_index: 0
        })
    );

    assert_eq!(sequencer.service(1050).unwrap(), ServiceTiming::Complete);
    assert_eq!(sequencer.state(), SequencerState::Complete);

    sequencer.restart(2000).unwrap();
    sequencer.service(2000).unwrap();
    assert_eq!(sequencer.current_color(), RED);

    sequencer.stop().unwrap();
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert_eq!(sequencer.current_color(), BLACK);

    sequencer.clear();
    assert_eq!(sequencer.state(), SequencerState::Idle);
    assert!(sequencer.current_sequence().is_none());
}

#[test]
fn borrowed_and_owned_sequences_play_through_every_state_alike() {
    let mut borrowing = RgbSequencer::new(MockLed::new());
    borrowing.load(&RED_THEN_GREEN);
    assert_red_then_green_plays_through_every_state(borrowing);

    let mut owning = owning_sequencer();
    owning.load_owned(red_then_green());
    assert_red_then_green_plays_through_every_state(owning);
}

#[test]
fn borrowed_sequence_is_not_copied() {
    // BEHAVIOR: the sequencer plays the static itself, so the sequence costs no RAM
    let mut sequencer = RgbSequencer::new(MockLed::new());
    sequencer.load(&RED_THEN_GREEN);

    assert!(core::ptr::eq(
        sequencer.current_sequence().unwrap(),
        RED_THEN_GREEN.as_ref()
    ));
}

#[test]
fn borrowed_and_owned_loads_replace_each_other() {
    static BLUE_HOLD: RgbSequenceBuf<1> = SequenceBuilder::new()
        .step(BLUE, 100, TransitionStyle::Step)
        .build_const();
    let mut sequencer = owning_sequencer();

    sequencer.load_and_start(&BLUE_HOLD, 0).unwrap();
    sequencer.service(0).unwrap();
    assert_eq!(sequencer.current_color(), BLUE);

    // An owned sequence replaces the borrowed one, and loading returns to Loaded
    sequencer.load_owned(red_then_green());
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    sequencer.start(10).unwrap();
    sequencer.service(10).unwrap();
    assert_eq!(sequencer.current_color(), RED);

    // A borrowed sequence replaces the owned one, which is dropped
    sequencer.load_and_start(&BLUE_HOLD, 20).unwrap();
    sequencer.service(20).unwrap();
    assert_eq!(sequencer.current_color(), BLUE);

    let (_led, owned) = sequencer.into_parts();
    assert!(owned.is_none());
}

#[test]
fn load_owned_and_start_runs_at_once() {
    let mut sequencer = owning_sequencer();

    sequencer
        .load_owned_and_start(red_then_green(), 500)
        .unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);

    sequencer.service(650).unwrap();
    assert_eq!(sequencer.current_color(), GREEN);
}

#[test]
fn load_actions_borrow_or_hand_over_the_sequence() {
    let mut sequencer = owning_sequencer();

    sequencer
        .handle_action(SequencerAction::Load(&RED_THEN_GREEN), 0)
        .unwrap();
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert!(core::ptr::eq(
        sequencer.current_sequence().unwrap(),
        RED_THEN_GREEN.as_ref()
    ));

    sequencer
        .handle_action(SequencerAction::LoadOwned(red_then_green()), 0)
        .unwrap();
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert!(!core::ptr::eq(
        sequencer.current_sequence().unwrap(),
        RED_THEN_GREEN.as_ref()
    ));

    sequencer
        .handle_action(SequencerAction::Start, 100)
        .unwrap();
    sequencer.service(150).unwrap();
    assert_eq!(sequencer.current_color(), RED);

    let (_led, owned) = sequencer.into_parts();
    assert_eq!(owned.unwrap().step_count(), 2);
}
