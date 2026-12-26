# Manual de usuario

[English](../MANUAL.md)

Cómo hacer cada cosa, paso a paso. Qué significa cada opción está en la **Ayuda** de la app, al final del menú.

- [Tu primer directo](#tu-primer-directo)
- [Cómo…](#cómo)
- [Algo no funciona](#algo-no-funciona)
- [Para quien usa comandos](#para-quien-usa-comandos)

## Qué necesitas

- Windows 10 u 11, Linux de 64 bits (Ubuntu 22.04, Debian 12 o posterior) o Android 6 o posterior.
- Una cuenta de TikTok que pueda transmitir. Ni contraseña ni clave de transmisión.
- Para mostrar overlays: TikTok LIVE Studio, OBS o cualquier programa que acepte enlaces.

## Tu primer directo

Los números de la imagen son los de los pasos.

![El panel, con el usuario, la prueba de la voz, los overlays y el regalo de mentira marcados](first-live.webp)

1. Abre el programa. Se abre el panel. Si Windows muestra un aviso, [lee esto antes](#windows-dice-que-protegió-tu-pc).
2. Escribe tu usuario y pulsa **Conectar**. Puedes hacerlo antes de empezar: te espera.
3. En **Voz**, pulsa **Probar voz**. Si quieres una más natural, descárgala ahí mismo.
4. En **Overlays**, copia el enlace del que quieras y agrégalo a tu programa:
   - TikTok LIVE Studio: fuente «Link». No acepta enlaces con una IP; el panel los copia ya listos.
   - OBS: fuente «Navegador».
5. Abre **Probar sin estar en vivo** y mándate un regalo: debes oírlo y verlo.

Si pierdes el panel, abre otra vez el programa y te lleva a él.

En Windows el panel tiene su propia ventana, aparte de tu navegador. Al cerrarla, la app pregunta si
[sigue leyendo en segundo plano o se cierra](#elegir-qué-pasa-al-cerrar-la-ventana). En segundo plano gasta mucho menos y
queda su icono junto al reloj: su menú abre el panel, lo pasa a tu navegador, silencia o sale. En Linux el panel es una
pestaña de tu navegador, y cerrarla no detiene la app. **Cerrar la app**, en el panel, sirve en cualquier computadora.

## Cómo…

### Usarla desde el celular

![Directo, voz, dinámicas y ajustes en el celular](phone.webp)

- **Solo Android, sin computadora:** instala el APK.
- **Como control remoto:** en la computadora, ábrela con `cenzontle-live --password "8 caracteres o más"`. En el celular,
  en la misma red, abre la IP de la computadora con el puerto, por ejemplo `http://192.168.1.20:8765`, y escribe la
  contraseña. Solo en una red de confianza: la contraseña viaja sin cifrar.
- **Desde cualquier lugar:** ponla en un servidor, como explica [esta guía](ALOJAR.md).

### Leer menos cuando hay mucha gente

En **Qué se lee**, elige a quién se lee, apaga las entradas y los likes, y limita el largo de los mensajes.

![Qué se lee, para seguidores y quien ya regaló](read.webp)

Las entradas se anuncian solo cuando esa persona hace algo, como escribir o dar like. Para oírlas todas, apaga **Solo si
interactúan**, debajo de **Entradas**.

Cuando no da abasto, la app ayuda sola: habla un poco más rápido, los regalos van primero, y el chat que lleva más de un
minuto esperando se salta. El mismo mensaje repetido en menos de un minuto se lee una sola vez.

### Mantener limpio el chat

Elige un nivel de moderación en **Qué se lee**. Haz clic en un mensaje para bloquear a esa persona o una palabra. También
puedes dejar que tus moderadores usen `!saltar`, `!silenciar` y `!bloquear`.

<img src="block.webp" width="400" alt="Lo que sale al hacer clic en un mensaje: bloquear, saltar, bloquear una palabra y la voz de esa persona">

### Que un regalo haga algo

**Alertas** › regla nueva › elige el regalo › **Agregar acción**: un sonido, una imagen, una frase, una escena de OBS, un
atajo de VTube Studio, teclas en tu juego, un comando de Minecraft, una acción de Streamer.bot, un contador o la ruleta.
Con **Solo para**, en esa misma lista, la regla vale únicamente para tus seguidores, suscriptores, club de fans, quienes han
regalado o moderadores.

Para saludar a la gente, elige **Primer mensaje** o **Entrada**. Con el usuario de alguien, es solo para esa persona. La
espera para repetir puede ser para todos o para cada persona, y así nadie repite un comando sin parar.

El overlay **Qué hace cada regalo** le enseña tus reglas al público. Se llena solo con las de la ruleta y los contadores; en
las demás, escríbelo en **Lo que lee el público**.

![Una regla para el regalo Galaxia, con alerta, frase y comando de Minecraft](rule.webp)

**Sonido de cada momento**, en la misma sección, es para todo lo demás: metas, seguidores nuevos, el sorteo, la ruleta y más.
Puede sonar junto con la voz o en su lugar, con **Sin la voz**. Si eliges varios, se turnan, al azar o en orden, y el tono
puede variar un poco para que el mismo no canse. La app trae ocho sonidos propios, que puedes usar en tu directo sin dar
crédito a nadie.

Tus sonidos e imágenes se suben en la misma sección: sonidos, como MP3 o WAV, e imágenes PNG, JPG, GIF o WebP, de hasta 20 MB cada uno. Una alerta también puede mostrar un video MP4 o WebM.

Para pulsar teclas (solo en Windows), escribe sus nombres unidos con `+`, como `w`, `space` o `ctrl+f5`. Las que tienen
nombre son `space` (espacio), `enter`, `esc`, `tab`, `backspace` (retroceso), `delete` (suprimir), `insert`, `home`
(inicio), `end` (fin), `pageup` y `pagedown` (avanzar y retroceder página), `left`, `up`, `right` y `down` (flechas),
`shift` (mayúsculas), `ctrl`, `alt` y de `f1` a `f12`. Pueden quedarse pulsadas hasta 10 segundos.

### Usar Streamer.bot

Con él, un regalo puede hacer cualquier cosa que sepa hacer [Streamer.bot](https://streamer.bot).

1. En Streamer.bot: **Servers/Clients** › **WebSocket Server** › **Start Server**. Marca **Auto Start** para que esté siempre
   encendido.
2. En **Alertas** › **Streamer.bot**, pulsa **Conectar y leer acciones**. La contraseña solo hace falta si activaste su
   autenticación.
3. En una regla: **Agregar acción** › **Streamer.bot**, y elige una de tus acciones.

La acción recibe lo que pasó como argumentos, como `%nick%`, `%message%`, `%gift%`, `%count%` y `%diamonds%`.
[Todos](API.md#streamerbot).

### Jugar con tu público

En **Dinámicas**: temporizador, metas, sorteo, encuesta, juegos de chat, contadores, ruleta, duelo, subasta y puntos. Agrega el overlay de la que uses
para que la vean.

![Ruleta, duelo entre dos equipos, subasta y puntos](games.webp)

Una meta puede ser de diamantes, likes, seguidores nuevos o hasta seis regalos, como 50 rosas y 3 galaxias.

Los **juegos de chat** son palabra oculta, letras revueltas, un número del 1 al 100, cuentas rápidas o tus propias preguntas.
Gana quien escribe primero la respuesta, y recibe puntos si están activados. Sola empieza otra ronda, y para después de cinco
sin respuesta. Si pones tus palabras, solo salen las tuyas.

En la **carrera de canicas**, quien escribe la palabra tiene una canica, hasta 30. Pulsa **Empezar la carrera** cuando quieras.

Para una **predicción** («¿Le gano a este jefe?»), abre una encuesta. Cuando sepas el resultado, abre **¿Era una predicción?** y
elige la respuesta correcta: quien la eligió gana puntos. Participar siempre es gratis, así que nadie puede perderlos.

En **Puntos** ves a todos, buscas a alguien por su nick o su @usuario, y das o quitas con un clic. Si una acción pagada con
puntos no se puede hacer, como una escena con OBS cerrado, se devuelven.

Si la app se cierra a mitad de un directo, ábrela otra vez: cuentas, metas, temporizador, sorteo, encuesta, duelo y subasta
siguen donde iban. El temporizador no corre mientras la app está cerrada.

Un contador puede ser de muertes, victorias o lagartijas. Se cambia en el panel, en el celular o con una regla. Si permites
los comandos de moderadores, escriben `!muertes` para sumar una, `!muertes -` para quitarla y `!muertes 5` para dejarlo en 5.

El temporizador crece con regalos, likes y seguidores. También puedes sumarle o quitarle minutos, o escribir el tiempo
exacto que queda.

### Que pidan canciones

**Canciones** funciona como lista desde el principio. Para mandarlas a tu Spotify necesitas Premium y seguir
[estos pasos](SPOTIFY.md), una sola vez. Deja su sonido fuera de tu directo: ni Spotify ni TikTok permiten transmitirlo.

![La canción que suena, la lista y cómo se pide](songs.webp)

### Tener todo listo para cada tipo de directo

En **Ajustes** › **Perfiles**, guarda lo que tienes ahora con un nombre, como «Cantar». Después vuelves con **Usar**. Lo que
bloqueas, las conexiones con otros programas y los contadores son los mismos en todos.

### Probar todo sin estar en vivo

Abre **Probar sin estar en vivo**. Los botones mandan un regalo, un seguidor o un mensaje de mentira, y nada cuenta para
rankings ni metas. Para probar un comando, como `!cancion Hey Jude` o `!puntos`, escríbelo en **Voz**, en el cuadro junto a
**Probar voz**, y pulsa **Chat**: la app responde como lo haría en un directo. El frasco de regalos, los fuegos artificiales y
los corazones tienen su propio **Probar** en **Overlays**.

### Cambiar cómo se ve un overlay

En **Overlays**, los ajustes junto a cada uno cambian su tamaño, su lugar y sus colores. En el chat eliges además qué se
muestra, cuántas líneas, y si los mensajes desaparecen después de unos segundos. Cambia al momento: no hace falta pegar el
enlace otra vez. **Aspecto** los cambia todos a la vez.

Si el cuadro que le das en tu programa de transmisión es pequeño, la letra se achica hasta que todo cabe. El chat conserva su
tamaño y muestra menos líneas.

![Los ajustes del overlay del chat: tamaño, lugar, líneas y qué muestra](overlay-look.webp)

### Poner varios overlays en un solo enlace

Cada enlace que agregas es una página más abierta en tu programa de transmisión. Con **Varios en un solo enlace**, el primero
de **Overlays**, hay una sola página para todos, y gasta menos memoria. Los demás enlaces siguen funcionando igual. Los que no
tienen nada que mostrar ni se cargan hasta que lo tengan.

1. Abre sus ajustes y marca los overlays que quieras. Cada uno toma un lugar libre, lejos de lo sombreado si cabe:
   es más o menos lo que TikTok tapa en un celular.
2. Arrástralos para moverlos, o por su esquina para cambiarles el tamaño. Al pulsar uno salen sus ajustes, con controles que
   hacen lo mismo que arrastrar.
3. Copia el enlace y agrégalo una sola vez. En OBS, dale a la fuente el **Ancho y alto** elegido ahí, como 1080 × 1920.

![Elegir los overlays y arrastrarlos a su lugar](one-link.webp)

Lo que cambies después se ve al momento, sin pegar el enlace otra vez. Cambiar **Ancho y alto** los acomoda todos de nuevo. El
overlay «Audio» va aparte, con su propio enlace.

### Elegir qué pasa al cerrar la ventana

La app te lo pregunta cada vez: **Seguir leyendo en segundo plano** o **Cerrar la app**. Marca **Hacer siempre esto** para
que no pregunte más. Se cambia en **Ajustes** › **Al cerrar la ventana**.

![Ajustes: idiomas, ventana, atajos de teclado y copia de seguridad](settings.webp)

En Android pregunta al salir con «Atrás» durante un directo. El botón de inicio y apagar la pantalla nunca la cierran.

### Usar atajos de teclado

En Windows, marca **Ajustes** › **Atajos de teclado** y vuelve a abrir la app. Sirven desde cualquier ventana: Ctrl+Alt+P
pausa, S salta, C vacía y M silencia. Para un Stream Deck, usa [comandos](#para-quien-usa-comandos).

### Cambiar de computadora

**Ajustes** › **Guardar una copia**. En la otra, **Recuperar una copia** en el mismo sitio. Lleva tus ajustes y los
puntos de todos. No lleva contraseñas, el permiso de Spotify, sonidos, imágenes, voces ni el historial.
Tampoco las direcciones de tus webhooks, porque quien tenga una puede usarla: en otra computadora, escríbelas de nuevo en tus
reglas.

### Actualizarla o quitarla

Cuando hay una versión nueva, el panel lo dice al abrir la app, con un botón a su página. Nunca instala nada por su cuenta. Si
no quieres que busque, desmárcalo en **Ajustes** › **Actualizaciones**. La de la Microsoft Store la actualiza la Tienda.

Para actualizar las demás, ciérrala y cambia el archivo por el nuevo: tus ajustes se quedan. Para quitarla, ciérrala y borra el
programa y estas carpetas:

| | Windows | Linux |
|---|---|---|
| Ajustes, puntos, historial y tus archivos | `%APPDATA%\cenzontle-live` | `~/.config/cenzontle-live` |
| Voces descargadas | `%LOCALAPPDATA%\cenzontle-live`, o `%ProgramData%\cenzontle-live` si tu nombre de usuario lleva acentos | `~/.local/share/cenzontle-live` |
| Motor de voz y ventana del panel | `%LOCALAPPDATA%\cenzontle-live` | En la de arriba |

Para abrir una en Windows, pega su nombre en la barra de direcciones de cualquier carpeta. En Android, desinstala la app.

## Algo no funciona

Busca lo que ves. Lo que va entre comillas son las palabras que muestra la app, en el chat del panel o en un aviso.

| Sobre | |
|---|---|
| [Conectar con tu directo](#conectar-con-tu-directo) | No conecta, TikTok quiere comprobar algo |
| [Avisos al instalarla](#avisos-al-instalarla) | Windows, antivirus y Android |
| [La voz](#la-voz) | No se oye, o tiene otro acento |
| [Overlays](#overlays) | No acepta el enlace, o no se ve nada |
| [Canciones y Spotify](#canciones-y-spotify) | |
| [Abrir y cerrar la app](#abrir-y-cerrar-la-app) | Abrirla dos veces, el puerto |
| [En el celular](#en-el-celular) | La contraseña, la voz se corta |
| [Ajustes y otros programas](#ajustes-y-otros-programas) | Algo parece que no se guardó, OBS |

### Conectar con tu directo

#### Qué significa cada estado

| Ves | Significa | Qué hacer |
|---|---|---|
| «En vivo» | Está conectada y lee tu directo | Nada |
| «No está en vivo» | El usuario es correcto, pero esa cuenta aún no transmite | Nada. Mira cada 45 segundos y se conecta sola |
| «Conectando…» | Está llamando a TikTok, o lo intenta otra vez tras un corte | Espera. Reintenta sola, como mucho cada minuto |
| «Desconectado» | No sigue ningún directo | Pulsa **Conectar** |

#### «Ese usuario no existe en TikTok.»

**Por qué:** TikTok no encontró a nadie con ese usuario.

**Qué hacer:** escribe el que va después de la @ en tu perfil de TikTok. No es el nombre en letras grandes: ese puede llevar
espacios y emojis. Luego pulsa **Conectar** otra vez.

#### Dice «No está en vivo», pero sí estás transmitiendo

**Por qué:** TikTok tarda un momento en anunciar un directo, y la app mira cada 45 segundos.

**Qué hacer:** espera un minuto. Si no cambia nada, revisa que el usuario sea el de la cuenta que está transmitiendo.

#### «TikTok quiere comprobar que hay una persona.»

**Por qué:** TikTok da a cada visitante una pequeña nota, llamada *cookie*, para reconocerlo la próxima vez. La app
necesita una para que la dejen entrar, igual que cualquier navegador. A veces TikTok quiere ver a una persona antes de
darla. No tiene que ver con tu cuenta ni hiciste nada malo.

**Qué hacer:**

![El aviso, con el botón Abrir TikTok](person.webp)

1. Pulsa **Abrir TikTok**. Se abre la página real de TikTok en una ventana pequeña.
2. Si TikTok te pide algo, como mover una pieza de un rompecabezas, hazlo.
3. La ventana se cierra sola y la app se conecta.

**No hace falta iniciar sesión.** Esa nota no dice quién eres ni da acceso a tu cuenta. Es lo único que la app toma de esa
ventana, y lo demás se borra al cerrarla. La app guarda la nota para las próximas veces, así que no deberías ver esto todos
los días.

**Si sigue saliendo:** deja la app abierta, porque sigue intentando sola. Prueba más tarde, o desde otra red, como los datos
de tu celular. TikTok decide: esto no funciona siempre, y puede que las reglas de TikTok no permitan leer un directo así.

**Si no hay botón:**

- En Linux hace falta tener instalado Chrome, Chromium, Edge o Brave. Instala uno y recarga el panel.
- En un servidor no hay pantalla donde mostrar la página. La app solo sigue intentando. Si no lo consigue, abre la app en tu
  computadora o celular, o prueba con otro proveedor.

**Si usas el celular como control remoto,** la ventana se abre en la computadora.

#### «Se perdió la conexión con TikTok.» o «Sin conexión con TikTok.»

**Por qué:** tu internet falló un momento, o TikTok cerró la conexión.

**Qué hacer:** nada, vuelve sola. Si pasa mucho, revisa tu conexión.

#### «…puede estar limitando esta conexión»

**Por qué:** TikTok recibió demasiadas peticiones desde tu red, o no confía en ella.

**Qué hacer:** cierra otros programas que lean tu directo y espera unos minutos. Si usas una VPN, prueba sin ella.

### Avisos al instalarla

Estos avisos son normales con un programa nuevo y sin firmar. Firmarlo es pagar a una empresa para que responda por quien lo
hace. **Nunca apagues tu protección por esta app.** Comprueba que tu archivo es el oficial y permite solo ese archivo.

#### ¿Mi archivo es el oficial?

1. Descárgala solo de [la página de versiones del proyecto](https://github.com/AdairRempty/cenzontle-live/releases), en
   GitHub.
2. Para estar más seguro, compara su huella, un número largo que cambia si alguien toca el archivo. Junto a las descargas
   está `SHA256SUMS.txt`, con la correcta de cada una.
   - Windows: abre PowerShell y escribe `Get-FileHash "$HOME\Downloads\cenzontle-live-windows-x64.exe"`
   - Linux: en la carpeta con los dos archivos, `sha256sum -c --ignore-missing SHA256SUMS.txt`

Si es igual, el archivo es el oficial. Las mayúsculas no importan. Si es distinta, bórralo y descárgalo otra vez.

#### Windows dice que protegió tu PC

**Por qué:** Windows no sabe quién hizo el programa y todavía lo usa poca gente.

**Qué hacer:** pulsa **Más información** y luego **Ejecutar de todas formas**. Si ese botón no está, esa computadora tiene
una regla más estricta, como Smart App Control o la de una escuela o empresa, que no admite excepciones. Usa la app en otro
dispositivo.

#### El antivirus lo bloquea o lo borra

**Por qué:** algunos antivirus desconfían de lo nuevo y de los programas que pueden pulsar teclas, como hace este si se lo
pides en una regla.

**Qué hacer:** [comprueba el archivo](#mi-archivo-es-el-oficial). Si es el oficial, permite solo ese archivo en tu antivirus
y, si te deja, avisa del error. Si no es igual, bórralo.

#### Android o Google Play Protect avisan

**Por qué:** la app no viene de Play Store, así que Google no la conoce.

**Qué hacer:** Android pide primero permiso para instalar apps desde tu navegador: dáselo por esta vez. Si Play Protect
avisa, abre los detalles y elige instalar de todas formas. Después puedes quitarle el permiso al navegador. Deja Play Protect
encendido.

### La voz

#### Conecta, pero no se oye nada

Mira esto, en orden:

1. ¿Están activados **Pausar** o **Silenciar**, arriba en el panel?
2. Pulsa **Voz** › **Probar voz**. Si suena, la voz está bien: revisa a quién se lee en **Qué se lee**.
3. Si no suena, revisa el volumen en **Voz**, y el volumen y la salida de sonido de tu computadora.

Si ves **«No se pudo reproducir el audio…»**, la computadora no tiene por dónde sonar: conecta bocinas o audífonos. En Linux
hace falta uno de estos paquetes: `pipewire`, `pulseaudio-utils` o `alsa-utils`.

#### Tú la oyes, pero tu público no

**Por qué:** tu programa de transmisión no está captando el sonido de la computadora.

**Qué hacer:** captúralo en ese programa, o agrega el overlay «Audio» y marca **Voz** › **La voz sale por el overlay
«Audio»**.

#### «La voz está sonando en esta computadora porque el overlay «Audio» no está abierto.»

**Por qué:** pediste que la voz saliera por ese overlay, pero ningún programa lo tiene abierto. Para que no se pierda nada,
suena aquí.

**Qué hacer:** agrega el enlace del overlay «Audio» en LIVE Studio u OBS, o desmarca esa opción en **Voz**.

#### Lee con otro acento o en otro idioma

**Por qué:** la computadora no tiene voz en el idioma de tu directo, así que usa la más parecida que tiene.

**Qué hacer:** mira primero **Ajustes** › **Idioma del directo**. Luego, en **Voz**, descarga una de tu idioma. Son gratis y
funcionan sin internet. En Windows también puedes pulsar **Agregar voces gratuitas de Windows**.

#### «No hay ninguna voz en tu idioma.»

**Qué hacer:** lo mismo: descarga una en **Voz**. En Linux, `sudo apt install espeak-ng` agrega una robótica.

#### «No se pudo descargar…»

| Qué dice después | Qué hacer |
|---|---|
| «No se pudo conectar con…» | Revisa tu internet. Un antivirus, o la red de una escuela o un trabajo, puede bloquear GitHub o Hugging Face, donde están las voces |
| «demasiadas descargas a la vez desde tu red…» | Espera unos minutos y pulsa descargar otra vez |
| «el archivo llegó dañado o fue modificado» | Se descartó para protegerte. Descárgala otra vez |

**«Las voces descargables no están disponibles para este procesador.»** Funcionan en Windows y Linux de 64 bits con procesador
Intel o AMD, y en Linux ARM de 64 bits. Usa una de tu sistema.

#### «La voz «…» está dañada: bórrala y vuelve a descargarla.»

**Qué hacer:** justo eso, en **Voz** › **Descargar más voces**.

#### Dice raro un nombre extranjero, o dice «Alguien»

**Por qué:** en español e inglés, la voz lee por cómo suenan las letras japonesas, chinas, coreanas, cirílicas, griegas, árabes y del
hindi. Es aproximado: se pierden los tonos, el árabe no escribe sus vocales y muchos nombres japoneses se pueden leer de varias
formas. Con otros alfabetos, como el tailandés, dice «Alguien» y se salta esa parte del mensaje. En pantalla todo se ve tal cual.

**Qué hacer:** si es alguien que viene seguido, agrega su nombre en **Frases** › **Pronunciación** con cómo suena, o dale una voz
de su idioma al hacer clic en uno de sus mensajes. Para saltarlos todos, desmarca **Ajustes** › **Idiomas** › **Leer nombres y
mensajes en otros alfabetos**.

### Overlays

#### LIVE Studio dice «Introduce una URL válida»

**Por qué:** LIVE Studio no acepta enlaces con números, como `127.0.0.1`.

**Qué hacer:** en **Overlays**, elige **Los enlaces son para: TikTok LIVE Studio** y copia el enlace otra vez. Pasa por
nip.io, un nombre público que lleva de vuelta a tu propia computadora. Lo que transmites no pasa por ahí.

#### LIVE Studio acepta el enlace pero no muestra nada

1. ¿Está abierta la app? Los overlays salen de ella.
2. Algunos overlays están vacíos hasta que pasa algo. Mándate un regalo en **Probar sin estar en vivo**.
3. Tu router puede bloquear los nombres que llevan a tu propia computadora. Cambia su DNS, o el de tu computadora, a 1.1.1.1
   o 8.8.8.8.

#### Un overlay se congeló o dejó de funcionar

**Por qué:** el programa de transmisión se quedó con una página vieja, o el enlace cambió: pasa si pulsas **Cambiar enlaces**
o abres la app en otro puerto.

**Qué hacer:** copia otra vez su enlace y cambia el viejo.

#### Un overlay no sale en otra computadora

**Por qué:** de entrada, la app solo responde a su propia computadora.

**Qué hacer:** ábrela con `--lan` y, en el enlace, cambia `127.0.0.1` por la IP de la computadora que tiene la app.

### Canciones y Spotify

#### «redirect_uri: Not matching configuration»

**Por qué:** Spotify solo vuelve a las direcciones escritas en tu app de Spotify, y esta falta o no es idéntica.

**Qué hacer:** en **Canciones**, pulsa el botón de copiar junto a la dirección. Pégala en tu app de Spotify › Settings ›
Redirect URIs, pulsa **Add** y luego **Save**.

#### Otros mensajes

| Ves | Qué hacer |
|---|---|
| «Abre Spotify y pon algo a sonar.» | Spotify solo recibe canciones mientras algo suena en uno de tus dispositivos |
| «Spotify pide una cuenta Premium.» | Es una regla de Spotify. Sin Premium, usa Canciones como lista |
| «Agrega tu cuenta en «User Management», en tu app de Spotify.» | La cuenta que suena no es la que creó la app: agrégala ahí |
| «Spotify pide esperar un rato.» | Demasiadas peticiones seguidas. Continúa sola |
| «Spotify pide HTTPS…» | Abriste el panel con la IP. Ábrelo en la computadora de la app o con tu dominio |
| Dejó de funcionar después de meses | El permiso dura 6 meses: pulsa **Conectar Spotify** otra vez |

La guía completa, con cada paso: [Conectar tu Spotify](SPOTIFY.md).

### Abrir y cerrar la app

#### La abres otra vez y no sale una segunda

**Por qué:** solo hay una a la vez, para que los mensajes no se lean dos veces. Al abrirla de nuevo te muestra la que ya
estaba.

**Qué hacer:** nada. Así se vuelve al panel si lo cerraste.

#### Cerraste la ventana y sigue leyendo

**Por qué:** elegiste que siga en segundo plano. Así no gasta la memoria de la ventana mientras transmites.

**Qué hacer:** para cerrar todo, usa **Cerrar la app**, al final del menú del panel, o **Salir** en el menú del icono junto al
reloj. En Android, **Cerrar** en su notificación. Para que se cierre siempre con la ventana, cambia **Ajustes** › **Al cerrar
la ventana**.

#### «Otro programa está usando el puerto 8765»

Quiere decir «No se pudo usar el puerto 8765».

**Por qué:** el panel y los overlays usan una especie de puerta numerada de tu computadora, y otro programa la tiene.

**Qué hacer:** cierra ese programa, o dale otro número a la app: `cenzontle-live --port 8770`. En Windows, crea un acceso
directo al programa, abre sus **Propiedades** y agrega ` --port 8770` al final de **Destino**. Después copia otra vez los
enlaces de tus overlays, porque el número es parte de ellos. Con Spotify, además,
[agrega la dirección nueva](SPOTIFY.md#si-algo-falla).

#### «La app no responde. ¿Se cerró?»

**Por qué:** el panel es solo una página. La app que le contesta se cerró, o ese dispositivo se quedó sin red.

**Qué hacer:** abre la app. La página vuelve sola.

### En el celular

#### Pide una contraseña

**Por qué:** la app se abrió con una, para que nadie más en tu red pueda controlar tu directo.

**Qué hacer:** escribe la que pusiste después de `--password`. No es la de TikTok. Tras 10 errores sale **«Demasiados intentos.
Espera un minuto.»**: espera y prueba otra vez. Si la olvidaste, cierra la app y ábrela con una nueva.

#### «El panel solo se puede abrir desde la computadora donde corre la app.»

**Por qué:** la app se abrió sin contraseña. Por tu seguridad, entonces solo la controla su propia computadora.

**Qué hacer:** ciérrala y [ábrela con una contraseña](#usarla-desde-el-celular).

#### La página no abre

Revisa que el celular y la computadora estén en el mismo wifi, que la app esté abierta y que escribiste la IP de la
computadora con `:8765` al final. Si Windows preguntó si la permitías en la red, la respuesta tiene que ser sí, en redes
privadas.

#### La voz no suena en el celular

1. Activa **Voz** › **Voz en este celular**. Los celulares piden un toque antes de dejar que una página suene.
2. Revisa el volumen multimedia del celular.
3. Si ves **«Nadie está escuchando…»**, ningún dispositivo la tiene activada todavía.

#### La voz se corta

**Por qué:** el navegador se duerme con la pantalla apagada o al cambiar de app.

**Qué hacer:** deja la página a la vista, o usa la app de Android, que sigue leyendo con la pantalla apagada. Si Android la
cierra, permítele usar la batería sin restricciones, en los ajustes del celular para la app.

### Ajustes y otros programas

#### Un ajuste parece que no se guardó

**Por qué:** en ese momento la página no pudo hablar con la app, por la red o porque estaba cerrada. Si ves **«La app no
responde. ¿Se cerró?»**, ese cambio todavía no se guardó.

**Qué hacer:** espera a que se conecte otra vez. El panel de la computadora guarda entonces el cambio por sí solo, si lo
dejaste abierto. La página del celular vuelve a lo que está guardado de verdad: ahí, haz el cambio de nuevo. No hay botón
de guardar: cada cambio se guarda al hacerlo.

#### «Revisa los campos marcados.»

**Qué hacer:** el panel te lleva a una casilla con un número que falta o no vale. Corrígelo y se guarda todo.

#### OBS no conecta

**Qué hacer:** hace falta OBS 28 o posterior. En OBS: Herramientas › Ajustes del servidor WebSocket › Habilitar. Copia la
contraseña de «Mostrar información de conexión» y pégala en **Overlays** › **OBS**.

#### Streamer.bot no conecta

**Qué hacer:** en Streamer.bot, revisa que **Servers/Clients** › **WebSocket Server** esté iniciado, y que su dirección y su
puerto sean los de **Alertas** › **Streamer.bot**. Si dice que falta la contraseña, copia la que está escrita allí.

#### Un regalo se dice en otro idioma

**Qué hacer:** ponle nombre en **Regalos**.

![Buscar un regalo y cambiar cómo se dice](gifts.webp)

### No está aquí

[Cuéntanos](https://github.com/AdairRempty/cenzontle-live/issues) qué hiciste y qué dijo la app. Nunca publiques
contraseñas, claves ni enlaces del panel.

## Para quien usa comandos

Nada de esto hace falta para el uso normal. En Windows, pon el nombre de tu archivo en vez de `cenzontle-live`.

| Al abrirla | |
|---|---|
| `cenzontle-live usuario` | Conecta con ese directo, sin abrir el panel |
| `--port 8770` | Otro puerto. El normal es 8765 |
| `--lan` | Otras computadoras de tu red pueden abrir los overlays, pero no el panel |
| `--password "…"` | También el panel, con esa contraseña de 8 caracteres o más |
| `--no-voice` | No se lee nada: solo overlays y alertas |
| `--server` | Para una computadora sin bocinas. Pide contraseña: mira [la guía](ALOJAR.md) |
| `--bind 127.0.0.1` | En qué dirección de la computadora responde |

| Mientras está abierta | |
|---|---|
| `--command skip` | Manda una orden a la app: desde un Stream Deck, un acceso directo o un script. Con contraseña, agrega `--password` |

Las órdenes son `pause`, `mute`, `skip`, `clear`, `connect`, `disconnect`, `reset`, `quit`, `timer`, `timer-more`, `timer-less`,
`timer-reset`, `winner`, `raffle-remove`, `poll-close`, `poll-remove`, `wheel`, `duel-end`, `duel-remove`, `auction-end` y
`auction-remove`. Con OBS conectado, también `obs-clip`, `obs-stream`, `obs-stream-stop`, `obs-record`, `obs-record-stop` y,
con un nombre, `"obs-scene Juego"`, `"obs-show Cámara"`, `"obs-hide Cámara"` y `"obs-mute Micro"`. Qué hace cada una está en la
[API](API.md#órdenes).

| Sin abrirla | |
|---|---|
| `--test "Hola"` | Lo dice y muestra la memoria que usó. También con `--voice`, `--language es` y `--save hola.wav` |
| `--voices`, `--catalog` | Las voces que tienes, y las que puedes descargar |
| `--download es_MX-…` | Descarga una de ellas |
| `--licenses`, `--help` | |

| Variable de entorno | |
|---|---|
| `TTS_PASSWORD` | Lo mismo que `--password`, sin dejarla a la vista de otros usuarios de la computadora |
| `TTS_BEHIND_PROXY` | `1` si a la app solo puede llegar un proxy de otra máquina o contenedor: se le cree quién pide cada cosa |
| `PORT` | Lo mismo que `--port` |
| `APPDATA`, `LOCALAPPDATA`, `ProgramData` (Windows); `XDG_CONFIG_HOME`, `XDG_DATA_HOME` (Linux) | Dónde van las carpetas de la app. Con otras, puede haber una segunda copia abierta, con sus propios ajustes y otro puerto |
