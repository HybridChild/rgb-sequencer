# rgb-sequencer Memory Footprint Analysis

**Generated:** Tue Dec  1 05:38:28 CET 2026  
**Optimization:** `opt-level = "z"`, LTO enabled
**Cargo arguments:** `--release --no-default-features`

This analysis uses a minimal reference binary to measure the baseline overhead of rgb-sequencer across different ARM Cortex-M targets.

## Target Comparison

| Target | Architecture | .text | .rodata | .data | .bss | Total Flash | Forbidden symbols |
|--------|--------------|-------|---------|-------|------|-------------|-------------------|
| `thumbv6m-none-eabi` | ARMv6-M, Cortex-M0/M0+ (no FPU) | 3256B | 0B | 0B | 0B | **3256B** | 0 |
| `thumbv7em-none-eabihf` | ARMv7E-M, Cortex-M4F/M7 (with FPU) | 2756B | 0B | 0B | 0B | **2756B** | 0 |

---

## thumbv6m-none-eabi (ARMv6-M, Cortex-M0/M0+ (no FPU))

### Binary Size Breakdown

```
   text	   data	    bss	    dec	    hex	filename
   3448	      0	      0	   3448	    d78	minimal


Detailed sections:
minimal  :
section              size        addr
.vector_table         192         0x0
.text                3256        0xc0
.rodata                 0       0xd78
.data                   0  0x20000000
.gnu.sgstubs            0       0xd80
.bss                    0  0x20000000
.uninit                 0  0x20000000
.debug_abbrev        2352         0x0
.debug_info         10060         0x0
.debug_aranges        728         0x0
.debug_ranges        2320         0x0
.debug_str          12631         0x0
.comment              154         0x0
.ARM.attributes        50         0x0
.debug_frame         1924         0x0
.debug_line         12044         0x0
.debug_loc            109         0x0
.debug_pubnames       489         0x0
.debug_pubtypes        71         0x0
Total               46380


```

### Forbidden Symbols

```
none
```

### Top 20 Largest Symbols

```
    Analyzing target/thumbv6m-none-eabi/release/minimal

File  .text   Size         Crate Name
1.3%  45.0% 1.4KiB       minimal minimal::test_sequence
0.5%  16.5%   538B           std compiler_builtins::mem::memcpy
0.3%  12.0%   390B           std compiler_builtins::int::specialized_div_rem::u32_div_rem
0.1%   3.4%   110B           std __aeabi_memcpy8
0.1%   3.3%   108B           std __clzsi2
0.1%   2.3%    76B rgb_sequencer rgb_sequencer::sequence::apply_easing
0.1%   2.3%    74B           std __aeabi_lmul
0.1%   2.0%    66B rgb_sequencer <rgb_sequencer::color::Rgb>::approx_eq
0.1%   2.0%    64B rgb_sequencer <rgb_sequencer::color::Rgb>::lerp
0.0%   1.6%    52B rgb_sequencer rgb_sequencer::fixed::remainder
0.0%   1.6%    52B rgb_sequencer rgb_sequencer::fixed::progress_q15
0.0%   1.2%    40B   cortex_m_rt Reset
0.0%   1.2%    38B rgb_sequencer rgb_sequencer::fixed::lerp_channel
0.0%   0.7%    22B           std __aeabi_uread4
0.0%   0.6%    18B           std __udivmodsi4
0.0%   0.5%    16B           std __aeabi_uidivmod
0.0%   0.4%    14B       minimal minimal::__cortex_m_rt_main
0.0%   0.3%    10B           std __aeabi_memcpy
0.0%   0.3%    10B           std __aeabi_uidiv
0.0%   0.2%     8B           std core::result::unwrap_failed
0.1%   1.8%    60B               And 9 smaller methods. Use -n N to show more.
2.8% 100.0% 3.2KiB               .text section size, the file size is 114.4KiB
```

---

## thumbv7em-none-eabihf (ARMv7E-M, Cortex-M4F/M7 (with FPU))

### Binary Size Breakdown

```
   text	   data	    bss	    dec	    hex	filename
   3780	      0	      0	   3780	    ec4	minimal


Detailed sections:
minimal  :
section             size        addr
.vector_table       1024         0x0
.text               2756       0x400
.rodata                0       0xec4
.data                  0  0x20000000
.gnu.sgstubs           0       0xee0
.bss                   0  0x20000000
.uninit                0  0x20000000
.debug_abbrev       1062         0x0
.debug_info         6281         0x0
.debug_aranges       440         0x0
.debug_ranges       1352         0x0
.debug_str          6920         0x0
.comment             154         0x0
.ARM.attributes       58         0x0
.debug_frame        1316         0x0
.debug_line         5023         0x0
.debug_loc           109         0x0
.debug_pubnames      702         0x0
.debug_pubtypes       71         0x0
Total              27268


```

