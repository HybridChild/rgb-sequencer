//! Integration tests for RgbSequence

mod common;
use common::*;

use rgb_sequencer::sequence::RgbSequence;
use rgb_sequencer::types::{LoopCount, SequenceError, TransitionStyle};
use rgb_sequencer::{Rgb, ServiceTiming, YELLOW};

#[test]
fn builder_rejects_empty_sequence() {
    let result = RgbSequence::<8>::builder().build();
    assert!(matches!(result, Err(SequenceError::EmptySequence)));
}

#[test]
fn builder_rejects_zero_duration_with_non_step() {
    let result = RgbSequence::<8>::builder()
        .step(RED, 0, TransitionStyle::Linear)
        .unwrap()
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));

    let result = RgbSequence::<8>::builder()
        .step(RED, 0, TransitionStyle::EaseIn)
        .unwrap()
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));

    let result = RgbSequence::<8>::builder()
        .step(RED, 0, TransitionStyle::EaseOut)
        .unwrap()
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));

    let result = RgbSequence::<8>::builder()
        .step(RED, 0, TransitionStyle::EaseInOut)
        .unwrap()
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));
}

#[test]
fn builder_rejects_start_color_with_step_transition() {
    // start_color only applies to interpolating transitions
    let result = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Step)
        .unwrap()
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::StartColorWithStepTransition)
    ));

    // But should accept with interpolating first step
    let result = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Linear)
        .unwrap()
        .build();
    assert!(result.is_ok());

    let result = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseIn)
        .unwrap()
        .build();
    assert!(result.is_ok());

    let result = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseOut)
        .unwrap()
        .build();
    assert!(result.is_ok());

    let result = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseInOut)
        .unwrap()
        .build();
    assert!(result.is_ok());
}

#[test]
fn builder_rejects_landing_color_with_infinite_loop() {
    // landing_color only applies to finite sequences
    let result = RgbSequence::<8>::builder()
        .step(RED, 1000, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .landing_color(BLACK)
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::LandingColorWithInfiniteLoop)
    ));

    // Should accept with finite loop
    let result = RgbSequence::<8>::builder()
        .step(RED, 1000, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(1))
        .landing_color(BLACK)
        .build();
    assert!(result.is_ok());
}

#[test]
fn builder_accepts_valid_sequence() {
    let result = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 200, TransitionStyle::Linear)
        .unwrap()
        .build();
    assert!(result.is_ok());
}

#[test]
fn solid_creates_single_step_sequence() {
    // BEHAVIOR: solid() creates a single-step sequence that holds one color with zero duration
    let seq = RgbSequence::<1>::solid(RED).unwrap();

    assert_eq!(seq.step_count(), 1);
    let step = seq.get_step(0).unwrap();
    assert!(colors_equal(step.color, RED));
    assert_eq!(step.duration_ms, 0);
    assert_eq!(step.transition, TransitionStyle::Step);
}

#[test]
fn solid_requires_capacity_of_at_least_one() {
    let result = RgbSequence::<0>::solid(RED);
    assert!(result.is_err());
    assert!(matches!(
        result.unwrap_err(),
        SequenceError::CapacityExceeded
    ));
}

#[test]
fn function_based_sequence_applies_function_to_base_color() {
    // BEHAVIOR: Function receives base_color as parameter, allowing reusable color functions
    fn brightness_pulse(base: Rgb, elapsed: u64) -> Rgb {
        if elapsed < 500 {
            Rgb::new(base.r / 2, base.g / 2, base.b / 2)
        } else {
            base
        }
    }

    fn test_timing(elapsed: u64) -> ServiceTiming {
        if elapsed < 1000 {
            ServiceTiming::Continuous
        } else {
            ServiceTiming::Complete
        }
    }

    let seq = RgbSequence::<8>::from_function(RED, brightness_pulse, test_timing);

    assert!(seq.is_function_based());
    assert_eq!(seq.start_color(), Some(RED));

    // Function modulates base color: RED at 50%, then 100%
    assert!(colors_equal(seq.evaluate(100).0, rgb_f(0.5, 0.0, 0.0)));
    assert!(colors_equal(seq.evaluate(600).0, RED));
}

