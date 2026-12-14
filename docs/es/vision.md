# Qutix: visión y arquitectura

[English](../en/vision.md) | **Español**

Última actualización: 2026-12-14

## Visión y objetivos

Qutix es una estación de audio open source para Raspberry Pi 5 que reúne cuatro funciones en un solo programa: efectos en vivo para instrumentos, producción musical, una interfaz de DJ de hasta 4 decks y transcripción de voz a notas con IA. El nombre viene de "Qu" por quad (las cuatro funciones) más "tix".

El proyecto tiene dos objetivos que conviven:

- **Objetivo de producto:** un programa útil por sí mismo, modular, expandible y personalizable, que cualquiera pueda modificar para crear su propia versión.
- **Objetivo personal:** aprender música construyendo la herramienta. Qutix tiene que hacer explícitos los conceptos que otros programas dan por sabidos (tempo, compás, tonalidad, cuantización), para tender un puente entre alguien que sabe de sistemas y toca la guitarra, y el mundo de la producción y el DJ.

**La idea que une todo:** cada pieza de música dentro de Qutix es un *clip* con tempo y tonalidad. Una canción en un deck, un riff de guitarra grabado y un patrón de batería generado por la IA son el mismo tipo de objeto. Por eso pueden pasar libremente de un módulo a otro.

**Escenario de referencia.** Grabo un ritmo con la guitarra mientras pruebo efectos en vivo; después cambio esos efectos sin volver a tocar y recorto los errores. Mientras escucho la grabación tarareo una batería con la boca ("bum", "tchss", "pss") y una melodía; la IA las convierte en notas que aparecen en la grilla, editables. Si quiero, paso el tema terminado a un deck y lo mezclo con otros. Un potenciómetro casero conectado a los GPIO controla la intensidad de un efecto. Cada módulo funciona también por separado.

## Principios de diseño

Cuando dos decisiones compiten, gana la que respeta mejor estos principios, en este orden.

1. **El audio nunca se corta.** El hilo de audio no reserva memoria, no espera locks y no hace entrada/salida. Si la interfaz, la IA o un script fallan, el sonido sigue. En vivo, el software no puede ser el eslabón débil.
2. **Modular por contrato.** Cada módulo es un paquete independiente que implementa el mismo contrato y se comunica con los demás solo a través de los conceptos compartidos del núcleo. Ningún módulo importa a otro.
3. **Todo es personalizable.** Cada parámetro de cada módulo tiene una dirección pública y se puede controlar desde cualquier fuente: teclado, controladora MIDI, GPIO, script o red.
4. **No destructivo.** Grabar guarda la señal original; efectos, cortes y transcripciones se aplican encima y se pueden rehacer.
5. **Explica lo que hace.** La interfaz nombra y explica los conceptos musicales en contexto, para que usar Qutix enseñe música.
6. **Hecho para que otros lo modifiquen.** Código documentado, decisiones registradas, ejemplos por cada punto de extensión y licencia GPL-3.0-or-later para que las versiones derivadas sigan abiertas.

## Arquitectura general

Qutix es un núcleo headless que no sabe nada de DJ ni de producción, más módulos que se enchufan a él y clientes que lo controlan desde afuera. Los módulos nunca se hablan directo: todo pasa por el núcleo.

```mermaid
flowchart TB
    UI["Interfaz<br/>Tauri + TypeScript"]
    CTRL["Controles<br/>Teclado, MIDI, HID"]
    GPIO["Servicio GPIO<br/>Potenciómetros vía ADC"]

    subgraph CORE["Núcleo headless (qutix-core)"]
        API["API de comandos y eventos"]
        subgraph MODS["Módulos"]
            FX["FX en vivo<br/>qutix-fx"]
            ST["Studio<br/>qutix-studio"]
            AI["IA<br/>qutix-ai"]
            DK["Decks DJ<br/>qutix-deck"]
        end
        subgraph SHARED["Conceptos compartidos"]
            CLIP["Clip<br/>Audio/MIDI, BPM, key"]
            CLK["Reloj y transporte<br/>Tempo compartido"]
            GRAPH["Grafo de audio<br/>Ruteo de señales"]
            BUS["Bus de eventos<br/>Control unificado"]
        end
        API --- SHARED
        MODS --- SHARED
    end

    UI <--> API
    CTRL <--> API
    GPIO <--> API
    CORE <--> HW["Placa de audio<br/>Entrada de guitarra, salida al ampli"]
    CORE <--> DISK["Proyectos y biblioteca<br/>Clips, mappings y presets en disco"]
```

