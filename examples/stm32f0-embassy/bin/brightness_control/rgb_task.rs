use defmt::info;
use embassy_futures::select::{Either, select};
use embassy_stm32::peripherals::TIM3;
use embassy_time::{Duration, Instant, Timer};
use rgb_sequencer::{
    LoopCount, RgbSequenceBuf, RgbSequencer, SequenceBuilder, ServiceTiming, TransitionStyle,
    colors::{degrees, hue},
};
use stm32f0_embassy::rgb_led::EmbassyPwmRgbLed;

use crate::types::RGB_COMMAND_CHANNEL;

/// Rainbow cycling through six hues, which plays throughout while the brightness changes
static RAINBOW: RgbSequenceBuf<6> = SequenceBuilder::new()
    .step(hue(degrees(0)), 2000, TransitionStyle::Linear) // Red
    .step(hue(degrees(60)), 2000, TransitionStyle::Linear) // Yellow
    .step(hue(degrees(120)), 2000, TransitionStyle::Linear) // Green
    .step(hue(degrees(180)), 2000, TransitionStyle::Linear) // Cyan
    .step(hue(degrees(240)), 2000, TransitionStyle::Linear) // Blue
    .step(hue(degrees(300)), 2000, TransitionStyle::Linear) // Magenta
    .loop_count(LoopCount::Infinite)
    .build_const();

#[embassy_executor::task]
pub async fn rgb_task(mut led: EmbassyPwmRgbLed<'static, TIM3>) {
    info!("RGB task started");

    // The rainbow plays from the start; commands only change the brightness
    let mut sequencer = RgbSequencer::new();
    sequencer
        .load_and_start(&RAINBOW, Instant::now().as_millis())
        .unwrap();

    // Service at once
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

        // Handle the command that ended the wait, then any queued behind it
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

        // Service on every pass, so a new brightness shows on the LED without waiting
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
