<p align="center"><img src="../../src/web/icon.svg" width="96" alt=""></p>

# Cenzontle Live

[English](../../README.md)

Lee en voz alta el chat de tu directo en TikTok, Twitch, YouTube y Kick, y también los regalos de TikTok, y te da overlays, alertas y juegos para tu público.
Pensado para laptops modestas: **un solo archivo de unos 5 MB. Mientras lee, usa cerca de 8 MB de RAM en Linux y de 17 a
22 en Windows**. En Windows su ventana suma unos 130 MB, solo mientras la tienes abierta.

Gratis y de código abierto, sin cuenta y sin anuncios. Solo pide tu nombre de usuario. Para Windows, Linux, Android
y tu propio servidor.

![El panel en la computadora y la vista para celular](cover.webp)

> No es una app de TikTok, ni tiene relación con TikTok, TikTok LIVE, Twitch, YouTube, Kick ni Spotify.

## Hecha con IA

**Esta es una recreación hecha por Claude, la IA de Anthropic, de una app personal y privada en .NET** que leía el chat
con las voces de accesibilidad de Windows. Claude la volvió a escribir desde cero en Rust, a petición y bajo la
supervisión de quien hizo aquella app, para gastar el mínimo de recursos.

**El arte también está hecho con IA:** el cenzontle del logotipo, los iconos, los dibujos y animaciones de los overlays y los sonidos
incluidos. Las imágenes de los regalos son de TikTok, y las voces, de [sus autores](#voces).

Se publica como herramienta para la libertad creativa, no como producto. Por eso depende de lo menos posible: todo corre
en tu equipo, no recopila datos y solo se conecta a donde haces directo, a la descarga de las voces que elijas, a los programas que tú
configures y, una vez al abrirse, a GitHub para saber si hay una versión nueva. Eso se puede apagar.

## Pruébala

| Sistema | Descarga |
|---|---|
| Windows 10 y 11 | [cenzontle-live.exe](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-windows-x64.exe) |
| Android 6 o posterior | [cenzontle-live.apk](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-android.apk) |
| Linux | [x64](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-linux-x64.tar.gz) · [ARM64](https://github.com/AdairRempty/cenzontle-live/releases/latest/download/cenzontle-live-linux-arm64.tar.gz) |
| Tu servidor | [Servicio web](ALOJAR.md) |

Ábrela: una guía te pide tu usuario y te ayuda a elegir la voz, qué se lee y qué muestra tu directo. Puedes omitir cualquier paso. No hay nada
que instalar. Si Windows avisa de que el editor es desconocido: «Más información» y «Ejecutar de todas formas».
[Por qué avisa, y cómo comprobar tu archivo](MANUAL.md#avisos-al-instalarla).

En Windows el panel tiene su propia ventana, que ocupa unos 130 MB mientras está abierta. Ciérrala y esa memoria vuelve:
la app pregunta si sigue leyendo desde su icono junto al reloj o se cierra. En Linux el panel se abre en tu navegador.

Lo demás, paso a paso, está en el [manual](MANUAL.md). **¿Algo no funciona?**
[Busca aquí lo que ves](MANUAL.md#algo-no-funciona).

**Es nueva y buscamos quien la pruebe.** Si algo falla o podría ir mejor en tu directo,
[cuéntanoslo](https://github.com/AdairRempty/cenzontle-live/issues/new/choose), en español o en inglés.

**¿Tienes dudas, o quieres conocer a más gente que transmite con ella?** Entra al [Discord](https://discord.gg/PAfVr9MV6a).

## Overlays

![El chat, las metas, una alerta y el top de donadores en un directo](stream.webp)

![Metas, alertas, chat, top de donadores, encuesta, temporizador y avatar sobre un directo](overlays.webp)

**Un solo enlace los muestra todos.** En **Overlays** › **Overlay principal**, elige qué mostrar, copia el enlace y pégalo una sola vez en tu
programa: una fuente «Enlace» en **TikTok LIVE Studio**, o una fuente «Navegador» en **OBS**. En cada directo vuelve solo.
[Con imágenes, paso a paso](MANUAL.md#poner-overlays-en-tu-directo).

<img src="one-link.webp" width="460" alt="El overlay principal: la vista con lo que TikTok tapa sombreado, las capas y los ajustes del elegido">

Arrastra cada uno a su lugar. Por una esquina crece todo, también la letra; por un lado, solo el ancho. Las capas dicen cuál va delante, y lo
sombreado muestra lo que TikTok tapa o los celulares recortan. Lo que cambias se ve al momento en tu directo, sin pegar el enlace otra vez.
Cada overlay tiene también su propio enlace, por si lo necesitas aparte, y «Audio» solo tiene ese.

Son veintiocho: chat, alertas, audio, subtítulos, avatar, top de donadores, top de likes, último y mayor regalo, metas,
espectadores, temporizador, sorteo, encuesta, canción, ruleta, duelo, subasta, puntos, juegos de chat, trono,
contadores, qué hace cada regalo, carrera de canicas, créditos, marcador de batallas, frasco de regalos, fuegos artificiales y corazones. Ocho
estilos ya hechos los cambian todos con un clic. También puedes elegir los colores, la letra y el tamaño, o cambiar todo con tu propio CSS.

## Juega con tu público

![La ruleta, una encuesta y un duelo en un directo](play.webp)

![Ruleta, duelo entre dos equipos, subasta y puntos](games.webp)

![Carrera de canicas, frasco de regalos, fuegos artificiales y corazones](effects.webp)

Vienen sencillas, para gastar la menor memoria. Si tu computadora puede, enciende las animadas:

![Las mismas dinámicas, animadas: pájaros que jalan una cuerda o corren por los votos, una ruleta con luces y un martillo](animated.webp)

Un regalo puede girar la ruleta, sumar a un equipo, pujar, dar minutos al temporizador, cambiar la escena de OBS, pulsar
una tecla en tu juego o llamar a un monstruo en Minecraft.

## Desde el celular

![Directo, voz, dinámicas y ajustes en el celular](phone.webp)

La misma app tiene una vista hecha para el pulgar. La voz puede sonar en el celular, y desde ahí pausas, saltas mensajes o
abres un sorteo. Para [conectarlo](MANUAL.md#usar-el-celular-como-control-remoto), activa **Ajustes** › **Control remoto** y apunta la cámara al dibujo: no hay que instalar
nada. En Android también funciona sola, sin computadora.

## Todo lo que hace

| | |
|---|---|
| **Leer** | Chat, regalos, seguidores, suscripciones, likes, compartidos y entradas, con frases editables |
| **Regalos bien dichos** | «3 Rosas», y más de mil en español con su plural y su género: «una Rosa», «veintiuna Rosas» |
| **Probarla sin directo** | Regalos, mensajes y comandos de mentira desde el panel, para ver cómo suena y se ve todo |
| **Moderar** | Listas de palabras ya hechas, por niveles en cada idioma, y las tuyas. Reconoce 𝓵𝓮𝓽𝓻𝓪𝓼 raras y disfraces. Un clic bloquea a alguien |
| **Elegir a quién se lee** | Todos, seguidores, suscriptores, moderadores, quien regaló o tu club de fans. Cada persona puede tener su voz |
| **Canciones** | El público las pide con `!cancion`, con límites o tu visto bueno. Como lista o con tu propio Spotify |
| **OBS** | Cambia de escena, transmite, graba y guarda clips desde el panel o el celular |
| **Alertas** | Por regalo, diamantes, likes, seguidor, suscripción, comando o meta, con sonido, imagen y frase |
| **Tus propios botones** | Un sonido, una alerta o un cambio de escena con un toque: debajo del chat, en el celular, con una tecla o desde un Stream Deck |
| **Dinámicas** | Temporizador, metas, sorteo, encuesta, ruleta, duelo, subasta, juegos de chat, carrera de canicas, contadores, puntos y recordatorios |
| **VTubers** | Un avatar que mueve la boca con la voz, y atajos de VTube Studio |
| **Otros programas** | [API](API.md), webhooks, Streamer.bot, Minecraft, teclas, Stream Deck y atajos de teclado |
| **Al terminar** | Créditos con los nombres de quienes participaron, como en una película, y un resumen de cada directo |
| **Idiomas** | Menús en español o inglés; directos en español, inglés o portugués. Se eligen por separado |

![Buscar un regalo y cambiar cómo se dice](gifts.webp)

## Cuánto consume

| Situación | RAM | CPU |
|---|---|---|
| Abierta, sin directo | 8 MB | Nada |
| Directo tranquilo, con el panel y nueve overlays | 8 MB | 0.2 % de un núcleo |
| Directo enorme: 10,000 eventos por segundo de 200,000 personas | 23 MB como máximo | 40 % de un núcleo |

| Lo que se suma | RAM | Cuándo |
|---|---|---|
| Windows: su icono junto al reloj y las bibliotecas del sistema | Unos 10 MB | Siempre |
| Windows: la ventana propia del panel | 120 a 140 MB | Solo mientras está abierta |
| Voz robótica | Casi nada | Mientras habla |
| Voz natural | 100 a 190 MB | Mientras habla, y hasta 45 s después |
| Dinámicas animadas | Hasta 15 MB cada una, en OBS | Solo si las enciendes |

Lo que no usas no se carga: OBS, canciones, puntos o dinámicas no cuestan nada apagados. **Para gastar lo mínimo:** cierra
el panel cuando todo esté listo, o marca «Abrir este panel en mi navegador» si siempre tienes uno abierto.

Son cifras aproximadas. La primera tabla es de Linux x64 y sale de `tests/load.py`; la segunda, de Windows 11 y de las
pruebas en GitHub. Los overlays gastan además lo que tu programa de transmisión necesite para mostrarlos y, en Linux, el
panel gasta lo que use tu navegador.

## Voces

| Voz | RAM al hablar |
|---|---|
| Robótica ([espeak-ng](https://github.com/espeak-ng/espeak-ng)) | Casi nada |
| La de Windows o la de tu celular | La que use tu sistema |
| Naturales, para descargar desde el panel: más de 300 en decenas de idiomas | 100 a 190 MB |

Funcionan sin internet. El motor de voz se cierra solo cuando nadie escribe y devuelve su RAM.

**¿Puedes ganar dinero con ellas?** Depende de la voz, y el panel lo dice junto a cada una. De entrada solo muestra las que
lo permiten.

![Voces para descargar, cada una con lo que permite su licencia](voices.webp)

| Etiqueta | Significa |
|---|---|
| ✔ Puedes ganar dinero | Dominio público o licencia sin condiciones |
| ✔ Si das crédito | Pon el texto de «Copiar crédito» en tu perfil o descripción |
| ✔ Con una nota | Su licencia lo permite, pero la nota avisa de algo sobre su origen |
| ⚠ Evítala | Nació de una voz no comercial, o no se sabe de dónde salió |
| ✖ No permite | Su licencia lo prohíbe |

Las etiquetas salen de la ficha de cada voz y de la
[lista de Piper](https://github.com/OHF-Voice/piper1-gpl/blob/main/docs/COMMERCIAL_USE.md), y están en `src/licenses.tsv`.
La licencia de Windows no menciona el uso comercial de sus voces. Esto es una guía, no asesoría legal.

## Spotify

Tu público puede agregar canciones a tu propia cola. Spotify pide que cada quien cree gratis su propia app, una sola vez
y con Premium: **[cómo crearla, paso a paso](SPOTIFY.md)**.

## Documentación

| Para | |
|---|---|
| Usarla | [Manual](MANUAL.md) |
| Arreglar algo | [Algo no funciona](MANUAL.md#algo-no-funciona) |
| Recibir canciones en tu Spotify | [Crear tu app de Spotify](SPOTIFY.md) |
| Conectar tus propios programas | [API](API.md), [OpenAPI](../openapi.yaml) y [ejemplos](../../examples) |
| Cambiarla | [Cómo contribuir](desarrollo.md) y [arquitectura](ARQUITECTURA.md) |
| Alojarla | [Servicio web](ALOJAR.md) |
| Hablar con la comunidad | [Discord](https://discord.gg/PAfVr9MV6a) |
| Seguir el proyecto | [Cambios](CAMBIOS.md), [seguridad](SEGURIDAD.md), [accesibilidad](ACCESIBILIDAD.md) y [código de conducta](CONDUCTA.md) |

## ¿Por qué «Cenzontle»?

El cenzontle es de las grandes voces de México. Su nombre viene del náhuatl y lleva dentro *centzontli*,
«cuatrocientos», que era también la forma de decir «incontables»: es el ave de las cuatrocientas voces.
Imita todo lo que oye y casi nunca se repite.

Una app que le pone voz a todo tu chat no podía llamarse de otra forma. Eso sí: esta canta ligero.

## Condiciones y licencia

- [Condiciones de uso](CONDICIONES.md). Tú respondes de lo que transmites. Las canciones son **solo un control remoto**:
  la app no reproduce ni transmite música, y conectar Spotify no te da permiso para transmitir la suya.
- [GNU GPL, versión 3 o posterior](../../LICENSE), desde la 1.2.0. Puedes usarla, modificarla y compartirla, también si ganas dinero
  con tus directos. Si se la das a otra persona, con cambios o sin ellos, dale también el código, con la misma licencia. Hasta la
  1.1.1 era Apache 2.0 con Commons Clause.
- El nombre «Cenzontle Live» y su cenzontle no entran en la licencia: si publicas tu propia versión, ponle otro nombre y otro logo.

Copyright © 2026 AdairRempty y quienes han contribuido.

Usa [piratetok-live-rs](https://github.com/PirateTok/live-rs) (0BSD) como referencia del protocolo,
[sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache-2.0, incluye espeak-ng, GPL-3.0) como motor de las voces
naturales, y las voces de [Piper](https://github.com/OHF-Voice/piper1-gpl). El motor y las voces no vienen con la app: se
descargan de su sitio cuando los pides.
