use defmt::info;
use rgb_sequencer::{RgbSequence, SequencerAction, SequencerCommand};
use stm32f0_embassy::blink::BLINK_COUNT_SIGNAL;
use stm32f0_embassy::button::BUTTON_SIGNAL;

use crate::sequences::transition_sequence_for;
use crate::types::{RGB_COMMAND_CHANNEL, TransitionMode};

/// Load a sequence on the LED and start it
async fn play(sequence: &'static RgbSequence) {
    RGB_COMMAND_CHANNEL
        .send(SequencerCommand::new((), SequencerAction::Load(sequence)))
        .await;
    RGB_COMMAND_CHANNEL
        .send(SequencerCommand::new((), SequencerAction::Start))
        .await;
}

#[embassy_executor::task]
pub async fn app_logic_task() {
    info!("App logic task started");

    let mut current_mode = TransitionMode::Step;

    info!("Initial mode: {:?}", current_mode);
    play(transition_sequence_for(current_mode.to_transition_style())).await;
    BLINK_COUNT_SIGNAL.signal(current_mode.blink_count());

    loop {
        BUTTON_SIGNAL.wait().await;

        current_mode = current_mode.next();
        info!("Switching to mode: {:?}", current_mode);

        BLINK_COUNT_SIGNAL.signal(current_mode.blink_count());
        play(transition_sequence_for(current_mode.to_transition_style())).await;
    }
}
