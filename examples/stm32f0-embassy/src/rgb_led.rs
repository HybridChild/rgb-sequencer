use embassy_stm32::timer::GeneralInstance4Channel;
use embassy_stm32::timer::simple_pwm::SimplePwm;
use rgb_sequencer::Rgb;

/// An RGB LED on channels 1, 2 and 3 of one timer's PWM
///
/// Writes the colors the sequencer returns as PWM duty cycles, handling common
/// anode/cathode logic.
pub struct EmbassyPwmRgbLed<'d, T: GeneralInstance4Channel> {
    pwm: SimplePwm<'d, T>,
    max_duty: u32,
    common_anode: bool,
}

impl<'d, T: GeneralInstance4Channel> EmbassyPwmRgbLed<'d, T> {
    /// Takes a PWM with red, green and blue on channels 1, 2 and 3, and enables them
    ///
    /// `common_anode` is true for a common anode LED (inverted logic), false for common
    /// cathode.
    pub fn new(mut pwm: SimplePwm<'d, T>, common_anode: bool) -> Self {
        let max_duty = pwm.max_duty_cycle();

        pwm.ch1().enable();
        pwm.ch2().enable();
        pwm.ch3().enable();

        Self {
            pwm,
            max_duty,
            common_anode,
        }
    }

    /// Convert a 0..=65535 channel value to a PWM duty cycle.
    ///
    /// A multiply and a shift: scaling by `max_duty + 1` over 65536 maps 0 to 0 and
    /// 65535 to `max_duty` exactly. The product is 64-bit because a 32-bit timer's
    /// `max_duty` can exceed 16 bits.
    fn channel_to_duty(&self, value: u16) -> u32 {
        let duty = ((value as u64 * (self.max_duty as u64 + 1)) >> 16) as u32;

        if self.common_anode {
            self.max_duty - duty
        } else {
            duty
        }
    }

    /// Writes a color to the LED
    ///
    /// A duty write is a register store, and rewriting an unchanged duty has no visible
    /// effect, so callers write every color rather than skipping the ones that repeat.
    pub fn set_color(&mut self, color: Rgb) {
        let red_duty = self.channel_to_duty(color.r);
        let green_duty = self.channel_to_duty(color.g);
        let blue_duty = self.channel_to_duty(color.b);

        self.pwm.ch1().set_duty_cycle(red_duty);
        self.pwm.ch2().set_duty_cycle(green_duty);
        self.pwm.ch3().set_duty_cycle(blue_duty);
    }
}
