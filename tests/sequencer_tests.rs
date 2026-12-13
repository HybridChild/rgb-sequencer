//! Integration tests for RgbSequencer

mod common;
use common::*;

use rgb_sequencer::sequence::{RgbSequence, RgbSequenceBuf, SequenceBuilder};
use rgb_sequencer::types::{LoopCount, TransitionStyle};
use rgb_sequencer::{
    Position, Rgb, RgbSequencer, SequencerAction, SequencerError, SequencerState, ServiceTiming,
    WHITE,
};

#[test]
fn start_requires_loaded_state() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    // Try to start from Idle state (no sequence loaded)
    let result = sequencer.start(now);
    assert!(matches!(result, Err(SequencerError::InvalidState { .. })));
}

#[test]
fn pause_requires_running_state() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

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
    let now = 0;
    let mut sequencer = RgbSequencer::new();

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
fn service_returns_black_and_forever_when_idle_or_loaded() {
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();
    let mut sequencer = RgbSequencer::new();

    assert_eq!(sequencer.state(), SequencerState::Idle);
    assert_eq!(sequencer.service(0), (BLACK, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Idle);

    sequencer.load(&SEQUENCE);
    assert_eq!(sequencer.service(500), (BLACK, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Loaded);
}

#[test]
fn loading_and_starting_sequence_shows_its_color() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    assert_eq!(sequencer.state(), SequencerState::Loaded);

    sequencer.start(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);

    assert_eq!(sequencer.service(now), (RED, delay(1000)));
}

#[test]
fn service_correctly_progresses_through_multiple_steps() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // At start - RED
    assert_eq!(sequencer.service(now).0, RED);

    // Advance to middle of first step
    now += 50;
    assert_eq!(sequencer.service(now).0, RED);

    // Advance to second step
    now += 60;
    assert_eq!(sequencer.service(now).0, GREEN);

    // Advance to third step
    now += 100;
    assert_eq!(sequencer.service(now).0, BLUE);
}

#[test]
fn function_based_sequence_computes_colors_correctly() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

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

    // At start - 50% brightness
    assert!(colors_equal(sequencer.service(now).0, rgb_f(0.5, 0.0, 0.0)));

    // After 500ms - full brightness
    now += 500;
    assert!(colors_equal(sequencer.service(now).0, RED));
}

#[test]
fn pause_resume_maintains_position() {
    // BEHAVIOR: Resume continues from the paused position, however long the pause lasted
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance 500ms into first step
    now += 500;
    assert_eq!(sequencer.service(now).0, RED);

    // Pause
    sequencer.pause(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Paused);

    // Advance time while paused (simulating delay)
    now += 3000;

    // Resume - should still be in RED step
    sequencer.resume(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    assert_eq!(sequencer.service(now).0, RED);

    // Advance 500ms more - should transition to GREEN (total 1000ms in RED)
    now += 500;
    assert_eq!(sequencer.service(now).0, GREEN);
}

#[test]
fn paused_service_returns_the_frozen_color_and_forever_whatever_now_is() {
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&ENDLESS_FADE, 10_000).unwrap();
    sequencer.pause(11_150).unwrap();
    let frozen = ENDLESS_FADE.evaluate(1150).0;

    for now in [11_150, 11_151, 50_000, 0, u64::MAX] {
        assert_eq!(
            sequencer.service(now),
            (frozen, ServiceTiming::Forever),
            "at {now}"
        );
        assert_eq!(sequencer.state(), SequencerState::Paused);
    }
}

#[test]
fn stop_returns_to_loaded_and_service_returns_black() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    assert_eq!(sequencer.service(now).0, RED);

    sequencer.stop().unwrap();
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert_eq!(sequencer.service(now), (BLACK, ServiceTiming::Forever));
}

#[test]
fn clear_returns_to_idle_and_service_returns_black() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    assert_eq!(sequencer.service(now).0, RED);

    sequencer.clear();
    assert_eq!(sequencer.state(), SequencerState::Idle);
    assert_eq!(sequencer.service(now), (BLACK, ServiceTiming::Forever));
}

