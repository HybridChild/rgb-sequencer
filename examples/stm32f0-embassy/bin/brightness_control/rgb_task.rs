use defmt::info;
use embassy_futures::select::{Either, select};
use embassy_stm32::peripherals::TIM3;
use embassy_stm32::timer::simple_pwm::SimplePwm;
use embassy_time::{Duration, Instant, Timer};
use rgb_sequencer::{
    LoopCount, Rgb, RgbSequenceBuf, RgbSequencer, SequenceBuilder, ServiceTiming, TransitionStyle,
    colors::{degrees, hue},
};

use crate::types::RGB_COMMAND_CHANNEL;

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
// Rainbow Sequence Creation
// ============================================================================

/// Colorful rainbow sequence that cycles through hues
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
pub async fn rgb_task(pwm: SimplePwm<'static, TIM3>, max_duty: u32) {
    info!("Starting RGB task...");

    // Create LED wrapper (common anode = true)
    let mut led = EmbassyPwmRgbLed::new(pwm, max_duty, true);

    // Create sequencer
    let mut sequencer = RgbSequencer::new();

    // Load and start the rainbow sequence
    info!("Loading rainbow sequence...");
    sequencer
        .load_and_start(&RAINBOW, Instant::now().as_millis())
        .unwrap();

    info!("RGB task ready - running rainbow sequence");

    // Start with a short delay, will be updated after first service
    let mut next_service_delay = Duration::from_millis(16);

    loop {
        // Wait for either a command or the next service time
        match select(
            RGB_COMMAND_CHANNEL.receive(),
            Timer::after(next_service_delay),
        )
        .await
        {
            Either::First(command) => {
                let now = Instant::now().as_millis();

                // Handle command using built-in dispatcher
                match sequencer.handle_action(command.action, now) {
                    Ok(_) => {
                        info!("Command handled successfully");
                    }
                    Err(e) => {
                        info!("Command error: {:?}", e);
                    }
                }

                // Service at once, so a new brightness shows on the LED without waiting
                next_service_delay = service_and_get_delay(&mut sequencer, &mut led, now);
            }
            Either::Second(_) => {
                // Time to service the sequencer
                let now = Instant::now().as_millis();
                next_service_delay = service_and_get_delay(&mut sequencer, &mut led, now);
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