#[test]
fn function_based_sequence_respects_timing_function() {
    fn test_color(base: Rgb, _elapsed: u64) -> Rgb {
        base
    }

    fn test_timing(elapsed: u64) -> ServiceTiming {
        if elapsed < 1000 {
            ServiceTiming::Continuous
        } else {
            ServiceTiming::Complete
        }
    }

    let seq = RgbSequence::<8>::from_function(RED, test_color, test_timing);

    let (_, timing) = seq.evaluate(100);
    assert_eq!(timing, ServiceTiming::Continuous);

    let (_, timing) = seq.evaluate(1000);
    assert_eq!(timing, ServiceTiming::Complete);
    assert!(seq.has_completed(1000));
}

#[test]
fn evaluate_returns_both_color_and_timing() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 200, TransitionStyle::Linear)
        .unwrap()
        .build()
        .unwrap();

    // At start - RED with 100ms until next step
    let (color, timing) = sequence.evaluate(0);
    assert!(colors_equal(color, RED));
    assert_eq!(timing, delay(100));

    // During linear transition - should return ZERO for continuous updates
    let (color, timing) = sequence.evaluate(200);
    assert!(colors_equal(color, RED.lerp(GREEN, factor(0.5))));
    assert_eq!(timing, ServiceTiming::Continuous);
}

#[test]
fn loop_duration_is_cached_correctly() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 200, TransitionStyle::Step)
        .unwrap()
        .step(BLUE, 50, TransitionStyle::Step)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(sequence.loop_duration_ms(), 350);
}

#[test]
fn step_transition_holds_color() {
    // BEHAVIOR: Step transition holds constant color for entire duration
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 1000, TransitionStyle::Step)
        .unwrap()
        .build()
        .unwrap();

    assert!(colors_equal(sequence.evaluate(0).0, RED));
    assert!(colors_equal(sequence.evaluate(999).0, RED));
}

#[test]
fn linear_transition_interpolates_correctly() {
    // BEHAVIOR: Linear transition smoothly interpolates from previous color to target color
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(BLUE, 1000, TransitionStyle::Linear)
        .unwrap()
        .build()
        .unwrap();

    let (color, _) = sequence.evaluate(100);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(600);
    let expected_middle = RED.lerp(BLUE, factor(0.5));
    assert!(colors_equal(color, expected_middle));

    let (color, _) = sequence.evaluate(1099);
    assert!(colors_equal(color, BLUE));
}

#[test]
fn first_step_with_linear_transition_interpolates_from_last_step() {
    // BEHAVIOR: When first step uses Linear and no start color set, loops interpolate from last step (seamless looping)
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 1000, TransitionStyle::Linear)
        .unwrap()
        .step(GREEN, 1000, TransitionStyle::Step)
        .unwrap()
        .step(BLUE, 1000, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    let expected_middle = BLUE.lerp(RED, factor(0.5));

    let (color, _) = sequence.evaluate(0);
    assert!(colors_equal(color, BLUE));

    let (color, _) = sequence.evaluate(500);
    assert!(colors_equal(color, expected_middle));

    let (color, _) = sequence.evaluate(999);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(3000);
    assert!(colors_equal(color, BLUE));

    let (color, _) = sequence.evaluate(3500);
    assert!(colors_equal(color, expected_middle));

    let (color, _) = sequence.evaluate(3999);
    assert!(colors_equal(color, RED));
}

#[test]
fn start_color_used_for_first_linear_step_first_loop_only() {
    // BEHAVIOR: start_color provides smooth entry into first loop only.
    // Subsequent loops interpolate from last step for seamless looping.
    let sequence = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Linear)
        .unwrap()
        .step(GREEN, 1000, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    // First loop: BLACK → RED (uses start_color)
    assert!(colors_equal(sequence.evaluate(0).0, BLACK));
    assert!(colors_equal(
        sequence.evaluate(500).0,
        BLACK.lerp(RED, factor(0.5))
    ));

    // Second loop: GREEN → RED (last step → first step)
    assert!(colors_equal(sequence.evaluate(2000).0, GREEN));
    assert!(colors_equal(
        sequence.evaluate(2500).0,
        GREEN.lerp(RED, factor(0.5))
    ));
}

