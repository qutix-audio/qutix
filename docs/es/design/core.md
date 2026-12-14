# Diseño del núcleo

[English](../../en/design/core.md) | **Español**

Tarea 0.1 del [plan de implementación](../plan.md) · Estado: **aprobado el 2026-12-14** · Última actualización: 2026-12-14

Este documento define cómo funciona `qutixd` por dentro: qué hilos tiene, cómo se comunican, qué contrato implementa un módulo, cómo se representan los parámetros y qué API expone a la interfaz, los controles y el servicio GPIO. Todo lo que se construye en la fase 0 sale de acá.

## Resumen de decisiones

| Tema | Decisión |
| --- | --- |
| Hilos | Tres roles: hilo de audio (tiempo real), hilo de control (async) e hilos de trabajo |
| Comunicación entre hilos | Colas SPSC sin bloqueo; el audio nunca espera a nadie |
| Contrato de módulo | Separado en dos partes: `Module` (lado de control) y `Processor` (lado de audio) |
| Parámetros dentro del audio | Identificador numérico `ParamId`, no texto; las direcciones se resuelven fuera del audio |
| Cambios de parámetros | Llegan al procesador con la muestra exacta del bloque donde aplican; los continuos se suavizan en rampa |
| Cambios de estructura (agregar o quitar efectos) | Se arma el grafo nuevo fuera del audio y se intercambia de una vez; el viejo se libera fuera del audio |
| Backends de audio | Rasgo `AudioBackend` con tres implementaciones: real (cpal), offline y nulo |
| API del núcleo | JSON sobre WebSocket, puerto 9300 por defecto, solo `localhost` salvo que se habilite la red con token |
| Tipos compartidos con la interfaz | Se generan desde Rust a TypeScript |

## Procesos

Qutix corre como varios procesos para que una falla en uno no corte el audio:

| Proceso | Qué hace | Se comunica con |
| --- | --- | --- |
| `qutixd` | Motor de audio, módulos, mappings y API | Todos los demás, por la API |
| Interfaz (Tauri) | Muestra y edita el estado del núcleo | `qutixd`, local o por la red |
| `qutix-gpio` | Lee potenciómetros y botones de la Pi | `qutixd`, por la API |

La interfaz y el servicio GPIO no tienen ningún privilegio especial: usan la misma API pública que podría usar cualquier otro cliente.

## Hilos dentro de `qutixd`

```mermaid
flowchart LR
    subgraph CTRL["Hilo de control (tokio)"]
        API["API WebSocket"]
        MAP["Mappings y bus de eventos"]
        REG["Registro de parámetros<br/>dirección a ParamId"]
        BUILD["Armado de grafos"]
    end
    subgraph RT["Hilo de audio (tiempo real)"]
        GRAPH["Grafo de procesadores"]
    end
    subgraph WORK["Hilos de trabajo"]
        DISK["Disco"]
        ANALYSIS["Análisis e IA"]
    end
    CTRL -- "cola de comandos" --> RT
    RT -- "cola de eventos" --> CTRL
    RT -- "cola de basura" --> CTRL
    CTRL <--> WORK
```

### Hilo de audio

Lo crea el backend de audio y lo llama una vez por bloque. Es el único hilo con prioridad de tiempo real. En cada bloque:

1. Vacía la cola de comandos (cambios de parámetros, grafo nuevo, transporte).
2. Ejecuta el grafo de procesadores sobre el bloque.
3. Publica eventos en la cola de eventos (niveles, xruns, confirmaciones).

Reglas, verificadas con `assert_no_alloc` en los tests (tarea T4):

- No reserva ni libera memoria.
- No toma locks ni espera a otro hilo.
- No hace entrada/salida (disco, red, consola).
- No entra en pánico: un error se reporta como evento y el bloque sale en silencio.

### Hilo de control

Corre un runtime de `tokio`. Atiende la API, aplica los mappings, mantiene el registro de parámetros y arma los grafos nuevos. Es el único que escribe en la cola de comandos.

### Hilos de trabajo

Para todo lo lento: escritura de grabaciones a disco (fase 1), análisis de temas (fase 3) e IA (fase 2). Se comunican con el hilo de control por canales comunes; nunca hablan directo con el hilo de audio, salvo los buffers de grabación y lectura de disco, que usan sus propias colas SPSC sin bloqueo.

### Colas

Todas las colas entre el audio y el resto son SPSC (un productor, un consumidor), sin bloqueo y de capacidad fija, reservadas al arrancar. Si una cola de eventos se llena, el audio descarta el evento y cuenta la pérdida; nunca espera. Candidata: `rtrb`.

