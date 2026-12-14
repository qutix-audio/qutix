# Cómo contribuir a Qutix

[English](CONTRIBUTING.md) | **Español**

Gracias por el interés. El proyecto está en una etapa temprana, así que antes de un cambio grande conviene abrir un issue para conversarlo.

## Principios

Las decisiones se toman según los principios de [docs/es/vision.md](docs/es/vision.md). Los dos más importantes al escribir código:

1. **El audio nunca se corta.** Lo que corre en el hilo de audio (`Module::process`, `Module::set_param`) no reserva memoria, no toma locks y no hace entrada/salida.
2. **Modular por contrato.** Un módulo no importa a otro: se comunican solo a través de `qutix-core`.

## Antes de abrir un pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

La integración continua corre lo mismo en Linux x86_64, Linux ARM64 y Windows. Además verifica que las dependencias tengan licencias compatibles con la GPL y no tengan vulnerabilidades conocidas (`cargo deny check`, configurado en `deny.toml`), y que la cobertura de líneas no baje del mínimo de `.github/coverage-min.txt`. El código que solo puede correr contra una placa de audio real queda fuera de esa medición (la lista está en `.github/coverage-ignore.txt` y tiene que ser corta) y se prueba en la Pi; la lógica que se puede separar del hardware va en archivos aparte, con sus tests.

## Tests de audio

- **Audio de referencia:** los tests de `crates/*/tests/reference.rs` procesan una señal fija y la comparan con un WAV guardado en `tests/reference/`. Si un cambio en el sonido es intencional, regenerá las referencias con `QUTIX_BLESS=1 cargo test` (en PowerShell: `$env:QUTIX_BLESS=1; cargo test`), escuchá el antes y el después y subí los archivos nuevos en el mismo PR.
- **Tiempo real:** los tests de `crates/*/tests/realtime.rs` fallan si un procesador reserva memoria en el hilo de audio. Cada efecto nuevo suma un caso ahí y al menos una referencia de audio.

## Convenciones

- Código en inglés: nombres de tipos, funciones y variables, comentarios y documentación de Rust (`///`).
- Documentación del proyecto en español **y** en inglés: cada archivo de `docs/es/` tiene su par con la misma ruta en `docs/en/`, y lo mismo `README` y `CONTRIBUTING`. Un PR que cambia un documento actualiza los dos idiomas; el CI lo verifica.
- Cada elemento público lleva documentación (`missing_docs` está activo).
- Cada archivo fuente empieza con `// SPDX-License-Identifier: GPL-3.0-or-later`.
- Mensajes de commit cortos y en imperativo: "Agrega efecto de delay", "Corrige latencia en la Pi".

## Licencia

Al contribuir aceptás que tu aporte se publique bajo [GPL-3.0-or-later](LICENSE).
