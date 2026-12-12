use defmt::info;
use embassy_futures::select::{Either, select};
use embassy_stm32::peripherals::TIM3;
use embassy_time::{Duration, Instant, Timer};
use rgb_sequencer::{RgbSequencer, ServiceTiming};
use stm32f0_embassy::rgb_led::EmbassyPwmRgbLed;

use crate::types::RGB_COMMAND_CHANNEL;

#[embassy_executor::task]
pub async fn rgb_task(mut led: EmbassyPwmRgbLed<'static, TIM3>) {
    info!("RGB task started");

    // Borrows the static sequence for the current transition style
    let mut sequencer = RgbSequencer::new();

    // Service at once, so the LED shows black until the first command
    let mut next_service_delay = Duration::from_millis(0);

    loop {
        // Wait for a command or the next service, whichever comes first
        let event = select(
            RGB_COMMAND_CHANNEL.receive(),
            Timer::after(next_service_delay),
        )
        .await;

        // One clock reading per pass, shared by the commands and the service
        let now = Instant::now().as_millis();

        // Handle the command that ended the wait, then any queued behind it, so a Load
        // and the Start sent after it show together
        let mut command = match event {
            Either::First(command) => Some(command),
            Either::Second(()) => None,
        };
        while let Some(cmd) = command {
            if let Err(e) = sequencer.handle_action(cmd.action, now) {
                info!("Action error: {:?}", e);
            }
            command = RGB_COMMAND_CHANNEL.try_receive().ok();
        }

        // Service on every pass, so a command shows on the LED without waiting
        let (color, timing) = sequencer.service(now);
        led.set_color(color);
        next_service_delay = delay_for(timing);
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
