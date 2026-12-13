//! Integration tests for RgbSequence

mod common;
use common::*;

use rgb_sequencer::sequence::{RgbSequence, RgbSequenceBuf, SequenceBuilder};
use rgb_sequencer::types::{LoopCount, SequenceError, TransitionStyle};
use rgb_sequencer::{Rgb, ServiceTiming, YELLOW};

#[test]
fn builder_rejects_empty_sequence() {
    let result = SequenceBuilder::<8>::new().build();
    assert!(matches!(result, Err(SequenceError::EmptySequence)));
}

#[test]
fn builder_rejects_zero_duration_with_non_step() {
    let result = SequenceBuilder::<8>::new()
        .step(RED, 0, TransitionStyle::Linear)
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));

    let result = SequenceBuilder::<8>::new()
        .step(RED, 0, TransitionStyle::EaseIn)
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));

    let result = SequenceBuilder::<8>::new()
        .step(RED, 0, TransitionStyle::EaseOut)
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));

    let result = SequenceBuilder::<8>::new()
        .step(RED, 0, TransitionStyle::EaseInOut)
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::ZeroDurationWithInterpolation)
    ));
}

#[test]
fn builder_rejects_start_color_with_step_transition() {
    // start_color only applies to interpolating transitions
    let result = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Step)
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::StartColorWithStepTransition)
    ));

    // But should accept with interpolating first step
    let result = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Linear)
        .build();
    assert!(result.is_ok());

    let result = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseIn)
        .build();
    assert!(result.is_ok());

    let result = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseOut)
        .build();
    assert!(result.is_ok());

    let result = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseInOut)
        .build();
    assert!(result.is_ok());
}

#[test]
fn builder_rejects_landing_color_with_infinite_loop() {
    // landing_color only applies to finite sequences
    let result = SequenceBuilder::<8>::new()
        .step(RED, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .landing_color(BLACK)
        .build();
    assert!(matches!(
        result,
        Err(SequenceError::LandingColorWithInfiniteLoop)
    ));

    // Should accept with finite loop
    let result = SequenceBuilder::<8>::new()
        .step(RED, 1000, TransitionStyle::Step)
        .loop_count(LoopCount::Finite(1))
        .landing_color(BLACK)
        .build();
    assert!(result.is_ok());
}

#[test]
fn builder_accepts_valid_sequence() {
    let result = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 200, TransitionStyle::Linear)
        .build();
    assert!(result.is_ok());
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
            ServiceTiming::Forever
        }
    }

    let seq = RgbSequenceBuf::<8>::from_function(RED, brightness_pulse, test_timing);

    assert!(seq.is_function_based());
    assert_eq!(seq.start_color(), Some(RED));

    // Function modulates base color: RED at 50%, then 100%
    assert!(colors_equal(seq.evaluate(100).0, rgb_f(0.5, 0.0, 0.0)));
    assert!(colors_equal(seq.evaluate(600).0, RED));
}

#[test]
fn function_based_sequence_returns_its_timing_function_hint_unchanged() {
    fn color(base: Rgb, _elapsed: u64) -> Rgb {
        base
    }

    fn timing(elapsed: u64) -> ServiceTiming {
        match elapsed {
            0..1000 => ServiceTiming::Continuous,
            1000..2000 => delay(1234),
            _ => ServiceTiming::Forever,
        }
    }

    let sequence = RgbSequenceBuf::<0>::from_function(RED, color, timing);

    assert_eq!(sequence.evaluate(0).1, ServiceTiming::Continuous);
    assert_eq!(sequence.evaluate(1500).1, delay(1234));
    assert_eq!(sequence.evaluate(2000).1, ServiceTiming::Forever);
    assert_eq!(sequence.evaluate(u64::MAX).1, ServiceTiming::Forever);
    assert!(!sequence.has_completed(1500));
    assert!(sequence.has_completed(2000));
}

#[test]
fn evaluate_returns_both_color_and_timing() {
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 200, TransitionStyle::Linear)
        .build()
        .unwrap();

    // At start - RED with 100ms until next step
    let (color, timing) = sequence.evaluate(0);
    assert!(colors_equal(color, RED));
    assert_eq!(timing, delay(100));

    // During linear transition - continuous updates
    let (color, timing) = sequence.evaluate(200);
    assert!(colors_equal(color, RED.lerp(GREEN, factor(0.5))));
    assert_eq!(timing, ServiceTiming::Continuous);
}

