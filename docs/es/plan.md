# Qutix: plan de implementación

[English](../en/plan.md) | **Español**

Última actualización: 2026-12-14

## Cómo seguimos ahora

El esqueleto está en `qutix-audio/qutix`, el diseño del núcleo (tarea 0.1) está aprobado y la base de tests de audio ya corre en CI. Lo siguiente es el audio en tiempo real.

Qutix llega a la versión 1.0 en cinco fases. Cada fase cierra con una versión publicada (v0.1 a v0.5) y su criterio de terminado probado en la Pi. Los tests automáticos no son una fase aparte al final: son la **Etapa T**, que arranca primero y acompaña todo el proyecto.

**Próximos pasos:**

1. Colas sin bloqueo para cambiar parámetros desde otros hilos (tarea 0.3).
2. Cadena de efectos con bypass y efectos básicos (tareas 0.4 y 0.5).
3. Bus de eventos y mappings de teclado (tarea 0.6).

Ya están hechos: la protección de `main` (T1), el render offline (T2), los tests de audio de referencia (T3), el detector de reservas de memoria (T4), el control de licencias y cobertura (T5), el backend de audio real y el nulo (0.2) y la migración de `qutix-core` y `qutix-fx` al contrato de [design/core.md](design/core.md).

## El plan de un vistazo

Cinco fases en orden, cada una con su versión, y una etapa de tests que corre debajo de todas desde el primer día.

```mermaid
flowchart LR
    F0["Fase 0<br/>Esqueleto<br/>v0.1"] --> F1["Fase 1<br/>Studio<br/>v0.2"] --> F2["Fase 2<br/>IA<br/>v0.3"] --> F3["Fase 3<br/>DJ<br/>v0.4"] --> F4["Fase 4<br/>Extras<br/>v0.5"] --> V1["Estable<br/>v1.0"]
    T0["T1 a T9<br/>Base completa"] -.-> F0
    T10["T10<br/>Benchmarks ARM64"] -.-> F1
    T11["T11<br/>Precisión IA"] -.-> F2
    T12["T12<br/>Sesiones MIDI"] -.-> F3
    TP["Plugins LV2 y<br/>módulos de terceros"] -.-> F4
    T1H["1 h sin cortes<br/>en la Pi"] -.-> V1
```

La fase 0 concentra casi toda la infraestructura de tests; las siguientes suman solo lo específico de cada módulo. Cada PR se prueba en Linux x86_64, Linux ARM64 y Windows; nada entra a `main` sin CI verde.

## Etapa T: tests automáticos

Ningún cambio entra a `main` sin que GitHub Actions lo compile y lo pruebe en Linux x86_64, Linux ARM64 y Windows. La etapa arranca antes que el audio, porque un motor de tiempo real sin tests se rompe en silencio.

### Niveles de test

| Nivel | Qué verifica | Herramienta | Cuándo corre |
| --- | --- | --- | --- |
| Unitarios | Lógica pura: direcciones, tempo, parsers de perfiles y mappings, modelo de proyecto | `cargo test` | Cada PR |
| Propiedades | Invariantes con entradas aleatorias: ningún efecto devuelve NaN ni infinito, 0 dB no cambia la señal, cuantizar dos veces da lo mismo | `proptest` | Cada PR (versión corta) y nightly (versión larga) |
| Audio de referencia | Se procesa un archivo de entrada fijo por una cadena y se compara contra un WAV de referencia con tolerancia | Backend offline + `hound` | Cada PR |
| Tiempo real | Que `process()` no reserve memoria ni tome locks | `assert_no_alloc` en builds de test | Cada PR |
| Integración del núcleo | Se levanta `qutixd` con backend falso, un cliente se conecta por la API, cambia parámetros y recibe eventos | Tests en `tests/` + cliente WebSocket | Cada PR |
| Mappings | Se reproducen sesiones grabadas de teclado, MIDI y GPIO simulado y se verifican los cambios de parámetros | Formato de sesión propio | Cada PR |
| Interfaz | Componentes, estado y flujos de la UI contra un núcleo simulado | Vitest y Playwright | Cada PR |
| Precisión de IA | Un dataset fijo de beatbox y tarareos tiene que superar umbrales de acierto (golpes detectados, notas correctas) | `cargo test --release` con feature `accuracy` | Nightly y PRs que tocan `qutix-ai` |
| Rendimiento | Tiempo de proceso por bloque de cada efecto y cadena en ARM64, comparado con la corrida anterior | `criterion` | Nightly |
| Hardware real | Latencia ida y vuelta y cortes de audio (xruns) en la Pi con la placa real y un cable de loopback | Runner self-hosted en la Pi | Manual y antes de cada release |

