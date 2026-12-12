# Memory Footprint Analysis

This directory contains tools for analyzing the memory footprint of the **rgb-sequencer** library on embedded ARM Cortex-M targets.

## Quick Start

```bash
cd tools/binary-analyzer
./analyze.sh
cat ../../reports/binary_report.md
```

This builds a minimal reference binary for multiple ARM Cortex-M targets and generates a comparative size report. The script exits non-zero if either binary links a forbidden symbol, which makes it a CI check. Arguments are passed to cargo.

## What Gets Analyzed

The analysis uses `minimal/` - a bare-bones embedded binary with:

- **A 4-step finite sequence**: Red → Green → Blue → White with Linear and Step transitions, built at run time and owned by its sequencer
- **All features exercised**: `start_color`, `landing_color`, finite loop count
- **API methods exercised**: `load`, `load_owned`, `start`, `service`, `peek`, `pause`, `resume`, `restart`, `stop`, `state`, `clear`, `set_brightness`, `handle_action`
- **A 2-step endless sequence**, built at compile time into a `static`, borrowed by a second sequencer and serviced so the loop-position path is linked
- **An opaque clock**: each `now` is a `u64` of milliseconds passed through `core::hint::black_box`, so LTO cannot evaluate the sequences at compile time
- **Opaque inputs and state**: the brightness and the action given to `handle_action` pass through `core::hint::black_box`, so the scaling and every action are linked, and so does each sequencer before `service()`, as in a main loop, so the path of every state is linked
- **No LED**: the color and hint each `service()` call returns go to `core::hint::black_box`, so evaluation is kept and no driver code is counted
- **Multiple targets**: `thumbv6m-none-eabi` (Cortex-M0/M0+) and `thumbv7em-none-eabihf` (Cortex-M4F/M7)
- **Production optimization**: `opt-level = "z"` with LTO enabled

## Reading the Report

The generated `reports/binary_report.md` contains:

1. **Target Comparison Table** - Side-by-side Flash/RAM usage and forbidden-symbol count for Cortex-M0 vs Cortex-M4F
2. **Per-Target Analysis**:
- Binary size breakdown (.text, .rodata, .data, .bss)
- Forbidden symbols: 64-bit division helpers and soft-float routines found in the binary
- Top 20 largest symbols showing what contributes to Flash usage
3. **Interpretation Guide**:
- Test scenario description
- Binary section meanings
- Symbol analysis guide
- How to estimate your application's total size

### Key Insights from the Report

- **Architecture comparison**: Cortex-M0/M0+ (ARMv6-M) vs Cortex-M4F/M7 (ARMv7E-M)
- **Symbol analysis**: Identifies library code (`RgbSequencer::service`) vs compiler support routines (`u32_div_rem`, `memcpy`, etc.)
- **Baseline cost**: Minimum library overhead with production optimization

## Understanding Your Total Cost

The analysis measures **rgb-sequencer's baseline overhead**, with no LED driver and no clock. Your actual binary will include:

**Measured baseline** (from `reports/binary_report.md`)
- Library code (sequencer logic, builder)
- Integer division support routines
- Minimal test sequence

**Your additions** (not measured):
- Writing the color to your LED: PWM/SPI drivers
- Reading the clock: your platform's timer or time driver
- Your sequence data: Additional sequencers and sequences

## Forbidden Symbols

The library links no 64-bit division helper (`__aeabi_uldivmod`, `__aeabi_ldivmod`, `u64_div_rem` and their kin) and no soft-float routine (`__divsf3`, `__addsf3`, `__mulsf3`, `__aeabi_f*` and their kin) on any target. All color math is fixed-point integer arithmetic whose intermediates fit in 32 bits, and the loop position of an endless sequence is a 32-bit long division over the 64-bit elapsed time. A 64-bit divide alone costs about 900 B on ARMv6-M, so the analysis fails if one appears.

The two targets are compared because ARMv6-M lacks instructions ARMv7E-M has (notably hardware divide), so the non-FPU build carries 32-bit division support routines the other does not.

To minimize overhead:
- Build constant sequences into `static`s and borrow them: they cost flash for their steps, no RAM and no build code
- Size the storage `N` of an owning sequencer to the longest sequence it is given, since `N` dominates its RAM
- Choose transition styles for their appearance; they are not a meaningful size or speed lever
