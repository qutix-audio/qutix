# Contributing to Qutix

**English** | [Español](CONTRIBUTING.es.md)

Thanks for your interest. The project is at an early stage, so before a large change it is best to open an issue to discuss it.

## Principles

Decisions follow the principles in [docs/en/vision.md](docs/en/vision.md). The two most important when writing code:

1. **Audio never drops out.** Whatever runs on the audio thread (`Module::process`, `Module::set_param`) does not allocate memory, does not take locks and does no I/O.
2. **Modular by contract.** A module never imports another one: they communicate only through `qutix-core`.

## Before opening a pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Continuous integration runs the same on Linux x86_64, Linux ARM64 and Windows. It also checks that dependencies have GPL-compatible licenses and no known vulnerabilities (`cargo deny check`, configured in `deny.toml`), and that line coverage does not fall below the minimum in `.github/coverage-min.txt`. Code that can only run against a real audio interface is left out of that measurement (the list is in `.github/coverage-ignore.txt` and must stay short) and is tested on the Pi; logic that can be separated from the hardware goes in its own files, with tests.

## Audio tests

- **Reference audio:** the tests in `crates/*/tests/reference.rs` process a fixed signal and compare it with a WAV stored in `tests/reference/`. If a change to the sound is intended, regenerate the references with `QUTIX_BLESS=1 cargo test` (in PowerShell: `$env:QUTIX_BLESS=1; cargo test`), listen to the before and after and commit the new files in the same PR.
- **Real time:** the tests in `crates/*/tests/realtime.rs` fail if a processor allocates memory on the audio thread. Every new effect adds a case there and at least one reference audio test.

## Conventions

- Code in English: names of types, functions and variables, comments and Rust documentation (`///`).
- Project documentation in Spanish **and** English: every file in `docs/en/` has a counterpart with the same path in `docs/es/`, and so do `README` and `CONTRIBUTING`. A PR that changes a document updates both languages; CI checks it.
- Every public item is documented (`missing_docs` is enabled).
- Every source file starts with `// SPDX-License-Identifier: GPL-3.0-or-later`.
- Short commit messages in the imperative mood: "Add delay effect", "Fix latency on the Pi".

## License

By contributing you agree that your contribution is published under [GPL-3.0-or-later](LICENSE).
