# RP2040 Benchmark Results

**Last Updated:** 2026-12-01 16:29:47  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Target:** thumbv6m-none-eabi (Cortex-M0+, no FPU)  
**Optimization:** --release

## Results

```
    Finished `release` profile [optimized] target(s) in 0.02s
     Running `probe-rs run --chip RP2040 --no-timestamps target/thumbv6m-none-eabi/release/benchmark-rp2040`
     Finished in 0.99s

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
Step             582/4        619/4        720/5        899/7  
Linear           725/5        759/6        859/6       1035/8  
EaseIn           725/5        764/6        864/6       1040/8  
EaseOut          731/5        768/6        868/6       1046/8  
EaseInOut        736/5        773/6        873/6       1051/8  

```