#[test]
fn start_color_only_affects_first_loop_with_finite_loops() {
    // BEHAVIOR: start_color applies to first loop only, regardless of loop count
    let sequence = RgbSequence::<8>::builder()
        .start_color(YELLOW)
        .step(RED, 1000, TransitionStyle::Linear)
        .unwrap()
        .step(GREEN, 1000, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(3))
        .build()
        .unwrap();

    // Loop 0: YELLOW → RED
    assert!(colors_equal(
        sequence.evaluate(500).0,
        YELLOW.lerp(RED, factor(0.5))
    ));

    // Loop 1 and beyond: GREEN → RED
    assert!(colors_equal(
        sequence.evaluate(2500).0,
        GREEN.lerp(RED, factor(0.5))
    ));
}

#[test]
fn multi_step_sequence_progresses_through_steps_over_time() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Step)
        .unwrap()
        .step(BLUE, 100, TransitionStyle::Step)
        .unwrap()
        .build()
        .unwrap();

    let (color, _) = sequence.evaluate(50);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(150);
    assert!(colors_equal(color, GREEN));

    let (color, _) = sequence.evaluate(250);
    assert!(colors_equal(color, BLUE));
}

#[test]
fn finite_loop_completes_and_shows_landing_color() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(2))
        .landing_color(BLACK)
        .build()
        .unwrap();

    let (color, _) = sequence.evaluate(50);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(350);
    assert!(colors_equal(color, GREEN));

    let (color, timing) = sequence.evaluate(400);
    assert!(colors_equal(color, BLACK));
    assert_eq!(timing, ServiceTiming::Complete);

    let (color, _) = sequence.evaluate(1000);
    assert!(colors_equal(color, BLACK));
}

#[test]
fn finite_loop_uses_last_step_color_when_no_landing_color() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Step)
        .unwrap()
        .step(BLUE, 100, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(2))
        .build()
        .unwrap();

    let (color, _) = sequence.evaluate(50);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(450);
    assert!(colors_equal(color, GREEN));

    let (color, _) = sequence.evaluate(600);
    assert!(colors_equal(color, BLUE));

    let (color, _) = sequence.evaluate(1000);
    assert!(colors_equal(color, BLUE));
}

#[test]
fn infinite_loop_never_completes() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    let (color, _) = sequence.evaluate(50);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(350);
    assert!(colors_equal(color, GREEN));

    let (color, _) = sequence.evaluate(1000050);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(1000350);
    assert!(colors_equal(color, GREEN));
}

#[test]
fn sequence_with_all_zero_duration_steps_completes_immediately() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 0, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 0, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(1))
        .landing_color(BLUE)
        .build()
        .unwrap();

    let (color, _) = sequence.evaluate(0);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(1);
    assert!(colors_equal(color, BLUE));

    let (color, _) = sequence.evaluate(100);
    assert!(colors_equal(color, BLUE));
}

#[test]
fn query_methods_return_correct_sequence_properties() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Linear)
        .unwrap()
        .step(GREEN, 200, TransitionStyle::Linear)
        .unwrap()
        .step(BLUE, 50, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(3))
        .landing_color(YELLOW)
        .start_color(BLACK)
        .build()
        .unwrap();

    assert_eq!(sequence.step_count(), 3);
    assert_eq!(sequence.loop_count(), LoopCount::Finite(3));
    assert_eq!(sequence.loop_duration_ms(), 350);
    assert_eq!(sequence.landing_color(), Some(YELLOW));
    assert_eq!(sequence.start_color(), Some(BLACK));
    assert!(!sequence.is_function_based());

    // Test get_step
    assert!(sequence.get_step(0).is_some());
    assert!(sequence.get_step(1).is_some());
    assert!(sequence.get_step(2).is_some());
    assert!(sequence.get_step(3).is_none());

    let step0 = sequence.get_step(0).unwrap();
    assert!(colors_equal(step0.color, RED));
    assert_eq!(step0.duration_ms, 100);
    assert_eq!(step0.transition, TransitionStyle::Linear);
}

