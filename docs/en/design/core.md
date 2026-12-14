# Core design

**English** | [Español](../../es/design/core.md)

Task 0.1 of the [implementation plan](../plan.md) · Status: **approved on 2026-12-14** · Last updated: 2026-12-14

This document defines how `qutixd` works inside: which threads it has, how they communicate, which contract a module implements, how parameters are represented and which API it exposes to the interface, the controls and the GPIO service. Everything built in phase 0 comes from here.

## Summary of decisions

| Topic | Decision |
| --- | --- |
| Threads | Three roles: audio thread (real time), control thread (async) and worker threads |
| Communication between threads | Non-blocking SPSC queues; audio never waits for anyone |
| Module contract | Split in two: `Module` (control side) and `Processor` (audio side) |
| Parameters inside the audio | Numeric `ParamId`, not text; addresses are resolved outside the audio |
| Parameter changes | Reach the processor with the exact sample in the block where they apply; continuous ones are smoothed with a ramp |
| Structural changes (adding or removing effects) | The new graph is built outside the audio and swapped in at once; the old one is freed outside the audio |
| Audio backends | `AudioBackend` trait with three implementations: real (cpal), offline and null |
| Core API | JSON over WebSocket, port 9300 by default, `localhost` only unless the network is enabled with a token |
| Types shared with the interface | Generated from Rust into TypeScript |

## Processes

Qutix runs as several processes so that a failure in one does not cut the audio:

| Process | What it does | Talks to |
| --- | --- | --- |
| `qutixd` | Audio engine, modules, mappings and API | All the others, through the API |
| Interface (Tauri) | Shows and edits the core's state | `qutixd`, locally or over the network |
| `qutix-gpio` | Reads the Pi's potentiometers and buttons | `qutixd`, through the API |

The interface and the GPIO service have no special privileges: they use the same public API any other client could use.

## Threads inside `qutixd`

```mermaid
flowchart LR
    subgraph CTRL["Control thread (tokio)"]
        API["WebSocket API"]
        MAP["Mappings and event bus"]
        REG["Parameter registry<br/>address to ParamId"]
        BUILD["Graph building"]
    end
    subgraph RT["Audio thread (real time)"]
        GRAPH["Processor graph"]
    end
    subgraph WORK["Worker threads"]
        DISK["Disk"]
        ANALYSIS["Analysis and AI"]
    end
    CTRL -- "command queue" --> RT
    RT -- "event queue" --> CTRL
    RT -- "garbage queue" --> CTRL
    CTRL <--> WORK
```

### Audio thread

Created by the audio backend, which calls it once per block. It is the only thread with real-time priority. In each block it:

1. Drains the command queue (parameter changes, new graph, transport).
2. Runs the processor graph over the block.
3. Publishes events on the event queue (levels, xruns, confirmations).

Rules, checked with `assert_no_alloc` in the tests (task T4):

- It does not allocate or free memory.
- It does not take locks or wait for another thread.
- It does no I/O (disk, network, console).
- It does not panic: an error is reported as an event and the block goes out silent.

### Control thread

Runs a `tokio` runtime. It serves the API, applies mappings, keeps the parameter registry and builds new graphs. It is the only writer to the command queue.

### Worker threads

For everything slow: writing recordings to disk (phase 1), track analysis (phase 3) and AI (phase 2). They talk to the control thread through ordinary channels; they never talk directly to the audio thread, except for disk recording and streaming buffers, which use their own non-blocking SPSC queues.

### Queues

All queues between the audio and the rest are SPSC (single producer, single consumer), non-blocking and fixed-capacity, allocated at startup. If an event queue fills up, the audio drops the event and counts the loss; it never waits. Candidate: `rtrb`.

| Queue | Direction | Content | If it fills up |
| --- | --- | --- | --- |
| Commands | Control to audio | Parameter changes, new graph, transport | Control retries on the next cycle |
| Events | Audio to control | Levels, xruns, confirmations | Dropped and counted |
| Garbage | Audio to control | Old graphs and processors to free | Should not happen: generous capacity and an alert in tests |

## Module contract

The current draft in `qutix-core` has a single `Module` trait that mixes control-side things (listing parameters, describing the module) with audio-side things (`process`, `set_param`). This design splits it in two, so the compiler prevents using from the audio anything that is not real-time safe.

```rust
/// Control side: lives on the control thread. May allocate memory.
pub trait Module: Send {
    fn info(&self) -> ModuleInfo;
    fn params(&self) -> &[ParamSpec];
    /// Creates a processor ready for audio. All memory is allocated here.
    fn create_processor(&self, config: &AudioConfig) -> Box<dyn Processor>;
    /// Saves and restores state that is not parameters (phase 1).
    fn save_state(&self) -> ModuleState;
    fn load_state(&mut self, state: &ModuleState) -> Result<(), StateError>;
}

/// Audio side: lives on the audio thread. Never allocates memory.
pub trait Processor: Send {
    fn process(&mut self, ctx: &mut ProcessContext<'_>);
    /// Returns to the initial state (for example, clears a delay's tail).
    fn reset(&mut self);
}
```

