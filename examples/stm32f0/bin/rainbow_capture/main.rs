#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;
use rtt_target::{rprintln, rtt_init_print};

mod app_state;
mod button;
mod hardware_setup;
mod sequences;

use app_state::AppState;

/// SysTick interrupt handler - called every 1ms
#[cortex_m_rt::exception]
fn SysTick() {
    stm32f0::clock::tick();
}

#[entry]
fn main() -> ! {
    rtt_init_print!();
    rprintln!("=== RGB LED Rainbow Capture Example ===");
    rprintln!("Starting initialization...");

    // Initialize all hardware
    let hw = hardware_setup::init_hardware();
    rprintln!("Hardware initialized successfully");

    // Initialize application state and run
    let mut app = AppState::new(hw);

    // Run the main application loop (never returns)
    app.run()
}
