use defmt::info;
use embassy_stm32::exti::ExtiInput;
use embassy_stm32::mode::Async;
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::Timer;

/// Signalled once per press of the user button
pub static BUTTON_SIGNAL: Signal<ThreadModeRawMutex, ()> = Signal::new();

/// Time for the contacts to settle after each press and release
const DEBOUNCE_MS: u64 = 50;

/// Signals [`BUTTON_SIGNAL`] once per press, ignoring contact bounce and a held button
#[embassy_executor::task]
pub async fn button_task(mut button: ExtiInput<'static, Async>) {
    loop {
        // The button pulls the pin low while pressed
        button.wait_for_low().await;
        info!("Button pressed");
        BUTTON_SIGNAL.signal(());
        Timer::after_millis(DEBOUNCE_MS).await;

        button.wait_for_high().await;
        Timer::after_millis(DEBOUNCE_MS).await;
    }
}