#[test]
fn service_timing_orders_by_urgency() {
    let ordered = [
        ServiceTiming::Continuous,
        delay(1),
        delay(2),
        delay(u32::MAX),
        ServiceTiming::Forever,
    ];
    for pair in ordered.windows(2) {
        assert!(pair[0] < pair[1], "{:?} < {:?}", pair[0], pair[1]);
    }

    // The hint for several LEDs is the most urgent of theirs.
    let folded = [delay(500), ServiceTiming::Forever, delay(20)]
        .into_iter()
        .min();
    assert_eq!(folded, Some(delay(20)));
}

#[test]
fn loop_duration_is_cached_correctly() {
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 200, TransitionStyle::Step)
        .step(BLUE, 50, TransitionStyle::Step)
        .build()
        .unwrap();

    assert_eq!(sequence.loop_duration_ms(), 350);
}

#[test]
fn step_transition_holds_color() {
    // BEHAVIOR: Step transition holds constant color for entire duration
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 1000, TransitionStyle::Step)
        .build()
        .unwrap();

    assert!(colors_equal(sequence.evaluate(0).0, RED));
    assert!(colors_equal(sequence.evaluate(999).0, RED));
}

#[test]
fn linear_transition_interpolates_correctly() {
    // BEHAVIOR: Linear transition smoothly interpolates from previous color to target color
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(BLUE, 1000, TransitionStyle::Linear)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 1000, TransitionStyle::Linear)
        .step(GREEN, 1000, TransitionStyle::Step)
        .step(BLUE, 1000, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Linear)
        .step(GREEN, 1000, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .start_color(YELLOW)
        .step(RED, 1000, TransitionStyle::Linear)
        .step(GREEN, 1000, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 100, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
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
    assert_eq!(timing, ServiceTiming::Forever);

    let (color, _) = sequence.evaluate(1000);
    assert!(colors_equal(color, BLACK));
}

#[test]
fn finite_loop_uses_last_step_color_when_no_landing_color() {
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 100, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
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
fn sequence_with_no_length_completes_once_any_time_has_passed() {
    // BEHAVIOR: with every step zero-duration there is no loop to repeat, so the loop count
    // makes no difference
    for loop_count in [
        LoopCount::Finite(1),
        LoopCount::Finite(5),
        LoopCount::Infinite,
    ] {
        let sequence = SequenceBuilder::<4>::new()
            .step(RED, 0, TransitionStyle::Step)
            .step(GREEN, 0, TransitionStyle::Step)
            .loop_count(loop_count)
            .build()
            .unwrap();

        assert_eq!(sequence.evaluate(0), (RED, ServiceTiming::Continuous));
        assert!(!sequence.has_completed(0), "{loop_count:?}");

        assert_eq!(sequence.evaluate(1), (GREEN, ServiceTiming::Forever));
        assert!(sequence.has_completed(1), "{loop_count:?}");
        assert!(sequence.has_completed(u64::MAX), "{loop_count:?}");
    }

    // A landing color takes the place of the last step's color.
    let landing = SequenceBuilder::<4>::new()
        .step(RED, 0, TransitionStyle::Step)
        .step(GREEN, 0, TransitionStyle::Step)
        .landing_color(BLUE)
        .build()
        .unwrap();

    assert_eq!(landing.evaluate(0), (RED, ServiceTiming::Continuous));
    assert_eq!(landing.evaluate(1), (BLUE, ServiceTiming::Forever));
}

#[test]
fn query_methods_return_correct_sequence_properties() {
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Linear)
        .step(GREEN, 200, TransitionStyle::Linear)
        .step(BLUE, 50, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 200, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    assert!(!sequence.has_completed(0));
    assert!(!sequence.has_completed(1000));
    assert!(!sequence.has_completed(1000000));
}

#[test]
fn remaining_ms_counts_down_to_the_end_of_a_finite_sequence() {
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 200, TransitionStyle::Linear)
        .loop_count(LoopCount::Finite(2))
        .build()
        .unwrap();

    let test_cases = [
        (0, 600, "at the start"),
        (250, 350, "within the first loop"),
        (300, 300, "at the start of the second loop"),
        (599, 1, "just before the end"),
        (600, 0, "at the end"),
        (u64::MAX, 0, "long past the end"),
    ];

    for (elapsed_ms, expected, desc) in test_cases {
        assert_eq!(
            sequence.remaining_ms(elapsed_ms),
            Some(expected),
            "{}",
            desc
        );
    }
}

#[test]
fn remaining_ms_is_none_for_an_infinite_sequence() {
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap();

    assert_eq!(sequence.remaining_ms(0), None);
    assert_eq!(sequence.remaining_ms(u64::MAX), None);
}

#[test]
fn remaining_ms_is_zero_for_a_sequence_with_no_length() {
    for loop_count in [LoopCount::Finite(3), LoopCount::Infinite] {
        let sequence = SequenceBuilder::<4>::new()
            .step(RED, 0, TransitionStyle::Step)
            .loop_count(loop_count)
            .build()
            .unwrap();

        assert_eq!(sequence.remaining_ms(0), Some(0), "{loop_count:?}");
        assert_eq!(sequence.remaining_ms(1), Some(0), "{loop_count:?}");
    }
}

#[test]
fn remaining_ms_is_none_for_a_function_based_sequence() {
    fn color(base: Rgb, _elapsed: u64) -> Rgb {
        base
    }

    fn finite_timing(elapsed: u64) -> ServiceTiming {
        if elapsed < 1000 {
            ServiceTiming::Continuous
        } else {
            ServiceTiming::Forever
        }
    }

    let sequence = RgbSequenceBuf::<0>::from_function(RED, color, finite_timing);

    assert_eq!(sequence.remaining_ms(0), None);
    assert_eq!(sequence.remaining_ms(2000), None);
}

#[test]
fn function_based_sequence_query_methods_return_expected_values() {
    fn test_color(base: Rgb, _elapsed: u64) -> Rgb {
        base
    }

    fn test_timing(_elapsed: u64) -> ServiceTiming {
        ServiceTiming::Continuous
    }

    let sequence = RgbSequenceBuf::<8>::from_function(RED, test_color, test_timing);

    assert!(sequence.is_function_based());
    assert_eq!(sequence.step_count(), 0);
    assert_eq!(sequence.loop_duration_ms(), 0);
    assert_eq!(sequence.start_color(), Some(RED));
    assert!(sequence.get_step(0).is_none());
}

#[test]
fn sequence_at_max_capacity_works_correctly() {
    // Build a sequence with exactly 4 steps (capacity)
    let sequence = SequenceBuilder::<4>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 100, TransitionStyle::Step)
        .step(YELLOW, 100, TransitionStyle::Step)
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
    let result = SequenceBuilder::<4>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .step(BLUE, 100, TransitionStyle::Step)
        .step(YELLOW, 100, TransitionStyle::Step)
        .step(BLACK, 100, TransitionStyle::Step) // One more than fits
        .build();

    assert!(matches!(result, Err(SequenceError::CapacityExceeded)));
}

