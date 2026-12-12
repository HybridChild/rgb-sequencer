use defmt::info;
use embassy_futures::select::{Either, select};
use embassy_stm32::peripherals::{TIM1, TIM3};
use embassy_stm32::timer::simple_pwm::SimplePwm;
use embassy_time::{Duration, Instant, Timer};
use rgb_sequencer::{Rgb, RgbSequenceBuf, RgbSequencer, ServiceTiming};

use crate::types::{ExtendedCommand, RGB_COMMAND_CHANNEL};

// ============================================================================
// PWM-based RGB LED implementation for Embassy
// ============================================================================

pub struct EmbassyPwmRgbLed<'d, T: embassy_stm32::timer::GeneralInstance4Channel> {
    pwm: SimplePwm<'d, T>,
    max_duty: u32,
    common_anode: bool,
}

impl<'d, T: embassy_stm32::timer::GeneralInstance4Channel> EmbassyPwmRgbLed<'d, T> {
    pub fn new(pwm: SimplePwm<'d, T>, max_duty: u32, common_anode: bool) -> Self {
        Self {
            pwm,
            max_duty,
            common_anode,
        }
    }

    /// Convert a 0..=65535 channel value to a PWM duty cycle.
    ///
    /// Integer math only: the product fits a u64 for any max_duty, so this
    /// costs a multiply and a divide rather than pulling in soft-float.
    fn channel_to_duty(&self, value: u16) -> u32 {
        let duty = (value as u64 * self.max_duty as u64 / 65535) as u32;

        if self.common_anode {
            self.max_duty - duty
        } else {
            duty
        }
    }

    /// Writes a color to the LED
    ///
    /// A duty write is a register store, and rewriting an unchanged duty has no visible
    /// effect, so the task writes every color rather than skipping the ones that repeat.
    pub fn set_color(&mut self, color: Rgb) {
        let red_duty = self.channel_to_duty(color.r);
        let green_duty = self.channel_to_duty(color.g);
        let blue_duty = self.channel_to_duty(color.b);

        self.pwm.ch1().set_duty_cycle(red_duty);
        self.pwm.ch2().set_duty_cycle(green_duty);
        self.pwm.ch3().set_duty_cycle(blue_duty);
    }
}

// ============================================================================
// RGB Task
// ============================================================================

/// Borrows the static sequences, and owns the one-step transitions built from captured
/// colors
type Sequencer = RgbSequencer<RgbSequenceBuf<1>>;

#[embassy_executor::task]
pub async fn rgb_task(
    pwm_tim3: SimplePwm<'static, TIM3>,
    max_duty_tim3: u32,
    pwm_tim1: SimplePwm<'static, TIM1>,
    max_duty_tim1: u32,
) {
    info!("RGB task started");

    // The two LEDs have different types, one per timer, so each is written by name. A
    // sequencer's type does not depend on its LED, so the sequencers share an array that
    // commands index by LED ID.
    let mut led_1 = EmbassyPwmRgbLed::new(pwm_tim3, max_duty_tim3, true);
    let mut led_2 = EmbassyPwmRgbLed::new(pwm_tim1, max_duty_tim1, true);
    let mut sequencers = [Sequencer::with_storage(), Sequencer::with_storage()];

    // Start with a short delay, will be updated after first service
    let mut next_service_delay = Duration::from_millis(16);

    loop {
        // Wait for either a command or the next service time
        let event = select(
            RGB_COMMAND_CHANNEL.receive(),
            Timer::after(next_service_delay),
        )
        .await;

        // One clock reading per pass, shared by the command and both LEDs, so they stay
        // on one timeline
        let now = Instant::now().as_millis();

        if let Either::First(command) = event {
            handle_command(command, &mut sequencers, now);
        }

        // Service both, so a command shows on its LED without waiting
        let [sequencer_1, sequencer_2] = &mut sequencers;

        let (color_1, timing_1) = sequencer_1.service(now);
        led_1.set_color(color_1);

        let (color_2, timing_2) = sequencer_2.service(now);
        led_2.set_color(color_2);

        // Come back when the more urgent of the two needs it
        next_service_delay = delay_for(timing_1.min(timing_2));
    }
}

/// Handle incoming commands using the library's handle_action method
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

/// How long to wait before servicing again, unless a command arrives first.
fn delay_for(timing: ServiceTiming) -> Duration {
    match timing {
        ServiceTiming::Continuous => {
            // Continuous animation - service at ~60fps
            Duration::from_millis(16)
        }
        ServiceTiming::Delay(delay) => {
            // Step transition - use the delay
            Duration::from_millis(delay.get().into())
        }
        ServiceTiming::Forever => {
            // Nothing changes until the next command, which ends the wait early
            Duration::from_secs(3600)
        }
    }
}
