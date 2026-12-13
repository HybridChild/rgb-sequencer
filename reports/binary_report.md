# rgb-sequencer Memory Footprint Analysis

**Generated:** Sun Dec 13 14:13:26 CET 2026  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Optimization:** `opt-level = "z"`, LTO enabled  
**Cargo arguments:** `--release --no-default-features`

This analysis uses a minimal reference binary to measure the baseline overhead of rgb-sequencer across different ARM Cortex-M targets.

## Target Comparison

| Target | Architecture | .text | .rodata | .data | .bss | Total Flash | Forbidden symbols |
|--------|--------------|-------|---------|-------|------|-------------|-------------------|
| `thumbv6m-none-eabi` | ARMv6-M, Cortex-M0/M0+ (no FPU) | 3456B | 72B | 0B | 0B | **3528B** | 0 |
| `thumbv7em-none-eabihf` | ARMv7E-M, Cortex-M4F/M7 (with FPU) | 2984B | 72B | 0B | 0B | **3056B** | 0 |

---

## thumbv6m-none-eabi (ARMv6-M, Cortex-M0/M0+ (no FPU))

### Binary Size Breakdown

```
   text	   data	    bss	    dec	    hex	filename
   3720	      0	      0	   3720	    e88	minimal


Detailed sections:
minimal  :
section              size        addr
.vector_table         192         0x0
.text                3456        0xc0
.rodata                72       0xe40
.data                   0  0x20000000
.gnu.sgstubs            0       0xea0
.bss                    0  0x20000000
.uninit                 0  0x20000000
.debug_abbrev        2352         0x0
.debug_info         10053         0x0
.debug_aranges        728         0x0
.debug_ranges        2320         0x0
.debug_str          12631         0x0
.comment              154         0x0
.ARM.attributes        50         0x0
.debug_frame         1868         0x0
.debug_line         12031         0x0
.debug_loc            109         0x0
.debug_pubnames       489         0x0
.debug_pubtypes        71         0x0
Total               46576


```

### Forbidden Symbols

```
none
```

### Top 20 Largest Symbols

```
    Analyzing target/thumbv6m-none-eabi/release/minimal

File  .text   Size         Crate Name
0.9%  31.4% 1.1KiB       minimal minimal::test_sequence
0.6%  19.1%   660B rgb_sequencer <rgb_sequencer::sequence::RgbSequence>::evaluate
0.5%  15.6%   538B           std compiler_builtins::mem::memcpy
0.3%  11.3%   390B           std compiler_builtins::int::specialized_div_rem::u32_div_rem
0.2%   5.2%   180B rgb_sequencer <rgb_sequencer::sequencer::RgbSequencer<rgb_sequencer::sequence::RgbSequence<[rgb_sequencer::types::SequenceStep; 4: usize]>>>::peek
0.1%   3.2%   110B           std __aeabi_memcpy8
0.1%   3.1%   108B           std __clzsi2
0.1%   2.1%    74B           std __aeabi_lmul
0.0%   1.6%    54B rgb_sequencer <rgb_sequencer::color::Rgb>::scale
0.0%   1.2%    40B   cortex_m_rt Reset
0.0%   1.1%    38B rgb_sequencer rgb_sequencer::fixed::lerp_channel
0.0%   0.6%    22B           std __aeabi_uread4
0.0%   0.5%    18B           std __udivmodsi4
0.0%   0.5%    16B           std __aeabi_uidivmod
0.0%   0.4%    14B       minimal minimal::__cortex_m_rt_main
0.0%   0.3%    10B           std __aeabi_memcpy
0.0%   0.3%    10B           std __aeabi_uidiv
0.0%   0.2%     8B           std core::option::unwrap_failed
0.0%   0.2%     8B           std core::panicking::panic_bounds_check
0.0%   0.2%     8B           std core::panicking::panic
0.0%   1.3%    44B               And 7 smaller methods. Use -n N to show more.
2.9% 100.0% 3.4KiB               .text section size, the file size is 114.5KiB
```

---

## thumbv7em-none-eabihf (ARMv7E-M, Cortex-M4F/M7 (with FPU))

### Binary Size Breakdown

