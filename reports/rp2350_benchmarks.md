# RP2350 Benchmark Results

**Last Updated:** 2026-12-01 16:27:48  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Target:** thumbv8m.main-none-eabihf (Cortex-M33, with FPU)  
**Optimization:** --release

## Results

```
    Finished `release` profile [optimized] target(s) in 0.04s
     Running `probe-rs run --chip RP235x --no-timestamps target/thumbv8m.main-none-eabihf/release/benchmark-rp2350`
     Finished in 0.98s

RGB Sequencer Benchmark
=======================

Platform: RP2350 (Cortex-M33F with FPU)
CPU Frequency: 150 MHz

service() Performance
---------------------
Test Configuration: Time position at last step midpoint

Transition       N=4          N=8          N=16         N=32
Style          cycles/µs    cycles/µs    cycles/µs    cycles/µs
============  ===========  ===========  ===========  ===========
Step             350/2        375/2        429/2        538/3  
Linear           406/2        434/2        488/3        590/3  
EaseIn           408/2        438/2        492/3        600/4  
EaseOut          414/2        444/2        495/3        606/4  
EaseInOut        420/2        444/2        500/3        606/4  

```
