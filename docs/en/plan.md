# Qutix: implementation plan

**English** | [Español](../es/plan.md)

Last updated: 2026-12-14

## Where we go from here

The skeleton is in `qutix-audio/qutix`, the core design (task 0.1) is approved and the audio testing foundation already runs in CI. Next comes real-time audio.

Qutix reaches version 1.0 in five phases. Each phase closes with a published version (v0.1 to v0.5) and its definition of done verified on the Pi. Automated tests are not a separate phase at the end: they are **Stage T**, which starts first and runs alongside the whole project.

**Next steps:**

1. Non-blocking queues to change parameters from other threads (task 0.3).
2. Effect chain with bypass and basic effects (tasks 0.4 and 0.5).
3. Event bus and keyboard mappings (task 0.6).

Already done: protection for `main` (T1), offline rendering (T2), reference audio tests (T3), the allocation detector (T4), the license and coverage checks (T5), the real and null audio backends (0.2) and the migration of `qutix-core` and `qutix-fx` to the contract in [design/core.md](design/core.md).

## The plan at a glance

Five phases in order, each with its version, and a testing stage that runs beneath all of them from day one.

```mermaid
flowchart LR
    F0["Phase 0<br/>Skeleton<br/>v0.1"] --> F1["Phase 1<br/>Studio<br/>v0.2"] --> F2["Phase 2<br/>AI<br/>v0.3"] --> F3["Phase 3<br/>DJ<br/>v0.4"] --> F4["Phase 4<br/>Extras<br/>v0.5"] --> V1["Stable<br/>v1.0"]
    T0["T1 to T9<br/>Full foundation"] -.-> F0
    T10["T10<br/>ARM64 benchmarks"] -.-> F1
    T11["T11<br/>AI accuracy"] -.-> F2
    T12["T12<br/>MIDI sessions"] -.-> F3
    TP["LV2 plugins and<br/>third-party modules"] -.-> F4
    T1H["1 h without dropouts<br/>on the Pi"] -.-> V1
```

Phase 0 holds almost all of the testing infrastructure; later phases add only what is specific to each module. Every PR is tested on Linux x86_64, Linux ARM64 and Windows; nothing reaches `main` without green CI.

## Stage T: automated tests

No change reaches `main` unless GitHub Actions builds and tests it on Linux x86_64, Linux ARM64 and Windows. The stage starts before the audio work, because a real-time engine without tests breaks silently.

### Test levels

| Level | What it checks | Tool | When it runs |
| --- | --- | --- | --- |
| Unit | Pure logic: addresses, tempo, profile and mapping parsers, project model | `cargo test` | Every PR |
| Property | Invariants with random inputs: no effect outputs NaN or infinity, 0 dB leaves the signal unchanged, quantizing twice gives the same result | `proptest` | Every PR (short run) and nightly (long run) |
| Reference audio | A fixed input file is processed through a chain and compared against a reference WAV within a tolerance | Offline backend + `hound` | Every PR |
| Real time | That `process()` does not allocate memory or take locks | `assert_no_alloc` in test builds | Every PR |
| Core integration | `qutixd` starts with a fake backend, a client connects through the API, changes parameters and receives events | Tests in `tests/` + WebSocket client | Every PR |
| Mappings | Recorded keyboard, MIDI and simulated GPIO sessions are replayed and the parameter changes are checked | Own session format | Every PR |
| Interface | UI components, state and flows against a simulated core | Vitest and Playwright | Every PR |
| AI accuracy | A fixed dataset of beatbox and humming has to pass accuracy thresholds (hits detected, correct notes) | `cargo test --release` with the `accuracy` feature | Nightly and PRs that touch `qutix-ai` |
| Performance | Processing time per block for each effect and chain on ARM64, compared with the previous run | `criterion` | Nightly |
| Real hardware | Round-trip latency and audio dropouts (xruns) on the Pi with the real interface and a loopback cable | Self-hosted runner on the Pi | Manual and before each release |

### GitHub Actions workflows

| Workflow | Trigger | What it runs |
| --- | --- | --- |
| `ci.yml` (exists) | Push to `main` and every PR | Formatting, clippy and all fast tests on the three platforms; documentation without warnings; bilingual docs check; UI tests |
| `quality.yml` | Every PR | `cargo-deny` (GPL-compatible licenses and known vulnerabilities) and coverage with `cargo-llvm-cov` posted on the PR |
| `nightly.yml` | Daily and manual | Long property runs, AI accuracy and ARM64 benchmarks against the baseline |
| `release.yml` | Tag `vX.Y.Z` | ARM64 `.deb` package for the Pi, Windows installer and GitHub Release with changelog |
| `pi-hil.yml` | Manual and before each release | Real-hardware tests on the Pi runner |

