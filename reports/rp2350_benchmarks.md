# RP2350 Benchmark Results

**Last Updated:** 2026-11-30 21:18:24  
**Toolchain:** rustc 1.100.0 (0ef1bc386 2026-11-09)  
**Target:** thumbv8m.main-none-eabihf (Cortex-M33, with FPU)  
**Optimization:** --release

## Results

```
   Compiling benchmark-rp2350 v0.1.0 (/Users/edn/Workbench/rgb-sequencer/tools/benchmark/rp2350)
    Finished `release` profile [optimized] target(s) in 0.84s
     Running `probe-rs run --chip RP235x --no-timestamps target/thumbv8m.main-none-eabihf/release/benchmark-rp2350`
     Finished in 1.15s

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
Step             391/2        419/2        474/3        581/3  
Linear           450/3        478/3        534/3        640/4  
EaseIn           456/3        485/3        540/3        648/4  
EaseOut          456/3        499/3        540/3        650/4  
EaseInOut        462/3        492/3        543/3        654/4  

```