La interfaz, los controles y el servicio GPIO son procesos o clientes separados: si alguno falla, el audio sigue sonando.

**Los cuatro conceptos compartidos** son el único medio de comunicación entre módulos:

- **Clip:** fragmento de audio o MIDI con metadatos (tempo, tonalidad, compás, curvas de expresión). La IA produce clips, el Studio los acomoda, los decks los reproducen.
- **Reloj y transporte:** un tempo global al que cada módulo puede sincronizarse o no.
- **Grafo de audio:** qué nodo se conecta con cuál. Una cadena de FX es un nodo que puede estar suelto o insertado en una pista.
- **Bus de eventos:** cada parámetro de cada módulo tiene una dirección y cualquier fuente de control puede escribirla.

**Contrato de módulo.** Cada módulo implementa la misma interfaz: registrarse en el núcleo, declarar sus parámetros, procesar audio en el hilo de tiempo real, recibir eventos y guardar o restaurar su estado. Los perfiles de arranque eligen qué módulos se cargan.

**Hilo de audio aislado.** El procesamiento de audio corre en un hilo de prioridad de tiempo real que se comunica con el resto solo mediante colas sin bloqueo. Análisis, IA, disco y red trabajan en otros hilos.

## Módulos

Cuatro módulos, cada uno usable por separado mediante perfiles de arranque (por ejemplo, "solo FX" convierte la Pi en una pedalera).

### FX en vivo (`qutix-fx`)

Procesa instrumentos en tiempo real con cadenas de efectos por entrada.

- Cadenas de efectos ordenables por cada entrada de audio: distorsión, delay, reverb, chorus, compresor, afinador.
- Hosting de plugins LV2 para aprovechar el ecosistema existente en Linux, más efectos propios escritos en Rust.
- Presets guardables y cambiables en vivo desde cualquier control.
- Funciona suelta (modo pedalera) o insertada en una pista del Studio.

### Studio (`qutix-studio`)

Producción musical basada en pistas y clips sobre una línea de tiempo.

- Tempo, compás y metrónomo; cuadrícula con cuantización.
- Grabación de la señal limpia del instrumento (DI) con los efectos aplicados aparte, para cambiarlos después sin volver a tocar (*re-amping*).
- Edición no destructiva: cortar, recortar, mover, duplicar clips.
- Pistas de audio y pistas MIDI; instrumentos virtuales (sampler de batería, sintetizador) que tocan los clips MIDI.
- Exportación de temas a la biblioteca con su tempo y tonalidad, listos para el módulo DJ.

### IA (`qutix-ai`)

Convierte la voz en clips MIDI editables. Todo corre localmente en la Pi y fuera del hilo de audio: se graba, se procesa en segundos y el resultado aparece en la grilla.

- **Beatbox a batería.** Detección de inicios de golpe, clasificación (bombo, redoblante, hi-hat y otros) y cuantización contra el tempo del proyecto. Usa **calibración personal**: el usuario graba unas pocas repeticiones de cada sonido y un clasificador liviano aprende su forma de hacerlos.
- **Tarareo a melodía.** Transcripción de la voz a notas con un modelo preentrenado liviano.
- **Voz a instrumento con expresión.** La voz se transcribe a notas **más curvas de expresión** por nota: afinación fina (vibrato, ligados), volumen, brillo y aire. Al tocarlas un instrumento virtual se traducen a pitch bend, velocity, expresión y timbre siguiendo el estándar MPE. Así se puede probar la misma idea con distintos instrumentos conservando la intención.
- **Control de expresión.** De 0% (notas limpias y cuantizadas) a 100% (la interpretación tal cual), para comparar y aprender.

### Decks DJ (`qutix-deck`)

Interfaz de DJ de hasta 4 decks; se desarrolla cuando ya exista la base.

- Análisis de tempo y tonalidad de cada tema al importarlo.
- Sincronización de tempo, cue points, loops, efectos por deck y crossfader.
- Lectura del audio desde disco con buffer, sin cargar los temas enteros en memoria (un tema de 5 minutos decodificado ocupa unos 106 MB).
- Preescucha por auriculares; con una placa de 2 salidas, en modo mono dividido (parlantes por un canal, auriculares por el otro).

## Sistema de control y mappings