#[test]
fn service_returns_continuous_timing_for_linear_transition() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Linear)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance into the linear transition step
    now += 150;
    let (_, timing) = sequencer.service(now);

    // Should return Continuous for linear transitions
    assert_eq!(timing, ServiceTiming::Continuous);
}

#[test]
fn finite_sequence_completes_and_transitions_to_complete_state() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .landing_color(BLUE)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance past the sequence duration
    now += 200;
    assert_eq!(sequencer.service(now), (BLUE, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);
}

#[test]
fn complete_service_returns_the_landing_color_and_forever_on_every_later_call() {
    static SEQUENCE: RgbSequenceBuf<2> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Linear)
        .landing_color(BLUE)
        .build_const();
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&SEQUENCE, 0).unwrap();

    assert_eq!(sequencer.service(2500), (BLUE, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);

    // A finished sequence no longer plays, so an earlier `now` shows the landing color too.
    for now in [2500, 2501, 100_000, 500, 0, u64::MAX] {
        assert_eq!(
            sequencer.service(now),
            (BLUE, ServiceTiming::Forever),
            "at {now}"
        );
        assert_eq!(sequencer.state(), SequencerState::Complete);
    }
}

#[test]
fn complete_function_based_sequence_holds_the_color_it_finished_on() {
    // A ramp whose color differs at every millisecond, so a color pins down a time.
    fn ramp(_base: Rgb, elapsed: u64) -> Rgb {
        let level = elapsed.min(u16::MAX as u64) as u16;
        Rgb::new(level, level, level)
    }

    fn done_after_one_second(elapsed: u64) -> ServiceTiming {
        if elapsed < 1000 {
            ServiceTiming::Continuous
        } else {
            ServiceTiming::Forever
        }
    }

    static SEQUENCE: RgbSequenceBuf<0> =
        RgbSequenceBuf::from_function(BLACK, ramp, done_after_one_second);
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&SEQUENCE, 0).unwrap();

    assert_eq!(
        sequencer.service(500),
        (ramp(BLACK, 500), ServiceTiming::Continuous)
    );

    // First serviced past its end at 1234 ms, so it holds the color at 1234 ms.
    let finished = ramp(BLACK, 1234);
    assert_eq!(sequencer.service(1234), (finished, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);

    for now in [1234, 1235, 5000, 0, u64::MAX] {
        assert_eq!(
            sequencer.service(now),
            (finished, ServiceTiming::Forever),
            "at {now}"
        );
    }
}

#[test]
fn peek_returns_what_service_would_in_every_state_and_changes_nothing() {
    static SEQUENCE: RgbSequenceBuf<2> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Linear)
        .landing_color(BLUE)
        .build_const();

    /// Peeks at `now`, checks that the state is unchanged, and checks that `service(now)`
    /// returns the same.
    fn peek_then_service(sequencer: &mut RgbSequencer, now: u64) -> (Rgb, ServiceTiming) {
        let state = sequencer.state();
        let peeked = sequencer.peek(now);
        assert_eq!(sequencer.state(), state, "peek at {now} changed the state");
        assert_eq!(sequencer.service(now), peeked, "at {now}");
        peeked
    }

    let mut sequencer = RgbSequencer::new();
    let half = bright(0.5);
    sequencer.set_brightness(half);

    assert_eq!(
        peek_then_service(&mut sequencer, 0),
        (BLACK, ServiceTiming::Forever)
    );

    sequencer.load(&SEQUENCE);
    assert_eq!(
        peek_then_service(&mut sequencer, 0),
        (BLACK, ServiceTiming::Forever)
    );

    sequencer.start(1000).unwrap();
    assert_eq!(
        peek_then_service(&mut sequencer, 1200),
        (RED.scale(half), delay(800))
    );
    let fading = peek_then_service(&mut sequencer, 2500);
    assert_eq!(
        fading,
        (
            SEQUENCE.evaluate(1500).0.scale(half),
            ServiceTiming::Continuous
        )
    );

    sequencer.pause(2500).unwrap();
    assert_eq!(
        peek_then_service(&mut sequencer, 9000),
        (fading.0, ServiceTiming::Forever)
    );

    sequencer.resume(9000).unwrap();
    assert_eq!(
        peek_then_service(&mut sequencer, 20_000),
        (BLUE.scale(half), ServiceTiming::Forever)
    );
    assert_eq!(sequencer.state(), SequencerState::Complete);
    assert_eq!(
        peek_then_service(&mut sequencer, 30_000),
        (BLUE.scale(half), ServiceTiming::Forever)
    );
}

