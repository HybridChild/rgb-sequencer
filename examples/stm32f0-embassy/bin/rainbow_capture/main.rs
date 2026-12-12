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
use stm32f0_embassy::{board, button::button_task, rgb_led::EmbassyPwmRgbLed};
use {defmt_rtt as _, panic_probe as _};

mod app_logic_task;
mod rgb_task;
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
    info!("=== RGB LED Rainbow Capture Example ===");

    let p = embassy_stm32::init(board::config());

    // LED 1 on TIM3: red PA6, green PA7, blue PB0, common anode
    let pwm_tim3 = SimplePwm::new(
        p.TIM3,
        Some(PwmPin::new(p.PA6, OutputType::PushPull)),
        Some(PwmPin::new(p.PA7, OutputType::PushPull)),
        Some(PwmPin::new(p.PB0, OutputType::PushPull)),
        None,
        Hertz(1_000),
        Default::default(),
    );
    let led_1 = EmbassyPwmRgbLed::new(pwm_tim3, true);

    // LED 2 on TIM1: red PA8, green PA9, blue PA10, common anode
    let pwm_tim1 = SimplePwm::new(
        p.TIM1,
        Some(PwmPin::new(p.PA8, OutputType::PushPull)),
        Some(PwmPin::new(p.PA9, OutputType::PushPull)),
        Some(PwmPin::new(p.PA10, OutputType::PushPull)),
        None,
        Hertz(1_000),
        Default::default(),
    );
    let led_2 = EmbassyPwmRgbLed::new(pwm_tim1, true);

    let button = ExtiInput::new(p.PC13, p.EXTI13, Pull::Up, Irqs);
    let onboard_led = Output::new(p.PA5, Level::Low, Speed::Low);

    spawner.spawn(button_task(button).unwrap());
    spawner.spawn(app_logic_task(onboard_led).unwrap());
    spawner.spawn(rgb_task(led_1, led_2).unwrap());

    info!("LED 1: Rainbow animation (red -> green -> blue)");
    info!("LED 2: Off (will capture colors from LED 1)");
    info!("Press button to pause LED 1 and capture color to LED 2");
    info!("Press again to resume LED 1 animation");

    // All the work is in the spawned tasks
    pending::<()>().await;
}
