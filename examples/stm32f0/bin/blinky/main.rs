#![no_std]
#![no_main]

use cortex_m_rt::entry;
use panic_halt as _;
use rtt_target::{rprintln, rtt_init_print};

use stm32f0xx_hal::{
    delay::Delay,
    gpio::{Input, gpioa, gpiob},
    pac,
    prelude::*,
    pwm,
    time::Hertz,
};

use stm32f0::rgb_led::PwmRgbLed;

use rgb_sequencer::{
    BLACK, LoopCount, RgbSequenceBuf, RgbSequencer, SequenceBuilder, ServiceTiming,
    TransitionStyle,
    colors::{degrees, hue},
};

/// Type alias for LED 1
pub type Led1 = PwmRgbLed<
    pwm::PwmChannels<pac::TIM3, pwm::C1>,
    pwm::PwmChannels<pac::TIM3, pwm::C2>,
    pwm::PwmChannels<pac::TIM3, pwm::C3>,
>;

/// Flashes yellow, cyan and purple, each fading out over a second. Built at compile time,
/// so it sits in flash and the sequencer only borrows it.
static BLINKY: RgbSequenceBuf<6> = SequenceBuilder::new()
    .step(hue(degrees(60)), 0, TransitionStyle::Step) // Yellow
    .step(BLACK, 1000, TransitionStyle::Linear) // Fade out
    .step(hue(degrees(180)), 0, TransitionStyle::Step) // Cyan
    .step(BLACK, 1000, TransitionStyle::Linear) // Fade out
    .step(hue(degrees(300)), 0, TransitionStyle::Step) // Purple
    .step(BLACK, 1000, TransitionStyle::Linear) // Fade out
    .loop_count(LoopCount::Infinite)
    .build_const();

pub const FRAME_RATE_MS: u32 = 16;

/// Configure the system clock
fn configure_clock(flash: &mut pac::FLASH, rcc: pac::RCC) -> stm32f0xx_hal::rcc::Rcc {
    let rcc = rcc.configure().freeze(flash);

    let sysclk_freq = rcc.clocks.sysclk();
    rprintln!("System clock configured: {} Hz", sysclk_freq.0);

    rcc
}

/// Configure PWM for LED using TIM3
fn setup_led1(
    pa6: gpioa::PA6<Input<stm32f0xx_hal::gpio::Floating>>,
    pa7: gpioa::PA7<Input<stm32f0xx_hal::gpio::Floating>>,
    pb0: gpiob::PB0<Input<stm32f0xx_hal::gpio::Floating>>,
    tim3: pac::TIM3,
    rcc: &mut stm32f0xx_hal::rcc::Rcc,
) -> Led1 {
    let pins = cortex_m::interrupt::free(|cs| {
        (
            pa6.into_alternate_af1(cs),
            pa7.into_alternate_af1(cs),
            pb0.into_alternate_af1(cs),
        )
    });

    let pwm_freq = Hertz(1_000);
    let (red, green, blue) = pwm::tim3(tim3, pins, rcc, pwm_freq);

    rprintln!("LED 1 configured on TIM3 (PA6, PA7, PB0)");

    // Common anode = true
    PwmRgbLed::new(red, green, blue, true)
}

#[entry]
fn main() -> ! {
    rtt_init_print!();
    rprintln!("=== Simple RGB LED Blinky Example ===");
    rprintln!("Starting initialization...");

    // Initialize hardware
    let mut dp = pac::Peripherals::take().unwrap();
    let cp = cortex_m::Peripherals::take().unwrap();

    let mut rcc = configure_clock(&mut dp.FLASH, dp.RCC);

    // Create delay provider using SysTick
    let mut delay = Delay::new(cp.SYST, &rcc);

    let gpioa = dp.GPIOA.split(&mut rcc);
    let gpiob = dp.GPIOB.split(&mut rcc);

    let mut led_1 = setup_led1(gpioa.pa6, gpioa.pa7, gpiob.pb0, dp.TIM3, &mut rcc);

    rprintln!("=== Hardware Ready ===");

    let mut sequencer = RgbSequencer::new();

    // No interrupt-driven clock here: time advances by exactly what the loop delays.
    let mut now: u64 = 0;

    sequencer.load_and_start(&BLINKY, now).unwrap();

    rprintln!("Sequence started");

    loop {
        let (color, timing) = sequencer.service(now);
        led_1.set_color(color);

        match timing {
            ServiceTiming::Continuous => {
                // Linear transition - maintain frame rate
                delay.delay_ms(FRAME_RATE_MS);
                now += u64::from(FRAME_RATE_MS);
            }
            ServiceTiming::Delay(hold_ms) => {
                // Step transition - delay for the specified time
                delay.delay_ms(hold_ms.get());
                now += u64::from(hold_ms.get());
            }
            ServiceTiming::Forever => {
                // Sequence complete
                break;
            }
        }
    }

    rprintln!("Sequence complete");

    loop {
        cortex_m::asm::wfi();
    }
}