| Cola | Dirección | Contenido | Si se llena |
| --- | --- | --- | --- |
| Comandos | Control a audio | Cambios de parámetro, grafo nuevo, transporte | El control reintenta en el próximo ciclo |
| Eventos | Audio a control | Niveles, xruns, confirmaciones | Se descarta y se cuenta |
| Basura | Audio a control | Grafos y procesadores viejos para liberar | No debería pasar: capacidad holgada y alerta en tests |

## Contrato de módulo

El borrador actual de `qutix-core` tiene un único rasgo `Module` que mezcla cosas del lado de control (listar parámetros, describir el módulo) con cosas del lado de audio (`process`, `set_param`). Esta propuesta lo separa en dos, para que el compilador impida usar desde el audio algo que no es apto para tiempo real.

```rust
/// Lado de control: vive en el hilo de control. Puede reservar memoria.
pub trait Module: Send {
    fn info(&self) -> ModuleInfo;
    fn params(&self) -> &[ParamSpec];
    /// Crea un procesador listo para el audio. Toda la memoria se reserva acá.
    fn create_processor(&self, config: &AudioConfig) -> Box<dyn Processor>;
    /// Guarda y restaura el estado que no son parámetros (fase 1).
    fn save_state(&self) -> ModuleState;
    fn load_state(&mut self, state: &ModuleState) -> Result<(), StateError>;
}

/// Lado de audio: vive en el hilo de audio. Nunca reserva memoria.
pub trait Processor: Send {
    fn process(&mut self, ctx: &mut ProcessContext<'_>);
    /// Vuelve al estado inicial (por ejemplo, vacía la cola de un delay).
    fn reset(&mut self);
}
```

`save_state` y `load_state` se agregan en la fase 1, cuando exista el modelo de proyecto; la fase 0 no guarda estado. Un módulo como `fx` puede crear muchos procesadores: uno por cada efecto de cada cadena. Lo que antes era `Gain` pasa a ser un `Processor` que crea el módulo `fx`.

### Contexto de proceso

```rust
pub struct ProcessContext<'a> {
    /// Canales de entrada y salida, cada uno con `frames` muestras.
    pub audio: AudioBuffers<'a>,
    pub frames: usize,
    /// Cambios de parámetros de este bloque, ordenados por `offset`.
    pub param_changes: &'a [ParamChange],
    /// Estado del transporte al inicio del bloque (fase 1).
    pub transport: &'a TransportState,
    /// Salida de eventos del procesador, de capacidad fija.
    pub events: &'a mut EventSink,
}

pub struct ParamChange {
    pub id: ParamId,
    /// Muestra del bloque donde aplica el cambio.
    pub offset: u32,
    pub value: f32,
}
```

`transport` y `events` se suman al contexto cuando haya quien los use (transporte en la fase 1, eventos con la API en 0.7). Los cambios llegan con su posición dentro del bloque, así un procesador puede aplicarlos en la muestra exacta. Para la fase 0 alcanza con aplicarlos al inicio del bloque y suavizar; la posición queda en el contrato para no tener que cambiarlo cuando haga falta precisión (por ejemplo, en el secuenciador del Studio).

## Parámetros

### Direcciones e identificadores

Hacia afuera, cada parámetro tiene su dirección de texto (`fx/guitarra/delay/mix`), como ya está implementado en `ParamAddress`. Hacia adentro del audio, cada parámetro se identifica con un `ParamId(u32)`: su posición en la lista `params()` de su módulo. El motor sabe a qué procesador va cada cambio, así que un procesador solo ve sus propios identificadores. El hilo de control traduce la dirección a procesador e identificador; el audio solo ve números.

Esto corrige un problema del borrador actual: `set_param(&ParamAddress, f32)` compara texto dentro del hilo de audio.

### Descripción de un parámetro

```rust
pub struct ParamSpec {
    pub address: ParamAddress,
    pub name: String,
    pub kind: ParamKind,
    pub unit: Option<String>,
}

pub enum ParamKind {
    /// Valor continuo, con su curva para mapear desde 0..1.
    Continuous { min: f32, max: f32, default: f32, curve: Curve },
    /// Encendido o apagado.
    Toggle { default: bool },
    /// Una opción de una lista (por ejemplo, el tipo de distorsión).
    Choice { options: Vec<String>, default: usize },
    /// Acción sin valor (por ejemplo, "tap tempo").
    Trigger,
}

pub enum Curve { Linear, Logarithmic }
```