### Forbidden Symbols

```
none
```

### Top 20 Largest Symbols

```
    Analyzing target/thumbv7em-none-eabihf/release/minimal

File  .text   Size         Crate Name
1.5%  51.2% 1.4KiB       minimal minimal::test_sequence
0.7%  23.9%   660B           std compiler_builtins::mem::memcpy
0.2%   6.0%   164B           std __aeabi_memcpy8
0.1%   2.6%    72B rgb_sequencer rgb_sequencer::sequence::apply_easing
0.1%   2.6%    72B rgb_sequencer <rgb_sequencer::color::Rgb>::lerp
0.1%   2.2%    62B   cortex_m_rt Reset
0.1%   2.2%    60B rgb_sequencer <rgb_sequencer::color::Rgb>::approx_eq
0.0%   1.7%    48B rgb_sequencer rgb_sequencer::fixed::remainder
0.0%   1.7%    48B rgb_sequencer rgb_sequencer::fixed::progress_q15
0.0%   1.4%    38B rgb_sequencer rgb_sequencer::fixed::lerp_channel
0.0%   0.5%    14B       minimal minimal::__cortex_m_rt_main
0.0%   0.4%    12B           std __aeabi_memcpy
0.0%   0.3%     8B           std core::result::unwrap_failed
0.0%   0.3%     8B           std core::option::unwrap_failed
0.0%   0.3%     8B           std core::panicking::panic_bounds_check
0.0%   0.3%     8B           std core::panicking::panic_fmt
0.0%   0.3%     8B     [Unknown] main
0.0%   0.2%     6B   cortex_m_rt HardFault_
0.0%   0.2%     6B    panic_halt __rustc::rust_begin_unwind
0.0%   0.2%     6B   cortex_m_rt DefaultPreInit
0.0%   0.4%    10B               And 2 smaller methods. Use -n N to show more.
2.8% 100.0% 2.7KiB               .text section size, the file size is 94.7KiB
```

---


## Interpretation Guide

**Build configuration:** Release build with `opt-level = "z"`, LTO enabled (production-grade size optimization).

### Test Scenario

A 4-step finite sequence (Red → Green → Blue → White) with:
- Linear and Step transitions
- `start_color` and `landing_color`
- Finite loop count (3 iterations)
- All API methods exercised: load, start, service, pause, resume, restart, state, clear

A 2-step endless sequence (EaseInOut and Linear), started and serviced, so the loop-position path is linked.

The LED is a zero-size stub. The clock reading is a `u64` of milliseconds returned through `core::hint::black_box`, so the optimizer cannot evaluate the sequences at compile time.

### Binary Sections

- **.text**: Executable code (Flash)
- **.rodata**: Constants and string literals (Flash)
- **.data**: Initialized variables (Flash → RAM at startup)
- **.bss**: Zero-initialized variables (RAM only, no Flash cost)

**Total Flash** = .text + .rodata + .data
**Total RAM** = .data + .bss + stack

### Understanding Symbol Analysis

**compiler_builtins symbols** are support routines the compiler emits for operations the target has no instruction for. Expect integer helpers such as `u32_div_rem` and `memcpy`; ARMv6-M carries more of them than ARMv7E-M because it lacks a hardware divide.

**Forbidden symbols** are the 64-bit division helpers (`__aeabi_uldivmod`, `__aeabi_ldivmod`, `u64_div_rem` and their kin) and soft-float routines (`__divsf3`, `__addsf3`, `__aeabi_f*` and their kin). All color math is fixed-point integer arithmetic that fits in 32 bits, and the loop position is computed without a 64-bit divide, so any symbol listed here is a cost the library should not impose. The analysis fails if one is linked.

**rgb_sequencer crate symbols** - Library code:
- `RgbSequencer::service` - Main sequencer logic
- `SequenceBuilder::step` - Sequence construction

**Your binary size** = Measured baseline + your implementations + your sequence data:
- `RgbLed` trait: PWM/SPI drivers
- Reading the clock
- Additional sequencers and sequences

