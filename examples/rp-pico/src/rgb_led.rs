use embedded_hal::pwm::SetDutyCycle;
use rgb_sequencer::Rgb;

/// An RGB LED on three PWM channels
///
/// Writes the colors the sequencer returns as PWM duty cycles, handling common
/// anode/cathode logic.
pub struct PwmRgbLed<R, G, B>
where
    R: SetDutyCycle,
    G: SetDutyCycle,
    B: SetDutyCycle,
{
    red: R,
    green: G,
    blue: B,
    max_duty: u16,
    common_anode: bool,
}

impl<R, G, B> PwmRgbLed<R, G, B>
where
    R: SetDutyCycle,
    G: SetDutyCycle,
    B: SetDutyCycle,
{
    /// Create a new RGB LED controller
    ///
    /// # Arguments
    /// * `red` - PWM channel for red LED
    /// * `green` - PWM channel for green LED
    /// * `blue` - PWM channel for blue LED
    /// * `common_anode` - true for common anode LED (inverted logic), false for common cathode
    pub fn new(red: R, green: G, blue: B, common_anode: bool) -> Self {
        let max_duty = red.max_duty_cycle();

        Self {
            red,
            green,
            blue,
            max_duty,
            common_anode,
        }
    }

    /// Convert a 0..=65535 channel value to a PWM duty cycle.
    /// Handles common anode inversion automatically.
    ///
    /// A multiply and a shift: scaling by `max_duty + 1` over 65536 maps 0 to 0 and
    /// 65535 to `max_duty` exactly, and the product fits a u32 for any `max_duty`.
    fn channel_to_duty(&self, value: u16) -> u16 {
        let duty = ((value as u32 * (self.max_duty as u32 + 1)) >> 16) as u16;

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
        // Convert 0..=65535 channel values to duty cycles
        let _ = self.red.set_duty_cycle(self.channel_to_duty(color.r));
        let _ = self.green.set_duty_cycle(self.channel_to_duty(color.g));
        let _ = self.blue.set_duty_cycle(self.channel_to_duty(color.b));
    }
}
