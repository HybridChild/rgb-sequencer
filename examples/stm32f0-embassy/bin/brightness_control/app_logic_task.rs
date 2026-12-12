use defmt::info;
use rgb_sequencer::{SequencerAction, SequencerCommand};

use stm32f0_embassy::blink::BLINK_COUNT_SIGNAL;
use stm32f0_embassy::button::BUTTON_SIGNAL;

use crate::types::{BrightnessLevel, RGB_COMMAND_CHANNEL};

/// Get the blink count for the current brightness level
/// - Full (100%): 0 blinks (solid ON)
/// - High (75%): 1 blink
/// - Medium (50%): 2 blinks
/// - Low (25%): 3 blinks
/// - Dim (10%): 4 blinks
fn get_blink_count(level: BrightnessLevel) -> u8 {
    match level {
        BrightnessLevel::Full => 0,
        BrightnessLevel::High => 1,
        BrightnessLevel::Medium => 2,
        BrightnessLevel::Low => 3,
        BrightnessLevel::Dim => 4,
    }
}

#[embassy_executor::task]
pub async fn app_logic_task() {
    info!("Starting app logic task...");

    let mut current_brightness = BrightnessLevel::Full;

    // Set initial brightness
    info!("Setting initial brightness: {:?}", current_brightness);
    RGB_COMMAND_CHANNEL
        .send(SequencerCommand::new(
            (),
            SequencerAction::SetBrightness(current_brightness.value()),
        ))
        .await;

    // Set initial blink pattern
    BLINK_COUNT_SIGNAL.signal(get_blink_count(current_brightness));

    loop {
        // Wait for button press signal
        BUTTON_SIGNAL.wait().await;
        info!("Button press received, cycling brightness...");

        // Cycle to next brightness level
        current_brightness = current_brightness.next();
        info!(
            "New brightness: {:?} ({}%)",
            current_brightness,
            current_brightness.percent()
        );

        // Update blink pattern
        BLINK_COUNT_SIGNAL.signal(get_blink_count(current_brightness));

        // Send brightness command to RGB task
        RGB_COMMAND_CHANNEL
            .send(SequencerCommand::new(
                (),
                SequencerAction::SetBrightness(current_brightness.value()),
            ))
            .await;

        info!("Brightness command sent to RGB task");
    }
}