#[test]
fn has_completed_for_step_based_finite_sequence() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 200, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(2))
        .build()
        .unwrap();

    // Total duration: 2 loops * 300ms = 600ms
    assert!(!sequence.has_completed(0));
    assert!(!sequence.has_completed(299));
    assert!(!sequence.has_completed(300)); // First loop done
    assert!(!sequence.has_completed(599));
    assert!(sequence.has_completed(600)); // Both loops done
    assert!(sequence.has_completed(1000));
}

#[test]
fn infinite_sequence_never_reports_completion() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    assert!(!sequence.has_completed(0));
    assert!(!sequence.has_completed(1000));
    assert!(!sequence.has_completed(1000000));
}

#[test]
fn function_based_sequence_query_methods_return_expected_values() {
    fn test_color(base: Rgb, _elapsed: u64) -> Rgb {
        base
    }

    fn test_timing(_elapsed: u64) -> ServiceTiming {
        ServiceTiming::Continuous
    }

    let sequence = RgbSequence::<8>::from_function(RED, test_color, test_timing);

    assert!(sequence.is_function_based());
    assert_eq!(sequence.step_count(), 0);
    assert_eq!(sequence.loop_duration_ms(), 0);
    assert_eq!(sequence.start_color(), Some(RED));
    assert!(sequence.get_step(0).is_none());
}

#[test]
fn sequence_at_max_capacity_works_correctly() {
    // Build a sequence with exactly 4 steps (capacity)
    let sequence = RgbSequence::<4>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Step)
        .unwrap()
        .step(BLUE, 100, TransitionStyle::Step)
        .unwrap()
        .step(YELLOW, 100, TransitionStyle::Step)
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(sequence.step_count(), 4);

    let (color, _) = sequence.evaluate(0);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(150);
    assert!(colors_equal(color, GREEN));

    let (color, _) = sequence.evaluate(350);
    assert!(colors_equal(color, YELLOW));
}

#[test]
fn sequence_exceeds_capacity() {
    // Try to build a sequence with 5 steps when capacity is 4
    let result = RgbSequence::<4>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Step)
        .unwrap()
        .step(BLUE, 100, TransitionStyle::Step)
        .unwrap()
        .step(YELLOW, 100, TransitionStyle::Step)
        .unwrap()
        .step(BLACK, 100, TransitionStyle::Step); // This should error

    assert!(matches!(result, Err(SequenceError::CapacityExceeded)));
}

#[test]
fn loop_boundaries_transition_at_exact_step_durations() {
    // BEHAVIOR: Steps transition precisely at duration boundaries (critical for timing accuracy)
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(2))
        .landing_color(BLUE)
        .build()
        .unwrap();

    // Step boundaries: transition at exact duration, not before/after
    assert!(colors_equal(sequence.evaluate(99).0, RED));
    assert!(colors_equal(sequence.evaluate(100).0, GREEN));

    // Loop boundaries: restart at exact loop duration
    assert!(colors_equal(sequence.evaluate(199).0, GREEN));
    assert!(colors_equal(sequence.evaluate(200).0, RED));

    // Completion boundary: landing color at exact completion time
    assert!(colors_equal(sequence.evaluate(399).0, GREEN));
    assert!(colors_equal(sequence.evaluate(400).0, BLUE));
}

