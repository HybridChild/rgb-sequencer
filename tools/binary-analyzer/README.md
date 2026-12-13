# Binary Analyzer

Builds a reference firmware for `thumbv6m-none-eabi` (Cortex-M0/M0+) and `thumbv7em-none-eabihf` (Cortex-M4F/M7) with `opt-level = "z"` and LTO, and writes its section sizes and largest symbols to `reports/binary_report.md`. It exits non-zero if either build links a forbidden symbol, which makes it a CI check. Arguments are passed to cargo.

```bash
cd tools/binary-analyzer
./analyze.sh
```

## The Reference Firmware

`minimal/` links what an application's main loop links, and no more:

- A 4-step finite sequence with `Linear` and `Step` transitions, a `start_color`, a `landing_color` and three loops, built at run time and owned by its sequencer, which goes through every control call, `peek` and `set_brightness`.
- A 2-step endless sequence built into a `static` and borrowed by a second sequencer, so the loop-position path is linked, and sent an action through `handle_action`.
- `core::hint::black_box` hides the clock reading, the brightness, the action and each sequencer's state from the optimizer, so the path of every state is linked. It also takes the color and hint each `service()` returns, so evaluation is kept and no LED driver is counted.

The result is the library's baseline. An application adds its LED driver, its clock and its own sequences.

## Forbidden Symbols

The 64-bit division helpers (`__aeabi_uldivmod`, `u64_div_rem` and their kin) and the soft-float routines (`__divsf3`, `__aeabi_f*` and their kin), matched by `FORBIDDEN_SYMBOLS` in `analyze.sh`. A 64-bit divide alone costs about 900 B on ARMv6-M; [docs/DESIGN.md](../../docs/DESIGN.md#arithmetic) says how the library avoids both.

ARMv6-M has no hardware divide, so its build carries 32-bit division helpers such as `u32_div_rem` that the ARMv7E-M build does not. Those are expected.
