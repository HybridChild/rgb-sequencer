use defmt::info;
use embassy_futures::select::{Either, select};
use embassy_stm32::peripherals::TIM3;
use embassy_stm32::timer::simple_pwm::SimplePwm;
use embassy_time::{Duration, Instant, Timer};
use rgb_sequencer::{Rgb, RgbSequencer, ServiceTiming};

use crate::types::RGB_COMMAND_CHANNEL;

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

#[embassy_executor::task]
pub async fn rgb_task(pwm_tim3: SimplePwm<'static, TIM3>, max_duty_tim3: u32) {
    info!("RGB task started");

    let mut led_1 = EmbassyPwmRgbLed::new(pwm_tim3, max_duty_tim3, true);
    let mut sequencer = RgbSequencer::new();

    info!("Sequencer created");

    let mut next_service_delay = Duration::from_millis(16);

    loop {
        match select(
            RGB_COMMAND_CHANNEL.receive(),
            Timer::after(next_service_delay),
        )
        .await
        {
            Either::First(command) => {
                info!("Handling command");
                let now = Instant::now().as_millis();

                match command.action {
                    rgb_sequencer::SequencerAction::Load(seq) => {
                        if let Err(e) = sequencer.load_and_start(seq, now) {
                            info!("Load and start error: {:?}", e);
                        }
                    }
                    _ => {
                        if let Err(e) = sequencer.handle_action(command.action, now) {
                            info!("Action error: {:?}", e);
                        }
                    }
                }

                // Service at once, so the command shows on the LED without waiting
                next_service_delay = service_and_get_delay(&mut sequencer, &mut led_1, now);
            }
            Either::Second(_) => {
                let now = Instant::now().as_millis();
                next_service_delay = service_and_get_delay(&mut sequencer, &mut led_1, now);
            }
        }
    }
}

/// Service the sequencer, write its color to the LED, and return how long to wait before
/// servicing again, unless a command arrives first.
fn service_and_get_delay(
    sequencer: &mut RgbSequencer,
    led: &mut EmbassyPwmRgbLed<TIM3>,
    now: u64,
) -> Duration {
    let (color, timing) = sequencer.service(now);
    led.set_color(color);

    match timing {
        ServiceTiming::Continuous => Duration::from_millis(16),
        ServiceTiming::Delay(delay) => Duration::from_millis(delay.get().into()),
        // Nothing changes until the next command, which ends the wait early
        ServiceTiming::Forever => Duration::from_secs(3600),
    }
}