#[test]
fn sequence_with_mixed_transition_styles_works_correctly() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Linear)
        .unwrap()
        .step(BLUE, 100, TransitionStyle::Step)
        .unwrap()
        .step(YELLOW, 100, TransitionStyle::Linear)
        .unwrap()
        .build()
        .unwrap();

    // Step transition - holds color
    let (color, timing) = sequence.evaluate(50);
    assert!(colors_equal(color, RED));
    assert_eq!(timing, delay(50)); // Time until step end

    // Linear transition - interpolates
    let (color, timing) = sequence.evaluate(150);
    assert!(colors_equal(color, RED.lerp(GREEN, factor(0.5))));
    assert_eq!(timing, ServiceTiming::Continuous); // Continuous

    // Another step transition
    let (color, _) = sequence.evaluate(250);
    assert!(colors_equal(color, BLUE));

    // Another linear transition
    let (color, _) = sequence.evaluate(350);
    assert!(colors_equal(color, BLUE.lerp(YELLOW, factor(0.5))));
}

#[test]
fn linear_interpolation_works_correctly_at_step_boundaries() {
    // Test that interpolation works correctly at boundaries
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::Linear)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    // At start of linear transition (beginning of step 1)
    let (color, _) = sequence.evaluate(100);
    assert!(colors_equal(color, RED));

    // Midway through linear transition
    let (color, _) = sequence.evaluate(150);
    assert!(colors_equal(color, RED.lerp(GREEN, factor(0.5))));

    // Near end of linear transition (99% progress)
    let (color, _) = sequence.evaluate(199);
    assert!(colors_equal(color, RED.lerp(GREEN, factor(0.99))));

    // Past end (should wrap to next loop, back to step 0 which is RED with Step transition)
    let (color, _) = sequence.evaluate(200);
    assert!(colors_equal(color, RED));
}

#[test]
fn single_step_infinite_sequence_works_correctly() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 1000, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    let (color, timing) = sequence.evaluate(0);
    assert!(colors_equal(color, RED));
    assert_eq!(timing, delay(1000));

    let (color, _) = sequence.evaluate(500);
    assert!(colors_equal(color, RED));

    let (color, _) = sequence.evaluate(1500);
    assert!(colors_equal(color, RED));
}

#[test]
fn sequence_with_many_loops_handles_large_durations_without_overflow() {
    // Test with many loops to check for potential overflow issues
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Finite(1000))
        .build()
        .unwrap();

    assert!(!sequence.has_completed(99_900));
    assert!(sequence.has_completed(100_000));

    let (color, _) = sequence.evaluate(50_000);
    assert!(colors_equal(color, RED));
}

#[test]
fn ease_in_transition_accelerates() {
    // BEHAVIOR: EaseIn starts slow and accelerates (quadratic: t²)
    let sequence = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseIn)
        .unwrap()
        .build()
        .unwrap();

    // At 50% time: 0.5² = 0.25 progress (slow start)
    assert!(sequence.evaluate(500).0.r > channel(0.2) && sequence.evaluate(500).0.r < channel(0.3));

    // At 100% time: reaches full color
    assert!(colors_equal(sequence.evaluate(1000).0, RED));
}

#[test]
fn ease_out_transition_decelerates() {
    // BEHAVIOR: EaseOut starts fast and decelerates (quadratic: t * (2 - t))
    let sequence = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseOut)
        .unwrap()
        .build()
        .unwrap();

    // At 50% time: 0.5 * 1.5 = 0.75 progress (fast start)
    assert!(sequence.evaluate(500).0.r > channel(0.7) && sequence.evaluate(500).0.r < channel(0.8));

    // At 100% time: reaches full color
    assert!(colors_equal(sequence.evaluate(1000).0, RED));
}

#[test]
fn ease_in_out_transition_symmetric() {
    // BEHAVIOR: EaseInOut is slow at both ends, fast in middle (S-curve)
    let sequence = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseInOut)
        .unwrap()
        .build()
        .unwrap();

    // At 25% time: ease-in phase (slow start, progress < 0.2)
    assert!(sequence.evaluate(250).0.r < channel(0.2));

    // At 50% time: midpoint (progress ≈ 0.5)
    assert!(
        sequence.evaluate(500).0.r > channel(0.49) && sequence.evaluate(500).0.r < channel(0.51)
    );

    // At 75% time: ease-out phase (fast middle, progress > 0.8)
    assert!(sequence.evaluate(750).0.r > channel(0.8));

    // At 100% time: reaches full color
    assert!(colors_equal(sequence.evaluate(1000).0, RED));
}

