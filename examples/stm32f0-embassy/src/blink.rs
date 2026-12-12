use embassy_stm32::gpio::Output;
use embassy_sync::blocking_mutex::raw::ThreadModeRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{Duration, Timer, with_timeout};

/// How many times the onboard LED blinks per cycle, to show a mode or level; 0 holds it on
pub static BLINK_COUNT_SIGNAL: Signal<ThreadModeRawMutex, u8> = Signal::new();

/// Blinks the onboard LED the signalled number of times every two seconds
#[embassy_executor::task]
pub async fn blink_task(mut led: Output<'static>) {
    const BLINK_ON_MS: u64 = 150;
    const BLINK_OFF_MS: u64 = 150;
    const CYCLE_PERIOD_MS: u64 = 2000;

    let mut blink_count: u8 = 0;

    loop {
        if blink_count == 0 {
            led.set_high();
        }

        for _ in 0..blink_count {
            led.set_high();
            Timer::after_millis(BLINK_ON_MS).await;
            led.set_low();
            Timer::after_millis(BLINK_OFF_MS).await;
        }

        // Wait out the rest of the cycle, or less if a new count arrives
        let blink_time = (BLINK_ON_MS + BLINK_OFF_MS) * u64::from(blink_count);
        let rest = Duration::from_millis(CYCLE_PERIOD_MS.saturating_sub(blink_time));
        if let Ok(count) = with_timeout(rest, BLINK_COUNT_SIGNAL.wait()).await {
            blink_count = count;
        }
    }
}
