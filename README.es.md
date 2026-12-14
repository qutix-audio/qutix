# Qutix

[English](README.md) | **Español**

Estación de audio open source para Raspberry Pi 5: efectos en vivo para instrumentos, producción musical, interfaz de DJ de hasta 4 decks y transcripción de voz a notas con IA, en un solo programa modular.

> **Estado:** desarrollo temprano. El repositorio tiene el esqueleto del proyecto; la fase 0 (efectos de guitarra en vivo) está por empezar.

## Qué va a hacer

| Módulo | Qué hace | Fase |
| --- | --- | --- |
| **FX en vivo** | Cadenas de efectos en tiempo real para guitarra u otros instrumentos. Funciona como pedalera o dentro del Studio | 0 |
| **Studio** | Producción con pistas y clips: grabás limpio, cambiás los efectos después, editás sin destruir | 1 |
| **IA** | Beatbox a batería, tarareo a melodía y voz a instrumento con expresión, todo como clips MIDI editables | 2 |
| **Decks DJ** | Hasta 4 decks sincronizados, con soporte de controladoras MIDI y HID | 3 |

Cada módulo funciona por separado, y todos se combinan: grabás un riff, tarareás la batería, la IA la convierte en un patrón editable y después mezclás el tema en un deck.

Todo es configurable: cada parámetro tiene una dirección (por ejemplo `fx/guitarra/delay/mix`) que se puede controlar desde el teclado, una controladora, un script o un potenciómetro casero conectado a los GPIO de la Pi.

## Arquitectura en una línea

Un núcleo headless en Rust (`qutixd`) corre el audio y expone una API; la interfaz (Tauri + TypeScript), los controles y el servicio GPIO son clientes. Los módulos nunca se hablan directo: comparten clips, un reloj, un grafo de audio y un bus de eventos definidos en `qutix-core`.

El diseño completo está en [docs/es/vision.md](docs/es/vision.md); el plan de implementación, en [docs/es/plan.md](docs/es/plan.md).

## Estructura del repositorio

```
crates/
  qutix-core/      Tipos y contratos compartidos (direcciones, parámetros, módulo, tempo)
  qutix-engine/    Motor de audio, cadena de procesadores y render offline
  qutix-fx/        Efectos en vivo
  qutix-studio/    Producción musical
  qutix-ai/        Voz a clips MIDI
  qutix-deck/      Decks de DJ
  qutix-control/   Bus de eventos, perfiles de dispositivo y mappings
  qutix-daemon/    Binario qutixd: el núcleo headless
ui/                Interfaz Tauri (se crea en la fase 0)
docs/es/, docs/en/ Documentación en español y en inglés
```

## Compilar y probar

Requisitos: [Rust](https://rustup.rs) estable (1.85 o más nuevo). En Linux, además, los encabezados de ALSA (`sudo apt install libasound2-dev` en Debian, Ubuntu y Raspberry Pi OS).

```sh
cargo build
cargo test --workspace
cargo run -p qutix-daemon
```

Antes de subir cambios:

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
```

## Probalo con tu instrumento

Conectá el instrumento a la placa de audio y corré:

```sh
cargo run --release -p qutix-daemon -- devices
cargo run --release -p qutix-daemon -- run --input "<parte del nombre de la placa>" --gain-db -6
```

`run` pasa la entrada por Qutix hacia la salida hasta que apretás Enter, y al final avisa si hubo cortes en el audio. `qutixd` sin argumentos muestra todas las opciones.

## Plataformas

- **Objetivo:** Raspberry Pi 5 con Raspberry Pi OS de 64 bits.
- **Desarrollo:** Windows, Linux o macOS. La integración continua compila y prueba en Linux x86_64, Linux ARM64 y Windows.

Las instrucciones para compilar e instalar en la Pi se agregan durante la fase 0.

## Nombre

"Qu" por quad, las cuatro funciones, más "tix". Qutix no usa el framework Qt.

## Licencia

[GPL-3.0-or-later](LICENSE). Podés usar, estudiar, modificar y redistribuir Qutix; las versiones modificadas que distribuyas tienen que seguir siendo abiertas bajo la misma licencia.