#[test]
fn easing_transitions_return_continuous_timing() {
    let test_cases = [
        TransitionStyle::Linear,
        TransitionStyle::EaseIn,
        TransitionStyle::EaseOut,
        TransitionStyle::EaseInOut,
    ];

    for transition in test_cases {
        let sequence = RgbSequence::<8>::builder()
            .step(RED, 1000, transition)
            .unwrap()
            .build()
            .unwrap();

        let (_, timing) = sequence.evaluate(500);
        assert_eq!(
            timing,
            ServiceTiming::Continuous,
            "Interpolating transitions should return continuous timing"
        );
    }
}

#[test]
fn zero_duration_with_easing_is_rejected() {
    let test_cases = [
        TransitionStyle::Linear,
        TransitionStyle::EaseIn,
        TransitionStyle::EaseOut,
        TransitionStyle::EaseInOut,
    ];

    for transition in test_cases {
        let result = RgbSequence::<8>::builder()
            .step(RED, 0, transition)
            .unwrap()
            .build();

        assert!(
            matches!(result, Err(SequenceError::ZeroDurationWithInterpolation)),
            "Zero-duration with {:?} should be rejected",
            transition
        );
    }
}

#[test]
fn easing_works_with_start_color() {
    let sequence = RgbSequence::<8>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseIn)
        .unwrap()
        .build()
        .unwrap();

    // Should interpolate from BLACK to RED with ease-in
    let (color_50, _) = sequence.evaluate(500);
    // At 50% time with ease-in: 0.5² = 0.25 progress
    assert!(color_50.r > channel(0.2) && color_50.r < channel(0.3));
    assert!(color_50.g < channel(0.01));
    assert!(color_50.b < channel(0.01));
}

#[test]
fn easing_works_in_multi_step_sequences() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 1000, TransitionStyle::EaseOut)
        .unwrap()
        .step(BLUE, 1000, TransitionStyle::EaseIn)
        .unwrap()
        .build()
        .unwrap();

    // At 100ms: Should be RED (end of first step)
    let (color_100, _) = sequence.evaluate(100);
    assert!(colors_equal(color_100, RED));

    // At 600ms (500ms into ease-out transition): Should be mostly green
    // Ease-out at 50%: 0.5 * 1.5 = 0.75 progress from RED to GREEN
    let (color_600, _) = sequence.evaluate(600);
    assert!(color_600.r < channel(0.3)); // Less red
    assert!(color_600.g > channel(0.7)); // More green

    // At 1600ms (500ms into ease-in transition): Should be transitioning slowly to blue
    // Ease-in at 50%: 0.5² = 0.25 progress from GREEN to BLUE
    let (color_1600, _) = sequence.evaluate(1600);
    assert!(color_1600.g > channel(0.7)); // Still mostly green
    assert!(color_1600.b < channel(0.3)); // Not much blue yet
}

#[test]
fn easing_loops_correctly() {
    let sequence = RgbSequence::<8>::builder()
        .step(RED, 100, TransitionStyle::EaseIn)
        .unwrap()
        .step(GREEN, 100, TransitionStyle::EaseOut)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    // First loop
    let (color_50, _) = sequence.evaluate(50);
    let first_loop_red = color_50.r;

    // Second loop - should have same color at same position
    let (color_250, _) = sequence.evaluate(250);
    assert!(color_250.r.abs_diff(first_loop_red) < channel(0.01));
}

// Milliseconds and the loop cap. A loop lasts at most 2^31 ms, because the loop
// position is a long division whose running remainder is doubled in a `u32`.

const MAX_LOOP_MS: u32 = 1 << 31;

