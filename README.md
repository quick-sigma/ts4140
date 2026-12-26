# TS-4140 · Sintetizador de 3 canales + Cintas de Acordes

Dos pestañas en el mismo instrumento, con «feeling» de VST y teclado siempre
pegado abajo en la pestaña del sintetizador:

1. **Sintetizador**: diseño en tarjetas oscuras (estilo Vital) con tres
   canales A/B/C a la izquierda (selector de onda en dos columnas por
   categorías y vista grande, nivel, octava, unísono de 1–8 voces con
   desafinado y apertura, y carga de WAV), y una columna derecha con
   **Envolvente ADSR** (gráfica + ataque, caída, sostén, cola) y **LFO**
   (forma, velocidad en Hz, profundidad y destino: afinación ±100 cents o
   volumen / trémolo). Todos los mandos son **perillas** (se arrastran y
   muestran su valor encima; doble clic para escribir el valor). Abajo,
   fijo: pista, estado y teclado de prueba de dos octavas (Do3–Si4). Si la
   cinta está sonando, cualquier cambio se oye en caliente.
2. **Cintas de acordes**: arrastra acordes (Am, F, C, G...) a una cinta, marca
   con el corchete de arriba qué trozo se repite en bucle y pulsa el botón
   redondo. Cada acorde suena entero, en arpegio o en una sola nota; la fila
   «combina con» sugiere acordes que encajan y las atmósferas filtran la
   biblioteca. La cinta toca con el sintetizador de la pestaña 1.

## Uso
    cargo run --release -- app
    cargo run --release -- play assets/demo.json 10
    cargo run --release -- render assets/demo.json out/demo.wav 8
    cargo run --release -- init [otro.json]

Todo se autoguarda en `ts4140.json` (cinta + sonido). La primera vez sale una
tarjeta de ayuda en la pestaña de cintas.

## Pestaña 1 · Sintetizador
- **Sonido de partida**: `inicial`, `gigante`, `cristal`, `bajo`.
- **Canales A/B/C** (se mezclan siempre), tarjetas apiladas a la izquierda:
  - El botón de la onda abre un **selector en dos columnas**: a la izquierda
    las categorías y a la derecha las ondas de la categoría elegida con su
    nombre. Clic en una onda la aplica; clic fuera o `Esc` cierra.
    - **Ondas base**: `seno`, `triángulo`, `sierra`, `cuadrada`, `pulso 25%`.
    - **Ondas compuestas**: `órgano`, `vidrio`, `voz`.
    - **Wavetables inventados**: `cuerda`, `brillo`, `campana`, `coral`,
      `viento`.
    - **Tus WAV**: las tablas importadas de archivo.
  - `nivel` (0–1), `oct` (-2…+2, botones `-` y `+`).
  - `UNÍSONO`: `voces` (1–8), `desaf.` (desafinado hasta 60 cents repartido
    entre las voces) y `apert.` (apertura: atenúa las voces más desafinadas).
- **Perillas** (`struct Knob` compartida por todos los mandos): arrastra
  arriba/abajo para cambiar (con `Shift`, más fino); mientras cambias, el
  valor sale encima de la perilla con su unidad; **doble clic** abre un campo
  para escribir el valor exacto (`Enter` aplica, `Esc` cancela; también se
  aplica al hacer clic fuera).
- **Envolvente** (tarjeta derecha arriba): gráfica ADSR con nodos y cuatro
  mandos: `ataque` (0.001–1.5 s), `caída` (0.005–1.5 s), `sostén` (0–1),
  `cola` / liberación (0.01–2 s). Se aplica a las notas de la cinta y al
  teclado (soltar una tecla dispara la cola).
- **LFO** (tarjeta derecha abajo): ondas `seno`, `triángulo`, `sierra`,
  `cuadrada`; `velocidad` 0.05–20 Hz; `profundidad` 0–1; destino `afinación`
  (vibrato de ±`profundidad`×100 cents) o `volumen` (trémolo hasta el 100 %).
  La gráfica muestra dos ciclos y la amplitud efectiva.
- **Cargar WAV**: botón `WAV…` en cada canal (abre un navegador que empieza en
  `assets/ondas/`) o arrastra un `.wav` a la ventana; entra en el canal
  enfocado (el último que tocaste; A por defecto). El WAV se convierte en una
  vuelta: se busca un ciclo entre dos cruces ascendentes por cero, se quita la
  continua, se normaliza y se remuestrea a 2048 muestras. Se guarda la ruta
  del archivo en `ts4140.json` y se recarga al abrir.