### Workflows de GitHub Actions

| Workflow | Disparador | Qué corre |
| --- | --- | --- |
| `ci.yml` (ya existe) | Push a `main` y cada PR | Formato, clippy y todos los tests rápidos en las tres plataformas; documentación sin advertencias; check de documentación bilingüe; tests de UI |
| `quality.yml` | Cada PR | `cargo-deny` (licencias compatibles con GPL y vulnerabilidades conocidas) y cobertura con `cargo-llvm-cov` publicada en el PR |
| `nightly.yml` | Todos los días y manual | Propiedades largas, precisión de IA y benchmarks en ARM64 contra la línea base |
| `release.yml` | Tag `vX.Y.Z` | Paquete `.deb` ARM64 para la Pi, instalador de Windows y GitHub Release con changelog |
| `pi-hil.yml` | Manual y antes de cada release | Tests de hardware real en el runner de la Pi |

El runner de la Pi nunca ejecuta PRs de forks: en un repo público, eso permitiría correr código ajeno en tu red. Solo corre a mano o sobre `main`.

### Reglas para mergear

- `main` protegida: sin push directo, todo entra por PR con `ci.yml` y `quality.yml` en verde.
- Cada bug arreglado viene con el test que lo reproduce.
- La cobertura de líneas no puede quedar debajo del mínimo de `.github/coverage-min.txt` (85% al empezar, con 88,4% medido). El mínimo solo sube: cuando la cobertura mejora de forma estable, se sube en el mismo PR.
- Las referencias de audio solo se regeneran con un comando explícito y el cambio se revisa escuchando el antes y el después.

### Tareas de la Etapa T

| # | Tarea | Fase |
| --- | --- | --- |
| T1 | CI verde en las tres plataformas y protección de `main` | 0 (hecha) |
| T2 | Backend de audio falso y offline, para procesar sin placa | 0 (hecha) |
| T3 | Tests de audio de referencia y comando para regenerarlas | 0 (hecha) |
| T4 | Detector de reservas de memoria en el hilo de audio | 0 (hecha) |
| T5 | `quality.yml` con `cargo-deny` y cobertura | 0 (hecha) |
| T6 | Tests de integración del núcleo por API | 0 |
| T7 | Tests de UI con Vitest y Playwright | 0 |
| T8 | `release.yml` para publicar v0.1 | 0 |
| T9 | Runner en la Pi y `pi-hil.yml` con medición de latencia | 0 |
| T10 | `nightly.yml` con benchmarks en ARM64 | 1 |
| T11 | Dataset y tests de precisión de IA | 2 |
| T12 | Grabación y reproducción de sesiones de controladoras | 3 |
| T13 | Verificar que cada documento exista en español y en inglés | 0 (hecha) |

## Fase 0: Esqueleto (v0.1)

La fase 0 entrega una pedalera de guitarra que corre en la Pi, se controla desde la PC por la red y responde a un potenciómetro casero. Es la fase más larga porque construye todo lo que las demás reutilizan: motor, API, control, interfaz, despliegue y tests.

**Listo cuando:** toco la guitarra con efectos en la Pi, un potenciómetro controla un efecto, la latencia está medida y documentada, y v0.1 está publicada en GitHub Releases.

| # | Tarea | Entregable | Tests automáticos |
| --- | --- | --- | --- |
| 0.1 | Diseño del contrato de módulo, el modelo de hilos y la API del núcleo | `docs/{es,en}/design/core.md` | Revisión en PR |
| 0.2 | Motor de audio con backends intercambiables: real (cpal, en Windows y Linux) y falso (offline) | Nuevo crate `qutix-engine` | T2: el backend falso procesa bloques sin placa |
| 0.3 | Hilo de audio con colas sin bloqueo para parámetros y eventos; suavizado de parámetros para evitar clics | `qutix-engine` | T4 sin reservas de memoria; propiedad: cada cambio llega en rampa, sin saltos |
| 0.4 | Cadena de efectos: entrada, efectos en orden, salida, con bypass por efecto | `qutix-fx::Chain` | Audio de referencia de una cadena completa |
| 0.5 | Efectos básicos: ganancia, compuerta de ruido, overdrive, delay, reverb simple y afinador | `qutix-fx` | Referencia y propiedades por efecto; el afinador detecta notas de archivos de prueba |
| 0.6 | Bus de eventos y mappings de teclado en TOML | `qutix-control` | Unitarios del parser; reproducción de sesiones de teclado |
| 0.7 | API del núcleo por WebSocket: listar módulos y parámetros, cambiar valores, suscribirse a eventos y niveles | `qutix-daemon` | T6 integración por API |
| 0.8 | Interfaz Tauri: conectar a un núcleo local o remoto, ver la cadena, perillas, presets y vúmetro | `ui/` | T7 Vitest y Playwright |
| 0.9 | Servicio GPIO: lee potenciómetros por ADC (SPI o I2C) y escribe direcciones en el núcleo | Nuevo crate `qutix-gpio` | Unitarios con un ADC simulado; prueba manual en la Pi |
| 0.10 | Despliegue en la Pi: compilación cruzada, servicio systemd, configuración de audio de baja latencia y guía paso a paso | `docs/{es,en}/install-on-pi.md` y paquete `.deb` | T8 release; T9 latencia medida en el hardware real |