/// A single held step of `loop_ms`, so the time into the step is the time into the loop.
fn endless_hold(loop_ms: u32) -> RgbSequence<4> {
    RgbSequence::<4>::builder()
        .step(RED, loop_ms, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap()
}

#[test]
fn builder_accepts_a_loop_of_exactly_the_cap() {
    let single = RgbSequence::<4>::builder()
        .step(RED, MAX_LOOP_MS, TransitionStyle::Step)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(single.loop_duration_ms(), MAX_LOOP_MS);

    let split = RgbSequence::<4>::builder()
        .step(RED, MAX_LOOP_MS / 2, TransitionStyle::Linear)
        .unwrap()
        .step(GREEN, MAX_LOOP_MS / 2, TransitionStyle::Step)
        .unwrap()
        .build()
        .unwrap();
    assert_eq!(split.loop_duration_ms(), MAX_LOOP_MS);
}

#[test]
fn builder_rejects_a_loop_past_the_cap() {
    let single = RgbSequence::<4>::builder()
        .step(RED, MAX_LOOP_MS + 1, TransitionStyle::Step)
        .unwrap()
        .build();
    assert!(matches!(single, Err(SequenceError::LoopTooLong)));

    // No single step is over the cap; only their sum is.
    let split = RgbSequence::<4>::builder()
        .step(RED, MAX_LOOP_MS / 2, TransitionStyle::Linear)
        .unwrap()
        .step(GREEN, MAX_LOOP_MS / 2 + 1, TransitionStyle::Step)
        .unwrap()
        .build();
    assert!(matches!(split, Err(SequenceError::LoopTooLong)));

    // A sum that overflows a u32 is past the cap too, not wrapped back under it.
    let wrapping = RgbSequence::<4>::builder()
        .step(RED, u32::MAX, TransitionStyle::Step)
        .unwrap()
        .step(GREEN, 2, TransitionStyle::Step)
        .unwrap()
        .build();
    assert!(matches!(wrapping, Err(SequenceError::LoopTooLong)));
}

#[test]
fn endless_loop_position_matches_a_64_bit_remainder_at_any_elapsed_time() {
    for loop_ms in [1u32, 7, 999_983, MAX_LOOP_MS - 1, MAX_LOOP_MS] {
        let sequence = endless_hold(loop_ms);
        let loop_64 = loop_ms as u64;

        let elapsed_times = [
            0,
            loop_64 - 1,
            loop_64,
            loop_64 + 1,
            (1 << 32) - 1,
            1 << 32,
            (1 << 32) + 1,
            (1 << 40) + 12_345,
            (1 << 63) + 7,
            u64::MAX - 1,
            u64::MAX,
        ];

        for elapsed in elapsed_times {
            let expected_in_loop = (elapsed % loop_64) as u32;
            let expected_loop = (elapsed / loop_64).min(u32::MAX as u64) as u32;

            let position = sequence.find_step_position(elapsed).unwrap();
            assert_eq!(
                position.time_in_step_ms, expected_in_loop,
                "loop {loop_ms}, elapsed {elapsed}: position in loop"
            );
            assert_eq!(
                position.current_loop, expected_loop,
                "loop {loop_ms}, elapsed {elapsed}: loop number"
            );
            assert!(!position.is_complete);

            // The evaluation path reaches the same remainder without the loop number.
            assert_eq!(
                sequence.evaluate(elapsed),
                (RED, delay(loop_ms - expected_in_loop)),
                "loop {loop_ms}, elapsed {elapsed}: evaluate"
            );
        }
    }
}

#[test]
fn endless_fade_wraps_from_last_step_at_large_elapsed_times() {
    // Step 0 fades in from the last step's color on every loop but the first, so the
    // first loop being `elapsed < loop` must hold far from zero as well.
    let sequence = RgbSequence::<4>::builder()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Linear)
        .unwrap()
        .step(BLUE, 1000, TransitionStyle::Step)
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    let halfway_from_black = BLACK.lerp(RED, factor(0.5));
    let halfway_from_blue = BLUE.lerp(RED, factor(0.5));

    assert!(colors_equal(sequence.evaluate(500).0, halfway_from_black));
    for loops in [1u64, 1 << 31, 1 << 33, (u64::MAX / 2000) - 1] {
        let elapsed = loops * 2000 + 500;
        assert!(
            colors_equal(sequence.evaluate(elapsed).0, halfway_from_blue),
            "after {loops} loops"
        );
    }
}