- **Teclado de prueba** (panel inferior fijo): mantén pulsada una tecla
  (Do3–Si4) para oír el sonido aunque la cinta esté parada; al soltar se apaga
  con la cola de la envolvente. Si el puntero se mueve con el botón pulsado,
  la nota se mantiene hasta soltar.
- **En caliente**: con la cinta sonando (botón redondo o `Espacio`), mover
  canales, envolvente o LFO cambia las notas que ya están sonando, sin cortar
  el bucle.
- Hay 4 ondas WAV de ejemplo en `assets/ondas/` para probar la importación.

## Pestaña 2 · Cintas de acordes
- Atmósferas (todos, feliz, triste, tensa, soñadora, abierta, misteriosa):
  filtran la biblioteca de acordes de arriba.
- Clic en una ficha de la biblioteca: la añade al final de la cinta.
  Arrástrala a la cinta para insertarla donde quieras (fantasma de la ficha).
- En la cinta: clic = entero / arpegio / una nota; borde derecho = duración
  (1–8 tiempos, burbuja mientras arrastras); cuerpo = mover; clic derecho = quitar.
- Corchete azul claro de arriba = bucle. Arrastra sus asas (inicio/fin) o su
  cuerpo; lo de fuera del corchete se ve apagado y no suena.
- **Siguiente** (columna izquierda): propone el acorde que sigue **según los
  acordes anteriores** de la cinta. Infiere la tonalidad (24 tonalidades por
  encaje diatónico y cadencias) y aplica fórmulas de función armónica; p. ej.
  tras `G` en C mayor: `C` que resuelve a tónica (V->I), `Am` cadencia rota
  (V->vi), `F` subdominante (V->IV). Con la cinta sonando el contexto va del
  inicio del bucle al acorde que suena; parada, usa todo el bucle. Clic = la
  añade al final de la cinta.
- **Cierre** (columna derecha): acordes puente que van del **último** acorde
  del bucle al **primero** para cerrarlo y repetir; p. ej. de `G` a `Am`:
  `C` relativa de Am, `E7` / `E` dominante de Am, `G#dim` sensible de Am.
  Tiene en cuenta ambos extremos y la tonalidad del bucle. Solo existe si el
  bucle tiene **al menos dos acordes**. Clic = inserta el acorde al final del
  bucle (queda dentro del bucle).
- Botón redondo verde (o Espacio): toca; naranja: para. "velocidad" = tempo.
- `Retroceso` = quitar el último acorde.

## Detalles
- Un tiempo = negra; un acorde dura 1-8 tiempos (4 pasos de semicorchea cada uno).
- Acordes: 12 raíces x 8 calidades (mayor, menor, 7, maj7, m7, sus4, dim, aug).
- Sonido: 3 canales x unísono (hasta 8 voces) sobre tablas de 2048 muestras,
  mezcla normalizada por 1/sqrt(voces); envolvente ADSR y LFO globales;
  glissando de 45 ms entre notas seguidas de la cinta, aire de arpegio
  (`pluck`), eco de 3 semicorcheas; mono 48 kHz; WAV PCM16.
- Límites: 32 acordes en la cinta (solo hay una cinta) y el bucle sin
  cruzar el final de la cinta.
- Capturas en `capturas/`: 01–03 cintas de acordes, 04–05 sintetizador
  (parado / sonando), 06 selector de ondas por categorías, 07 perilla
  mostrando el valor, 08 perilla escribiendo el valor con doble clic.

## Acceso desde el menú de inicio
La carpeta `acceso/` trae lo necesario para instalarlo en el menú de
aplicaciones del usuario:

    bash acceso/instalar-menu.sh

Copia el lanzador `~/.local/bin/ts4140`, el icono (`ts4140.svg` + PNG 256) y
la entrada `~/.local/share/applications/ts4140.desktop` («TS-4140»). El
lanzador ejecuta `cargo build --release` solo si el código es más nuevo que el
binario y abre `target/release/ts4140 app`: así **siempre se abre la última
versión compilada**. Mientras compila avisa con `notify-send` («compilando la
última versión…», la primera vez tarda unos minutos); si falla, avisa y abre
el último binario de debug si existe, dejando el detalle en
`~/.cache/ts4140-lanzador.log`. También evita abrir dos ventanas a la vez. Si
mueves la carpeta del proyecto, vuelve a ejecutar `instalar-menu.sh`.

## Binario
`cargo build --release` deja el ejecutable en `target/release/ts4140`
(necesita X11 y ALSA/PipeWire en tiempo de ejecución; los `.so` de X11 se
cargan con dlopen). En cada release de GitHub se adjunta
`ts4140-linux-x86_64`.
