# TS-4140 Cintas de Acordes

Un instrumento para construir progresiones sin saber teoría: arrastra acordes
(Am, F, C, G...) a una cinta, marca con el corchete de arriba qué trozo se
repite en bucle y pulsa el botón redondo. Cada acorde lo eliges entero, en
arpegio o en una sola nota, y el programa te sugiere qué acorde va bien
después y te deja filtrar los acordes por cómo suenan de ánimo.

## Uso
    cargo run --release -- app
    cargo run --release -- play assets/demo.json 10
    cargo run --release -- render assets/demo.json out/demo.wav 8
    cargo run --release -- init assets/demo.json

## Cómo se toca
- Atmósferas (todos, feliz, triste, tensa, soñadora, abierta, misteriosa):
  filtran la biblioteca de acordes de arriba.
- Clic en una ficha de la biblioteca: la añade al final de la cinta.
  Arrástrala a la cinta para insertarla donde quieras (fantasma de la ficha).
- En la cinta: clic = entero / arpegio / una nota; borde derecho = duración
  (1-8 tiempos, burbuja mientras arrastras); cuerpo = mover; clic derecho = quitar.
- Corchete azul claro de arriba = bucle. Arrastra sus asas (inicio/fin) o su
  cuerpo; lo de fuera del corchete se ve apagado y no suena.
- Fila "X combina con": su relativa, subdominante, dominante y mismo bajo.
  Clic en una sugerencia = la añade al final de la cinta.
- Botón redondo verde (o Espacio): toca; naranja: para. "velocidad" = tempo.
- Todo se autoguarda en ts4140.json; la primera vez sale una tarjeta de ayuda.

## Detalles
- Un tiempo = negra; un acorde dura 1-8 tiempos (4 pasos de semicorchea cada uno).
- Acordes: 12 raíces x 8 calidades (mayor, menor, 7, maj7, m7, sus4, dim, aug).
- Sonido: oscilador con distorsión de fase según calidad, glissando de 45 ms
  entre notas seguidas, aire, coro, eco de 3 semicorcheas; arpegio con pluck;
  mono 48 kHz; WAV PCM16.
- Límites: 32 acordes en la cinta (solo hay una cinta) y el bucle sin
  cruzar el final de la cinta.