#[test]
fn finite_sequence_longer_than_32_bits_completes_exactly_at_its_total() {
    for (loop_ms, count) in [
        (MAX_LOOP_MS, 3u32),
        (1_000_000, 5_000),
        (MAX_LOOP_MS, u32::MAX),
    ] {
        let sequence = RgbSequence::<4>::builder()
            .step(RED, loop_ms / 2, TransitionStyle::Step)
            .unwrap()
            .step(GREEN, loop_ms / 2, TransitionStyle::Step)
            .unwrap()
            .loop_count(LoopCount::Finite(count))
            .landing_color(BLUE)
            .build()
            .unwrap();

        let total = loop_ms as u64 * count as u64;
        assert!(total > u32::MAX as u64);

        assert!(!sequence.has_completed(total - 1), "{loop_ms} x {count}");
        assert_eq!(sequence.evaluate(total - 1), (GREEN, delay(1)));

        assert!(sequence.has_completed(total), "{loop_ms} x {count}");
        assert_eq!(sequence.evaluate(total), (BLUE, ServiceTiming::Complete));

        let position = sequence.find_step_position(total - 1).unwrap();
        assert_eq!(position.current_loop, count - 1);
        assert!(!position.is_complete);
    }
}

#[test]
fn sequence_with_no_length_completes_whatever_its_loop_count() {
    for loop_count in [
        LoopCount::Finite(1),
        LoopCount::Finite(5),
        LoopCount::Infinite,
    ] {
        let sequence = RgbSequence::<4>::builder()
            .step(RED, 0, TransitionStyle::Step)
            .unwrap()
            .loop_count(loop_count)
            .build()
            .unwrap();

        assert_eq!(sequence.evaluate(0), (RED, ServiceTiming::Continuous));
        assert!(!sequence.has_completed(0), "{loop_count:?}");

        assert_eq!(sequence.evaluate(1), (RED, ServiceTiming::Complete));
        assert!(sequence.has_completed(1), "{loop_count:?}");
        assert!(sequence.has_completed(u64::MAX), "{loop_count:?}");
    }
}

#[test]
fn service_timing_orders_by_urgency() {
    let ordered = [
        ServiceTiming::Continuous,
        delay(1),
        delay(2),
        delay(u32::MAX),
        ServiceTiming::Complete,
    ];
    for pair in ordered.windows(2) {
        assert!(pair[0] < pair[1], "{:?} < {:?}", pair[0], pair[1]);
    }

    // The hint for several LEDs is the most urgent of theirs.
    let folded = [delay(500), ServiceTiming::Complete, delay(20)]
        .into_iter()
        .min();
    assert_eq!(folded, Some(delay(20)));
}

#[test]
fn function_based_timing_reaches_the_caller_unchanged() {
    fn color(base: Rgb, _elapsed: u64) -> Rgb {
        base
    }

    fn timing(elapsed: u64) -> ServiceTiming {
        match elapsed {
            0..1000 => ServiceTiming::Continuous,
            1000..2000 => delay(1234),
            _ => ServiceTiming::Complete,
        }
    }

    let sequence = RgbSequence::<0>::from_function(RED, color, timing);

    assert_eq!(sequence.evaluate(0).1, ServiceTiming::Continuous);
    assert_eq!(sequence.evaluate(1500).1, delay(1234));
    assert_eq!(sequence.evaluate(2000).1, ServiceTiming::Complete);
    assert_eq!(sequence.evaluate(u64::MAX).1, ServiceTiming::Complete);
    assert!(!sequence.has_completed(1500));
    assert!(sequence.has_completed(2000));
}