```
   text	   data	    bss	    dec	    hex	filename
   4080	      0	      0	   4080	    ff0	minimal


Detailed sections:
minimal  :
section             size        addr
.vector_table       1024         0x0
.text               2984       0x400
.rodata               72       0xfa8
.data                  0  0x20000000
.gnu.sgstubs           0      0x1000
.bss                   0  0x20000000
.uninit                0  0x20000000
.debug_abbrev       1062         0x0
.debug_info         6274         0x0
.debug_aranges       440         0x0
.debug_ranges       1352         0x0
.debug_str          6920         0x0
.comment             154         0x0
.ARM.attributes       58         0x0
.debug_frame        1256         0x0
.debug_line         5010         0x0
.debug_loc           109         0x0
.debug_pubnames      702         0x0
.debug_pubtypes       71         0x0
Total              27488


```

### Forbidden Symbols

```
none
```

### Top 20 Largest Symbols

```
    Analyzing target/thumbv7em-none-eabihf/release/minimal

File  .text   Size         Crate Name
1.1%  36.3% 1.1KiB       minimal minimal::test_sequence
0.7%  22.1%   660B           std compiler_builtins::mem::memcpy
0.6%  20.8%   620B rgb_sequencer <rgb_sequencer::sequence::RgbSequence>::evaluate
0.2%   5.9%   176B rgb_sequencer <rgb_sequencer::sequencer::RgbSequencer<rgb_sequencer::sequence::RgbSequence<[rgb_sequencer::types::SequenceStep; 4: usize]>>>::peek
0.2%   5.5%   164B           std __aeabi_memcpy8
0.1%   2.1%    62B   cortex_m_rt Reset
0.1%   1.9%    56B rgb_sequencer <rgb_sequencer::color::Rgb>::scale
0.0%   1.3%    38B rgb_sequencer rgb_sequencer::fixed::lerp_channel
0.0%   0.5%    14B       minimal minimal::__cortex_m_rt_main
0.0%   0.4%    12B           std __aeabi_memcpy
0.0%   0.3%     8B           std core::option::unwrap_failed
0.0%   0.3%     8B           std core::panicking::panic_bounds_check
0.0%   0.3%     8B           std core::panicking::panic
0.0%   0.3%     8B           std core::panicking::panic_fmt
0.0%   0.3%     8B     [Unknown] main
0.0%   0.2%     6B   cortex_m_rt HardFault_
0.0%   0.2%     6B    panic_halt __rustc::rust_begin_unwind
0.0%   0.2%     6B   cortex_m_rt DefaultPreInit
0.0%   0.2%     6B   cortex_m_rt DefaultHandler_
0.0%   0.1%     4B      cortex_m __nop
3.1% 100.0% 2.9KiB               .text section size, the file size is 94.9KiB
```

---


## Interpretation Guide

**Build configuration:** Release build with `opt-level = "z"`, LTO enabled (production-grade size optimization).

### Test Scenario

A 4-step finite sequence (Red → Green → Blue → White), built at run time and owned by its sequencer, with:
- Linear and Step transitions
- `start_color` and `landing_color`
- Finite loop count (3 iterations)
- All API methods exercised: load, load_owned, start, service, peek, pause, resume, restart, stop, state, clear, set_brightness

A 2-step endless sequence (EaseInOut and Linear), built at compile time into a `static` and borrowed by a second sequencer, started and serviced, so the loop-position path is linked, and then sent an action through `handle_action`. The static is in `.rodata`, so `.data` stays at 0 B: the sequence costs no RAM and no start-up copy.

There is no LED: the color and hint each `service()` call returns go to `core::hint::black_box`, so the optimizer cannot discard the evaluation. The clock reading is a `u64` of milliseconds returned through `core::hint::black_box`, so the optimizer cannot evaluate the sequences at compile time. The brightness and the action pass through it too, so the scaling and every action are linked, and so does each sequencer before `service()`, as in a main loop, so the path of every state is linked rather than only the one the calls before it leave.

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
- `RgbSequence::evaluate` - Playback, one copy whatever the sequences' capacities
- `RgbSequencer::service` - State machine and brightness, often inlined into the caller
- `SequenceBuilder` - Construction at run time; a sequence built at compile time adds no code, only its steps in `.rodata`

**Your binary size** = Measured baseline + your implementations + your sequence data:
- Writing the color to your LED: PWM/SPI drivers
- Reading the clock
- Additional sequencers and sequences

