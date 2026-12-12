# RP2040 Benchmark Results

**Last Updated:** 2026-12-12 11:48:02  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  
**Optimization:** --release

## Results

```
    Finished `release` profile [optimized] target(s) in 0.03s
     Running `probe-rs run --chip RP2040 --no-timestamps target/thumbv6m-none-eabi/release/benchmark-rp2040`
     Finished in 0.98s

RGB Sequencer Benchmark
=======================

Platform: RP2040 (Cortex-M0+ without FPU)
CPU Frequency: 125 MHz

service() Performance
---------------------
Test Configuration: Time position at last step midpoint

Transition       N=4          N=8          N=16         N=32
Style          cycles/µs    cycles/µs    cycles/µs    cycles/µs
============  ===========  ===========  ===========  ===========
Step             557/4        606/4        695/5        872/6  
Linear           699/5        745/5        835/6       1010/8  
EaseIn           704/5        750/6        840/6       1015/8  
EaseOut          708/5        755/6        844/6       1019/8  
EaseInOut        713/5        760/6        849/6       1024/8  

```