Todo control de Qutix pasa por un solo bus de eventos y un sistema de mappings en tres capas, para que soportar un dispositivo nuevo sea describirlo, no programarlo.

**Direcciones de parámetros.** Cada parámetro expuesto por un módulo tiene una dirección estable, por ejemplo `fx/guitarra/delay/mix`, `deck/1/play` o `studio/transport/tempo`. Cualquier fuente puede leerla o escribirla.

**Las tres capas:**

| Capa | Qué describe | Formato | Quién la escribe |
| --- | --- | --- | --- |
| Perfil de dispositivo | Los controles físicos: tipo (botón, fader, perilla, encoder, jog), mensaje MIDI o campo HID, resolución, LEDs, secuencia de inicialización | TOML | Una vez por modelo, con un asistente que lo genera ("mové el crossfader") |
| Mapping | Qué control dispara qué dirección: capas con shift, modo absoluto o relativo, curvas, soft takeover | TOML | El usuario o la comunidad, sin programar |
| Script | Comportamientos complejos: scratch con jog, animaciones de LEDs, lógica condicional | TypeScript o JavaScript | Solo cuando el mapping declarativo no alcanza |

**Scripts.** El núcleo ejecuta JavaScript con QuickJS embebido. Acepta archivos `.ts` y les quita los tipos al cargarlos (con swc). La API se publica como paquete de tipos (`@qutix/mapping-api`) para tener autocompletado y detección de errores en el editor.

**Fuentes de control previstas:**

- Teclado y mouse.
- Controladoras MIDI (la mayoría de las controladoras DJ son MIDI estándar).
- Controladoras HID, necesarias para jog wheels de alta resolución y algunos modelos de Native Instruments.
- GPIO de la Raspberry Pi, a través de un servicio aparte que es un cliente más del núcleo. Los potenciómetros requieren un conversor ADC (MCP3008 o ADS1115) porque la Pi no tiene entradas analógicas.
- Red (OSC o WebSocket) para controles remotos desde otro dispositivo.

**Calidad de los mappings.** Para evitar los mappings rotos de otras comunidades:

- Grabación y reproducción de sesiones de control, que permite tests automatizados sin tener el aparato conectado.
- Monitor de mensajes en la interfaz para diagnosticar.
- Tabla de compatibilidad con nivel de calidad por dispositivo: verificado con hardware, aportado por la comunidad, sin probar.

**Importador de mappings de Mixxx (fase 3).** Lee los XML de Mixxx y ejecuta sus scripts sobre una capa que imita su API, traduciendo sus nombres de controles a direcciones de Qutix. Es un puente de compatibilidad para tener cientos de controladoras desde el inicio, no el formato principal.

## Decisiones técnicas

El stack es Rust para el núcleo y Tauri con TypeScript para la interfaz, bajo GPL-3.0-or-later. Cada decisión queda registrada con lo que se descartó y por qué, para que quien llegue después entienda el diseño.

| Tema | Decisión | Alternativas descartadas | Motivo |
| --- | --- | --- | --- |
| Núcleo de audio | Rust, motor propio | Fork de Mixxx (C++/Qt); C++ sobre Tracktion Engine | Libertad total de diseño; Mixxx está pensado para decks y no para pistas; Tracktion acelera pero impone su modelo de datos. Proyecto propio para portfolio |
| Organización del código | Workspace de Cargo con un crate por módulo (`qutix-core`, `qutix-fx`, `qutix-studio`, `qutix-ai`, `qutix-deck`, `qutix-control`) | Un único binario monolítico | Módulos independientes, compilables y documentables por separado |
| Procesos | Núcleo headless separado de la interfaz, comunicados por API | Interfaz y audio en el mismo proceso | Si la interfaz falla el audio sigue; permite interfaces alternativas y desarrollo remoto |
| Interfaz | Tauri con TypeScript | UI nativa en Rust (egui, Slint) | Experiencia previa con Tauri; más fácil de tematizar y de contribuir |
| Scripts de mappings | TypeScript o JavaScript sobre QuickJS embebido | Lua; Rhai | Tipos para detectar errores en el editor y compatibilidad con mappings de Mixxx |
| Formato declarativo | TOML para perfiles, mappings y configuración | YAML; XML | Legible, estándar en el ecosistema Rust |
| Plugins de efectos | LV2 más efectos nativos | Solo efectos propios | Aprovechar el ecosistema de efectos existente en Linux |
| Expresión en IA | Notas con curvas de expresión, salida MPE | Solo notas MIDI planas; transferencia de timbre audio a audio | Flexibilidad para cambiar de instrumento conservando la intención; la transferencia de timbre es demasiado pesada para 4 GB |
| Licencia | GPL-3.0-or-later | MIT; Apache 2.0 | Las versiones derivadas deben seguir abiertas; compatible con reutilizar mappings de Mixxx |
| Repositorio | Organización `qutix-audio` en GitHub; repo principal `qutix-audio/qutix` | Repos en la cuenta personal | Identidad propia del proyecto; lugar para repos de la comunidad |
| Idiomas | Documentación en español e inglés desde el inicio; código y comentarios en inglés | Solo español hasta una fase posterior | Alcance del proyecto open source desde el primer día |

