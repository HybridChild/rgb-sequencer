# Design

**rgb-sequencer** animates single RGB LEDs from embedded Rust. It is a `no_std` crate with no heap, no floating point and no `unsafe`.

This document holds the reasons that span several declarations. A reason that governs a single declaration is in that declaration's rustdoc, and how the API is used is in [FEATURES.md](FEATURES.md).

Part 1 describes the animation mechanism, which most decisions follow from. Part 2 gives the decisions involved in building it as a `no_std` Rust crate.

## Contents

- [Part 1: The mechanism](#part-1-the-mechanism)
  - [What this is](#what-this-is)
  - [The building blocks](#the-building-blocks)
  - [The core idea](#the-core-idea)
  - [The timeline](#the-timeline)
  - [Non-goals](#non-goals)
- [Part 2: The decisions](#part-2-the-decisions)
  - [Sequences in Rust](#sequences-in-rust)
  - [Time](#time)
  - [The sequencer](#the-sequencer)
  - [Output](#output)
  - [Color](#color)
  - [Arithmetic](#arithmetic)

## Part 1: The mechanism

### What this is

You describe an animation once, as a list of colors and durations or as a function of time. The library works out the color the LED should show at any moment and returns it, with a hint for when to ask again. Your code writes the color to the LED.

The library never reads a clock, never allocates and never touches hardware. Time goes in as a number and the color comes out as a number. A host test passes whatever times it likes and checks the colors, and a firmware passes a hardware timer's reading and writes the colors to its LED. The library sees only the numbers, so a test runs exactly the code the device runs.

### The building blocks

**`Rgb`** is a color: three `u16` channels running 0 to 65535. It knows nothing about time or hardware.

**`RgbSequence`** is the description: either a list of steps and a loop count, or a pair of functions with a base color. Given elapsed time, it returns a color and a timing hint. It holds no state and knows nothing of clocks, LEDs or brightness. `RgbSequenceBuf<N>` is the same description with room for `N` steps, which is what a builder produces and what a `static` holds.

**`RgbSequencer`** is one LED's playback. It borrows or owns the loaded sequence, and holds the lifecycle state, the origin or paused position, and a brightness. It turns a clock reading into elapsed time, asks the sequence, and returns the answer scaled by its brightness. It holds no LED, so it is plain data.

```mermaid
flowchart LR
    app[Your loop]
    sequencer["<b>RgbSequencer</b><br/>origin / position<br/>brightness"]
    sequence["<b>RgbSequence</b>"]
    hardware[Your hardware]

    app -- now --> sequencer
    sequencer -- elapsed --> sequence
    sequence -- color, timing hint --> sequencer
    sequencer -- Rgb, ServiceTiming --> app
    app -- Rgb, converted --> hardware
```

Your loop converts the color into what the hardware takes, such as a PWM duty, a WS2812 byte or a driver chip's register, and writes it.

### The core idea

#### A sequence is a lookup table

A sequence describes color against a timeline. You can point at any place on the timeline and ask what color is there and how long it stays that color, and the answer depends only on where you point. Here is a sequence of three steps, 1000 ms in all:

```text
  [0] RED, 400ms, Linear   [1] RED, 300ms, Step   [2] BLACK, 300ms, Linear

  0 ms                    400 ms              700 ms                1000 ms
  |------------------------|-------------------|---------------------|
  [ black ──► red         ][ red              ][ red ──► black      ]
              ^                      ^
            200 ms                 550 ms
     halfway, black to red     red, and it stays red for 150 ms more
```

Step 0 fades in from black because the sequence ends on black, as [Loops](#loops) explains.

#### Elapsed time and the origin

When playback starts, the sequencer records the clock reading as its origin. From then on it turns each clock reading, `now`, into elapsed time, so the color at `now` is the sequence's color at `now − origin`. The origin is the sequencer's only time state while running, and while paused it keeps the position playback resumes from instead:

```text
  // Action
  start(now)   :  origin = now
  pause(now)   :  position = now − origin
  resume(now)  :  origin = now − position

  // State
  Running      :  elapsed = now − origin
  Paused       :  elapsed = position
```

That is all "running" and "paused" mean as far as time goes.

#### What follows from it

The table holds no state and the origin is the only time the sequencer keeps, so the color at any moment depends on nothing but the clock reading:

- **Animation cannot drift.** A late `service()` shows the color for the time it is called. Lateness delays that one frame and nothing after it.
- **Sequencers stay exactly in sync.** Two sequencers started with the same clock reading share the same origin, so at any clock reading they are at the same point of their sequences, and will never drift however often each is serviced.
- **Pause and resume are an origin shift.** Resuming shifts the origin forward by the length of the pause, so playback carries on exactly where it stopped.
- **Timing hints come from the table.** The whole timeline is known in advance, so the lookup that finds a color also finds when it next changes. At 550 ms above, red holds for another 150 ms, and the library can say so.

### The timeline

#### A step is a destination

A step names a color, how long it takes to get there, and how to approach it. `Step` jumps there at once and holds it. `Linear` fades there evenly, and `EaseIn`, `EaseOut` and `EaseInOut` fade there along a curve. A transition therefore belongs to the step it enters, and every fade starts from the color the previous step ended on, whatever that step's own transition was.

A step covers the timeline from its start up to, but not including, its end. A fade's progress is the time into the step over its duration, eased by the step's curve, and each channel moves that fraction of the way from the previous color to the step's color. The step's color is reached exactly at its end, which is the first instant of whatever comes next.

A zero-duration `Step` takes up no time, so the LED never shows it, but it still sets the color the next fade starts from. It is a waypoint:

```text
  [0] YELLOW, 0 ms, Step     [1] BLACK, 1000 ms, Linear

   0 ms                                               1000 ms
  | |--------------------------------------------------|
  [][ yellow ───────────────────────────────► black   ][ yellow ──► …
```

A fade of zero duration would have nothing to interpolate, so only a `Step` may take no time.

#### Loops

A loop lasts the sum of the step durations.

**An endless sequence (`LoopCount::Infinite`) is a ring.** Elapsed time folds into the loop: 2400 ms into a 1000 ms loop is position 400 ms. Because the timeline joins up, step 0's predecessor is the last step, and step 0 fades in from the last step's color.

**A finite sequence is a line** of `count` loops laid end to end. Inside the line the loops join up as a ring's do. At `loop × count` the sequence is complete, and from then on it holds its final color.

#### Two kinds of sequence

A step-based sequence describes waypoints. Anything computed, such as a sine breathe, a candle flicker or a procedural pattern, is a function-based sequence instead: a pair of functions, one mapping a base color and elapsed time to a color, the other mapping elapsed time to a timing hint. This is the one place to plug in behavior of your own.

Both kinds answer the same question in the same shape, what color at this elapsed time and when to ask again, so the sequencer cannot tell them apart. A function-based sequence gets drift-free lookup, pause and resume, and brightness for free, and its timing function can let a device sleep exactly as a step-based one does. It is complete when its timing function returns `Forever`.

### Non-goals

- **Strips.** A sequencer drives one LED, not an addressable strip.
- **Gamma and color-space conversion.** Colors are interpolated as given.
- **Blending between sequencers.** Each LED shows exactly one sequence.
- **Playlists or chaining.** One sequence is loaded at a time, and what plays next is the application's decision.
- **Per-sequencer clocks.** Every sequencer is handed the application's clock reading.
- **Output formats beyond `to_u8`.** Channel order, bit packing and wire protocols belong to the application.

## Part 2: The decisions

### Sequences in Rust

**A sequence is one struct in two forms.** `RgbSequenceBuf<N>` holds up to `N` steps in an array, and `RgbSequence` is the same struct with the capacity erased, as `[T]` is to `[T; N]`. Everything that plays a sequence takes `&RgbSequence`, so evaluation is compiled once, and capacity is chosen per sequence: a two-step blink reserves two steps, and a function-based sequence uses `N = 0`.

**Every builder method is a `const fn`**, so a constant sequence is a `static` in flash and no code runs at start-up to build it. It is a `static` rather than a `const` so that it is one object however many sequencers load it. `?` is not available in a `const fn`, so `step()` cannot fail and `build()` checks every rule at the end. `build_const()` panics on a broken rule, and a panic during constant evaluation is a compile error that names the rule.

**A sequencer borrows a `static` and owns a sequence built at run time.** A sequence built at run time cannot usefully be borrowed, because the borrow checker would forbid changing it for as long as the sequencer lives. The sequencer's storage type parameter says how much room it keeps to own one, and the default, `NoStorage`, is uninhabited, so a sequencer that only borrows pays for no slot. Borrowed sequences are `&'static`, which keeps every type in the crate free of lifetime parameters; whatever a shorter borrow could serve, owning serves equally well.

**A function-based sequence holds `fn` pointers**, not closures or `Fn` generics. It stays plain data that can be written in a `static`, and neither `RgbSequence` nor `RgbSequencer` gains a type parameter. Any state its functions need belongs to the application.

**The step search is linear.** Each step costs about 11 cycles on RP2040, and LED animations use few steps, while a binary search would need a table of start times in every sequence. An animation that needs dozens of waypoints is likely better written as a function.

### Time

**A clock reading is a `u64` of milliseconds, passed in as `now`.**

- A 64-bit millisecond count never wraps in a device's lifetime, and Rust's embedded time drivers already hand out 64-bit time.
- One reading per frame shows every LED serviced in that frame at the same instant.
- The sequencer holds no clock, so it has no lifetime and can live in a `static`, and tests pass plain numbers.
- Milliseconds are fine enough: a frame at 60 fps lasts about 17 ms.

**Durations are `u32` milliseconds, and a loop lasts at most 2^31 ms (24.8 days).** The loop position is found by long division (see [arithmetic](#arithmetic)), which doubles a remainder below the loop length, and that fits a `u32` only up to 2^31. `build()` enforces the limit.

**Clock arithmetic is wrapping**, so no value of `now` can make a call panic. A misbehaving clock has an exact effect instead:

- A clock that steps back moves the animation back by as much, unless that takes `now` behind the origin. Elapsed time then wraps to just under 2^64: a finite sequence completes at once, and an endless one shows an unrelated point of its loop until the clock passes the origin again.
- A 32-bit counter widened to `u64` steps back by 2^32 ms each time it wraps, every 49.7 days, which is the case above. Keep the counter 64 bits wide, extending it in the timer interrupt.
- A paused sequencer is unaffected, because it holds a position rather than an origin.

**Never make time generic.** A trait for instants and durations looks portable, but every evaluation is in integer milliseconds, so the trait only adds a conversion: a 64-bit division per step for any tick that is not a millisecond, and a linked 64-bit divide whatever the clock. A `const fn` cannot call a trait method, so no sequence could be a `static`, and the orphan rule would make every platform wrap its time type in a newtype.

**Never store a clock in the sequencer.** Two `start()` calls a few cycles apart would get different origins, tests would need a mock clock, and the stored reference would give the sequencer a lifetime.

**Units are bare integers with `_ms` names**, such as `duration_ms` and `elapsed_ms()`. A `Millis` newtype would make every call site wrap its reading, to guard against a mistake that shows on the first frame.

### The sequencer

**The state carries its time.** The private `Playback` enum holds `Running { origin }`, `Paused { position }` and `Complete { position }` alongside `Idle` and `Loaded`: [the origin and position](#elapsed-time-and-the-origin) of Part 1 as a Rust type. No field is stale in any state, and a running sequencer has an origin by construction.

**Completion follows the hint.** `service()` moves a running sequencer to `Complete` when the sequence's hint is `Forever`, which a finite step-based sequence returns from `loop × count` onwards and a function-based one when its timing function does. The sequencer keeps that call's elapsed time as its position, so every later call returns the color the finishing call did. The position marks where completion was seen, not a point playback can resume from, so `elapsed_ms(now)` and `current_position(now)` return `None` once complete.

**The hint is a schedule, not a status.** `ServiceTiming` only says when to call again. Completion is read with `state()`, since a paused sequencer reports `Forever` too. The variants are ordered by urgency, so the hint for several LEDs is the `min` of theirs.

**Brightness is per sequencer.** A sequencer is one physical output, and one knob per output is how people think about dimming, while the sequence stays a description that sequencers at different brightness share. It is a `u16` factor, because 16 bits keep dimming smooth at the bottom of the range, where an 8-bit factor would move 257 channel counts at a time.

### Output

**The sequencer returns the color, and the application writes it.** Converting to the LED's format, skipping writes, batching, awaiting and handling bus errors all belong to the code that knows what a write costs.

**Never let the sequencer own the LED.** A trait for the LED, held by the sequencer, looks like the natural abstraction, and it is a trap:

- Every LED type makes a different sequencer type, so sequencers for different LEDs no longer share an array.
- A method that returns nothing cannot be awaited or report a bus error.
- One write per sequencer cannot put several LEDs into one bus transaction.
- The sequencer would decide which writes to skip without knowing what a write costs.
- A sequencer holding pins is not plain data, so it cannot be `Copy` or a `const`.

### Color

**Channels are `u16`.** A normalized `0..=65535` range keeps the library independent of hardware: PWM of any depth converts with a multiply and a shift, and an 8-bit driver takes the high byte. Sixteen bits also leave room to interpolate, so slow fades show no banding even on 12- and 16-bit PWM.

- **Never narrow channels to `u8`.** 8-bit interpolation bands visibly on slow fades and at low brightness.
- **Never add an `f32` color path**, even for FPU targets. Software float costs a Cortex-M0 about 1.6 KB of flash, measurement shows no gain on FPU targets, and a second color system puts `cfg` in every public signature.
- **Never add gamma conversion.** Fades interpolate the channel values as given. A fade in linear light would look more even, but it costs a linearize and a re-encode per channel per frame and builds one transfer curve into every LED. An LED that needs correcting is corrected where the application writes its color.

### Arithmetic

**Integer only.** `src/` has no floating point, so no soft-float helper is linked on any target. A function-based sequence's color function may still use `f32`; that cost is the user's to choose.

**Every intermediate fits in 32 bits**, apart from additions, subtractions and comparisons on clock values. A 64-bit divide links about 900 B, so the library uses none: the loop position is a long division in base 2 that is exact and costs the same at any uptime.

**Two scales, never unified.** `FULL` = 65535 scales channel values and factors such as brightness, so full brightness leaves a color exactly unchanged. `ONE` = 32768 is the Q0.15 scale for progress and easing, which squares into a `u32` and keeps both ends of every curve exact, so every fade lands on its target.

The primitives, and the reason behind each, are in `src/fixed.rs`.
