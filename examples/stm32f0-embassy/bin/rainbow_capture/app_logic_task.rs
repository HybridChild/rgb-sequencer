use defmt::info;
use embassy_stm32::gpio::Output;
use rgb_sequencer::{
    BLUE, GREEN, LoopCount, RED, Rgb, RgbSequenceBuf, SequenceBuilder, SequencerAction,
    SequencerCommand, TransitionStyle,
};
use stm32f0_embassy::button::BUTTON_SIGNAL;

use crate::types::{COLOR_RESPONSE_SIGNAL, ExtendedCommand, LedId, RGB_COMMAND_CHANNEL};

/// Rainbow cycle sequence (red -> green -> blue), sent to LED 1 as a reference
static RAINBOW: RgbSequenceBuf<3> = SequenceBuilder::new()
    .step(RED, 4000, TransitionStyle::Linear)
    .step(GREEN, 4000, TransitionStyle::Linear)
    .step(BLUE, 4000, TransitionStyle::Linear)
    .loop_count(LoopCount::Infinite)
    .build_const();

/// Create a smooth transition sequence from one color to another
///
/// Built at run time from the captured color, so it travels to LED 2 by value.
fn create_transition_sequence(from: Rgb, to: Rgb, duration_ms: u32) -> RgbSequenceBuf<1> {
    SequenceBuilder::new()
        .start_color(from)
        .step(to, duration_ms, TransitionStyle::Linear)
        .build()
        .unwrap()
}

/// Send a control call to one LED's sequencer
async fn send(led_id: LedId, action: SequencerAction<RgbSequenceBuf<1>>) {
    RGB_COMMAND_CHANNEL
        .send(ExtendedCommand::Sequencer(SequencerCommand::new(
            led_id, action,
        )))
        .await;
}

/// Ask the RGB task for the color an LED shows now
async fn query_color(led_id: LedId) -> Rgb {
    RGB_COMMAND_CHANNEL
        .send(ExtendedCommand::GetColor {
            led_id,
            response: &COLOR_RESPONSE_SIGNAL,
        })
        .await;
    COLOR_RESPONSE_SIGNAL.wait().await
}

#[embassy_executor::task]
pub async fn app_logic_task(mut onboard_led: Output<'static>) {
    info!("App logic task started");

    // LED 1 plays the rainbow. LED 2 stays idle, which shows black, until a color is
    // captured.
    send(LedId::Led1, SequencerAction::Load(&RAINBOW)).await;
    send(LedId::Led1, SequencerAction::Start).await;

    info!("Press button to capture color from LED 1 to LED 2");

    // Turn on onboard LED to show LED 1 is running
    onboard_led.set_high();

    // Track LED 1 state (running or paused)
    let mut led1_is_paused = false;

    loop {
        // Wait for button press
        BUTTON_SIGNAL.wait().await;

        if led1_is_paused {
            info!("Button pressed - resuming LED 1");
            send(LedId::Led1, SequencerAction::Resume).await;

            led1_is_paused = false;
            onboard_led.set_high();
        } else {
            info!("Button pressed - pausing LED 1 and capturing color");
            send(LedId::Led1, SequencerAction::Pause).await;

            // LED 1 is paused, so its color holds still
            let captured_color = query_color(LedId::Led1).await;
            let (r, g, b) = captured_color.to_u8();
            info!("Captured color: R={} G={} B={}", r, g, b);

            // Fade LED 2 from what it shows now, black at first, to the captured color
            let led2_current = query_color(LedId::Led2).await;
            let transition_sequence = create_transition_sequence(
                led2_current,
                captured_color,
                2000, // 2 second transition
            );

            send(LedId::Led2, SequencerAction::LoadOwned(transition_sequence)).await;
            send(LedId::Led2, SequencerAction::Start).await;

            info!("LED 2 transitioning to captured color");

            led1_is_paused = true;
            onboard_led.set_low();
        }
    }
}
