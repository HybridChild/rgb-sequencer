use defmt::info;
use embassy_futures::select::{Either, select};
use embassy_stm32::peripherals::TIM3;
use embassy_stm32::timer::simple_pwm::SimplePwm;
use embassy_time::{Instant, Timer};
use rgb_sequencer::{
    LoopCount, Rgb, RgbLed, RgbSequence8, RgbSequencer8, ServiceTiming, TransitionStyle,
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
}

impl<'d, T: embassy_stm32::timer::GeneralInstance4Channel> RgbLed for EmbassyPwmRgbLed<'d, T> {
    fn set_color(&mut self, color: Rgb) {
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

/// Create a colorful rainbow sequence that cycles through hues
fn create_rainbow_sequence() -> RgbSequence8 {
    use rgb_sequencer::colors::{degrees, hue};

    RgbSequence8::builder()
        .step(
            hue(degrees(0)), // Red
            2000,
            TransitionStyle::Linear,
        )
        .unwrap()
        .step(
            hue(degrees(60)), // Yellow
            2000,
            TransitionStyle::Linear,
        )
        .unwrap()
        .step(
            hue(degrees(120)), // Green
            2000,
            TransitionStyle::Linear,
        )
        .unwrap()
        .step(
            hue(degrees(180)), // Cyan
            2000,
            TransitionStyle::Linear,
        )
        .unwrap()
        .step(
            hue(degrees(240)), // Blue
            2000,
            TransitionStyle::Linear,
        )
        .unwrap()
        .step(
            hue(degrees(300)), // Magenta
            2000,
            TransitionStyle::Linear,
        )
        .unwrap()
        .loop_count(LoopCount::Infinite)
        .build()
        .unwrap()
}

#[embassy_executor::task]
pub async fn rgb_task(pwm: SimplePwm<'static, TIM3>, max_duty: u32) {
    info!("Starting RGB task...");

    // Create LED wrapper (common anode = true)
    let led = EmbassyPwmRgbLed::new(pwm, max_duty, true);

    // Create sequencer
    let mut sequencer = RgbSequencer8::new(led);

    // Load and start the rainbow sequence
    let sequence = create_rainbow_sequence();
    info!("Loading rainbow sequence...");
    sequencer
        .load_and_start(sequence, Instant::now().as_millis())
        .unwrap();

    info!("RGB task ready - running rainbow sequence");

    loop {
        // Select between receiving commands and servicing the sequencer
        match select(
            RGB_COMMAND_CHANNEL.receive(),
            Timer::after_millis(16), // ~60 FPS
        )
        .await
        {
            Either::First(command) => {
                // Handle command using built-in dispatcher
                match sequencer.handle_action(command.action, Instant::now().as_millis()) {
                    Ok(_) => {
                        info!("Command handled successfully");
                    }
                    Err(e) => {
                        info!("Command error: {:?}", e);
                    }
                }
            }
            Either::Second(_) => {
                // Service the sequencer
                if sequencer.is_running() {
                    match sequencer.service(Instant::now().as_millis()) {
                        Ok(ServiceTiming::Continuous) => {
                            // Continue at current frame rate
                        }
                        Ok(ServiceTiming::Delay(delay)) => {
                            // Could optimize by sleeping for the delay,
                            // but we keep it simple at 60 FPS for demo
                            let _ = delay;
                        }
                        Ok(ServiceTiming::Complete) => {
                            info!("Sequence completed");
                        }
                        Err(e) => {
                            info!("Service error: {:?}", e);
                        }
                    }
                }
            }
        }
    }
}
