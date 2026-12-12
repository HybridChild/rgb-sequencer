//! Transition Styles Example
//!
//! Demonstrates all five TransitionStyle variants. Press the user button to cycle through modes.
//! The onboard LED blinks to indicate the current mode:
//! - Solid ON: Step, 1 blink: Linear, 2 blinks: EaseIn, 3 blinks: EaseOut, 4 blinks: EaseInOut

#![no_std]
#![no_main]

use core::future::pending;
use defmt::*;
use embassy_executor::Spawner;
use embassy_stm32::exti::{self, ExtiInput};
use embassy_stm32::gpio::{Level, Output, OutputType, Pull, Speed};
use embassy_stm32::time::Hertz;
use embassy_stm32::timer::simple_pwm::{PwmPin, SimplePwm};
use embassy_stm32::{bind_interrupts, interrupt};
use stm32f0_embassy::{blink::blink_task, board, button::button_task, rgb_led::EmbassyPwmRgbLed};
use {defmt_rtt as _, panic_probe as _};

mod app_logic_task;
mod rgb_task;
mod sequences;
mod types;

use app_logic_task::app_logic_task;
use rgb_task::rgb_task;

// The user button's EXTI line
bind_interrupts!(
    struct Irqs {
        EXTI4_15 => exti::InterruptHandler<interrupt::typelevel::EXTI4_15>;
    }
);

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    info!("=== RGB LED Transition Styles Example ===");

    let p = embassy_stm32::init(board::config());

    // The RGB LED on TIM3: red PA6, green PA7, blue PB0, common anode
    let pwm = SimplePwm::new(
        p.TIM3,
        Some(PwmPin::new(p.PA6, OutputType::PushPull)),
        Some(PwmPin::new(p.PA7, OutputType::PushPull)),
        Some(PwmPin::new(p.PB0, OutputType::PushPull)),
        None,
        Hertz(1_000),
        Default::default(),
    );
    let led = EmbassyPwmRgbLed::new(pwm, true);

    let button = ExtiInput::new(p.PC13, p.EXTI13, Pull::Up, Irqs);
    let onboard_led = Output::new(p.PA5, Level::Low, Speed::Low);

    spawner.spawn(button_task(button).unwrap());
    spawner.spawn(blink_task(onboard_led).unwrap());
    spawner.spawn(app_logic_task().unwrap());
    spawner.spawn(rgb_task(led).unwrap());

    info!("Ready! Press the button to cycle through transition styles");

    // All the work is in the spawned tasks
    pending::<()>().await;
}
