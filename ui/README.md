# Interfaz de Qutix

La interfaz es una aplicación Tauri con TypeScript. Es un cliente más del núcleo (`qutixd`): se conecta a su API, tanto en la misma máquina como por la red a una Raspberry Pi.

Se crea al empezar la fase 0 con:

```sh
npm create tauri-app@latest
```

Cuando exista, su parte en Rust (`src-tauri`) se suma al workspace de Cargo de la raíz.
