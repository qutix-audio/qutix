# Qutix

**English** | [Español](README.es.md)

Open source audio workstation for the Raspberry Pi 5: live effects for instruments, music production, a DJ interface with up to 4 decks and AI voice-to-notes transcription, in a single modular program.

> **Status:** early development. The repository holds the project skeleton; phase 0 (live guitar effects) is about to start.

## What it will do

| Module | What it does | Phase |
| --- | --- | --- |
| **Live FX** | Real-time effect chains for guitar or other instruments. Works as a pedalboard or inside the Studio | 0 |
| **Studio** | Production with tracks and clips: record clean, change the effects later, edit non-destructively | 1 |
| **AI** | Beatbox to drums, humming to melody and voice to instrument with expression, all as editable MIDI clips | 2 |
| **DJ decks** | Up to 4 synced decks, with support for MIDI and HID controllers | 3 |

Each module works on its own, and they all combine: record a riff, hum the drums, let the AI turn them into an editable pattern, then mix the track on a deck.

Everything is configurable: every parameter has an address (for example `fx/guitarra/delay/mix`) that can be controlled from the keyboard, a controller, a script or a homemade potentiometer wired to the Pi's GPIO.

## Architecture in one line

A headless Rust core (`qutixd`) runs the audio and exposes an API; the interface (Tauri + TypeScript), the controls and the GPIO service are clients. Modules never talk to each other directly: they share clips, a clock, an audio graph and an event bus defined in `qutix-core`.

The full design is in [docs/en/vision.md](docs/en/vision.md); the implementation plan, in [docs/en/plan.md](docs/en/plan.md).

## Repository layout

```
crates/
  qutix-core/      Shared types and contracts (addresses, parameters, module, tempo)
  qutix-engine/    Audio engine, processor chain and offline rendering
  qutix-fx/        Live effects
  qutix-studio/    Music production
  qutix-ai/        Voice to MIDI clips
  qutix-deck/      DJ decks
  qutix-control/   Event bus, device profiles and mappings
  qutix-daemon/    The qutixd binary: the headless core
ui/                Tauri interface (created in phase 0)
docs/en/, docs/es/ Documentation in English and Spanish
```

## Build and test

Requirements: stable [Rust](https://rustup.rs) (1.85 or newer). On Linux, also the ALSA headers (`sudo apt install libasound2-dev` on Debian, Ubuntu and Raspberry Pi OS).

```sh
cargo build
cargo test --workspace
cargo run -p qutix-daemon
```

Before pushing changes:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
```

## Try it with your instrument

Plug the instrument into the audio interface and run:

```sh
cargo run --release -p qutix-daemon -- devices
cargo run --release -p qutix-daemon -- run --input "<part of the interface name>" --gain-db -6
```

`run` plays the input through Qutix to the output until you press Enter, and reports any gaps in the audio. `qutixd` without arguments lists every option.

## Platforms

- **Target:** Raspberry Pi 5 with 64-bit Raspberry Pi OS.
- **Development:** Windows, Linux or macOS. Continuous integration builds and tests on Linux x86_64, Linux ARM64 and Windows.

Instructions to build and install on the Pi are added during phase 0.

## Name

"Qu" for quad, the four functions, plus "tix". Qutix does not use the Qt framework.

## License

[GPL-3.0-or-later](LICENSE). You can use, study, modify and redistribute Qutix; modified versions you distribute must remain open under the same license.