### Valor normalizado y valor real

Los controles físicos y los mappings trabajan con valores normalizados de 0 a 1 (una perilla MIDI manda 0 a 127, un ADC 0 a 1023). La curva del parámetro convierte lo normalizado al valor real: una frecuencia de 20 Hz a 20 kHz es logarítmica, así la mitad del recorrido cae cerca de 630 Hz y no en 10 kHz. La API acepta los dos formatos.

### Suavizado

Un cambio brusco en un parámetro continuo produce un clic audible. Los parámetros continuos se suavizan con una rampa lineal de 20 ms por defecto, configurable por parámetro. `qutix-core` ofrece un tipo `SmoothedParam` (en `qutix_core::dsp`) para que cada procesador no reimplemente la rampa. Los parámetros `Toggle` usan un fundido corto en lugar de un corte.

## Grafo de audio

En la fase 0 el grafo es una cadena: entrada, efectos en orden, salida. El diseño ya prevé el grafo general (con ramas y mezclas) que necesitan el Studio y los decks, pero no se implementa hasta la fase 1.

**Cambios de parámetros** viajan por la cola de comandos y no tocan la estructura.

**Cambios de estructura** (agregar, quitar, mover o puentear un efecto) siguen estos pasos:

1. El hilo de control arma un grafo nuevo completo, con sus procesadores y buffers ya reservados. Los procesadores que siguen se trasladan del grafo viejo para conservar su estado (la cola de un delay, por ejemplo).
2. Manda el grafo nuevo por la cola de comandos.
3. El audio lo toma al inicio de un bloque, hace un fundido cruzado corto entre el viejo y el nuevo y devuelve el viejo por la cola de basura.
4. El hilo de control libera el grafo viejo.

Así el audio nunca reserva ni libera, y el cambio no produce clics.

## Backends de audio

```rust
pub trait AudioBackend {
    fn start(&mut self, config: &AudioConfig, engine: EngineHandle) -> Result<(), BackendError>;
    fn stop(&mut self);
    fn devices(&self) -> Vec<DeviceInfo>;
}
```

| Backend | Para qué | Tarea |
| --- | --- | --- |
| Real (`cpal`) | Uso normal en Windows y Linux. En la Pi se evalúa JACK o PipeWire directo si no alcanza la latencia | 0.2 |
| Offline | Procesa un WAV de entrada y escribe un WAV de salida, sin placa y sin tiempo real. Determinista: misma entrada, misma salida | T2, T3 |
| Nulo | Genera silencio a ritmo de tiempo real, para probar la API sin placa | T6 |

En la implementación, la entrada y la salida son dos streams de cpal unidos por un buffer circular sin bloqueo: la entrada empuja el canal del instrumento y la salida corre la cadena. El buffer arranca con algo de silencio (256 muestras por defecto, 5,3 ms a 48 kHz) para que la salida no se quede sin datos; ese margen es parte de la latencia y se puede ajustar. Por ahora no hay conversión de frecuencia de muestreo: entrada y salida tienen que poder funcionar a la misma.

Configuración por defecto: 48 kHz. Tamaño de bloque de 128 muestras en la PC y objetivo de 64 en la Pi, a confirmar con la medición de latencia (T9). A 48 kHz, un bloque de 64 muestras dura 1,33 ms.

## API del núcleo

### Transporte

- **WebSocket** con mensajes JSON, puerto **9300** por defecto (configurable).
- Por defecto escucha solo en `localhost`. Para el desarrollo con la PC conectada a la Pi se habilita la red explícitamente, y entonces el cliente tiene que mandar un token configurado en la Pi. En una red ajena, nadie más puede mover tus efectos.
- Versión del protocolo en el saludo inicial; el núcleo rechaza clientes con una versión mayor incompatible.

Se empieza con JSON para todo porque es fácil de depurar. Si la medición muestra que los niveles o las formas de onda pesan demasiado, esos dos mensajes pasan a binario (MessagePack) sin cambiar el resto.

### Formato de los mensajes

Cada pedido lleva un `id` que la respuesta repite. Los eventos no llevan `id`.

```json
{ "type": "set", "id": 7, "address": "fx/guitarra/delay/mix", "value": 0.35 }
{ "type": "ok", "id": 7 }
{ "type": "event", "event": "param_changed", "address": "fx/guitarra/delay/mix", "value": 0.35, "source": "ui" }
```

### Pedidos (fase 0)