`save_state` and `load_state` are added in phase 1, when the project model exists; phase 0 saves no state. A module such as `fx` can create many processors: one for each effect in each chain. What used to be `Gain` becomes a `Processor` created by the `fx` module.

### Process context

```rust
pub struct ProcessContext<'a> {
    /// Input and output channels, each with `frames` samples.
    pub audio: AudioBuffers<'a>,
    pub frames: usize,
    /// Parameter changes for this block, sorted by `offset`.
    pub param_changes: &'a [ParamChange],
    /// Transport state at the start of the block (phase 1).
    pub transport: &'a TransportState,
    /// The processor's event output, fixed capacity.
    pub events: &'a mut EventSink,
}

pub struct ParamChange {
    pub id: ParamId,
    /// Sample in the block where the change applies.
    pub offset: u32,
    pub value: f32,
}
```

`transport` and `events` join the context when something uses them (transport in phase 1, events with the API in 0.7). Changes arrive with their position inside the block, so a processor can apply them at the exact sample. For phase 0 it is enough to apply them at the start of the block and smooth; the position stays in the contract so it does not have to change when precision is needed (for example, in the Studio's sequencer).

## Parameters

### Addresses and identifiers

Towards the outside, each parameter has its text address (`fx/guitarra/delay/mix`), as already implemented in `ParamAddress`. Inside the audio, each parameter is identified by a `ParamId(u32)`: its position in its module's `params()` list. The engine knows which processor each change goes to, so a processor only sees its own identifiers. The control thread translates the address into processor and identifier; the audio only sees numbers.

This fixes a problem in the current draft: `set_param(&ParamAddress, f32)` compares text on the audio thread.

### Parameter description

```rust
pub struct ParamSpec {
    pub address: ParamAddress,
    pub name: String,
    pub kind: ParamKind,
    pub unit: Option<String>,
}

pub enum ParamKind {
    /// Continuous value, with its curve to map from 0..1.
    Continuous { min: f32, max: f32, default: f32, curve: Curve },
    /// On or off.
    Toggle { default: bool },
    /// One option from a list (for example, the distortion type).
    Choice { options: Vec<String>, default: usize },
    /// Action without a value (for example, "tap tempo").
    Trigger,
}

pub enum Curve { Linear, Logarithmic }
```

### Normalized value and real value

Physical controls and mappings work with normalized values from 0 to 1 (a MIDI knob sends 0 to 127, an ADC 0 to 1023). The parameter's curve converts the normalized value to the real one: a frequency from 20 Hz to 20 kHz is logarithmic, so the middle of the travel lands near 630 Hz and not at 10 kHz. The API accepts both formats.

### Smoothing

An abrupt change in a continuous parameter produces an audible click. Continuous parameters are smoothed with a linear ramp of 20 ms by default, configurable per parameter. `qutix-core` provides a `SmoothedParam` type (in `qutix_core::dsp`) so each processor does not reimplement the ramp. `Toggle` parameters use a short fade instead of a hard cut.

## Audio graph

In phase 0 the graph is a chain: input, effects in order, output. The design already anticipates the general graph (with branches and mixes) that the Studio and the decks need, but it is not implemented until phase 1.

**Parameter changes** travel through the command queue and do not touch the structure.

**Structural changes** (adding, removing, moving or bypassing an effect) follow these steps:

1. The control thread builds a complete new graph, with its processors and buffers already allocated. Processors that stay are moved over from the old graph to keep their state (a delay's tail, for example).
2. It sends the new graph through the command queue.
3. The audio picks it up at the start of a block, does a short crossfade between old and new and returns the old one through the garbage queue.
4. The control thread frees the old graph.

This way the audio never allocates or frees, and the change produces no clicks.

## Audio backends

```rust
pub trait AudioBackend {
    fn start(&mut self, config: &AudioConfig, engine: EngineHandle) -> Result<(), BackendError>;
    fn stop(&mut self);
    fn devices(&self) -> Vec<DeviceInfo>;
}
```

| Backend | Purpose | Task |
| --- | --- | --- |
| Real (`cpal`) | Normal use on Windows and Linux. On the Pi, JACK or PipeWire directly is evaluated if latency is not good enough | 0.2 |
| Offline | Processes an input WAV and writes an output WAV, without an interface and without real time. Deterministic: same input, same output | T2, T3 |
| Null | Generates silence at real-time pace, to test the API without an interface | T6 |

In the implementation, input and output are two cpal streams joined by a non-blocking ring buffer: the input pushes the instrument channel and the output runs the chain. The ring starts with some silence (256 samples by default, 5.3 ms at 48 kHz) so the output does not run dry; that margin is part of the latency and can be tuned. There is no sample rate conversion yet: input and output must be able to run at the same rate.

Default configuration: 48 kHz. Block size of 128 samples on the PC and a target of 64 on the Pi, to be confirmed with the latency measurement (T9). At 48 kHz, a 64-sample block lasts 1.33 ms.

## Core API

### Transport

- **WebSocket** with JSON messages, port **9300** by default (configurable).
- By default it listens only on `localhost`. For development with the PC connected to the Pi the network is enabled explicitly, and then the client has to send a token configured on the Pi. On someone else's network, nobody else can move your effects.
- Protocol version in the initial handshake; the core rejects clients with an incompatible major version.

JSON is used for everything at first because it is easy to debug. If measurements show that levels or waveforms weigh too much, those two messages move to binary (MessagePack) without changing the rest.

### Message format

Every request carries an `id` that the response repeats. Events carry no `id`.

```json
{ "type": "set", "id": 7, "address": "fx/guitarra/delay/mix", "value": 0.35 }
{ "type": "ok", "id": 7 }
{ "type": "event", "event": "param_changed", "address": "fx/guitarra/delay/mix", "value": 0.35, "source": "ui" }
```

### Requests (phase 0)

| Request | What it does |
| --- | --- |
| `hello` | Handshake with protocol version, client name and token if needed |
| `list_modules` | Lists the loaded modules |
| `list_params` | Lists parameters, optionally under a prefix (`fx/guitarra`) |
| `get` | Current value of an address |
| `set` | Changes a real (`value`) or normalized (`normalized`) value |
| `trigger` | Fires a `Trigger` parameter |
| `subscribe` | Subscribes to events under a prefix, to levels or to engine state |
| `unsubscribe` | Cancels a subscription |
| `chain_add`, `chain_remove`, `chain_move`, `chain_bypass` | Edit the effect chain |
| `preset_save`, `preset_load`, `preset_list` | Chain presets |
| `devices` | Lists audio interfaces and the current configuration |

### Events

| Event | When |
| --- | --- |
| `param_changed` | A parameter changed, with its source (`ui`, `gpio`, `mapping`, `preset`) so the interface does not fight its own change |
| `chain_changed` | The chain changed structure |
| `levels` | Peaks and RMS per channel, about 30 times per second |
| `engine` | The engine started, stopped or changed configuration |
| `xrun` | An audio dropout happened, with the running count |

### Errors

```json
{ "type": "error", "id": 7, "code": "unknown_address", "message": "fx/guitarra/delay/mx does not exist" }
```

Codes are stable and documented; the message is for humans.

### Types shared with TypeScript

Messages are defined once as Rust types with `serde`, and the TypeScript types for the interface are generated from them (candidate: `ts-rs`). A CI test fails if the generated types are out of date, so the interface and the core cannot drift apart.

### Example: turning a knob from the interface

```mermaid
sequenceDiagram
    participant UI as Interface
    participant C as Control thread
    participant A as Audio thread
    UI->>C: set fx/guitarra/delay/mix = 0.35
    C->>C: address to ParamId, clamp to range
    C->>A: ParamChange through the command queue
    C-->>UI: ok
    A->>A: 20 ms ramp towards 0.35
    C-->>UI: event param_changed (source: ui)
```

## How this design is tested

| Piece | Test | Task |
| --- | --- | --- |
| Processors | Reference audio with the offline backend | T3 |
| Audio thread | `assert_no_alloc` around every block in the tests | T4 |
| Smoothing | Property: no jump between consecutive samples larger than the ramp step | 0.3 |
| Structural changes | Adding and removing effects during an offline render produces no jumps or allocations | 0.4 |
| API | `qutixd` with the null backend and a test client that goes through every request | T6 |
| Shared types | The generated TypeScript types match the Rust ones | 0.7 |

## Implementation status

| Piece | Status |
| --- | --- |
| `qutix-core`: `Module`, `Processor`, `ParamId`, `ParamKind`, `Curve`, `ParamChange`, `ProcessContext`, `SmoothedParam` | Done |
| `qutix-fx`: `Gain` as module and processor, with its smoothed parameter | Done |
| `qutix-engine`: allocation-free processor chain and offline rendering | Done |
| `qutix-engine`: real backend with cpal (input and output joined by a non-blocking ring buffer) and null backend | Done (task 0.2) |
| `qutix-engine`: command queues to change parameters from other threads | Task 0.3 |
| `qutix-engine`: general graph and structural changes with crossfade | Task 0.4 and phase 1 |
| `qutix-daemon`: API server | Task 0.7 |

## Approved values

All decisions in this document were approved on 2026-12-14. These values are revisited with measurements:

- **Port 9300:** configurable.
- **20 ms ramp:** tuned by ear.
- **64-sample block on the Pi:** confirmed with the T9 latency measurement.
- **Windows with WASAPI, no ASIO:** ASIO requires Steinberg's proprietary SDK; live use happens on the Pi.
