use defmt::info;
use rgb_sequencer::{
    BLACK, BLUE, GREEN, LoopCount, RED, Rgb, RgbSequence, RgbSequenceBuf, SequenceBuilder,
    SequencerAction, SequencerCommand, ServiceTiming, TransitionStyle, WHITE,
};

use stm32f0_embassy::blink::BLINK_COUNT_SIGNAL;
use stm32f0_embassy::button::BUTTON_SIGNAL;

use crate::types::{Mode, RGB_COMMAND_CHANNEL};

/// Sine-based breathing effect function
///
/// Modulates the brightness of a base color using a sine wave to create
/// a smooth breathing effect. The brightness oscillates between 10% and 100%
/// over a 4-second cycle (2 seconds fade up, 2 seconds fade down).
///
/// # Arguments
/// * `base_color` - The color to modulate (typically white)
/// * `elapsed_ms` - Milliseconds elapsed since sequence started
///
/// # Returns
/// The color with modulated brightness based on sine wave position
fn breathing_sine_wave(base_color: Rgb, elapsed_ms: u64) -> Rgb {
    // Breathing cycle period in milliseconds (4 seconds total)
    const PERIOD_MS: u32 = 4000;

    // Position within the current breathing cycle (0.0 to 1.0). Narrowed to u32 first,
    // since a u64 remainder links a 64-bit divide; the breath skips once every 49.7 days.
    let time_in_cycle = (elapsed_ms as u32 % PERIOD_MS) as f32 / PERIOD_MS as f32;

    // Convert to angle in radians (0 to 2π)
    let angle = time_in_cycle * 2.0 * core::f32::consts::PI;

    // Calculate brightness using sine wave
    // sin(angle) ranges from -1 to 1
    // We transform it to range from 0.1 (dim) to 1.0 (bright)
    let sine_value = libm::sinf(angle);
    let brightness = 0.1 + 0.45 * (1.0 + sine_value);

    // Apply brightness to the base color. The sequencer core is float-free; this
    // effect opts into f32 for the sine and hands back a 16-bit scale factor.
    base_color.scale((brightness * 65535.0) as u16)
}

/// Timing function for continuous animation
///
/// Returns `Continuous` so the animation is serviced every frame for smooth
/// transitions. Never returns `Forever`, since the animation never ends.
fn continuous_timing(_elapsed_ms: u64) -> ServiceTiming {
    ServiceTiming::Continuous
}

/// Breathing white sequence using function-based animation
///
/// Uses a sine wave to create a smooth breathing effect, demonstrating
/// the function-based sequence feature. The brightness oscillates between
/// 10% and 100% over a 4-second cycle.
static BREATHING: RgbSequenceBuf<0> =
    RgbSequenceBuf::from_function(WHITE, breathing_sine_wave, continuous_timing);

/// Rainbow cycle sequence
static RAINBOW: RgbSequenceBuf<3> = SequenceBuilder::new()
    .step(RED, 4000, TransitionStyle::Linear)
    .step(GREEN, 4000, TransitionStyle::Linear)
    .step(BLUE, 4000, TransitionStyle::Linear)
    .loop_count(LoopCount::Infinite)
    .build_const();

/// Police lights sequence
static POLICE: RgbSequenceBuf<8> = SequenceBuilder::new()
    .step(RED, 100, TransitionStyle::Step)
    .step(BLACK, 100, TransitionStyle::Step)
    .step(RED, 100, TransitionStyle::Step)
    .step(BLACK, 100, TransitionStyle::Step)
    .step(BLUE, 100, TransitionStyle::Step)
    .step(BLACK, 100, TransitionStyle::Step)
    .step(BLUE, 100, TransitionStyle::Step)
    .step(BLACK, 100, TransitionStyle::Step)
    .loop_count(LoopCount::Infinite)
    .build_const();

