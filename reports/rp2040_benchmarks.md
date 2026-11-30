# RP2040 Benchmark Results

**Last Updated:** 2026-11-30 21:15:43  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  
**Optimization:** --release

## Results

```
    Finished `release` profile [optimized] target(s) in 0.09s
     Running `probe-rs run --chip RP2040 --no-timestamps target/thumbv6m-none-eabi/release/benchmark-rp2040`
     Finished in 1.12s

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
Step             595/4        650/5        738/5        915/7  
Linear           745/5        799/6        889/7       1065/8  
EaseIn           750/6        804/6        892/7       1065/8  
EaseOut          750/6        808/6        895/7       1072/8  
EaseInOut        750/6        811/6        899/7       1075/8  

```
