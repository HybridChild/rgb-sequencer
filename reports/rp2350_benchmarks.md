# RP2350 Benchmark Results

**Last Updated:** 2026-12-12 11:49:53  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Target:** thumbv8m.main-none-eabihf (Cortex-M33, with FPU)  
**Optimization:** --release

## Results

```
    Finished `release` profile [optimized] target(s) in 0.05s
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
Step             333/2        362/2        413/2        524/3  
Linear           390/2        420/2        468/3        582/3  
EaseIn           400/2        420/2        476/3        588/3  
EaseOut          399/2        426/2        479/3        590/3  
EaseInOut        402/2        432/2        483/3        594/3  

```
