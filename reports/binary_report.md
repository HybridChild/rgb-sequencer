# rgb-sequencer Memory Footprint Analysis

**Generated:** Tue Dec  1 06:56:41 CET 2026  
**Optimization:** `opt-level = "z"`, LTO enabled
**Cargo arguments:** `--release --no-default-features`

This analysis uses a minimal reference binary to measure the baseline overhead of rgb-sequencer across different ARM Cortex-M targets.

## Target Comparison

| Target | Architecture | .text | .rodata | .data | .bss | Total Flash | Forbidden symbols |
|--------|--------------|-------|---------|-------|------|-------------|-------------------|
| `thumbv6m-none-eabi` | ARMv6-M, Cortex-M0/M0+ (no FPU) | 3024B | 8B | 0B | 0B | **3032B** | 0 |
| `thumbv7em-none-eabihf` | ARMv7E-M, Cortex-M4F/M7 (with FPU) | 2520B | 8B | 0B | 0B | **2528B** | 0 |

---

## thumbv6m-none-eabi (ARMv6-M, Cortex-M0/M0+ (no FPU))

### Binary Size Breakdown

```
   text	   data	    bss	    dec	    hex	filename
   3224	      0	      0	   3224	    c98	minimal


Detailed sections:
minimal  :
section              size        addr
.vector_table         192         0x0
.text                3024        0xc0
.rodata                 8       0xc90
.data                   0  0x20000000
.gnu.sgstubs            0       0xca0
.bss                    0  0x20000000
.uninit                 0  0x20000000
.debug_abbrev        2352         0x0
.debug_info         10053         0x0
.debug_aranges        728         0x0
.debug_ranges        2320         0x0
.debug_str          12631         0x0
.comment              154         0x0
.ARM.attributes        50         0x0
.debug_frame         1832         0x0
.debug_line         12031         0x0
.debug_loc            109         0x0
.debug_pubnames       489         0x0
.debug_pubtypes        71         0x0
Total               46044


```

### Forbidden Symbols

```
none
```

### Top 20 Largest Symbols

```
    Analyzing target/thumbv6m-none-eabi/release/minimal

File  .text   Size         Crate Name
0.7%  27.1%   820B       minimal minimal::test_sequence
0.6%  21.8%   660B rgb_sequencer <rgb_sequencer::sequence::RgbSequence>::evaluate
0.5%  17.8%   538B           std compiler_builtins::mem::memcpy
0.3%  12.9%   390B           std compiler_builtins::int::specialized_div_rem::u32_div_rem
0.1%   3.6%   110B           std __aeabi_memcpy8
0.1%   3.6%   108B           std __clzsi2
0.1%   2.4%    74B           std __aeabi_lmul
0.1%   2.1%    64B rgb_sequencer <rgb_sequencer::color::Rgb>::approx_eq
0.0%   1.3%    40B   cortex_m_rt Reset
0.0%   1.3%    38B rgb_sequencer rgb_sequencer::fixed::lerp_channel
0.0%   0.7%    22B           std __aeabi_uread4
0.0%   0.6%    18B           std __udivmodsi4
0.0%   0.5%    16B           std __aeabi_uidivmod
0.0%   0.5%    14B       minimal minimal::__cortex_m_rt_main
0.0%   0.3%    10B           std __aeabi_memcpy
0.0%   0.3%    10B           std __aeabi_uidiv
0.0%   0.3%     8B           std core::option::unwrap_failed
0.0%   0.3%     8B           std core::panicking::panic_bounds_check
0.0%   0.3%     8B           std core::panicking::panic
0.0%   0.3%     8B           std core::panicking::panic_fmt
0.0%   1.2%    36B               And 6 smaller methods. Use -n N to show more.
2.6% 100.0% 3.0KiB               .text section size, the file size is 113.7KiB
```

---

## thumbv7em-none-eabihf (ARMv7E-M, Cortex-M4F/M7 (with FPU))

### Binary Size Breakdown

```
   text	   data	    bss	    dec	    hex	filename
   3552	      0	      0	   3552	    de0	minimal


Detailed sections:
minimal  :
section             size        addr
.vector_table       1024         0x0
.text               2520       0x400
.rodata                8       0xdd8
.data                  0  0x20000000
.gnu.sgstubs           0       0xde0
.bss                   0  0x20000000
.uninit                0  0x20000000
.debug_abbrev       1062         0x0
.debug_info         6274         0x0
.debug_aranges       440         0x0
.debug_ranges       1352         0x0
.debug_str          6920         0x0
.comment             154         0x0
.ARM.attributes       58         0x0
.debug_frame        1220         0x0
.debug_line         5010         0x0
.debug_loc           109         0x0
.debug_pubnames      702         0x0
.debug_pubtypes       71         0x0
Total              26924


```

### Forbidden Symbols

```
none
```

### Top 20 Largest Symbols

```
    Analyzing target/thumbv7em-none-eabihf/release/minimal

File  .text   Size         Crate Name
0.8%  31.6%   796B       minimal minimal::test_sequence
0.7%  26.2%   660B           std compiler_builtins::mem::memcpy
0.6%  24.6%   620B rgb_sequencer <rgb_sequencer::sequence::RgbSequence>::evaluate
0.2%   6.5%   164B           std __aeabi_memcpy8
0.1%   2.5%    62B   cortex_m_rt Reset
0.1%   2.3%    58B rgb_sequencer <rgb_sequencer::color::Rgb>::approx_eq
0.0%   1.5%    38B rgb_sequencer rgb_sequencer::fixed::lerp_channel
0.0%   0.6%    14B       minimal minimal::__cortex_m_rt_main
0.0%   0.5%    12B           std __aeabi_memcpy
0.0%   0.3%     8B           std core::option::unwrap_failed
0.0%   0.3%     8B           std core::panicking::panic_bounds_check
0.0%   0.3%     8B           std core::panicking::panic
0.0%   0.3%     8B           std core::panicking::panic_fmt
0.0%   0.3%     8B     [Unknown] main
0.0%   0.2%     6B   cortex_m_rt HardFault_
0.0%   0.2%     6B    panic_halt __rustc::rust_begin_unwind
0.0%   0.2%     6B   cortex_m_rt DefaultPreInit
0.0%   0.2%     6B   cortex_m_rt DefaultHandler_
0.0%   0.2%     4B      cortex_m __nop
2.6% 100.0% 2.5KiB               .text section size, the file size is 94.0KiB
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