#[test]
fn capacity_exceeded_is_reported_before_other_rules() {
    // BEHAVIOR: once a step does not fit, build() reports that, whatever else is wrong
    let result = SequenceBuilder::<1>::new()
        .step(RED, 0, TransitionStyle::Linear)
        .step(GREEN, 100, TransitionStyle::Step)
        .build();
    assert!(matches!(result, Err(SequenceError::CapacityExceeded)));

    let result = SequenceBuilder::<1>::new()
        .start_color(BLACK)
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 0, TransitionStyle::Linear)
        .loop_count(LoopCount::Infinite)
        .landing_color(BLUE)
        .build();
    assert!(matches!(result, Err(SequenceError::CapacityExceeded)));
}

#[test]
fn loop_boundaries_transition_at_exact_step_durations() {
    // BEHAVIOR: Steps transition precisely at duration boundaries (critical for timing accuracy)
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Linear)
        .step(BLUE, 100, TransitionStyle::Step)
        .step(YELLOW, 100, TransitionStyle::Linear)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Linear)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 1000, TransitionStyle::Step)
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
fn ease_in_transition_accelerates() {
    // BEHAVIOR: EaseIn starts slow and accelerates (quadratic: t²)
    let sequence = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseIn)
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
    let sequence = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseOut)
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
    let sequence = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseInOut)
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
        let sequence = SequenceBuilder::<8>::new()
            .step(RED, 1000, transition)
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
        let result = SequenceBuilder::<8>::new().step(RED, 0, transition).build();

        assert!(
            matches!(result, Err(SequenceError::ZeroDurationWithInterpolation)),
            "Zero-duration with {:?} should be rejected",
            transition
        );
    }
}

