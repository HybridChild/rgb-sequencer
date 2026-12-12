use defmt::info;
use embassy_futures::select::{Either, select};
use embassy_stm32::peripherals::{TIM1, TIM3};
use embassy_time::{Duration, Instant, Timer};
use rgb_sequencer::{RgbSequenceBuf, RgbSequencer, ServiceTiming};
use stm32f0_embassy::rgb_led::EmbassyPwmRgbLed;

use crate::types::{ExtendedCommand, RGB_COMMAND_CHANNEL};

/// Borrows the static rainbow, and owns the one-step transitions built from captured
/// colors
type Sequencer = RgbSequencer<RgbSequenceBuf<1>>;

#[embassy_executor::task]
pub async fn rgb_task(
    mut led_1: EmbassyPwmRgbLed<'static, TIM3>,
    mut led_2: EmbassyPwmRgbLed<'static, TIM1>,
) {
    info!("RGB task started");

    // The two LEDs have different types, one per timer, so each is written by name. A
    // sequencer's type does not depend on its LED, so the sequencers share an array that
    // commands index by LED ID.
    let mut sequencers = [Sequencer::with_storage(), Sequencer::with_storage()];

    // Service at once, so both LEDs show black until the first command
    let mut next_service_delay = Duration::from_millis(0);

    loop {
        // Wait for a command or the next service, whichever comes first
        let event = select(
            RGB_COMMAND_CHANNEL.receive(),
            Timer::after(next_service_delay),
        )
        .await;

        // One clock reading per pass, shared by the commands and both LEDs, so they stay
        // on one timeline
        let now = Instant::now().as_millis();

        // Handle the command that ended the wait, then any queued behind it, so a Load
        // and the Start sent after it show together
        let mut command = match event {
            Either::First(command) => Some(command),
            Either::Second(()) => None,
        };
        while let Some(cmd) = command {
            handle_command(cmd, &mut sequencers, now);
            command = RGB_COMMAND_CHANNEL.try_receive().ok();
        }

        // Service both on every pass, so a command shows on its LED without waiting
        let [sequencer_1, sequencer_2] = &mut sequencers;

        let (color_1, timing_1) = sequencer_1.service(now);
        led_1.set_color(color_1);

        let (color_2, timing_2) = sequencer_2.service(now);
        led_2.set_color(color_2);

        // Come back when the more urgent of the two needs it
        next_service_delay = delay_for(timing_1.min(timing_2));
    }
}

/// Dispatch a sequencer command to its LED's sequencer, or answer a color query
fn handle_command(command: ExtendedCommand, sequencers: &mut [Sequencer; 2], now: u64) {
    match command {
        ExtendedCommand::Sequencer(cmd) => {
            info!("Handling sequencer command for {:?}", cmd.led_id);
            let sequencer = &mut sequencers[cmd.led_id.index()];
            if let Err(e) = sequencer.handle_action(cmd.action, now) {
                info!("Action error on {:?}: {:?}", cmd.led_id, e);
            }
        }
        ExtendedCommand::GetColor { led_id, response } => {
            let color = sequencers[led_id.index()].peek(now).0;
            let (r, g, b) = color.to_u8();
            info!("Color query for {:?}: R={} G={} B={}", led_id, r, g, b);
            response.signal(color);
        }
    }
}

/// How long to wait before servicing again, unless a command arrives first
fn delay_for(timing: ServiceTiming) -> Duration {
    match timing {
        // The color is changing: service at ~60 fps
        ServiceTiming::Continuous => Duration::from_millis(16),
        // The color holds: service when it changes
        ServiceTiming::Delay(ms) => Duration::from_millis(ms.get().into()),
        // Nothing changes until a command, which ends the wait early
        ServiceTiming::Forever => Duration::from_secs(3600),
    }
}