#[test]
fn peek_past_the_end_leaves_a_running_sequence_running() {
    static SEQUENCE: RgbSequenceBuf<1> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .landing_color(BLUE)
        .build_const();
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&SEQUENCE, 0).unwrap();

    assert_eq!(sequencer.peek(1100), (BLUE, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Running);

    // Still running, so an earlier `now` still plays the sequence.
    assert_eq!(sequencer.peek(500), (RED, delay(500)));

    assert_eq!(sequencer.service(1100), (BLUE, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);
}

#[test]
fn restart_from_running_state() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Advance into the sequence
    now += 1500;
    assert_eq!(sequencer.service(now).0, GREEN);

    // Restart should reset to beginning
    let restart_result = sequencer.restart(now);
    assert!(restart_result.is_ok());
    assert_eq!(sequencer.state(), SequencerState::Running);
    assert_eq!(sequencer.service(now).0, RED);
}

#[test]
fn restart_from_paused_state() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    now += 1500;
    sequencer.pause(now).unwrap();

    // Restart from paused should reset and run
    sequencer.restart(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    assert_eq!(sequencer.service(now).0, RED);
}

#[test]
fn restart_from_complete_state() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .landing_color(BLUE)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    now += 200;
    assert_eq!(sequencer.service(now), (BLUE, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);

    // Restart should reset and run from beginning
    sequencer.restart(now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    assert_eq!(sequencer.service(now).0, RED);
}

#[test]
fn restart_from_invalid_state_fails() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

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
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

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
    assert_eq!(sequencer.service(now), (RED, delay(50)));
    assert_eq!(sequencer.elapsed_ms(now), Some(50));
}

#[test]
fn stop_from_paused_state() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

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
    assert_eq!(sequencer.service(now), (BLACK, ServiceTiming::Forever));
}

#[test]
fn stop_from_complete_state() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();
    now += 200;
    assert_eq!(sequencer.service(now), (RED, ServiceTiming::Forever));

    assert_eq!(sequencer.state(), SequencerState::Complete);

    let result = sequencer.stop();
    assert!(result.is_ok());
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert_eq!(sequencer.service(now), (BLACK, ServiceTiming::Forever));
}

#[test]
fn multiple_service_calls_without_time_advancement_are_safe() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Multiple service calls without time advancement should be safe
    for _ in 0..10 {
        assert_eq!(sequencer.service(now), (RED, delay(1000)));
    }
}

#[test]
fn loading_new_sequence_replaces_existing_and_resets_state() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE1: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .build_const();

    static SEQUENCE2: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(GREEN, 200, TransitionStyle::Step)
        .build_const();

    // Load first sequence and start
    sequencer.load(&SEQUENCE1);
    sequencer.start(now).unwrap();
    assert_eq!(sequencer.service(now).0, RED);

    // Load second sequence should stop the first and transition to Loaded
    sequencer.load(&SEQUENCE2);
    assert_eq!(sequencer.state(), SequencerState::Loaded);

    // Start second sequence
    sequencer.start(now).unwrap();
    assert_eq!(sequencer.service(now).0, GREEN);
}

#[test]
fn load_and_start_convenience_method_works() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Step)
        .build_const();

    // Should go from Idle -> Loaded -> Running in one call
    sequencer.load_and_start(&SEQUENCE, now).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);
    assert_eq!(sequencer.service(now).0, RED);

    // Advance and verify it progresses through sequence
    now += 1100;
    assert_eq!(sequencer.service(now).0, GREEN);
}