**Orden sugerido:** 0.1 y T1 a T5 primero; después 0.2 a 0.5 (el audio, probado offline); después 0.6 a 0.8 (control e interfaz); al final 0.9 y 0.10 en la Pi.

## Fase 1: Studio mínimo (v0.2)

La fase 1 convierte la pedalera en un estudio: grabar limpio, cambiar los efectos después, editar sin destruir y sumar una batería programada.

**Listo cuando:** grabo un riff sobre el metrónomo, cambio sus efectos y lo recorto sin volver a tocar, le agrego un patrón de batería en la grilla, guardo el proyecto, lo vuelvo a abrir y suena igual.

| # | Tarea | Entregable | Tests automáticos |
| --- | --- | --- | --- |
| 1.1 | Placa de audio recomendada: medir la actual y definir una de referencia para la documentación | `docs/{es,en}/hardware.md` | T9 con la placa elegida |
| 1.2 | Transporte y reloj global: play, stop, posición, tempo, compás y metrónomo | `qutix-core` y `qutix-engine` | Propiedades: la posición en compases y en muestras siempre coincide |
| 1.3 | Modelo de proyecto: pistas, clips, efectos y parámetros, guardado en disco con versión de formato | `qutix-studio` | Ida y vuelta: guardar y abrir da el mismo proyecto; abrir formatos viejos |
| 1.4 | Grabación de la señal limpia a disco, escrita fuera del hilo de audio | `qutix-studio` | Grabación offline comparada con la entrada; T4 en el hilo de audio |
| 1.5 | Reproducción de pistas de audio con su cadena de efectos aplicada en vivo (re-amping) | `qutix-studio` | Audio de referencia: mismo clip con dos cadenas distintas |
| 1.6 | Edición no destructiva: cortar, recortar, mover, duplicar, fundidos; deshacer y rehacer | `qutix-studio` | Unitarios de cada operación; propiedad: deshacer todo vuelve al estado inicial |
| 1.7 | Pistas MIDI, grilla con cuantización, sampler de batería y sintetizador simple | `qutix-studio` | Referencia del render de un patrón fijo; propiedades de cuantización |
| 1.8 | Interfaz del Studio: línea de tiempo, pistas, editor de clips y grilla | `ui/` | Playwright: grabar, cortar y deshacer contra el núcleo simulado |
| 1.9 | Exportar un tema a la biblioteca con tempo y tonalidad | `qutix-studio` | El archivo exportado coincide con el render offline |
| 1.10 | Glosario dentro de la interfaz: cada concepto musical con su explicación en contexto | `ui/` | Test que verifica que cada término usado en la UI existe en el glosario |

## Fase 2: IA (v0.3)

La fase 2 convierte la voz en clips MIDI editables, todo en la Pi y fuera del hilo de audio. Primero se arma el dataset de prueba, porque sin él no hay forma de saber si un cambio mejora o empeora la transcripción.

**Listo cuando:** hago beatbox sobre el metrónomo y en pocos segundos aparece un patrón de batería editable en la grilla; tarareo una melodía y la escucho con distintos instrumentos conservando el vibrato y la dinámica.