/// Flickering flame effect function
///
/// Simulates a flickering flame by combining multiple sine waves at different
/// frequencies to create pseudo-random variations in brightness and color temperature.
/// The flame color shifts between deep orange and bright yellow-orange while the
/// brightness flickers irregularly.
///
/// # Arguments
/// * `base_color` - The base color to modulate (typically orange)
/// * `elapsed_ms` - Milliseconds elapsed since sequence started
///
/// # Returns
/// The color with modulated brightness and temperature to simulate flame flicker
fn flame_flicker(base_color: Rgb, elapsed_ms: u64) -> Rgb {
    // Restart the time base every hour: an f32 holds whole milliseconds only up to 2^24
    // (4.7 hours). An hour is a whole number of cycles of every wave below, so the
    // restart is seamless. Narrowing to u32 first avoids a 64-bit divide, and its wrap
    // every 49.7 days is lost in the flicker.
    let t = (elapsed_ms as u32 % 3_600_000) as f32;

    // Use multiple sine waves at different frequencies to create pseudo-random flicker
    // Main flicker: fast, irregular brightness changes (~4 Hz)
    let fast_angle = (t * 0.004) * 2.0 * core::f32::consts::PI; // ~4 Hz
    let fast_flicker = libm::sinf(fast_angle);

    // Medium flicker: adds complexity (~1.5 Hz)
    let med_angle = (t * 0.0015) * 2.0 * core::f32::consts::PI; // ~1.5 Hz
    let med_flicker = libm::sinf(med_angle);

    // Slow wave: gentle overall brightness variation (~0.7 Hz)
    let slow_angle = (t * 0.0007) * 2.0 * core::f32::consts::PI; // ~0.7 Hz
    let slow_wave = libm::sinf(slow_angle);

    // Color temperature variation (flame shifts between deep orange and bright yellow)
    let color_angle = (t * 0.001) * 2.0 * core::f32::consts::PI; // ~1 Hz
    let color_shift = libm::sinf(color_angle);

    // Combine flickers with different weights
    // Fast flicker dominates (50%), medium adds complexity (30%), slow adds drift (20%)
    let combined_flicker = 0.5 * fast_flicker + 0.3 * med_flicker + 0.2 * slow_wave;

    // Map to brightness range: 0.5 (50%) to 1.0 (100%)
    // Flames are never completely dim, but flicker noticeably
    let brightness = 0.5 + 0.25 * (1.0 + combined_flicker);

    // Color temperature: shift between deep orange (more red) and bright yellow-orange
    // Positive color_shift = more yellow (hotter), negative = more red (cooler flame)
    // Each channel gets its own factor, so scale them individually and clamp
    // before converting back to the integer color space.
    let scale = |channel: u16, factor: f32| -> u16 {
        let scaled = channel as f32 * factor;
        if scaled > 65535.0 {
            65535
        } else {
            scaled as u16
        }
    };

    Rgb::new(
        scale(base_color.r, brightness),
        scale(base_color.g, brightness * (1.0 + 0.15 * color_shift)),
        scale(base_color.b, brightness * (1.0 + 0.3 * color_shift)),
    )
}

/// Flickering flame sequence using function-based animation
///
/// Simulates a realistic candle or torch flame with irregular flickering.
/// The effect combines multiple sine waves at different frequencies to create
/// complex, pseudo-random brightness and color temperature variations.
/// The flame stays within orange/yellow tones and never goes completely dark.
static FLAME: RgbSequenceBuf<0> = RgbSequenceBuf::from_function(
    Rgb::from_u8(255, 102, 0), // Base flame color: warm orange
    flame_flicker,
    continuous_timing,
);

/// Get the sequence for a given mode
fn get_sequence_for_mode(mode: Mode) -> &'static RgbSequence {
    match mode {
        Mode::Rainbow => &RAINBOW,
        Mode::Police => &POLICE,
        Mode::Breathing => &BREATHING,
        Mode::Flame => &FLAME,
    }
}

/// Get the blink count for the current mode
/// - Rainbow: 1 blink
/// - Police: 2 blinks
/// - Flame: 3 blinks
/// - Breathing: 4 blinks
fn get_blink_count(mode: Mode) -> u8 {
    match mode {
        Mode::Rainbow => 1,
        Mode::Police => 2,
        Mode::Flame => 3,
        Mode::Breathing => 4,
    }
}

/// Load a mode's sequence on the LED and start it
///
/// The sequences are statics, so each command carries only a reference.
async fn play(sequence: &'static RgbSequence) {
    // Unit LED ID, since there is only one LED
    RGB_COMMAND_CHANNEL
        .send(SequencerCommand::new((), SequencerAction::Load(sequence)))
        .await;
    RGB_COMMAND_CHANNEL
        .send(SequencerCommand::new((), SequencerAction::Start))
        .await;
}

#[embassy_executor::task]
pub async fn app_logic_task() {
    info!("Starting app logic task...");

    let mut current_mode = Mode::Rainbow;

    info!("Initial mode: {:?}", current_mode);
    play(get_sequence_for_mode(current_mode)).await;
    BLINK_COUNT_SIGNAL.signal(get_blink_count(current_mode));

    loop {
        // Wait for button press signal
        BUTTON_SIGNAL.wait().await;
        info!("Button press received, cycling mode...");

        // Cycle to next mode
        current_mode = current_mode.next();
        info!("New mode: {:?}", current_mode);

        BLINK_COUNT_SIGNAL.signal(get_blink_count(current_mode));
        play(get_sequence_for_mode(current_mode)).await;
    }
}