#[test]
fn sequence_with_mixed_zero_and_nonzero_durations_works_correctly() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 0, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 0, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(2))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // At time 0, zero-duration steps are skipped, so we're at GREEN (second step)
    assert_eq!(sequencer.service(now).0, GREEN);

    // After 50ms, still in GREEN (second step)
    now += 50;
    assert_eq!(sequencer.service(now).0, GREEN);

    // At 100ms, loop wraps around - back to GREEN (RED is skipped)
    now += 50;
    assert_eq!(sequencer.service(now).0, GREEN);

    // At 200ms, sequence completes and shows BLUE (last step fallback)
    now += 100;
    assert_eq!(sequencer.service(now), (BLUE, ServiceTiming::Forever));
}

#[test]
fn current_position_returns_none_when_not_running() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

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
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    assert_eq!(sequencer.current_position(now).unwrap().step_index, 0);

    now += 100;
    assert_eq!(sequencer.service(now), (GREEN, delay(100)));
    assert_eq!(sequencer.current_position(now).unwrap().step_index, 1);

    now += 100;
    assert_eq!(sequencer.service(now), (GREEN, ServiceTiming::Forever));
    assert_eq!(sequencer.current_position(now), None); // Complete
}

#[test]
fn current_position_tracks_loop_changes() {
    // BEHAVIOR: current_position() tracks loop_index as sequence loops
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(3))
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    assert_eq!(sequencer.current_position(now).unwrap().loop_index, 0);

    now += 200;
    assert_eq!(sequencer.service(now), (RED, delay(100)));
    assert_eq!(sequencer.current_position(now).unwrap().loop_index, 1);

    now += 200;
    assert_eq!(sequencer.service(now), (RED, delay(100)));
    assert_eq!(sequencer.current_position(now).unwrap().loop_index, 2);
}

#[test]
fn current_position_returns_frozen_position_when_paused() {
    // BEHAVIOR: current_position() returns frozen position during pause
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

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
    assert_eq!(sequencer.service(now), (GREEN, delay(50)));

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
    assert_eq!(sequencer.service(now), (GREEN, delay(50)));
    let position_after_resume = sequencer.current_position(now).unwrap();
    assert_eq!(position_after_resume, position_before_pause);
}

#[test]
fn current_position_returns_none_for_function_based_sequences() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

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
fn brightness_defaults_to_full() {
    let sequencer = RgbSequencer::new();
    assert_eq!(sequencer.brightness(), bright(1.0));
}

#[test]
fn set_brightness_scales_the_returned_color() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    // Set brightness to 50%
    sequencer.set_brightness(bright(0.5));
    assert_eq!(sequencer.brightness(), bright(0.5));

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // RED at 50% brightness
    let expected = rgb_f(0.5, 0.0, 0.0);
    assert!(colors_equal_epsilon(
        sequencer.service(now).0,
        expected,
        BRIGHTNESS_EPSILON
    ));
}

#[test]
fn brightness_round_trips_across_its_whole_range() {
    // Brightness is a u16, so the type itself bounds the range - there is no
    // out-of-range value to clamp.
    let mut sequencer = RgbSequencer::new();

    for value in [0u16, 1, 16384, 32768, 49151, 65534, 65535] {
        sequencer.set_brightness(value);
        assert_eq!(sequencer.brightness(), value);
    }
}

#[test]
fn set_brightness_action_reaches_the_sequencer() {
    // The command-routing path is how the embassy example sets brightness, and it is
    // otherwise untested - handle_action must land on the same state as the setter.
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    sequencer
        .handle_action(SequencerAction::SetBrightness(bright(0.25)), now)
        .unwrap();

    assert_eq!(sequencer.brightness(), bright(0.25));
}

#[test]
fn brightness_can_be_changed_during_playback() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Initially at full brightness
    assert_eq!(sequencer.service(now).0, RED);

    // Change brightness to 25% during playback
    sequencer.set_brightness(bright(0.25));
    now += 100;

    // The color is now at 25% brightness
    let expected = rgb_f(0.25, 0.0, 0.0);
    assert!(colors_equal_epsilon(
        sequencer.service(now).0,
        expected,
        BRIGHTNESS_EPSILON
    ));
}