#[test]
fn easing_works_with_start_color() {
    let sequence = SequenceBuilder::<8>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::EaseIn)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 1000, TransitionStyle::EaseOut)
        .step(BLUE, 1000, TransitionStyle::EaseIn)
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
    let sequence = SequenceBuilder::<8>::new()
        .step(RED, 100, TransitionStyle::EaseIn)
        .step(GREEN, 100, TransitionStyle::EaseOut)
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

// The 2^31 ms loop cap, and elapsed times far beyond 32 bits.

const MAX_LOOP_MS: u32 = 1 << 31;

/// A single held step of `loop_ms`, so the time into the step is the time into the loop.
fn endless_hold(loop_ms: u32) -> RgbSequenceBuf<4> {
    SequenceBuilder::<4>::new()
        .step(RED, loop_ms, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap()
}

#[test]
fn builder_accepts_a_loop_of_exactly_the_cap() {
    let single = SequenceBuilder::<4>::new()
        .step(RED, MAX_LOOP_MS, TransitionStyle::Step)
        .build()
        .unwrap();
    assert_eq!(single.loop_duration_ms(), MAX_LOOP_MS);

    let split = SequenceBuilder::<4>::new()
        .step(RED, MAX_LOOP_MS / 2, TransitionStyle::Linear)
        .step(GREEN, MAX_LOOP_MS / 2, TransitionStyle::Step)
        .build()
        .unwrap();
    assert_eq!(split.loop_duration_ms(), MAX_LOOP_MS);
}

#[test]
fn builder_rejects_a_loop_past_the_cap() {
    let single = SequenceBuilder::<4>::new()
        .step(RED, MAX_LOOP_MS + 1, TransitionStyle::Step)
        .build();
    assert!(matches!(single, Err(SequenceError::LoopTooLong)));

    // No single step is over the cap; only their sum is.
    let split = SequenceBuilder::<4>::new()
        .step(RED, MAX_LOOP_MS / 2, TransitionStyle::Linear)
        .step(GREEN, MAX_LOOP_MS / 2 + 1, TransitionStyle::Step)
        .build();
    assert!(matches!(split, Err(SequenceError::LoopTooLong)));

    // A sum that overflows a u32 is past the cap too, not wrapped back under it.
    let wrapping = SequenceBuilder::<4>::new()
        .step(RED, u32::MAX, TransitionStyle::Step)
        .step(GREEN, 2, TransitionStyle::Step)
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
                position.loop_index, expected_loop,
                "loop {loop_ms}, elapsed {elapsed}: loop index"
            );
            assert!(!position.is_complete);

            // The evaluation path reaches the same remainder without the loop index.
            assert_eq!(
                sequence.evaluate(elapsed),
                (RED, delay(loop_ms - expected_in_loop)),
                "loop {loop_ms}, elapsed {elapsed}: evaluate"
            );
        }
    }
}

#[test]
fn start_color_applies_to_the_first_loop_only_at_any_elapsed_time() {
    // BEHAVIOR: step 0 fades in from the start color on the first loop, and from the last
    // step's color on every later loop, however far from zero it lies
    let sequence = SequenceBuilder::<4>::new()
        .start_color(BLACK)
        .step(RED, 1000, TransitionStyle::Linear)
        .step(BLUE, 1000, TransitionStyle::Step)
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
        let sequence = SequenceBuilder::<4>::new()
            .step(RED, loop_ms / 2, TransitionStyle::Step)
            .step(GREEN, loop_ms / 2, TransitionStyle::Step)
            .loop_count(LoopCount::Finite(count))
            .landing_color(BLUE)
            .build()
            .unwrap();

        let total = loop_ms as u64 * count as u64;
        assert!(total > u32::MAX as u64);

        assert!(!sequence.has_completed(total - 1), "{loop_ms} x {count}");
        assert_eq!(sequence.evaluate(total - 1), (GREEN, delay(1)));

        assert!(sequence.has_completed(total), "{loop_ms} x {count}");
        assert_eq!(sequence.evaluate(total), (BLUE, ServiceTiming::Forever));

        assert_eq!(sequence.remaining_ms(0), Some(total));
        assert_eq!(sequence.remaining_ms(total - 1), Some(1));
        assert_eq!(sequence.remaining_ms(total), Some(0));

        let position = sequence.find_step_position(total - 1).unwrap();
        assert_eq!(position.loop_index, count - 1);
        assert!(!position.is_complete);
    }
}

