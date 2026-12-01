//! Memory calculator for rgb-sequencer
//!
//! This utility calculates and displays the exact memory footprint of RGB sequences
//! and full RgbSequencer instances with different configurations. Run it to understand
//! the memory implications of your sequence capacity and LED implementation choices.
//!
//! Usage:
//!   cd tools/sizeof-calculator
//!   cargo run --release
//!   cat ../../reports/sizeof_report.md

use rgb_sequencer::{
    LoopCount, Rgb, RgbLed, RgbSequenceBuf, RgbSequencer, SequenceStep, ServiceTiming,
    TransitionStyle,
};
use std::fs::File;
use std::io::Write;
use std::mem::size_of;

// ============================================================================
// Mock LED Types (representing different implementation sizes)
// ============================================================================

// Small LED - minimal GPIO implementation
#[repr(C)]
struct SmallLed {
    _pin_r: u8,
    _pin_g: u8,
    _pin_b: u8,
}

impl RgbLed for SmallLed {
    fn set_color(&mut self, _color: Rgb) {
        // Mock implementation
    }
}

// Medium LED - typical PWM implementation
#[repr(C)]
struct MediumLed {
    _pwm_r: u32,
    _pwm_g: u32,
    _pwm_b: u32,
    _max_duty: u16,
}

impl RgbLed for MediumLed {
    fn set_color(&mut self, _color: Rgb) {
        // Mock implementation
    }
}

// Large LED - complex driver with state
#[repr(C)]
struct LargeLed {
    _pwm_r: u32,
    _pwm_g: u32,
    _pwm_b: u32,
    _max_duty: u16,
    _gamma_table: [u8; 16],
    _calibration: [f32; 3],
}

impl RgbLed for LargeLed {
    fn set_color(&mut self, _color: Rgb) {
        // Mock implementation
    }
}

// ============================================================================
// Report Generation Functions
// ============================================================================

fn write_header(f: &mut File) -> std::io::Result<()> {
    writeln!(f, "# RGB Sequencer Memory Footprint Analysis")?;
    writeln!(f)?;
    writeln!(
        f,
        "**Generated:** {}  ",
        chrono::Local::now().format("%Y-%m-%d %H:%M:%S")
    )?;
    writeln!(
        f,
        "**Architecture:** {}-bit host",
        std::mem::size_of::<usize>() * 8
    )?;
    writeln!(f)?;
    Ok(())
}

fn write_component_sizes(f: &mut File) -> std::io::Result<()> {
    writeln!(f, "## Component Sizes")?;
    writeln!(f)?;
    writeln!(f, "| Component | Size |")?;
    writeln!(f, "|-----------|------|")?;
    writeln!(f, "| `Rgb` | {} B |", size_of::<Rgb>())?;
    writeln!(f, "| `Option<Rgb>` | {} B |", size_of::<Option<Rgb>>())?;
    writeln!(
        f,
        "| `TransitionStyle` | {} B |",
        size_of::<TransitionStyle>()
    )?;
    writeln!(f, "| `LoopCount` | {} B |", size_of::<LoopCount>())?;
    writeln!(f, "| `ServiceTiming` | {} B |", size_of::<ServiceTiming>())?;
    writeln!(f, "| `SequenceStep` | {} B |", size_of::<SequenceStep>())?;
    writeln!(
        f,
        "| Color function pointer | {} B |",
        size_of::<Option<fn(Rgb, u64) -> Rgb>>()
    )?;
    writeln!(
        f,
        "| Timing function pointer | {} B |",
        size_of::<Option<fn(u64) -> ServiceTiming>>()
    )?;
    writeln!(f)?;
    Ok(())
}

fn write_led_sizes(f: &mut File) -> std::io::Result<()> {
    writeln!(f, "## LED Implementation Sizes")?;
    writeln!(f)?;
    writeln!(f, "| Implementation | Size | Description |")?;
    writeln!(f, "|----------------|------|-------------|")?;
    writeln!(
        f,
        "| Small | {} B | Minimal GPIO (3× u8 pins) |",
        size_of::<SmallLed>()
    )?;
    writeln!(
        f,
        "| Medium | {} B | PWM (3× u32 channels + u16 duty) |",
        size_of::<MediumLed>()
    )?;
    writeln!(
        f,
        "| Large | {} B | Complex (PWM + gamma table + calibration) |",
        size_of::<LargeLed>()
    )?;
    writeln!(f)?;
    Ok(())
}