#[test]
fn brightness_set_while_paused_or_complete_shows_at_the_next_service() {
    static SEQUENCE: RgbSequenceBuf<1> = SequenceBuilder::new()
        .step(WHITE, 1000, TransitionStyle::Step)
        .landing_color(RED)
        .build_const();
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&SEQUENCE, 0).unwrap();

    sequencer.pause(500).unwrap();
    sequencer.set_brightness(bright(0.5));
    assert_eq!(
        sequencer.service(600),
        (WHITE.scale(bright(0.5)), ServiceTiming::Forever)
    );

    sequencer.resume(600).unwrap();
    assert_eq!(
        sequencer.service(2000),
        (RED.scale(bright(0.5)), ServiceTiming::Forever)
    );
    assert_eq!(sequencer.state(), SequencerState::Complete);
    sequencer.set_brightness(bright(0.25));
    assert_eq!(
        sequencer.service(3000),
        (RED.scale(bright(0.25)), ServiceTiming::Forever)
    );
}

#[test]
fn zero_brightness_returns_black() {
    let now = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build_const();

    sequencer.set_brightness(bright(0.0));
    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Completely off, while the sequence plays on
    assert_eq!(sequencer.service(now), (BLACK, delay(1000)));
}

#[test]
fn brightness_applies_to_all_color_channels() {
    let now = 0;
    let mut sequencer = RgbSequencer::<RgbSequenceBuf<1>>::with_storage();

    // White color, built at run time
    let white = rgb_f(1.0, 1.0, 1.0);

    let sequence = SequenceBuilder::new()
        .step(white, 1000, TransitionStyle::Step)
        .build()
        .unwrap();

    sequencer.set_brightness(bright(0.3));
    sequencer.load_owned(sequence);
    sequencer.start(now).unwrap();

    // All channels should be at 30%
    let expected = rgb_f(0.3, 0.3, 0.3);
    assert!(colors_equal_epsilon(
        sequencer.service(now).0,
        expected,
        BRIGHTNESS_EPSILON
    ));
}

#[test]
fn brightness_works_with_linear_transitions() {
    let mut now: u64 = 0;
    let mut sequencer = RgbSequencer::new();

    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::Linear)
        .loop_count(LoopCount::Finite(1))
        .build_const();

    sequencer.set_brightness(bright(0.5));
    sequencer.load(&SEQUENCE);
    sequencer.start(now).unwrap();

    // Start at RED at 50%
    assert!(colors_equal_epsilon(
        sequencer.service(now).0,
        rgb_f(0.5, 0.0, 0.0),
        BRIGHTNESS_EPSILON
    ));

    // Advance into linear transition
    now += 600; // 500ms into linear transition

    // Should be half way transitioning from RED to GREEN, at 50% brightness
    assert!(colors_equal_epsilon(
        sequencer.service(now).0,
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
    let mut every_frame = RgbSequencer::new();
    let mut now_and_then = RgbSequencer::new();

    let mut now: u64 = (1 << 40) + 123;
    every_frame.load_and_start(&ENDLESS_FADE, now).unwrap();
    now_and_then.load_and_start(&ENDLESS_FADE, now).unwrap();

    for frame in 0..2000u64 {
        now += 7;
        let shown = every_frame.service(now);
        if frame % 13 == 0 {
            assert_eq!(now_and_then.service(now), shown, "frame {frame}");
        }
    }
}

#[test]
fn pause_and_resume_keep_the_position_however_long_the_pause() {
    // BEHAVIOR: playback resumes exactly where it paused, for pauses from none at all to 2^63 ms,
    // including when the clock passes the end of u64 between start and pause

    for start in [1000, u64::MAX - 1000] {
        for pause in [0, 1, 1 << 32, 1 << 63] {
            let mut sequencer = RgbSequencer::new();
            let mut now = start;
            sequencer.load_and_start(&ENDLESS_FADE, now).unwrap();

            now = now.wrapping_add(1150);
            let color_before = sequencer.service(now).0;
            assert_eq!(color_before, ENDLESS_FADE.evaluate(1150).0);

            sequencer.pause(now).unwrap();
            now = now.wrapping_add(pause);
            sequencer.resume(now).unwrap();

            assert_eq!(
                sequencer.elapsed_ms(now),
                Some(1150),
                "start {start}, pause {pause}"
            );
            assert_eq!(
                sequencer.service(now).0,
                color_before,
                "start {start}, pause {pause}"
            );

            now = now.wrapping_add(400);
            assert_eq!(
                sequencer.service(now).0,
                ENDLESS_FADE.evaluate(1550).0,
                "start {start}, pause {pause}"
            );
        }
    }
}

#[test]
fn clock_wrapping_past_u64_max_keeps_elapsed_time() {
    // BEHAVIOR: elapsed time is the wrapping difference, so crossing the end of u64 changes nothing
    let mut sequencer = RgbSequencer::new();

    sequencer
        .load_and_start(&ENDLESS_FADE, u64::MAX - 500)
        .unwrap();

    let now = 499;
    assert_eq!(sequencer.elapsed_ms(now), Some(1000));
    assert_eq!(sequencer.service(now), ENDLESS_FADE.evaluate(1000));
}

#[test]
fn clock_stepping_back_moves_the_animation_back() {
    // BEHAVIOR: a clock that steps back by b ms, staying ahead of the origin, moves the animation
    // back by b ms
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&ENDLESS_FADE, 10_000).unwrap();

    assert_eq!(sequencer.service(11_500), ENDLESS_FADE.evaluate(1500));

    assert_eq!(sequencer.service(11_200), ENDLESS_FADE.evaluate(1200));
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
    let mut sequencer = RgbSequencer::new();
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
        sequencer.peek(behind_origin),
        (BLUE, ServiceTiming::Forever)
    );

    assert_eq!(
        sequencer.service(behind_origin),
        (BLUE, ServiceTiming::Forever)
    );
    assert_eq!(sequencer.state(), SequencerState::Complete);
}