| # | Tarea | Entregable | Tests automáticos |
| --- | --- | --- | --- |
| 2.1 | Dataset de prueba: grabaciones de beatbox y tarareos con su transcripción correcta anotada a mano | `tests/fixtures/ai/` | Base de T11 |
| 2.2 | Detección de golpes (onsets) y extracción de características de cada golpe | `qutix-ai` | T11: porcentaje de golpes detectados por encima del umbral |
| 2.3 | Calibración personal y clasificador liviano de sonidos (bombo, redoblante, hi-hat y otros) | `qutix-ai` y `ui/` | T11: acierto de clasificación con la calibración del dataset |
| 2.4 | Cuantización contra el tempo del proyecto y creación del clip de batería | `qutix-ai` | Unitarios con golpes sintéticos en tiempos conocidos |
| 2.5 | Tarareo a notas con un modelo preentrenado liviano | `qutix-ai` | T11: porcentaje de notas correctas; tiempo de proceso en ARM64 |
| 2.6 | Curvas de expresión por nota: afinación fina, volumen, brillo y aire | `qutix-ai` | Unitarios con señales sintéticas (un vibrato conocido se detecta con su frecuencia) |
| 2.7 | Salida MPE y un sintetizador del Studio que la toque | `qutix-studio` | Referencia del render de un clip con expresión |
| 2.8 | Dial de expresión de 0% a 100% | `qutix-ai` | Propiedad: 0% da notas cuantizadas sin curvas; 100% conserva las curvas originales |
| 2.9 | Flujo en la interfaz: grabar voz, ver la transcripción, aceptarla en la grilla | `ui/` | Playwright con un resultado de IA simulado |

Los umbrales de acierto se fijan con la primera versión que funcione y después solo pueden subir: un PR que los baja falla en CI.

## Fase 3: DJ (v0.4)

La fase 3 suma los decks sobre el motor, los clips y los mappings que ya existen, y cierra el problema que dio origen al proyecto: controladoras con mappings confiables.

**Listo cuando:** mezclo un tema hecho en el Studio con otros temas en 4 decks sincronizados, usando una controladora MIDI con un perfil verificado, sin cortes en la Pi.

| # | Tarea | Entregable | Tests automáticos |
| --- | --- | --- | --- |
| 3.1 | Biblioteca de temas: importar, decodificar formatos comunes y guardar metadatos | `qutix-deck` | Unitarios de decodificación con archivos de prueba |
| 3.2 | Análisis de tempo y tonalidad al importar | `qutix-deck` | Precisión sobre un set de temas con BPM y tonalidad conocidos |
| 3.3 | Lectura desde disco con buffer, sin cargar temas enteros | `qutix-deck` | T4 en el hilo de audio; uso de memoria acotado con 4 decks |
| 3.4 | Deck: play, cue, loops, cambio de tempo sin cambiar el tono | `qutix-deck` | Audio de referencia; propiedad: a +8% de tempo la duración baja en la proporción esperada |
| 3.5 | Sincronización, crossfader, EQ y efectos por deck | `qutix-deck` | Propiedad: dos decks sincronizados no se desfasan en 10 minutos |
| 3.6 | Preescucha por auriculares, incluido el modo mono dividido para placas de 2 salidas | `qutix-engine` | Referencia de canales separados |
| 3.7 | Interfaz de decks: formas de onda, cue points, mezclador | `ui/` | Playwright contra el núcleo simulado |
| 3.8 | Perfiles de dispositivo MIDI, asistente para crearlos y monitor de mensajes | `qutix-control` y `ui/` | T12: reproducción de sesiones grabadas por controladora |
| 3.9 | Scripts de mappings en TypeScript o JavaScript con QuickJS y paquete de tipos `@qutix/mapping-api` | `qutix-control` | Unitarios de la API de scripts; tipado verificado con `tsc` en CI |
| 3.10 | Controladoras HID | `qutix-control` | Reproducción de sesiones HID grabadas |
| 3.11 | Importador de mappings de Mixxx | `qutix-control` | Mappings de ejemplo importados y probados con sesiones grabadas |
| 3.12 | Tabla de compatibilidad de dispositivos con nivel de calidad | `docs/{es,en}/controllers.md` | Generada desde los perfiles y sus tests |

## Fase 4 y camino a la 1.0

La fase 4 abre Qutix a otros (v0.5) y la 1.0 llega cuando una persona que no participó del desarrollo puede instalarlo en su Pi y usar los cuatro módulos siguiendo solo la documentación.

| # | Tarea | Entregable | Tests automáticos |
| --- | --- | --- | --- |
| 4.1 | Hosting de plugins LV2 en las cadenas de efectos | `qutix-fx` | Referencia con un plugin LV2 libre instalado en CI |
| 4.2 | API pública para módulos y efectos de terceros, con un módulo de ejemplo | `docs/{es,en}/extending.md` | El módulo de ejemplo compila y pasa sus tests en CI |
| 4.3 | Más hardware casero por GPIO: botones, encoders, LEDs | `qutix-gpio` | Unitarios con hardware simulado |
| 4.4 | Interfaz web o táctil como cliente alternativo | Nuevo cliente | Playwright |
| 4.5 | Más instrumentos virtuales y presets | `qutix-studio` | Referencias de render |
| 4.6 | Revisión completa de la documentación en inglés por alguien que no participó de la traducción | `docs/en/` | Verificación de enlaces en CI |

