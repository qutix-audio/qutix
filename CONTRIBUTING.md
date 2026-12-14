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

Continuous integration runs the same on Linux x86_64, Linux ARM64 and Windows.

## Conventions

- Code in English: names of types, functions and variables, comments and Rust documentation (`///`).
- Project documentation in Spanish **and** English: every file in `docs/en/` has a counterpart with the same path in `docs/es/`, and so do `README` and `CONTRIBUTING`. A PR that changes a document updates both languages; CI checks it.
- Every public item is documented (`missing_docs` is enabled).
- Every source file starts with `// SPDX-License-Identifier: GPL-3.0-or-later`.
- Short commit messages in the imperative mood: "Add delay effect", "Fix latency on the Pi".

## License

By contributing you agree that your contribution is published under [GPL-3.0-or-later](LICENSE).