**Consecuencia a tener en cuenta:** con GPL, cambiar la licencia en el futuro requiere el permiso de cada persona que haya contribuido código.

## Hardware, desarrollo y despliegue

Qutix se desarrolla en una PC con Windows y se despliega en una Raspberry Pi 5 de 4 GB con Raspberry Pi OS de 64 bits, dedicada a Qutix mientras se usa.

**Hardware de partida:**

| Componente | Situación | Nota |
| --- | --- | --- |
| Raspberry Pi 5, 4 GB | Disponible | Sistema de 64 bits confirmado; no corre otros servicios pesados mientras Qutix está en uso |
| Placa de audio USB, 1 entrada y 2 salidas | Disponible, básica | Sirve para validar. Conviene que la entrada sea de instrumento (Hi-Z) para la guitarra |
| Guitarra y amplificador | Disponibles | La Pi procesa la guitarra y el ampli reproduce la señal con efectos |
| Monitor, teclado y mouse | Disponibles | Interfaz principal por ahora |
| Controladora DJ | No disponible | A largo plazo; no es necesaria hasta la fase 3 |
| Conversor ADC y potenciómetros | A conseguir | Para los controles caseros por GPIO |

**Límites de los 4 GB de RAM:**

- Los decks leen el audio desde disco con buffer en lugar de cargar temas completos.
- Los modelos de IA deben ser livianos y correr fuera del hilo de audio.
- Qutix no se compila en la Pi: enlazar Rust más Tauri con 4 GB es lento y puede quedarse sin memoria.

**Flujo de desarrollo:**

1. Interfaz y núcleo se desarrollan y prueban en Windows.
2. Desde el principio, el núcleo también corre en la Pi y la interfaz de la PC se conecta a él por la red. Así el audio se prueba siempre en el hardware real, con la placa y la latencia reales.
3. El núcleo, que es Rust sin dependencias gráficas, se compila para ARM64 con `cross` o `cargo-zigbuild`.
4. La aplicación completa con interfaz se compila para la Pi en Docker, WSL o GitHub Actions, y se instala como paquete `.deb`.

**Audio en la Pi:** baja latencia mediante PipeWire o JACK, prioridad de tiempo real para el hilo de audio y, si hace falta, kernel con parches de tiempo real. La latencia final depende sobre todo de la placa de audio; el objetivo es que el software nunca sea el cuello de botella.

## Hoja de ruta

Qutix se construye en cinco fases sin fechas fijas; cada una se cierra cuando su criterio de terminado se cumple de punta a punta en la Pi. Cada fase termina con algo que se puede tocar.

| Fase | Contenido | Listo cuando |
| --- | --- | --- |
| 0. Esqueleto | Núcleo y API, E/S de audio, FX de guitarra, mappings de teclado, potenciómetro por GPIO, interfaz remota conectada a la Pi | Toco con efectos en la Pi y un potenciómetro los controla |
| 1. Studio mínimo | Tempo y metrónomo, grabación limpia, FX no destructivos, línea de tiempo, recortar y mover, sampler de batería | Grabo un riff, cambio sus efectos y lo edito sin volver a tocar |
| 2. IA | Beatbox a batería con calibración propia, tarareo a melodía, voz con expresión, salida MPE, dial de expresión | Mi beatbox queda como patrón editable en la grilla |
| 3. DJ | 2 decks y luego 4, análisis de BPM y tonalidad, sync, cue y loops, temas del Studio, controladoras MIDI, importador de Mixxx | Mezclo un tema propio con otros usando una controladora |
| 4. Extras | Plugins de la comunidad, hardware casero, interfaz táctil o web, más instrumentos, mappings HID | Sin cierre: crece con la comunidad |

