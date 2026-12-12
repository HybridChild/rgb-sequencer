# rgb-sequencer — Design

rgb-sequencer animates single RGB LEDs from embedded Rust. It is a `no_std` crate with no heap, no floating point and no `unsafe`, and the same code runs in host tests and on a Cortex-M0.

This document holds the reasons that span several declarations. A reason that governs a single declaration stays beside it in rustdoc, and how the API is used is in [FEATURES.md](FEATURES.md).

The animation mechanism comes first and in detail, because almost every other decision follows from it. Part 2 then takes the decisions that make it a Rust crate, and points back to Part 1 wherever the mechanism settles a question.

## Contents

- [Part 1: The mechanism](#part-1-the-mechanism)
  - [What this is](#what-this-is)
  - [The core idea](#the-core-idea)
  - [The building blocks](#the-building-blocks)
  - [How a service call works](#how-a-service-call-works)
  - [Non-goals](#non-goals)
- [Part 2: The decisions](#part-2-the-decisions)
  - [Sequences in Rust](#sequences-in-rust)
  - [Time](#time)
  - [The sequencer](#the-sequencer)
  - [Service timing](#service-timing)
  - [Output](#output)
  - [Several LEDs and commands](#several-leds-and-commands)
  - [Color](#color)
  - [Arithmetic](#arithmetic)
  - [Verification](#verification)
  - [Relationship to strip-sequencer](#relationship-to-strip-sequencer)

## Part 1: The mechanism

### What this is

You describe an animation once, as a list of colors and durations or as a function of time. The library works out what color the LED should show at any moment and returns it, with when to come back. Your code writes the color to the LED.

The library never reads a clock, never allocates, and never touches hardware. Every call that depends on time is handed the time as a number, and the color comes back as a number. A host test passes whatever numbers it likes and reads the colors, a firmware passes a hardware timer's reading and writes the colors to its LED, and the library cannot tell the two apart.

### The core idea

#### A sequence is a lookup table, not a tape

The natural picture of an animation is a tape: it plays forward step by step and pushes colors out as it goes. That picture makes the animation stateful, because the color shown depends on how playback got there, and once it does you can no longer simply ask what the animation shows at a given moment.

So a sequence here is a description of color against a timeline. You can point at any place on that timeline and ask what color is there and how long it stays that color. Nothing advances and nothing is consumed. Here is a sequence of three steps, 1000 ms in all:

```text
  step 0: fade to RED, 400 ms     step 1: hold RED, 300 ms     step 2: fade to BLACK, 300 ms

  0 ms                    400 ms              700 ms                1000 ms
  |------------------------|-------------------|---------------------|
  [ black ──► red         ][ red              ][ red ──► black      ]
              ^                      ^
            200 ms                 550 ms
     halfway, black to red     red, and it stays red for 150 ms more
```

Ask at 200 ms and the answer is halfway from black to red. Ask at 200 ms again a week later and the answer is the same. Step 0 fades in from black because the sequence ends on black, which [loops](#loops-and-what-happens-off-the-ends) explains.

Everything the library does rests on this property. Because a lookup is stateless and repeatable:

- **Animation cannot drift.** A late `service()` looks up the real time and gets the color for now, not the color it would have shown a frame ago. Lateness costs one late frame, never a slowly growing error.
- **Sequencers stay exactly in sync.** Two sequencers started with the same clock reading and serviced with the same clock readings show the same point of their sequences forever, because neither is counting. Both are looking up.
- **Pause and resume are an origin shift.** Pausing records how far into the timeline playback had got. Resuming sets a new origin that far behind the present, so the pointer carries on from where it stopped.
- **Timing hints come from the table.** The whole timeline is known in advance, so the lookup that finds a color also finds when it next changes. At 550 ms above, red holds for another 150 ms, and the library can say so.

#### Elapsed time and the origin

A sequence answers questions about elapsed time: milliseconds since the start of the sequence. The sequencer turns a clock reading, `now`, into elapsed time, and its only time state is the reading elapsed time is measured from, the origin.

```text
  running:   elapsed = now − origin         start(now), restart(now):  origin = now
  paused:    elapsed = position             pause(now):                position = now − origin
                                            resume(now):               origin = now − position
```

That is all "running" and "paused" mean as far as time goes. A paused sequencer has no origin, only the position playback will resume from, and the length of the pause never enters the arithmetic.

#### A step is a destination

A step names a color, how long it takes to get there, and how to approach it. `Step` jumps there at once and holds it. `Linear` fades there evenly, and `EaseIn`, `EaseOut` and `EaseInOut` fade there along a curve. So a transition belongs to the step it enters, and every fade starts from the color the previous step ended on, whatever that step's own transition was.

A step covers its timeline from its start up to, but not including, its end. A fade's progress is the time into the step over its duration, eased by the step's curve, and each channel moves that fraction of the way from the previous color to the step's color. The step's own color is reached exactly at its end, which is the first instant of whatever comes next.

A zero-duration `Step` takes up no time, so the LED never shows it, yet it still sets the color the next fade starts from. It is a waypoint:

```text
  [0] YELLOW, 0 ms, Step     [1] BLACK, 1000 ms, Linear     endless

  0 ms                                              1000 ms
  |--------------------------------------------------|
  [ yellow ───────────────────────────────► black   ][ yellow ──► …
```

A fade of zero duration would have nothing to interpolate, so only a `Step` may take no time.

#### Loops, and what happens off the ends

A loop is the sum of the step durations. Elapsed time is never negative, so a sequence has only one end to fall off, and what lies past it depends on whether the sequence repeats forever.

**An endless sequence is a ring.** Elapsed time folds into the loop: 2400 ms into a 1000 ms loop is position 400 ms. Because the timeline joins up, step 0's predecessor is the last step, and step 0 fades in from the last step's color on every loop.

**A finite sequence is a line** of `count` loops laid end to end. Inside the line the loops join up exactly as a ring's do. At `loop × count` the sequence is complete, and from then on it shows its landing color, or its last step's color if it has none.

```text
  endless:      … s0 s1 s2 │ s0 s1 s2 │ s0 s1 s2 │ s0 …        each s0 fades in from s2

  finite × 2:   [ s0 s1 s2 │ s0 s1 s2 ]  landing color, held from loop × count onwards
                  ^
                  first loop only: s0 fades in from the start color, if there is one
```

The first fade of all is the one place where the ring gives no answer, because on the first loop nothing came before step 0. Without a start color, step 0 fades in from the last step's color, as on every other loop. With one, step 0 fades in from the start color on the first loop only. That gives a smooth entry from a known color, such as black or whatever the application was showing, into a sequence that loops on its own colors afterwards. It applies to endless and finite sequences alike.

Two of the builder's rules follow from these shapes rather than from taste. A landing color on an endless sequence is rejected (`LandingColorWithInfiniteLoop`), because an endless sequence never completes and so never lands. A start color on a sequence whose first step is a `Step` is rejected (`StartColorWithStepTransition`), because a step that jumps has no fade for the start color to feed.

A sequence with no length at all, in which every step is a zero-duration `Step` as `RgbSequenceBuf::solid` builds, has no loop to fold into. It shows its first step's color at elapsed time 0 and is complete as soon as any time has passed, showing its landing color or its last step's color, whatever its loop count.

#### Two kinds of sequence

A step table describes waypoints. Anything computed, such as a sine breathe, a candle flicker or a procedural pattern, is a pair of functions instead. One maps a base color and elapsed time to a color, and the other maps elapsed time to a timing hint. This is the one place to plug in behavior of your own.

Both kinds are asked the same question in the same shape: what color at this elapsed time, and when to ask again. So the sequencer cannot tell them apart. A function-based sequence gets drift-free lookup, pause and resume, and brightness without doing anything, and its timing function can let a device sleep exactly as a step table does. It is complete when its timing function returns `Forever`.

### The building blocks

**`Rgb`** is a color: three `u16` channels running 0 to 65535. It knows nothing about time or hardware.

**`RgbSequence`** is the description: either a list of steps with a loop count and optional start and landing colors, or a pair of functions with a base color. Given elapsed time, it returns a color and a timing hint. It holds no state and knows nothing of clocks, LEDs or brightness. `RgbSequenceBuf<N>` is the same description with room for `N` steps, which is what a builder produces and what a `static` holds.

**`RgbSequencer`** is one LED's playback. It borrows or owns the loaded sequence, and holds the lifecycle state, the origin or paused position, and a brightness. It turns a clock reading into elapsed time, asks the sequence, and returns the answer scaled by its brightness. It holds no LED, so it is plain data.

```text
                 now                         elapsed
  your loop  ─────────►  RgbSequencer  ─────────────────►  RgbSequence
   │     ▲               state             ◄─────────────────  color, timing hint
   │     │               origin / position
   │     │               brightness
   │     │                     │
   │     └─────────────────────┘
   │        Rgb, ServiceTiming
   │
   │ Rgb, converted
   ▼
  your hardware
```

Nothing in the picture holds a clock or an LED. The time enters as `now` with each call, and the color leaves with a hint saying when the next call is worth making. Your loop converts the color into what the hardware takes, such as a PWM duty, a WS2812 byte or a driver chip's register, and writes it.

### How a service call works

One call to `service(now)`, end to end. Every decision in Part 2 has its place somewhere on this path.

1. **State.** A running sequencer's elapsed time is `now − origin`. A paused or complete one looks up the position it stores instead, whatever `now` is, and its hint is `Forever` whatever the lookup says, because the position does not move. An idle or loaded one has nothing to show: its color is black, its hint `Forever`, and the call goes on at step 6.
2. **Completion and loop position.** A finite step sequence whose elapsed time has reached `loop × count` is complete, and so is a sequence with no length once any time has passed: its color is the landing color or its last step's, its hint is `Forever`, and the call goes on at step 6. Otherwise the position is elapsed time folded into the loop, and the sequence is on its first loop while elapsed time is less than one loop. A function-based sequence skips steps 2 to 5 and calls its two functions with the elapsed time instead.
3. **Step search.** The steps are walked in order, adding up their durations, until one ends after the position. That is the active step, and the position minus the step's start is the time into it.
4. **Color.** A `Step` shows its own color. A fade computes its progress, eases it, and interpolates each channel from the previous color: the preceding step's, or for step 0 the last step's, or the start color if this is the first loop and the sequence has one.
5. **Timing hint.** A `Step` reports the time left until it ends. A fade reports that the color is changing continuously.
6. **Brightness.** The color is scaled by the sequencer's brightness, unless brightness is full.
7. **Return.** The color and the hint go back to the caller. A running sequencer whose hint is `Forever` has finished: it moves to `Complete`, and keeps the elapsed time as its position.

Steps 2 to 5 are Part 1's lookup. They are a pure function of elapsed time. `peek(now)` runs the same path without the move to `Complete`, so it returns what `service(now)` would and changes nothing.

### Non-goals

- **Strips.** Addressable strips are strip-sequencer's job. A sequencer here drives one LED.
- **Gamma and color-space conversion.** Colors are interpolated as given, and a particular LED's transfer curve belongs where the application writes the color.
- **Blending between sequencers.** Each LED shows exactly one sequence.
- **Playlists or chaining.** One sequence is loaded at a time, and what plays next is the application's decision.
- **Per-sequencer clocks.** Every sequencer is handed the application's clock reading.
- **Output formats beyond `to_u8`.** Channel order, bit packing and wire protocols belong where the application writes the color, and to the driver it writes through.

## Part 2: The decisions

### Sequences in Rust

**Each `SequenceError` names a rule**, in a fixed sentence that `message()` returns and `Display` prints. A sequence built at run time, often from configuration or input, gets a broken rule back from `build()` as a value. A sequence built at compile time fails to compile, and the rule is the error: `build_const()` panics with the sentence, and a panic during constant evaluation is a compile error that quotes it.

```text
error[E0080]: evaluation panicked: zero-duration steps must use Step transition (interpolating transitions require non-zero duration)
```

| Error | Rule |
|---|---|
| `EmptySequence` | A sequence has at least one step. |
| `CapacityExceeded` | A builder holds at most `N` steps; reported before every other rule. |
| `ZeroDurationWithInterpolation` | Only a `Step` may take no time ([a step is a destination](#a-step-is-a-destination)). |
| `StartColorWithStepTransition` | A start color needs a first step that fades ([loops](#loops-and-what-happens-off-the-ends)). |
| `LandingColorWithInfiniteLoop` | An endless sequence never lands ([loops](#loops-and-what-happens-off-the-ends)). |
| `LoopTooLong` | A loop lasts at most 2^31 ms ([time](#time)). |

**A sequence is one struct in two forms.** Its steps are its last field. `RgbSequenceBuf<N>` holds them in an array of `N` with a count of those in use, and `RgbSequence` is the same struct with the capacity erased. Everything that plays a sequence takes `&RgbSequence`, and `&RgbSequenceBuf<N>` coerces to it as `&[T; N]` coerces to `&[T]`, the pairing of `PathBuf` and `Path`. Capacity is therefore chosen per sequence: a two-step blink reserves two steps, at 12 bytes each, and a function-based sequence, which has none, uses `N = 0`. Evaluation is defined on `RgbSequence`, so it is compiled once, not once per capacity.

**Every builder method is a `const fn`.** A constant sequence is then a `static`: the compiler evaluates it, it sits in flash, and no code runs at start-up to build it. It is a `static` rather than a `const` so that it is one object at one address however many sequencers load it. `?` is not available in a `const fn`, so `step()` cannot fail. A step past the capacity is counted and not stored, and `build()` checks every rule at the end, capacity first. The capacity is written once, in the destination's type, and `SequenceBuilder::new()` infers it.

**A sequencer borrows a `static` and owns a sequence built at run time.** `load(&'static RgbSequence)` costs the sequencer one reference. A sequence built at run time cannot be borrowed usefully: once a sequencer borrows it, the borrow checker forbids assigning to it for as long as the sequencer lives, so it could never change. The sequencer's storage type parameter says how much room it keeps to own one. `RgbSequencer` keeps none, and `RgbSequencer<RgbSequenceBuf<4>>` can hold a sequence of up to four steps, which `load_owned()` takes by value. The default storage, `NoStorage`, is uninhabited, so a sequencer that only borrows has no slot to pay for. A capacity parameter defaulting to 0 would not do the same: its slot would still hold a sequence's header, which doubles a sequencer that only borrows.

Borrowed sequences are `&'static`. Whatever a shorter borrow could serve, such as a sequence built once at start-up, owning serves equally well, and the bound keeps every type in the crate free of lifetime parameters.

**The step search is linear.** Each step it passes costs a 32-bit add and compare. A binary search would need a table of step start times stored in every sequence, and more code, to speed up a search over the few steps LED animations use. Cost grows with the number of steps, as the [RP2040](../reports/rp2040_benchmarks.md) and [RP2350](../reports/rp2350_benchmarks.md) results show. An animation that needs dozens of waypoints is usually better written as a function.

**The functions are `fn` pointers:** `fn(Rgb, u64) -> Rgb` for color and `fn(u64) -> ServiceTiming` for timing. A closure that captures nothing coerces to one.

- No captured state, so a sequence stays plain data. Any state an effect needs belongs to the application.
- No extra type parameter on `RgbSequence` and `RgbSequencer`, as a closure or `Fn` generic would add.
- They can be written in a `static`, so a function-based sequence is built at compile time like any other.
- They are `Copy` and `Debug`, so they add no bounds to the derived `Clone` and `Debug`.

The base color parameter lets one function serve many colors. Elapsed time is a `u64`, so an effect is correct at any uptime. An effect willing to wrap after 49.7 days may narrow it to a `u32` itself, as FEATURES.md shows.

### Time

**A clock reading is a `u64` of milliseconds, passed in as `now`.**

- A 64-bit millisecond count does not wrap in any span a device runs for, so an endless sequence stays correct on a device that is never switched off.
- Rust's embedded clocks already hand out 64-bit time. Embassy's `Instant::as_millis()` goes in as it is, esp-hal's instants are 64-bit too, and the RP2040's 64-bit microsecond timer converts with a division by 1000, a 64-bit divide the application makes once per reading.
- A reading passed in is one reading per frame. Every sequencer serviced in a frame sees the same instant, which is what [exact sync](#a-sequence-is-a-lookup-table-not-a-tape) needs.
- Tests pass plain numbers and need no mock clock.
- The sequencer holds no reference to a clock, so it has no lifetime. It can sit in a `static` behind a mutex, in an RTIC resource or in an Embassy task.

Milliseconds are the resolution because nothing in an LED animation is finer. A frame at 60 fps lasts about 17 ms.

**Durations are `u32` milliseconds**, so a step stays at 12 bytes. A step is part of a loop, so it lasts at most as long as one, 24.8 days, far beyond any LED animation.

**A loop lasts at most 2^31 ms (24.8 days), and `build()` enforces it.** The loop position is a 64-bit remainder found by long division (see [arithmetic](#arithmetic)), whose running remainder is doubled at every step. The remainder stays below the loop length, so doubling it fits a `u32` only when the loop is at most 2^31. A finite sequence's total length, `loop × count`, is then below 2^63 and is computed in 64 bits.

**Clock arithmetic is wrapping.** Every operation on a clock value wraps rather than checks, so no value of `now` can make a call panic or leave an LED stuck. What a misbehaving clock does instead is exact:

- A clock that steps back by `b` ms moves the animation back by `b` ms, unless that takes `now` behind the origin. Then elapsed time wraps to just under 2^64. A finite sequence completes at once and shows its landing color. An endless one shows an unrelated point of its loop until the clock passes the origin again.
- A 32-bit tick counter widened to `u64` steps back by 2^32 ms each time it wraps, every 49.7 days, which is the case above. A finite sequence in flight at the wrap finishes early. An endless one jumps phase at the wrap and again when the counter passes the origin. The fix is to keep the counter in 64 bits, extending it in the timer interrupt, before it reaches the library.
- A paused sequencer is unaffected, because it holds a position rather than an origin, and `resume` derives a fresh origin from the `now` it is given.

**Never make time generic.** A trait for instants and durations looks like the portable choice, and it is a trap.

- Every evaluation in Part 1 is defined in integer milliseconds, so a generic time type is converted to milliseconds at the door anyway, and the trait adds nothing but the conversion.
- Converting inside the step search costs a 64-bit division per step for any type whose tick is not a millisecond, and on a Cortex-M0 each one is a library call.
- Loop arithmetic on a 64-bit time type links a 64-bit divide, about 900 B, whatever clock the application has.
- The traits would be this crate's own, so the orphan rule would make every platform wrap its time types in newtypes.
- A borrowed time source gives the sequencer a lifetime and keeps it out of a `static`.
- A `const fn` cannot call a trait method, so a sequence built from generic durations can never be a constant.

**Never store a clock in the sequencer.** A sequencer that reads the clock itself loses every reason above for passing the reading in: two `start()` calls a few cycles apart get different origins, tests need a mock clock, and the stored reference brings the lifetime back.

**Never take a 32-bit clock.** An endless sequence started at boot jumps phase every 49.7 days on a device that stays up, and no arithmetic on a 32-bit reading can tell a wrap from a clock that stepped back.

**Units are bare integers with `_ms` names:** `duration_ms`, `time_in_step_ms`, `loop_duration_ms()`, `elapsed_ms()`. `now` is the one exception, since it is always a clock reading in milliseconds. A `Millis` newtype would check units at compile time, but every call site would wrap its reading to guard against a mistake that shows on the first frame: an animation running a thousand times too fast or too slow.

### The sequencer

**Five states.** A sequencer is `Idle` with nothing loaded, then `Loaded`, `Running`, `Paused` or `Complete`. Each control call accepts the states it applies to and refuses the rest with `SequencerError::InvalidState`, which names the expected and the actual state. FEATURES.md tabulates which call leads where. `service()` refuses nothing and cannot fail, because what an LED should show has an answer in every state.

strip-sequencer goes the other way on purpose, with one bit of state and no refusals. There a sequencer drives many pixels, finishing is a segment's question, and every state but "following the clock" can be derived. Here a sequencer is one LED, so its lifecycle is the LED's, and `Complete` means the LED has landed, which an application wants to act on.

**Control calls change state, and `service()` shows it.** `load`, `start`, `pause`, `resume`, `restart`, `stop`, `clear` and `set_brightness` touch only the state, so several sequencers can be moved together and then serviced in one pass with one `now`. What a call did shows in the color the next `service()` returns, which after `stop()` or `clear()` is black.

**The state carries its time.** Internally the running state is `Running { origin: u64 }`, and the paused and complete states are `Paused { position: u64 }` and `Complete { position: u64 }`, alongside `Idle` and `Loaded`. `state()` reports the public `SequencerState` without the fields. This is [the origin and position](#elapsed-time-and-the-origin) of Part 1 as a Rust type. No field is stale in some states, and no time value is ever unwrapped, because a running sequencer has an origin by construction.

A complete sequencer's position is the elapsed time at which `service()` found the sequence finished. Every position past a step sequence's end looks up its landing color, and a function-based sequence is looked up where its timing function said it was done, so every later call returns the color the finishing call did. That position is where completion was seen, not a place on the timeline that playback can resume from. So `elapsed_ms(now)` and `current_position(now)` report a point of the timeline only while running or paused, and `None` once complete.

**Brightness is per sequencer.** It is a `u16` factor where 65535 is full, applied after the lookup in every state, and skipped entirely at full brightness, the common case. Sixteen bits keep dimming smooth at the bottom of the range, where the eye is most sensitive and an 8-bit factor would move 257 channel counts at a time. It belongs to the sequencer because a sequencer is one physical output, and one knob per output is how people think about dimming. The sequence stays a pure description, which sequencers at different brightness can share. A change shows at the next `service()` whatever the state, so a paused or complete LED dims too.

### Service timing

`ServiceTiming` is the hint `service()` and `peek()` return with the color, and what a timing function returns.

- **`Continuous`**: the color is changing. Call again at your frame rate. The library leaves the rate to you because it knows neither how the LED responds nor what the power budget is.
- **`Delay(NonZeroU32)`**: the color holds for exactly this many milliseconds. A step table's delay comes from the table ([the core idea](#a-sequence-is-a-lookup-table-not-a-tape)), so it is exact. Waking early costs a call that changes nothing. Waking late shows the next color late, but correctly.
- **`Forever`**: nothing changes until a control call. An idle, loaded, paused or complete sequencer reports it, and so does a sequence that has finished. A timing function returns it when its sequence is done.

The hint only says when to call again, as strip-sequencer's `Hold::Forever` does. Completion is a state, read with `state()`: a paused sequencer reports `Forever` too, and has not finished.

The variants are ordered by urgency, so the hint for several LEDs is the `min` of theirs. A timing function returns the same type, so its hint reaches the caller unchanged, with no sentinel to translate.

### Output

**The sequencer returns the color, and the application writes it.** `service()` decides what an LED should show, from the sequence, the state and the brightness. How and when that color reaches the hardware is the application's: the conversion into the LED's format, any gamma, which writes to skip, and how writes are batched, awaited or retried.

- **One type for every LED.** A sequencer's type names only its storage, so sequencers for a PWM LED, a driver chip and a WS2812 sit in one array, and a command indexes it by LED.
- **Plain data.** A borrowing sequencer is `Copy` and its constructors are `const fn`, so it can be a `const`, sit in a `static` or be repeated in an array.
- **Writes of any shape.** A write can be async, fail on a bus, or go out with other LEDs in one transaction. The application writes the way its driver needs, and handles a bus error where something can be done about it.
- **The write policy sits with the write.** Only the application knows what a write costs. A PWM duty that does not change has no visible effect, while an I2C transaction costs far more than an evaluation. It can skip unchanged colors with `!=`, near-identical ones with `Rgb::approx_eq`, or neither.
- **Tests read values.** A test compares the colors `service()` returns, with no mock LED to record them.

This is the time contract in reverse. Time enters the library as a number and the color leaves it as a number, so the library touches neither a clock nor a pin.

**Never let the sequencer own the LED.** A trait for the LED, held by the sequencer, looks like the natural abstraction, and it is a trap.

- Every LED type makes a different sequencer type, so sequencers for different LEDs share an array only through an enum written to unify them.
- A method that returns nothing cannot be awaited and cannot report a bus error, so an async or fallible driver has no honest way to implement it.
- One write per sequencer per call cannot put several LEDs into one bus transaction.
- The sequencer has to decide which writes to skip without knowing what a write costs, and a threshold that skips small changes leaves the LED short of the exact color.
- A sequencer holding pins or a bus handle is not plain data. It cannot be a `const` or `Copy`, and the LED has to be handed back before other code can drive it.

### Several LEDs and commands

Read the clock once per frame and service every sequencer with that reading. That is how [exact sync](#a-sequence-is-a-lookup-table-not-a-tape) is used in practice.

`SequencerAction` is a sequencer's control methods as a value, and `SequencerCommand` pairs an action with an LED identifier of the application's choosing. A command can then travel through a channel from wherever the decision is made to the task that owns the sequencers. `handle_action(action, now)` takes `now` because `Start`, `Pause`, `Resume` and `Restart` need it, and one signature for every action keeps dispatch to a single call. Like any control call it changes only state, and the next `service()` shows the result, so the task services right after handling a command rather than at its next frame. `Load` carries a `&'static RgbSequence`, so an action stays a few words and a channel of them stays small. `LoadOwned` carries a sequence by value, for a sequencer that owns one. It takes the action's storage type, which defaults to `NoStorage`, so it exists only where an application asks for it, and then every action is as large as that sequence.

### Color

**Channels are `u16`.** A normalized `0..=65535` range keeps the library independent of hardware. A PWM channel of any depth converts with a multiply and a shift, an 8-bit driver takes the high byte, and 16-bit PWM takes the value as it is. Sixteen bits also leave room to interpolate. A full-scale fade over 10 s at 60 fps moves about 109 counts a frame, far above the quantization floor, so slow fades show no banding even on 12- and 16-bit PWM.

- **Never narrow channels to `u8`.** Three bytes per color is tempting, but 8-bit interpolation bands visibly on slow fades and at low brightness, and it throws away precision that 12- and 16-bit PWM can use.
- **Never add an `f32` color path,** even behind a feature for FPU targets. Software float costs a Cortex-M0 about 1.6 KB of flash and a large per-call cost, measurement shows no gain on FPU targets, and a second color system puts `cfg` in every public signature.

**`to_u8` serves 8-bit drivers** such as the WS2812, keeping the high byte of each channel.

**Interpolation works on the channel values as given.** A fade moves each channel linearly between the stored values, which an LED reads as gamma-encoded. A fade in linear light would look more even, since a red-to-green fade here dips at its midpoint, but it would cost a linearize and a re-encode per channel per frame, and it would build one transfer curve into every LED. **Never add gamma conversion to the library.** An LED whose curve needs correcting is corrected where the application writes its color.

### Arithmetic

**Integer only.** `src/` has no floating point, so no soft-float helper is linked on any target. A user's effect function may still use `f32` and `libm`; that cost is the user's to choose.

**Every intermediate fits in 32 bits**, apart from the 64-bit additions, subtractions and comparisons on clock values. A 64-bit divide links `compiler_builtins`' `u64_div_rem`, about 900 B, so the library uses none. The one place a 64-bit value meets a division, the loop position, is a long division in base 2 that is exact and costs the same at any uptime. Its quotient is the loop index, computed only where it is reported. `service()` never needs it, because "first loop" is `elapsed < loop`.

**Two scales, never unified.** `FULL` = 65535 is the scale for channel values and for factors such as brightness, so full brightness leaves a color exactly unchanged. `ONE` = 32768 is the Q0.15 scale for progress and easing, which squares into a `u32` and keeps both ends of every curve exact, so every fade lands precisely on its target.

The primitives that keep to these rules, and the reason behind each, are in `src/fixed.rs`.

### Verification

- **Black-box tests only.** Tests live in `tests/` and use the public API, and `src/` holds no `#[cfg(test)]`.
- **Private arithmetic is reached through the public API.** Easing is driven through one black-to-white step of 32768 ms, so the red channel reads back the eased Q0.15 progress at every millisecond, at finer resolution than the value checked. The loop remainder is driven through an endless sequence evaluated at elapsed times around 2^32, 2^40 and `u64::MAX`, against a host-side `%`.
- **Debug overflow checks are a sanitiser.** Tests run in debug, so every intermediate a test reaches is checked for overflow, and a non-wrapping operation on a clock value fails a test rather than shipping.
- **The footprint check.** `tools/binary-analyzer` builds a minimal firmware for `thumbv6m-none-eabi` and `thumbv7em-none-eabihf` that services a finite sequence built at run time and an endless `static` from an opaque clock, and passes each returned color and hint through `black_box`, so the optimizer cannot fold evaluation away. It fails if the binary links a 64-bit division helper or any soft-float helper.
- **Benchmarks.** `tools/benchmark` counts `service()` cycles on RP2040 (Cortex-M0+) and RP2350 (Cortex-M33F) with elapsed time at the last step's midpoint, the worst case for the step search, and passes the returned color and hint through `black_box`.

### Relationship to strip-sequencer

The two crates are siblings, not layers. strip-sequencer brings the strip mechanism of StripSequencer, a C++ library, to Rust, and this crate drives single LEDs.

They share the ecosystem shape: `no_std`, no `unsafe`, `defmt` behind a feature, tests in `tests/`, and MIT OR Apache-2.0. They also share the time contract: a `u64` millisecond `now` passed into every call, `u32` durations, wrapping clock arithmetic and the long-division loop position. And they share the shape of a sequence: one struct in two forms (`RgbSequenceBuf<N>` and `RgbSequence` here, `SequenceBuf<N>` and `Sequence` there), a `const fn` builder, and a sequencer that borrows `&'static` sequences or owns one in storage named by a type parameter that defaults to `NoStorage`. Neither touches hardware: a strip renders into a pixel buffer the application owns, and a sequencer here returns its color.

They differ on purpose:

- A five-state machine here, one bit there, for the reasons under [the sequencer](#the-sequencer).
- `start_color` here is where the first fade starts. There it is what lies before a finite timeline, which a strip needs because its pixels look behind the playhead.
- Interpolation factors here are Q0.15. strip-sequencer blends on a 0..65535 scale.

There is no shared core crate. The same words mean different things in each, and a shared core would force one of the two to change its arithmetic.