fn write_sequence_row<const N: usize>(f: &mut File) -> std::io::Result<()> {
    let total_size = size_of::<RgbSequenceBuf<N>>();
    let storage_cost = size_of::<SequenceStep>() * N;
    writeln!(
        f,
        "| {} | {} B | {} B | {} B |",
        N,
        total_size,
        storage_cost,
        total_size - storage_cost
    )
}

fn write_sequence_table(f: &mut File) -> std::io::Result<()> {
    writeln!(f, "## Sequence Memory Usage")?;
    writeln!(f)?;
    writeln!(f, "### `RgbSequenceBuf<N>`")?;
    writeln!(f)?;
    writeln!(f, "| Capacity | Total Size | Storage Cost | Overhead |")?;
    writeln!(f, "|----------|------------|--------------|----------|")?;
    write_sequence_row::<4>(f)?;
    write_sequence_row::<8>(f)?;
    write_sequence_row::<16>(f)?;
    write_sequence_row::<32>(f)?;
    write_sequence_row::<64>(f)?;
    writeln!(f)?;
    Ok(())
}

fn write_sequencer_row<L: RgbLed, const N: usize>(f: &mut File) -> std::io::Result<()> {
    let total_size = size_of::<RgbSequencer<L, RgbSequenceBuf<N>>>();
    let sequence_size = size_of::<RgbSequenceBuf<N>>();
    writeln!(
        f,
        "| {} | {} B | {} B | {} B |",
        N,
        total_size,
        sequence_size,
        total_size - sequence_size
    )
}

fn write_sequencer_table<L: RgbLed>(f: &mut File, led_name: &str) -> std::io::Result<()> {
    writeln!(f, "### `RgbSequencer<{}, RgbSequenceBuf<N>>`", led_name)?;
    writeln!(f)?;
    writeln!(
        f,
        "| Capacity | Total Size | Sequence Size | Sequencer OH |"
    )?;
    writeln!(
        f,
        "|----------|------------|---------------|--------------|"
    )?;
    write_sequencer_row::<L, 4>(f)?;
    write_sequencer_row::<L, 8>(f)?;
    write_sequencer_row::<L, 16>(f)?;
    write_sequencer_row::<L, 32>(f)?;
    write_sequencer_row::<L, 64>(f)?;
    writeln!(f)?;
    Ok(())
}

fn main() -> std::io::Result<()> {
    let report_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../reports/sizeof_report.md"
    );

    // Remove old report if it exists
    let _ = std::fs::remove_file(report_path);

    let mut file = File::create(report_path)?;

    println!("Generating memory footprint analysis...");

    // Header and metadata
    write_header(&mut file)?;

    // Component sizes
    write_component_sizes(&mut file)?;
    write_led_sizes(&mut file)?;

    // Sequence table
    write_sequence_table(&mut file)?;

    // Sequencer tables
    writeln!(&mut file, "## Sequencer Memory Usage")?;
    writeln!(&mut file)?;
    writeln!(
        &mut file,
        "Sequencer overhead includes the LED, the playback state with its clock value, the color, epsilon and brightness, and the `Option` around the owned sequence."
    )?;
    writeln!(&mut file)?;
    write_sequencer_table::<SmallLed>(&mut file, "Small")?;
    write_sequencer_table::<MediumLed>(&mut file, "Medium")?;
    write_sequencer_table::<LargeLed>(&mut file, "Large")?;

    // Key insights
    writeln!(&mut file, "## Key Insights")?;
    writeln!(&mut file)?;
    writeln!(
        &mut file,
        "- Sequence overhead is constant regardless of capacity"
    )?;
    writeln!(
        &mut file,
        "- Sequencer adds fixed overhead for LED + state tracking"
    )?;
    writeln!(
        &mut file,
        "- LED implementation size directly affects total sequencer size"
    )?;
    writeln!(&mut file)?;
    writeln!(&mut file, "## Architecture Note")?;
    writeln!(&mut file)?;
    writeln!(
        &mut file,
        "Analysis performed on {}-bit host architecture. Embedded 32-bit targets are smaller wherever a type holds a pointer or `usize` (4 B rather than 8 B), which includes the function pointers and the step count. A `SequenceStep` is the same size on both.",
        std::mem::size_of::<usize>() * 8
    )?;

    println!("✓ Report generated: {}", report_path);
    println!("  View with: cat {}", report_path);

    Ok(())
}