| Pedido | Qué hace |
| --- | --- |
| `hello` | Saludo con versión de protocolo, nombre del cliente y token si hace falta |
| `list_modules` | Lista los módulos cargados |
| `list_params` | Lista parámetros, opcionalmente bajo un prefijo (`fx/guitarra`) |
| `get` | Valor actual de una dirección |
| `set` | Cambia un valor real (`value`) o normalizado (`normalized`) |
| `trigger` | Dispara un parámetro de tipo `Trigger` |
| `subscribe` | Se suscribe a eventos de un prefijo, a niveles o a estado del motor |
| `unsubscribe` | Cancela una suscripción |
| `chain_add`, `chain_remove`, `chain_move`, `chain_bypass` | Edita la cadena de efectos |
| `preset_save`, `preset_load`, `preset_list` | Presets de cadena |
| `devices` | Lista placas de audio y configuración actual |

### Eventos

| Evento | Cuándo |
| --- | --- |
| `param_changed` | Un parámetro cambió, con la fuente (`ui`, `gpio`, `mapping`, `preset`) para que la interfaz no se pise con su propio cambio |
| `chain_changed` | La cadena cambió de estructura |
| `levels` | Picos y RMS por canal, unas 30 veces por segundo |
| `engine` | El motor arrancó, se detuvo o cambió de configuración |
| `xrun` | Hubo un corte de audio, con el contador acumulado |

### Errores

```json
{ "type": "error", "id": 7, "code": "unknown_address", "message": "no existe fx/guitarra/delay/mx" }
```

Los códigos son estables y documentados; el mensaje es para humanos.

### Tipos compartidos con TypeScript

Los mensajes se definen una sola vez como tipos de Rust con `serde`, y los tipos de TypeScript para la interfaz se generan desde ahí (candidata: `ts-rs`). Un test de CI falla si los tipos generados no están actualizados, así la interfaz y el núcleo no pueden desincronizarse.

### Ejemplo: mover una perilla desde la interfaz

```mermaid
sequenceDiagram
    participant UI as Interfaz
    participant C as Hilo de control
    participant A as Hilo de audio
    UI->>C: set fx/guitarra/delay/mix = 0.35
    C->>C: dirección a ParamId, ajuste al rango
    C->>A: ParamChange por la cola de comandos
    C-->>UI: ok
    A->>A: rampa de 20 ms hacia 0.35
    C-->>UI: event param_changed (source: ui)
```

## Cómo se prueba este diseño

| Pieza | Test | Tarea |
| --- | --- | --- |
| Procesadores | Audio de referencia con el backend offline | T3 |
| Hilo de audio | `assert_no_alloc` alrededor de cada bloque en los tests | T4 |
| Suavizado | Propiedad: ningún salto entre muestras consecutivas mayor que el paso de la rampa | 0.3 |
| Cambios de estructura | Agregar y quitar efectos durante un render offline no produce saltos ni reservas | 0.4 |
| API | `qutixd` con backend nulo y un cliente de test que recorre todos los pedidos | T6 |
| Tipos compartidos | Los tipos de TypeScript generados coinciden con los de Rust | 0.7 |

## Estado de la implementación

| Pieza | Estado |
| --- | --- |
| `qutix-core`: `Module`, `Processor`, `ParamId`, `ParamKind`, `Curve`, `ParamChange`, `ProcessContext`, `SmoothedParam` | Hecho |
| `qutix-fx`: `Gain` como módulo y procesador, con su parámetro suavizado | Hecho |
| `qutix-engine`: cadena de procesadores sin reservas de memoria y render offline | Hecho |
| `qutix-engine`: backend real con cpal (entrada y salida unidas por un buffer circular sin bloqueo) y backend nulo | Hecho (tarea 0.2) |
| `qutix-engine`: colas de comandos para cambiar parámetros desde otros hilos | Tarea 0.3 |
| `qutix-engine`: grafo general y cambios de estructura con fundido | Tarea 0.4 y fase 1 |
| `qutix-daemon`: servidor de la API | Tarea 0.7 |

## Valores aprobados

Todas las decisiones de este documento se aprobaron el 2026-12-14. Estos valores se revisan con mediciones:

- **Puerto 9300:** configurable.
- **20 ms de rampa:** se ajusta escuchando.
- **Bloque de 64 muestras en la Pi:** se confirma con la medición de latencia de T9.
- **Windows con WASAPI, sin ASIO:** ASIO requiere el SDK propietario de Steinberg; el uso en vivo es en la Pi.