The Pi runner never runs PRs from forks: on a public repo, that would let someone else's code run on your network. It only runs manually or on `main`.

### Merge rules

- `main` is protected: no direct pushes, everything comes in through a PR with `ci.yml` and `quality.yml` green.
- Every bug fix comes with the test that reproduces it.
- Line coverage cannot fall below the minimum in `.github/coverage-min.txt` (85% to start, with 88.4% measured). The minimum only goes up: when coverage improves steadily, it is raised in the same PR.
- Reference audio is only regenerated with an explicit command, and the change is reviewed by listening to before and after.

### Stage T tasks

| # | Task | Phase |
| --- | --- | --- |
| T1 | Green CI on the three platforms and protection for `main` | 0 (done) |
| T2 | Fake and offline audio backend, to process without an audio interface | 0 (done) |
| T3 | Reference audio tests and a command to regenerate them | 0 (done) |
| T4 | Allocation detector on the audio thread | 0 (done) |
| T5 | `quality.yml` with `cargo-deny` and coverage | 0 (done) |
| T6 | Core integration tests through the API | 0 |
| T7 | UI tests with Vitest and Playwright | 0 |
| T8 | `release.yml` to publish v0.1 | 0 |
| T9 | Runner on the Pi and `pi-hil.yml` with latency measurement | 0 |
| T10 | `nightly.yml` with ARM64 benchmarks | 1 |
| T11 | Dataset and AI accuracy tests | 2 |
| T12 | Recording and replay of controller sessions | 3 |
| T13 | Check that every document exists in Spanish and English | 0 (done) |

## Phase 0: Skeleton (v0.1)

Phase 0 delivers a guitar pedalboard that runs on the Pi, is controlled from the PC over the network and responds to a homemade potentiometer. It is the longest phase because it builds everything the others reuse: engine, API, control, interface, deployment and tests.

**Done when:** I play guitar with effects on the Pi, a potentiometer controls an effect, latency is measured and documented, and v0.1 is published on GitHub Releases.

| # | Task | Deliverable | Automated tests |
| --- | --- | --- | --- |
| 0.1 | Design of the module contract, the threading model and the core API | `docs/{es,en}/design/core.md` | Review in PR |
| 0.2 | Audio engine with swappable backends: real (cpal, on Windows and Linux) and fake (offline) | New `qutix-engine` crate | T2: the fake backend processes blocks without an interface |
| 0.3 | Audio thread with non-blocking queues for parameters and events; parameter smoothing to avoid clicks | `qutix-engine` | T4 no allocations; property: every change arrives as a ramp, without jumps |
| 0.4 | Effect chain: input, effects in order, output, with per-effect bypass | `qutix-fx::Chain` | Reference audio of a full chain |
| 0.5 | Basic effects: gain, noise gate, overdrive, delay, simple reverb and tuner | `qutix-fx` | Reference and property tests per effect; the tuner detects notes from test files |
| 0.6 | Event bus and keyboard mappings in TOML | `qutix-control` | Parser unit tests; replay of keyboard sessions |
| 0.7 | Core API over WebSocket: list modules and parameters, change values, subscribe to events and levels | `qutix-daemon` | T6 API integration |
| 0.8 | Tauri interface: connect to a local or remote core, view the chain, knobs, presets and level meter | `ui/` | T7 Vitest and Playwright |
| 0.9 | GPIO service: reads potentiometers through an ADC (SPI or I2C) and writes addresses to the core | New `qutix-gpio` crate | Unit tests with a simulated ADC; manual test on the Pi |
| 0.10 | Deployment on the Pi: cross-compilation, systemd service, low-latency audio setup and a step-by-step guide | `docs/{es,en}/install-on-pi.md` and `.deb` package | T8 release; T9 latency measured on the real hardware |

**Suggested order:** 0.1 and T1 to T5 first; then 0.2 to 0.5 (the audio, tested offline); then 0.6 to 0.8 (control and interface); finally 0.9 and 0.10 on the Pi.

## Phase 1: Minimal Studio (v0.2)

Phase 1 turns the pedalboard into a studio: record clean, change the effects afterwards, edit non-destructively and add a programmed drum beat.

**Done when:** I record a riff over the metronome, change its effects and trim it without playing again, add a drum pattern on the grid, save the project, reopen it and it sounds the same.

