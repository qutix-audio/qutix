# Cómo contribuir a Qutix

Gracias por el interés. El proyecto está en una etapa temprana, así que antes de un cambio grande conviene abrir un issue para conversarlo.

## Principios

Las decisiones se toman según los principios de [docs/vision-y-arquitectura.md](docs/vision-y-arquitectura.md). Los dos más importantes al escribir código:

1. **El audio nunca se corta.** Lo que corre en el hilo de audio (`Module::process`, `Module::set_param`) no reserva memoria, no toma locks y no hace entrada/salida.
2. **Modular por contrato.** Un módulo no importa a otro: se comunican solo a través de `qutix-core`.

## Antes de abrir un pull request

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

La integración continua corre lo mismo en Linux x86_64, Linux ARM64 y Windows.

## Convenciones

- Nombres de tipos, funciones y variables en inglés; comentarios y documentación en español.
- Cada elemento público lleva documentación (`missing_docs` está activo).
- Cada archivo fuente empieza con `// SPDX-License-Identifier: GPL-3.0-or-later`.
- Mensajes de commit cortos y en imperativo: "Agrega efecto de delay", "Corrige latencia en la Pi".

## Licencia

Al contribuir aceptás que tu aporte se publique bajo [GPL-3.0-or-later](LICENSE).