// Sequences built at compile time.

static FADE_HOLD_FADE: RgbSequenceBuf<4> = SequenceBuilder::new()
    .start_color(BLACK)
    .step(RED, 400, TransitionStyle::EaseInOut)
    .step(GREEN, 300, TransitionStyle::Step)
    .step(BLUE, 200, TransitionStyle::Linear)
    .loop_count(LoopCount::Finite(3))
    .landing_color(YELLOW)
    .build_const();

#[test]
fn static_sequence_evaluates_like_the_same_sequence_built_at_run_time() {
    let built_at_run_time = SequenceBuilder::<4>::new()
        .start_color(BLACK)
        .step(RED, 400, TransitionStyle::EaseInOut)
        .step(GREEN, 300, TransitionStyle::Step)
        .step(BLUE, 200, TransitionStyle::Linear)
        .loop_count(LoopCount::Finite(3))
        .landing_color(YELLOW)
        .build()
        .unwrap();

    // Read through the form without a capacity, as a sequencer does.
    let built_at_compile_time: &RgbSequence = &FADE_HOLD_FADE;

    assert_eq!(built_at_compile_time.step_count(), 3);
    assert_eq!(built_at_compile_time.loop_duration_ms(), 900);
    for elapsed in (0..=3000).step_by(7) {
        assert_eq!(
            built_at_compile_time.evaluate(elapsed),
            built_at_run_time.evaluate(elapsed),
            "at {elapsed} ms"
        );
    }
}

fn blink(base: Rgb, elapsed_ms: u64) -> Rgb {
    if elapsed_ms % 1000 < 500 { base } else { BLACK }
}

fn every_frame(_elapsed_ms: u64) -> ServiceTiming {
    ServiceTiming::Continuous
}

static BLINK: RgbSequenceBuf<0> = RgbSequenceBuf::from_function(RED, blink, every_frame);

#[test]
fn function_based_sequence_can_be_a_static() {
    assert!(BLINK.is_function_based());
    assert_eq!(BLINK.evaluate(100), (RED, ServiceTiming::Continuous));
    assert_eq!(BLINK.evaluate(600), (BLACK, ServiceTiming::Continuous));
    assert_eq!(BLINK.evaluate(1100), (RED, ServiceTiming::Continuous));
}

// `build_const()` panics with the broken rule's message, which in a `static` is the
// compile error. Called at run time here so the message can be checked.

#[test]
#[should_panic(expected = "sequence must have at least one step")]
fn build_const_panics_for_an_empty_sequence() {
    let _ = SequenceBuilder::<4>::new().build_const();
}

#[test]
#[should_panic(
    expected = "zero-duration steps must use Step transition (interpolating transitions require non-zero duration)"
)]
fn build_const_panics_for_a_zero_duration_fade() {
    let _ = SequenceBuilder::<4>::new()
        .step(RED, 0, TransitionStyle::Linear)
        .build_const();
}

#[test]
#[should_panic(expected = "sequence capacity exceeded")]
fn build_const_panics_when_capacity_is_exceeded() {
    let _ = SequenceBuilder::<1>::new()
        .step(RED, 100, TransitionStyle::Step)
        .step(GREEN, 100, TransitionStyle::Step)
        .build_const();
}

#[test]
#[should_panic(
    expected = "start_color only applies when first sequence step has TransitionStyle != Step"
)]
fn build_const_panics_for_a_start_color_before_a_step_transition() {
    let _ = SequenceBuilder::<4>::new()
        .start_color(BLACK)
        .step(RED, 100, TransitionStyle::Step)
        .build_const();
}

#[test]
#[should_panic(
    expected = "landing_color only applies to finite sequences (infinite loops never complete)"
)]
fn build_const_panics_for_a_landing_color_on_an_infinite_loop() {
    let _ = SequenceBuilder::<4>::new()
        .step(RED, 100, TransitionStyle::Step)
        .loop_count(LoopCount::Infinite)
        .landing_color(BLACK)
        .build_const();
}

#[test]
#[should_panic(
    expected = "sequence loop must last at most 2^31 ms (step durations add up to more)"
)]
fn build_const_panics_for_a_loop_past_the_cap() {
    let _ = SequenceBuilder::<4>::new()
        .step(RED, MAX_LOOP_MS, TransitionStyle::Step)
        .step(GREEN, 1, TransitionStyle::Step)
        .build_const();
}
