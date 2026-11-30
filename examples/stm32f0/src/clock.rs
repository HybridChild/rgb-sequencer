use core::cell::Cell;
use critical_section::Mutex;

/// Milliseconds since boot, incremented by the SysTick interrupt.
///
/// 64 bits so that it never wraps: an endless sequence keeps its phase however long the
/// device stays up.
static MILLIS: Mutex<Cell<u64>> = Mutex::new(Cell::new(0));

/// Advances the clock by one millisecond. Call it from the SysTick handler.
pub fn tick() {
    critical_section::with(|cs| {
        let millis = MILLIS.borrow(cs);
        millis.set(millis.get() + 1);
    });
}

/// Reads the clock: milliseconds since boot, as the sequencer's `now`.
pub fn now() -> u64 {
    critical_section::with(|cs| MILLIS.borrow(cs).get())
}
