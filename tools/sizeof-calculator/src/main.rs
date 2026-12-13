//! Memory calculator for rgb-sequencer
//!
//! Writes the memory footprint of sequences, sequencers and commands on a 32-bit target to
//! `reports/sizeof_report.md`. It builds the `probe` crate for the target and reads the sizes
//! out of the compiled object, since `size_of` evaluated on the host gives the host's sizes.
//!
//! Usage:
//!   cd tools/sizeof-calculator
//!   cargo run --release
//!   cat ../../reports/sizeof_report.md

use object::read::archive::ArchiveFile;
use object::{Object, ObjectSection, ObjectSymbol};
use rgb_sequencer_sizeof_probe::Sizes;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::Command;

const TARGET: &str = "thumbv6m-none-eabi";
const MANIFEST_DIR: &str = env!("CARGO_MANIFEST_DIR");

// ============================================================================
// Measurement
// ============================================================================

fn cargo() -> Command {
    Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
}

/// Builds the probe for `TARGET` and reads its `SIZES` static out of the rlib
fn measure() -> Result<Sizes, String> {
    let target_dir = format!("{MANIFEST_DIR}/target/probe");
    let status = cargo()
        .args(["build", "--release", "--target", TARGET])
        .args([
            "--manifest-path",
            &format!("{MANIFEST_DIR}/probe/Cargo.toml"),
        ])
        .args(["--target-dir", &target_dir])
        .status()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !status.success() {
        return Err(format!(
            "the probe did not build for {TARGET}; install the target with `rustup target add {TARGET}`"
        ));
    }

    let rlib = format!("{target_dir}/{TARGET}/release/librgb_sequencer_sizeof_probe.rlib");
    let data = std::fs::read(&rlib).map_err(|e| format!("cannot read {rlib}: {e}"))?;
    let archive = ArchiveFile::parse(&*data).map_err(|e| format!("{rlib}: {e}"))?;
    for member in archive.members() {
        let member = member.map_err(|e| format!("{rlib}: {e}"))?;
        let Ok(object) = object::File::parse(member.data(&*data).map_err(|e| e.to_string())?)
        else {
            continue; // The crate metadata is not an object file
        };
        if object.is_64() || !object.is_little_endian() {
            return Err(format!("{TARGET} is not a 32-bit little-endian target"));
        }
        let Some(symbol) = object.symbols().find(|s| s.name() == Ok("SIZES")) else {
            continue;
        };
        let index = symbol.section_index().ok_or("`SIZES` has no section")?;
        let section = object.section_by_index(index).map_err(|e| e.to_string())?;
        let bytes = section.data().map_err(|e| e.to_string())?;
        let start = (symbol.address() - section.address()) as usize;
        let end = start + symbol.size() as usize;
        return Sizes::from_le_bytes(&bytes[start..end])
            .ok_or_else(|| "`SIZES` has an unexpected size".to_string());
    }
    Err(format!("no `SIZES` symbol in {rlib}"))
}

fn toolchain() -> String {
    Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|version| version.trim().to_string())
        .unwrap_or_else(|| "unknown".to_string())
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
    writeln!(f, "**Toolchain:** {}  ", toolchain())?;
    writeln!(f, "**Target:** {TARGET} (32-bit)")?;
    writeln!(f)?;
    Ok(())
}

fn write_component_sizes(f: &mut File, s: &Sizes) -> std::io::Result<()> {
    writeln!(f, "## Component Sizes")?;
    writeln!(f)?;
    writeln!(f, "| Component | Size |")?;
    writeln!(f, "|-----------|------|")?;
    writeln!(f, "| `Rgb` | {} B |", s.rgb)?;
    writeln!(f, "| `Option<Rgb>` | {} B |", s.option_rgb)?;
    writeln!(f, "| `TransitionStyle` | {} B |", s.transition_style)?;
    writeln!(f, "| `LoopCount` | {} B |", s.loop_count)?;
    writeln!(f, "| `ServiceTiming` | {} B |", s.service_timing)?;
    writeln!(f, "| `SequenceStep` | {} B |", s.sequence_step)?;
    writeln!(f, "| Color function pointer | {} B |", s.color_fn)?;
    writeln!(f, "| Timing function pointer | {} B |", s.timing_fn)?;
    writeln!(f, "| `&'static RgbSequence` | {} B |", s.sequence_ref)?;
    writeln!(f)?;
    Ok(())
}

