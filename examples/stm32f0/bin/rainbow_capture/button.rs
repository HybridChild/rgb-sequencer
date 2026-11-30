/// Simple button debouncer for handling button press detection
pub struct ButtonDebouncer {
    pressed: bool,
    last_press_time: u64,
    debounce_ms: u32,
}

impl ButtonDebouncer {
    /// Create a new button debouncer
    ///
    /// # Arguments
    /// * `debounce_ms` - Minimum time between presses in milliseconds
    pub fn new(debounce_ms: u32) -> Self {
        Self {
            pressed: false,
            last_press_time: 0,
            debounce_ms,
        }
    }

    /// Check if button was just pressed (returns true on falling edge)
    ///
    /// # Arguments
    /// * `button_is_low` - Current state of the button (true if pressed)
    /// * `now` - Clock reading in milliseconds
    ///
    /// # Returns
    /// `true` if a valid button press was detected (after debounce period)
    pub fn check_press(&mut self, button_is_low: bool, now: u64) -> bool {
        if button_is_low && !self.pressed {
            let time_diff = now - self.last_press_time;
            if time_diff >= u64::from(self.debounce_ms) {
                self.pressed = true;
                self.last_press_time = now;
                return true;
            }
        } else if !button_is_low && self.pressed {
            self.pressed = false;
        }
        false
    }
}
