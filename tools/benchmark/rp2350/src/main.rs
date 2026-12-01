#![no_std]
#![no_main]

mod bench;

use core::hint::black_box;
use rp235x_hal::entry;
use rp235x_hal::{Clock, clocks::init_clocks_and_plls, pac, watchdog::Watchdog};
use rtt_target::ChannelMode;

use panic_rtt_target as _;
use rtt_target::rprintln;

use bench::{
    BENCH_ITERATIONS, BenchLed, HardwareTimer, RpTimer, WARMUP_ITERATIONS, cycles_to_micros,
};

use rgb_sequencer::{LoopCount, RgbSequenceBuf, RgbSequencer, SequenceBuilder, TransitionStyle};

// RP2350 boot block - required for the chip to boot
#[unsafe(link_section = ".start_block")]
#[used]
pub static IMAGE_DEF: rp235x_hal::block::ImageDef = rp235x_hal::block::ImageDef::secure_exe();

// Crystal frequency for RP2350 (12 MHz)
const XOSC_CRYSTAL_FREQ: u32 = 12_000_000;

const STEP_DURATION_MS: u32 = 1000;

#[entry]
fn main() -> ! {
    rtt_target::rtt_init_print!(ChannelMode::NoBlockSkip);

    rprintln!("");
    rprintln!("RGB Sequencer Benchmark");
    rprintln!("=======================");
    rprintln!("");

    // Get peripherals
    let mut pac = pac::Peripherals::take().unwrap();

    let mut watchdog = Watchdog::new(pac.WATCHDOG);
    let clocks = init_clocks_and_plls(
        XOSC_CRYSTAL_FREQ,
        pac.XOSC,
        pac.CLOCKS,
        pac.PLL_SYS,
        pac.PLL_USB,
        &mut pac.RESETS,
        &mut watchdog,
    )
    .ok()
    .unwrap();

    let cpu_freq_hz = clocks.system_clock.freq().to_Hz();
    let timer = rp235x_hal::Timer::new_timer0(pac.TIMER0, &mut pac.RESETS, &clocks);
    let timer_freq_hz = RpTimer::calibrate(&timer, cpu_freq_hz);

    rprintln!("Platform: RP2350 (Cortex-M33F with FPU)");
    rprintln!("CPU Frequency: {} MHz", cpu_freq_hz / 1_000_000);
    rprintln!("");
    rprintln!("service() Performance");
    rprintln!("---------------------");
    rprintln!("Test Configuration: Time position at last step midpoint");
    rprintln!("");
    rprintln!("Transition       N=4          N=8          N=16         N=32");
    rprintln!("Style          cycles/µs    cycles/µs    cycles/µs    cycles/µs");
    rprintln!("============  ===========  ===========  ===========  ===========");

    fn bench_capacity<const N: usize>(
        transition: TransitionStyle,
        timer_freq_hz: u32,
        cpu_freq_hz: u32,
    ) -> u32 {
        let led = BenchLed::new();
        let mut sequencer = RgbSequencer::<BenchLed, RgbSequenceBuf<N>>::with_storage(led);
        let mut builder = SequenceBuilder::<N>::new();

        for i in 0..N {
            // Spread hues evenly around the wheel; u16 spans the full circle.
            let hue = (i as u32 * 65536 / N as u32) as u16;
            let color = rgb_sequencer::colors::hue(hue);
            builder = builder.step(color, STEP_DURATION_MS, transition);
        }

        let sequence = builder.loop_count(LoopCount::Infinite).build().unwrap();
        sequencer.load_owned_and_start(sequence, 0).unwrap();

        let last_step_midpoint =
            ((N - 1) as u64) * u64::from(STEP_DURATION_MS) + u64::from(STEP_DURATION_MS / 2);

        let mut samples = [0u32; BENCH_ITERATIONS as usize];
        for _ in 0..WARMUP_ITERATIONS {
            let _ = black_box(sequencer.service(black_box(last_step_midpoint)));
        }
        for sample in &mut samples {
            let now = black_box(last_step_midpoint);
            let timer = RpTimer::start(timer_freq_hz);
            let _ = black_box(sequencer.service(now));
            *sample = timer.elapsed_cycles(cpu_freq_hz);
        }

        let sum: u64 = samples.iter().map(|&x| x as u64).sum();
        (sum / samples.len() as u64) as u32
    }

    fn bench_row(name: &str, transition: TransitionStyle, timer_freq_hz: u32, cpu_freq_hz: u32) {
        let n4 = bench_capacity::<4>(transition, timer_freq_hz, cpu_freq_hz);
        let n8 = bench_capacity::<8>(transition, timer_freq_hz, cpu_freq_hz);
        let n16 = bench_capacity::<16>(transition, timer_freq_hz, cpu_freq_hz);
        let n32 = bench_capacity::<32>(transition, timer_freq_hz, cpu_freq_hz);

        let n4_us = cycles_to_micros(n4, cpu_freq_hz);
        let n8_us = cycles_to_micros(n8, cpu_freq_hz);
        let n16_us = cycles_to_micros(n16, cpu_freq_hz);
        let n32_us = cycles_to_micros(n32, cpu_freq_hz);

        rprintln!(
            "{:<12}    {:>4}/{:<4}    {:>4}/{:<4}   {:>5}/{:<3}    {:>5}/{:<3}",
            name,
            n4,
            n4_us,
            n8,
            n8_us,
            n16,
            n16_us,
            n32,
            n32_us
        );
    }

    bench_row("Step", TransitionStyle::Step, timer_freq_hz, cpu_freq_hz);
    bench_row(
        "Linear",
        TransitionStyle::Linear,
        timer_freq_hz,
        cpu_freq_hz,
    );
    bench_row(
        "EaseIn",
        TransitionStyle::EaseIn,
        timer_freq_hz,
        cpu_freq_hz,
    );
    bench_row(
        "EaseOut",
        TransitionStyle::EaseOut,
        timer_freq_hz,
        cpu_freq_hz,
    );
    bench_row(
        "EaseInOut",
        TransitionStyle::EaseInOut,
        timer_freq_hz,
        cpu_freq_hz,
    );

    rprintln!("");
    rprintln!("Benchmark complete.");

    loop {
        cortex_m::asm::wfi();
    }
}