| # | Task | Deliverable | Automated tests |
| --- | --- | --- | --- |
| 1.1 | Recommended audio interface: measure the current one and define a reference one for the documentation | `docs/{es,en}/hardware.md` | T9 with the chosen interface |
| 1.2 | Global transport and clock: play, stop, position, tempo, time signature and metronome | `qutix-core` and `qutix-engine` | Property: position in bars and in samples always match |
| 1.3 | Project model: tracks, clips, effects and parameters, saved to disk with a format version | `qutix-studio` | Round trip: saving and opening gives the same project; opening old formats |
| 1.4 | Recording of the clean signal to disk, written off the audio thread | `qutix-studio` | Offline recording compared with the input; T4 on the audio thread |
| 1.5 | Playback of audio tracks with their effect chain applied live (re-amping) | `qutix-studio` | Reference audio: same clip with two different chains |
| 1.6 | Non-destructive editing: cut, trim, move, duplicate, fades; undo and redo | `qutix-studio` | Unit tests for each operation; property: undoing everything returns to the initial state |
| 1.7 | MIDI tracks, grid with quantization, drum sampler and simple synthesizer | `qutix-studio` | Reference render of a fixed pattern; quantization properties |
| 1.8 | Studio interface: timeline, tracks, clip editor and grid | `ui/` | Playwright: record, cut and undo against the simulated core |
| 1.9 | Export a track to the library with tempo and key | `qutix-studio` | The exported file matches the offline render |
| 1.10 | Glossary inside the interface: each musical concept with its explanation in context | `ui/` | Test that checks every term used in the UI exists in the glossary |

## Phase 2: AI (v0.3)

Phase 2 turns the voice into editable MIDI clips, all on the Pi and off the audio thread. The test dataset comes first, because without it there is no way to know whether a change improves or worsens the transcription.

**Done when:** I beatbox over the metronome and within a few seconds an editable drum pattern appears on the grid; I hum a melody and hear it with different instruments while keeping the vibrato and dynamics.

| # | Task | Deliverable | Automated tests |
| --- | --- | --- | --- |
| 2.1 | Test dataset: beatbox and humming recordings with their correct transcription annotated by hand | `tests/fixtures/ai/` | Basis for T11 |
| 2.2 | Hit (onset) detection and feature extraction for each hit | `qutix-ai` | T11: share of hits detected above the threshold |
| 2.3 | Personal calibration and a lightweight sound classifier (kick, snare, hi-hat and others) | `qutix-ai` and `ui/` | T11: classification accuracy with the dataset's calibration |
| 2.4 | Quantization against the project tempo and creation of the drum clip | `qutix-ai` | Unit tests with synthetic hits at known times |
| 2.5 | Humming to notes with a lightweight pre-trained model | `qutix-ai` | T11: share of correct notes; processing time on ARM64 |
| 2.6 | Per-note expression curves: fine pitch, volume, brightness and breath | `qutix-ai` | Unit tests with synthetic signals (a known vibrato is detected with its rate) |
| 2.7 | MPE output and a Studio synthesizer that plays it | `qutix-studio` | Reference render of a clip with expression |
| 2.8 | Expression dial from 0% to 100% | `qutix-ai` | Property: 0% gives quantized notes without curves; 100% keeps the original curves |
| 2.9 | Interface flow: record voice, view the transcription, accept it onto the grid | `ui/` | Playwright with a simulated AI result |

Accuracy thresholds are set with the first working version and can only go up afterwards: a PR that lowers them fails CI.

## Phase 3: DJ (v0.4)

Phase 3 adds the decks on top of the engine, clips and mappings that already exist, and solves the problem that started the project: controllers with reliable mappings.

**Done when:** I mix a track made in the Studio with other tracks on 4 synced decks, using a MIDI controller with a verified profile, without dropouts on the Pi.

| # | Task | Deliverable | Automated tests |
| --- | --- | --- | --- |
| 3.1 | Track library: import, decode common formats and store metadata | `qutix-deck` | Decoding unit tests with test files |
| 3.2 | Tempo and key analysis on import | `qutix-deck` | Accuracy on a set of tracks with known BPM and key |
| 3.3 | Streaming from disk with a buffer, without loading whole tracks | `qutix-deck` | T4 on the audio thread; bounded memory use with 4 decks |
| 3.4 | Deck: play, cue, loops, tempo change without changing pitch | `qutix-deck` | Reference audio; property: at +8% tempo the duration shrinks by the expected ratio |
| 3.5 | Sync, crossfader, EQ and per-deck effects | `qutix-deck` | Property: two synced decks do not drift over 10 minutes |
| 3.6 | Headphone pre-listening, including split mono mode for 2-output interfaces | `qutix-engine` | Reference for separated channels |
| 3.7 | Deck interface: waveforms, cue points, mixer | `ui/` | Playwright against the simulated core |
| 3.8 | MIDI device profiles, a wizard to create them and a message monitor | `qutix-control` and `ui/` | T12: replay of recorded sessions per controller |
| 3.9 | Mapping scripts in TypeScript or JavaScript with QuickJS and the `@qutix/mapping-api` types package | `qutix-control` | Unit tests of the script API; typing checked with `tsc` in CI |
| 3.10 | HID controllers | `qutix-control` | Replay of recorded HID sessions |
| 3.11 | Mixxx mapping importer | `qutix-control` | Sample mappings imported and tested with recorded sessions |
| 3.12 | Device compatibility table with a quality level | `docs/{es,en}/controllers.md` | Generated from the profiles and their tests |

