//! Memory calculator for rgb-sequencer
//!
//! This utility calculates and displays the exact memory footprint of RGB sequences,
//! RgbSequencer instances and commands with different configurations. Run it to
//! understand the memory implications of borrowing or owning sequences, of sequence
//! capacity, and of your LED implementation.
//!
//! Usage:
//!   cd tools/sizeof-calculator
//!   cargo run --release
//!   cat ../../reports/sizeof_report.md

use rgb_sequencer::{
    LoopCount, Rgb, RgbLed, RgbSequence, RgbSequenceBuf, RgbSequencer, SequenceStep,
    SequencerAction, SequencerCommand, ServiceTiming, TransitionStyle,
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
    writeln!(
        f,
        "| `&'static RgbSequence` | {} B |",
        size_of::<&'static RgbSequence>()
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
    writeln!(
        f,
        "A sequence built into a `static` occupies this much flash and no RAM. Function-based sequences have no steps and use `N = 0`."
    )?;
    writeln!(f)?;
    writeln!(f, "| Capacity | Total Size | Storage Cost | Overhead |")?;
    writeln!(f, "|----------|------------|--------------|----------|")?;
    write_sequence_row::<0>(f)?;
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

fn write_borrowing_sequencer_table(f: &mut File) -> std::io::Result<()> {
    writeln!(f, "### `RgbSequencer<L>`, borrowing")?;
    writeln!(f)?;
    writeln!(f, "| LED | Total Size |")?;
    writeln!(f, "|-----|------------|")?;
    writeln!(f, "| Small | {} B |", size_of::<RgbSequencer<SmallLed>>())?;
    writeln!(f, "| Medium | {} B |", size_of::<RgbSequencer<MediumLed>>())?;
    writeln!(f, "| Large | {} B |", size_of::<RgbSequencer<LargeLed>>())?;
    writeln!(f)?;
    Ok(())
}

fn write_action_row<S>(f: &mut File, storage: &str) -> std::io::Result<()> {
    writeln!(
        f,
        "| {} | {} B | {} B |",
        storage,
        size_of::<SequencerAction<S>>(),
        size_of::<SequencerCommand<u8, S>>()
    )
}

fn write_action_table(f: &mut File) -> std::io::Result<()> {
    writeln!(f, "## Command Memory Usage")?;
    writeln!(f)?;
    writeln!(
        f,
        "An action that borrows carries a reference; one for owning sequencers has room for a whole sequence. A command channel holds one per slot."
    )?;
    writeln!(f)?;
    writeln!(
        f,
        "| Storage | `SequencerAction<S>` | `SequencerCommand<u8, S>` |"
    )?;
    writeln!(
        f,
        "|---------|----------------------|---------------------------|"
    )?;
    write_action_row::<rgb_sequencer::NoStorage>(f, "`NoStorage` (borrowing)")?;
    write_action_row::<RgbSequenceBuf<4>>(f, "`RgbSequenceBuf<4>`")?;
    write_action_row::<RgbSequenceBuf<8>>(f, "`RgbSequenceBuf<8>`")?;
    write_action_row::<RgbSequenceBuf<16>>(f, "`RgbSequenceBuf<16>`")?;
    writeln!(f)?;
    Ok(())
}

fn write_sequencer_table<L: RgbLed>(f: &mut File, led_name: &str) -> std::io::Result<()> {
    writeln!(
        f,
        "### `RgbSequencer<{}, RgbSequenceBuf<N>>`, owning",
        led_name
    )?;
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
        "A sequencer that only borrows holds a reference to a `static` sequence. One that owns has room for a sequence of up to `N` steps. Sequencer overhead includes the LED, the playback state with its clock value, the color, epsilon and brightness, and the slot that holds the sequence or the reference."
    )?;
    writeln!(&mut file)?;
    write_borrowing_sequencer_table(&mut file)?;
    write_sequencer_table::<SmallLed>(&mut file, "Small")?;
    write_sequencer_table::<MediumLed>(&mut file, "Medium")?;
    write_sequencer_table::<LargeLed>(&mut file, "Large")?;

    // Command table
    write_action_table(&mut file)?;

    // Key insights
    writeln!(&mut file, "## Key Insights")?;
    writeln!(&mut file)?;
    writeln!(
        &mut file,
        "- A sequence built into a `static` and borrowed costs no RAM; the sequencer and each action hold a reference"
    )?;
    writeln!(
        &mut file,
        "- An owning sequencer, and each action for one, carries a whole sequence of its capacity"
    )?;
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
        "Analysis performed on {}-bit host architecture. Embedded 32-bit targets are smaller wherever a type holds a pointer or `usize` (4 B rather than 8 B), which includes the function pointers, the step count and the `&'static RgbSequence` reference. A `SequenceStep` is the same size on both.",
        std::mem::size_of::<usize>() * 8
    )?;

    println!("✓ Report generated: {}", report_path);
    println!("  View with: cat {}", report_path);

    Ok(())
}