**Criterios para la 1.0:**

- Los cuatro módulos cumplen el criterio de terminado de su fase.
- Una sesión de una hora en la Pi sin cortes de audio (test de `pi-hil.yml`).
- Instalación desde el `.deb` y guía probadas por alguien externo al proyecto.
- Formato de proyecto y API estables, con compatibilidad garantizada dentro de la 1.x.

## Forma de trabajo

Cada tarea de este plan es un issue de GitHub y cada fase un milestone, así el avance se ve en el repo y no solo en este documento.

- **Issues y milestones:** un milestone por fase (`v0.1` a `v0.5`); un issue por tarea con su número (`0.4`, `T3`) y su criterio de terminado.
- **Ramas:** `main` siempre compila y pasa los tests. Cada tarea se trabaja en una rama corta (`feat/0.4-cadena-fx`, `test/t3-referencias`, `fix/...`).
- **Pull requests:** uno por tarea o parte de tarea, con descripción de qué cambia y cómo se probó. Se mergea con squash cuando el CI está verde.
- **Versiones:** versionado semántico. Al cerrar cada fase se crea el tag (`v0.1.0`) y `release.yml` publica los paquetes.
- **Changelog:** `CHANGELOG.md` actualizado en cada PR que cambia algo visible.
- **Decisiones:** las decisiones de diseño nuevas se registran en `docs/{es,en}/design/` con lo que se descartó y por qué.
- **Idiomas:** la documentación se escribe en español y en inglés desde el inicio, con la misma ruta en `docs/es/` y `docs/en/`; el código y sus comentarios, en inglés.

**Definición de terminado de una tarea:** el código está en `main`, tiene tests automáticos que corren en CI, la documentación pública está al día y, si toca audio, se probó al menos una vez en la Pi.

## Decisiones pendientes y librerías a validar

Ninguna librería entra al proyecto sin una prueba de concepto chica en la tarea donde se necesita; las de esta tabla son candidatas, no decisiones.

**Decisiones pendientes:**

| Decisión | Opciones | Se decide en |
| --- | --- | --- |
| Formato de mensajes de la API | **Decidido:** JSON sobre WebSocket; binario solo si una medición lo justifica | 0.1 (hecha) |
| Framework de la interfaz dentro de Tauri | React, Svelte, Solid | 0.8 |
| Placa de audio recomendada | A definir tras medir la actual | 1.1 |
| Formato del archivo de proyecto | TOML más carpeta de audio; base SQLite | 1.3 |
| Idioma de la documentación pública | **Decidido:** español e inglés desde el inicio | 2026-12-14 |

**Librerías candidatas:**

| Necesidad | Candidata | Tarea | Nota |
| --- | --- | --- | --- |
| Entrada y salida de audio | `cpal` | 0.2 | En la Pi, evaluar JACK o PipeWire directo si no alcanza la latencia |
| Colas sin bloqueo | `rtrb` | 0.3 | |
| Detectar reservas en el hilo de audio | `assert_no_alloc` | T4 | |
| Servidor de la API | `tokio` con `tokio-tungstenite` o `axum` | 0.7 | |
| Configuración y mappings | `serde` y `toml` | 0.6 | |
| Leer y escribir WAV | `hound` | T3 y 1.4 | |
| Decodificar MP3, FLAC y otros | `symphonia` | 3.1 | |
| MIDI | `midir` | 3.8 | |
| HID | `hidapi` | 3.10 | |
| GPIO, SPI e I2C en la Pi | `rppal` | 0.9 | |
| Scripts JavaScript | `rquickjs` | 3.9 | |
| Quitar tipos de TypeScript | `swc` | 3.9 | |
| Modelos de IA | `tract` u `ort` (ONNX Runtime) | 2.5 | `tract` es Rust puro y más simple de compilar para ARM64 |
| Cambio de tempo sin cambiar el tono | Rubber Band o una alternativa en Rust | 3.4 | Rubber Band es GPL, compatible con la licencia de Qutix |
| Tests | `proptest`, `criterion`, `cargo-llvm-cov`, `cargo-deny` | Etapa T | |