La fase 0 empieza por los efectos de guitarra porque usa el hardware disponible y valida a la vez la latencia, la arquitectura y el sistema de control. El DJ queda para la fase 3, cuando el motor, los clips y los mappings ya existen. El plan detallado está en [plan.md](plan.md).

## Glosario

Términos musicales y técnicos que aparecen en Qutix, explicados para alguien que viene de sistemas. La idea es que crezca junto con el proyecto y que la interfaz use las mismas definiciones.

| Término | Significado |
| --- | --- |
| BPM (tempo) | Pulsos por minuto: la velocidad de un tema. Sincronizar dos temas es igualar sus BPM |
| Compás | Grupo de pulsos que se repite; en la mayoría de la música popular, 4 pulsos. La grilla se organiza en compases |
| Tonalidad (key) | La escala sobre la que está armado un tema, como La menor. Dos temas en tonalidades compatibles suenan bien juntos |
| Cuantizar | Mover las notas al punto más cercano de la grilla para que queden a tiempo |
| Clip | En Qutix, un fragmento de audio o MIDI con su tempo y tonalidad. Es la unidad que comparten todos los módulos |
| MIDI | Protocolo que transmite eventos musicales (qué nota, cuándo, con qué fuerza), no sonido |
| Velocity | La fuerza con que se toca una nota MIDI, de 0 a 127 |
| Pitch bend | Desplazamiento fino de la afinación de una nota; permite vibratos y ligados |
| MPE | MIDI Polyphonic Expression: estándar para que cada nota tenga su propia afinación, presión y timbre |
| DI (señal limpia) | La señal del instrumento antes de cualquier efecto |
| Re-amping | Pasar una grabación limpia por efectos o amplificadores después de grabarla |
| Latencia | Tiempo entre tocar y escuchar. Por encima de unos 10 ms empieza a notarse al tocar |
| Buffer de audio | Bloque de muestras que se procesa de una vez. Más chico da menos latencia y más riesgo de cortes |
| Deck | Reproductor de un tema en el software de DJ, equivalente a una bandeja |
| Cue | Punto marcado en un tema para empezar desde ahí; también, preescuchar por auriculares |
| Crossfader | Control que pasa gradualmente del sonido de un deck al de otro |
| Jog wheel | Disco giratorio de una controladora DJ para mover o scratchear un tema |
| Soft takeover | El software ignora una perilla física hasta que su posición coincide con el valor actual, para evitar saltos |
| LV2 | Formato abierto de plugins de audio, muy usado en Linux |
| HID | Protocolo USB genérico; algunas controladoras lo usan en lugar de MIDI por su mayor resolución |
| ADC | Conversor analógico a digital; necesario para leer potenciómetros desde la Pi |

## Riesgos y próximos pasos

El mayor riesgo es el alcance: son cuatro productos en uno, y se controla terminando cada fase de punta a punta antes de abrir la siguiente.

| Riesgo | Impacto | Mitigación |
| --- | --- | --- |
| Alcance demasiado grande | El proyecto no llega a ser usable | Fases cerradas con criterio de terminado; DJ recién en fase 3 |
| Latencia o cortes en la Pi | Inútil para tocar en vivo | Núcleo probado en la Pi desde la fase 0; reglas estrictas del hilo de audio; medir latencia como test |
| Placa de audio básica | Ruido, latencia o sonido opaco en la guitarra | Validar la arquitectura con ella; definir una placa recomendada antes de la fase 1 |
| 4 GB de RAM | Límites para decks y modelos de IA | Streaming desde disco; modelos livianos; perfiles que cargan solo los módulos necesarios |
| Precisión de la IA | Transcripciones que hay que corregir a mano | Calibración personal; resultado siempre editable en la grilla |
| Ecosistema de audio en Rust todavía joven | Más código propio que en C++ | Estudiar proyectos existentes como referencia; aislar dependencias detrás de interfaces propias |

**Próximos pasos:**

- [x] Crear el repo `qutix-audio/qutix` con el workspace de Cargo, la licencia y este documento como base del README y de `docs/`.
- [ ] Verificar si la entrada de la placa de audio es de instrumento (Hi-Z) y medir su latencia en la Pi.
- [x] Diseñar el contrato de módulo y el formato de direcciones de parámetros (primer documento de diseño en `docs/es/design/core.md`).
- [ ] Elegir las librerías base de audio, MIDI y comunicación entre procesos con pruebas de concepto chicas.
- [ ] Arrancar la fase 0.