#[test]
fn clock_stepping_behind_the_origin_leaves_an_endless_sequence_running() {
    // BEHAVIOR: behind the origin, an endless sequence shows the point of its loop that the
    // wrapped elapsed time falls on
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&ENDLESS_FADE, 10_000).unwrap();

    let behind_origin = 9_000u64;
    let wrapped = behind_origin.wrapping_sub(10_000);
    assert_eq!(sequencer.elapsed_ms(behind_origin), Some(wrapped));

    assert_eq!(
        sequencer.service(behind_origin),
        ENDLESS_FADE.evaluate(wrapped)
    );
    assert_eq!(sequencer.state(), SequencerState::Running);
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
    let mut sequencer = RgbSequencer::new();
    sequencer.load_and_start(&SEQUENCE, start).unwrap();

    let counter = |elapsed: u64| (start + elapsed) % COUNTER_WRAP;

    assert_eq!(sequencer.service(counter(999)), (RED, delay(1001)));
    assert_eq!(
        sequencer.service(counter(1000)),
        (BLUE, ServiceTiming::Forever)
    );
}

#[test]
fn widened_32_bit_counter_jumps_an_endless_sequence_twice_per_wrap() {
    // BEHAVIOR: against a true 64-bit clock, a widened 32-bit counter jumps phase once at its wrap
    // and again when it passes the origin, holding each shift in between
    const LOOP: u64 = 3000;
    let start = COUNTER_WRAP - 1000;

    let mut true_clock = RgbSequencer::new();
    let mut widened = RgbSequencer::new();
    true_clock.load_and_start(&ENDLESS_FADE, start).unwrap();
    widened.load_and_start(&ENDLESS_FADE, start).unwrap();

    // How far ahead in the loop the widened counter is, `elapsed` ms after the start, having
    // checked that each LED shows its own loop position.
    let mut phase_shift = |elapsed: u64| {
        let now = start + elapsed;
        let counter = now % COUNTER_WRAP;

        let true_color = true_clock.service(now).0;
        let widened_color = widened.service(counter).0;
        let true_position = true_clock.elapsed_ms(now).unwrap() % LOOP;
        let widened_position = widened.elapsed_ms(counter).unwrap() % LOOP;
        assert_eq!(true_color, ENDLESS_FADE.evaluate(true_position).0);
        assert_eq!(widened_color, ENDLESS_FADE.evaluate(widened_position).0);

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
    let mut sequencer = RgbSequencer::new();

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

    assert_eq!(sequencer.service(9700), (RED, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);
    assert_eq!(sequencer.elapsed_ms(9700), None);
}

#[test]
fn remaining_ms_follows_the_playback_state() {
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 400, TransitionStyle::Step)
        .step(GREEN, 600, TransitionStyle::Step)
        .build_const();
    let mut sequencer = RgbSequencer::new();

    assert_eq!(sequencer.remaining_ms(0), None);
    sequencer.load(&SEQUENCE);
    assert_eq!(sequencer.remaining_ms(0), None);

    sequencer.start(1000).unwrap();
    assert_eq!(sequencer.remaining_ms(1000), Some(1000));
    assert_eq!(sequencer.remaining_ms(1300), Some(700));

    sequencer.pause(1300).unwrap();
    assert_eq!(sequencer.remaining_ms(1300), Some(700));
    assert_eq!(sequencer.remaining_ms(9000), Some(700));

    sequencer.resume(9000).unwrap();
    assert_eq!(sequencer.remaining_ms(9100), Some(600));

    // Past the end but not yet serviced
    assert_eq!(sequencer.remaining_ms(9800), Some(0));
    assert_eq!(sequencer.state(), SequencerState::Running);

    assert_eq!(sequencer.service(9800), (GREEN, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);
    assert_eq!(sequencer.remaining_ms(9800), Some(0));
    assert_eq!(sequencer.remaining_ms(0), Some(0));

    sequencer.stop().unwrap();
    assert_eq!(sequencer.remaining_ms(9800), None);
}

#[test]
fn remaining_ms_is_none_while_playing_an_infinite_sequence() {
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .build_const();
    let mut sequencer = RgbSequencer::new();

    sequencer.load_and_start(&SEQUENCE, 0).unwrap();
    assert_eq!(sequencer.remaining_ms(500), None);
}

#[test]
fn handle_action_passes_now_to_time_dependent_actions() {
    static SEQUENCE: RgbSequenceBuf<8> = SequenceBuilder::new()
        .step(RED, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .build_const();
    let mut sequencer = RgbSequencer::new();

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
fn owning_sequencer() -> RgbSequencer<RgbSequenceBuf<2>> {
    RgbSequencer::with_storage()
}

/// Drives a sequencer with `RED_THEN_GREEN` loaded, borrowed or owned, through every state.
fn assert_red_then_green_plays_through_every_state<S: AsRef<RgbSequence>>(
    mut sequencer: RgbSequencer<S>,
) {
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert_eq!(sequencer.current_sequence().unwrap().step_count(), 2);

    sequencer.start(0).unwrap();
    assert_eq!(sequencer.service(0), (RED, delay(100)));

    sequencer.pause(150).unwrap();
    assert_eq!(sequencer.state(), SequencerState::Paused);
    assert_eq!(sequencer.service(500), (GREEN, ServiceTiming::Forever));
    sequencer.resume(1000).unwrap();
    assert_eq!(sequencer.service(1020), (GREEN, delay(30)));
    assert_eq!(
        sequencer.current_position(1020),
        Some(Position {
            step_index: 1,
            loop_index: 0
        })
    );

    assert_eq!(sequencer.service(1050), (GREEN, ServiceTiming::Forever));
    assert_eq!(sequencer.state(), SequencerState::Complete);

    sequencer.restart(2000).unwrap();
    assert_eq!(sequencer.service(2000), (RED, delay(100)));

    sequencer.stop().unwrap();
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    assert_eq!(sequencer.service(2050), (BLACK, ServiceTiming::Forever));

    sequencer.clear();
    assert_eq!(sequencer.state(), SequencerState::Idle);
    assert!(sequencer.current_sequence().is_none());
    assert_eq!(sequencer.service(2100), (BLACK, ServiceTiming::Forever));
}

#[test]
fn borrowed_and_owned_sequences_play_through_every_state_alike() {
    let mut borrowing = RgbSequencer::new();
    borrowing.load(&RED_THEN_GREEN);
    assert_red_then_green_plays_through_every_state(borrowing);

    let mut owning = owning_sequencer();
    owning.load_owned(red_then_green());
    assert_red_then_green_plays_through_every_state(owning);
}

#[test]
fn borrowed_sequence_is_not_copied() {
    // BEHAVIOR: the sequencer plays the static itself, so the sequence costs no RAM
    let mut sequencer = RgbSequencer::new();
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
    assert_eq!(sequencer.service(0).0, BLUE);

    // An owned sequence replaces the borrowed one, and loading returns to Loaded
    sequencer.load_owned(red_then_green());
    assert_eq!(sequencer.state(), SequencerState::Loaded);
    sequencer.start(10).unwrap();
    assert_eq!(sequencer.service(10).0, RED);

    // A borrowed sequence replaces the owned one
    sequencer.load_and_start(&BLUE_HOLD, 20).unwrap();
    assert_eq!(sequencer.service(20).0, BLUE);
    assert!(core::ptr::eq(
        sequencer.current_sequence().unwrap(),
        BLUE_HOLD.as_ref()
    ));
}

#[test]
fn load_owned_and_start_runs_at_once() {
    let mut sequencer = owning_sequencer();

    sequencer
        .load_owned_and_start(red_then_green(), 500)
        .unwrap();
    assert_eq!(sequencer.state(), SequencerState::Running);

    assert_eq!(sequencer.service(650).0, GREEN);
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
    assert_eq!(sequencer.current_sequence().unwrap().step_count(), 2);

    sequencer
        .handle_action(SequencerAction::Start, 100)
        .unwrap();
    assert_eq!(sequencer.service(150).0, RED);
}

// The sequencer as plain data.

#[test]
fn constructors_initialise_a_const() {
    const BORROWING: RgbSequencer = RgbSequencer::new();
    const OWNING: RgbSequencer<RgbSequenceBuf<2>> = RgbSequencer::with_storage();
    static IN_A_STATIC: RgbSequencer = RgbSequencer::new();

    for sequencer in [BORROWING, IN_A_STATIC] {
        assert_eq!(sequencer.state(), SequencerState::Idle);
        assert_eq!(sequencer.brightness(), bright(1.0));
        assert_eq!(sequencer.peek(0), (BLACK, ServiceTiming::Forever));
    }

    let mut owning = OWNING;
    assert_eq!(owning.state(), SequencerState::Idle);
    owning.load_owned_and_start(red_then_green(), 0).unwrap();
    assert_eq!(owning.service(0), (RED, delay(100)));
}

#[test]
fn default_matches_the_constructors() {
    let borrowing: RgbSequencer = Default::default();
    let mut owning: RgbSequencer<RgbSequenceBuf<2>> = Default::default();

    assert_eq!(borrowing.state(), SequencerState::Idle);
    assert_eq!(borrowing.brightness(), bright(1.0));
    assert_eq!(borrowing.peek(0), (BLACK, ServiceTiming::Forever));

    assert_eq!(owning.state(), SequencerState::Idle);
    owning.load_owned_and_start(red_then_green(), 0).unwrap();
    assert_eq!(owning.service(0), (RED, delay(100)));
}

#[test]
fn borrowing_sequencer_is_copy() {
    // Repeating a value in an array needs `Copy`.
    let mut sequencers = [RgbSequencer::new(); 3];
    sequencers[0].load_and_start(&RED_THEN_GREEN, 0).unwrap();

    // A copy plays on independently of the sequencer it was copied from.
    let mut copy = sequencers[0];
    copy.pause(50).unwrap();
    assert_eq!(sequencers[0].service(150), (GREEN, delay(50)));
    assert_eq!(copy.service(150), (RED, ServiceTiming::Forever));
    assert_eq!(sequencers[1].state(), SequencerState::Idle);
}

#[test]
fn owning_sequencer_clones_with_its_sequence() {
    let mut original = owning_sequencer();
    original.load_owned_and_start(red_then_green(), 0).unwrap();

    let mut clone = original.clone();
    original.clear();

    assert_eq!(clone.service(150), (GREEN, delay(50)));
    assert_eq!(original.service(150), (BLACK, ServiceTiming::Forever));
}

#[test]
fn sequencers_of_every_storage_are_debug() {
    fn assert_debug<T: core::fmt::Debug>() {}

    assert_debug::<RgbSequencer>();
    assert_debug::<RgbSequencer<RgbSequenceBuf<2>>>();
}