fn write_sequence_table(f: &mut File, s: &Sizes) -> std::io::Result<()> {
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
    for (n, total) in [
        (0, s.buf_0),
        (4, s.buf_4),
        (8, s.buf_8),
        (16, s.buf_16),
        (32, s.buf_32),
        (64, s.buf_64),
    ] {
        let storage = s.sequence_step * n;
        writeln!(
            f,
            "| {n} | {total} B | {storage} B | {} B |",
            total - storage
        )?;
    }
    writeln!(f)?;
    Ok(())
}

fn write_borrowing_sequencer_table(f: &mut File, s: &Sizes) -> std::io::Result<()> {
    writeln!(f, "### `RgbSequencer`, borrowing")?;
    writeln!(f)?;
    writeln!(f, "| Total Size |")?;
    writeln!(f, "|------------|")?;
    writeln!(f, "| {} B |", s.sequencer)?;
    writeln!(f)?;
    Ok(())
}

fn write_sequencer_table(f: &mut File, s: &Sizes) -> std::io::Result<()> {
    writeln!(f, "### `RgbSequencer<RgbSequenceBuf<N>>`, owning")?;
    writeln!(f)?;
    writeln!(
        f,
        "| Capacity | Total Size | Sequence Size | Sequencer OH |"
    )?;
    writeln!(
        f,
        "|----------|------------|---------------|--------------|"
    )?;
    for (n, total, sequence) in [
        (4, s.sequencer_4, s.buf_4),
        (8, s.sequencer_8, s.buf_8),
        (16, s.sequencer_16, s.buf_16),
        (32, s.sequencer_32, s.buf_32),
        (64, s.sequencer_64, s.buf_64),
    ] {
        writeln!(
            f,
            "| {n} | {total} B | {sequence} B | {} B |",
            total - sequence
        )?;
    }
    writeln!(f)?;
    Ok(())
}

fn write_action_table(f: &mut File, s: &Sizes) -> std::io::Result<()> {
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
    for (storage, action, command) in [
        (
            "`NoStorage` (borrowing)",
            s.action_borrowing,
            s.command_borrowing,
        ),
        ("`RgbSequenceBuf<4>`", s.action_4, s.command_4),
        ("`RgbSequenceBuf<8>`", s.action_8, s.command_8),
        ("`RgbSequenceBuf<16>`", s.action_16, s.command_16),
    ] {
        writeln!(f, "| {storage} | {action} B | {command} B |")?;
    }
    writeln!(f)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("Building the probe for {TARGET}...");
    let sizes = measure()?;

    let report_path = Path::new(MANIFEST_DIR).join("../../reports/sizeof_report.md");
    let mut file = File::create(&report_path)?;

    println!("Generating memory footprint analysis...");

    // Header and metadata
    write_header(&mut file)?;

    // Component sizes
    write_component_sizes(&mut file, &sizes)?;

    // Sequence table
    write_sequence_table(&mut file, &sizes)?;

    // Sequencer tables
    writeln!(&mut file, "## Sequencer Memory Usage")?;
    writeln!(&mut file)?;
    writeln!(
        &mut file,
        "A sequencer that only borrows holds a reference to a `static` sequence. One that owns has room for a sequence of up to `N` steps. Sequencer overhead covers the playback state with its clock value, the brightness, and the slot that holds the sequence or the reference."
    )?;
    writeln!(&mut file)?;
    write_borrowing_sequencer_table(&mut file, &sizes)?;
    write_sequencer_table(&mut file, &sizes)?;

    // Command table
    write_action_table(&mut file, &sizes)?;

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
        "- A sequencer adds a fixed overhead for its playback state and brightness"
    )?;
    writeln!(&mut file)?;
    writeln!(&mut file, "## Architecture Note")?;
    writeln!(&mut file)?;
    writeln!(
        &mut file,
        "Sizes are measured by compiling for {TARGET}, where a reference, a function pointer and `usize` take 4 B and a `u64` is aligned to 8 B. A 64-bit host gives every type that holds a pointer or `usize` a larger size."
    )?;

    println!("✓ Report generated: {}", report_path.display());
    println!("  View with: cat {}", report_path.display());

    Ok(())
}