## Phase 4 and the road to 1.0

Phase 4 opens Qutix up to others (v0.5), and 1.0 arrives when someone who did not take part in development can install it on their Pi and use all four modules by following only the documentation.

| # | Task | Deliverable | Automated tests |
| --- | --- | --- | --- |
| 4.1 | LV2 plugin hosting in effect chains | `qutix-fx` | Reference with a free LV2 plugin installed in CI |
| 4.2 | Public API for third-party modules and effects, with an example module | `docs/{es,en}/extending.md` | The example module builds and passes its tests in CI |
| 4.3 | More homemade GPIO hardware: buttons, encoders, LEDs | `qutix-gpio` | Unit tests with simulated hardware |
| 4.4 | Web or touch interface as an alternative client | New client | Playwright |
| 4.5 | More virtual instruments and presets | `qutix-studio` | Render references |
| 4.6 | Full review of the English documentation by someone who did not take part in the translation | `docs/en/` | Link check in CI |

**Criteria for 1.0:**

- All four modules meet their phase's definition of done.
- A one-hour session on the Pi without audio dropouts (`pi-hil.yml` test).
- Installation from the `.deb` and the guide tested by someone outside the project.
- Stable project format and API, with compatibility guaranteed within 1.x.

## Way of working

Every task in this plan is a GitHub issue and every phase a milestone, so progress is visible in the repo and not only in this document.

- **Issues and milestones:** one milestone per phase (`v0.1` to `v0.5`); one issue per task with its number (`0.4`, `T3`) and its definition of done.
- **Branches:** `main` always builds and passes the tests. Each task is worked on in a short branch (`feat/0.4-fx-chain`, `test/t3-references`, `fix/...`).
- **Pull requests:** one per task or part of a task, describing what changes and how it was tested. Squash-merged when CI is green.
- **Versions:** semantic versioning. When each phase closes, the tag is created (`v0.1.0`) and `release.yml` publishes the packages.
- **Changelog:** `CHANGELOG.md` updated in every PR that changes something visible.
- **Decisions:** new design decisions are recorded in `docs/{es,en}/design/` with what was discarded and why.
- **Languages:** documentation is written in Spanish and English from the start, with the same path under `docs/es/` and `docs/en/`; code and its comments are in English.

**Definition of done for a task:** the code is on `main`, has automated tests that run in CI, the public documentation is up to date and, if it touches audio, it was tested at least once on the Pi.

## Open decisions and libraries to validate

No library joins the project without a small proof of concept in the task where it is needed; the ones in this table are candidates, not decisions.

**Open decisions:**

| Decision | Options | Decided in |
| --- | --- | --- |
| API message format | **Decided:** JSON over WebSocket; binary only if a measurement justifies it | 0.1 (done) |
| Interface framework inside Tauri | React, Svelte, Solid | 0.8 |
| Recommended audio interface | To be defined after measuring the current one | 1.1 |
| Project file format | TOML plus an audio folder; SQLite database | 1.3 |
| Language of the public documentation | **Decided:** Spanish and English from the start | 2026-12-14 |

**Candidate libraries:**

| Need | Candidate | Task | Note |
| --- | --- | --- | --- |
| Audio input and output | `cpal` | 0.2 | On the Pi, evaluate JACK or PipeWire directly if latency is not good enough |
| Non-blocking queues | `rtrb` | 0.3 | |
| Detect allocations on the audio thread | `assert_no_alloc` | T4 | |
| API server | `tokio` with `tokio-tungstenite` or `axum` | 0.7 | |
| Configuration and mappings | `serde` and `toml` | 0.6 | |
| Read and write WAV | `hound` | T3 and 1.4 | |
| Decode MP3, FLAC and others | `symphonia` | 3.1 | |
| MIDI | `midir` | 3.8 | |
| HID | `hidapi` | 3.10 | |
| GPIO, SPI and I2C on the Pi | `rppal` | 0.9 | |
| JavaScript scripts | `rquickjs` | 3.9 | |
| Strip TypeScript types | `swc` | 3.9 | |
| AI models | `tract` or `ort` (ONNX Runtime) | 2.5 | `tract` is pure Rust and simpler to build for ARM64 |
| Tempo change without pitch change | Rubber Band or a Rust alternative | 3.4 | Rubber Band is GPL, compatible with Qutix's license |
| Tests | `proptest`, `criterion`, `cargo-llvm-cov`, `cargo-deny` | Stage T | |
