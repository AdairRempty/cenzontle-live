# Manual de usuario

[English](../MANUAL.md)

Cómo hacer cada cosa, paso a paso y sin saber de computadoras. Los números de cada imagen son los de los pasos. Qué
significa cada opción está en la **Ayuda** de la app, al final del menú.

- [Tu primer directo](#tu-primer-directo)
- [Cómo…](#cómo)
- [Algo no funciona](#algo-no-funciona)
- [Para quien usa comandos](#para-quien-usa-comandos)

## Qué necesitas

- Windows 10 u 11, Linux de 64 bits (Ubuntu 22.04, Debian 12 o posterior) o Android 6 o posterior.
- Una cuenta que pueda transmitir en TikTok, Twitch, YouTube o Kick. Ni contraseña ni clave de transmisión.
- Para mostrar overlays: TikTok LIVE Studio, OBS o cualquier programa que acepte enlaces.

## Tu primer directo

La primera vez, una guía configura contigo lo más importante: tu usuario, la voz, qué lee y qué no debe leer nunca, cómo se ve en tu
directo, el chat, una alerta para los regalos y una meta. **Omitir este paso** deja ese como estaba, y **Saltar todo** cierra la
guía. Puedes volver a abrirla desde **Ajustes** o **Ayuda**.

![La guía: dónde transmites y tu usuario ahí](guide.webp)

Si prefieres hacerlo por tu cuenta:

![El panel, con el usuario, la prueba de la voz, los overlays y el regalo de mentira marcados](first-live.webp)

1. Abre el programa. Se abre el panel. Si Windows muestra un aviso, [lee esto antes](#windows-dice-que-protegió-tu-pc).
2. Pulsa **Agrega tu cuenta**, escribe tu usuario de donde haces directo y pulsa **Conectar**. Puedes hacerlo antes de empezar: te espera.
3. En **Voz**, pulsa **Probar voz**. Si quieres una más natural, descárgala ahí mismo.
4. En **Overlays**, agrega lo que quieras mostrar al **Overlay principal**, copia su enlace y agrégalo a tu programa:
   - TikTok LIVE Studio: fuente «Enlace» ([con imágenes](#poner-overlays-en-tu-directo)). No acepta enlaces con una IP; el panel los copia ya listos.
   - OBS: fuente «Navegador».
5. Abre **Probar sin estar en vivo** y mándate un regalo: debes oírlo y verlo.

Si pierdes el panel, abre otra vez el programa y te lleva a él.

En Windows el panel tiene su propia ventana, aparte de tu navegador. Al cerrarla, la app pregunta si
[sigue leyendo en segundo plano o se cierra](#elegir-qué-pasa-al-cerrar-la-ventana). En segundo plano gasta mucho menos y
queda su icono junto al reloj: su menú abre el panel, lo pasa a tu navegador, silencia o sale. En Linux el panel es una
pestaña de tu navegador, y cerrarla no detiene la app. **Cerrar la app**, en el panel, sirve en cualquier computadora.

## Cómo…

### Hacer directo en Twitch, YouTube o Kick

![Mis cuentas: una línea por plataforma, con el usuario y lo que se puede cambiar en cada una](accounts.webp)

En **Ajustes** › **Mis cuentas** hay una línea por plataforma. Escribe tu usuario y se enciende sola. Si transmites en varias a la vez,
enciéndelas todas: sus chats se leen juntos y cada mensaje lleva el dibujo de su plataforma, en el panel y en el overlay del chat.
Puedes encenderlas y apagarlas en pleno directo. Lo que está apagado no gasta nada.

- **YouTube:** tu @canal. Si el directo no está listado, pega mejor su enlace.
- **Su voz y a quién leer:** otra voz para esa plataforma, o solo sus suscriptores o moderadores. La voz propia de una persona va
  primero, y lo que bloqueas también.

No todas cuentan lo mismo:

| | TikTok | Twitch | YouTube | Kick |
|---|---|---|---|---|
| Chat, con moderadores y suscriptores | Sí | Sí | Sí | Sí |
| Overlays, juegos de chat, sorteos, encuestas y canciones desde el chat | Sí | Sí | Sí | Sí |
| Regalos, me gusta, seguidores, quién entra y cuántos miran | Sí | No | No | No |
| El chat se lee antes de empezar el directo | No | Sí | No | Sí |

Un mensaje pagado de YouTube se lee como los demás, sin decir cuánto.

**No es oficial.** Ninguna de estas plataformas ofrece una forma documentada de leer el chat de un directo sin cuenta, así que la app lee
lo que ve cualquier visitante. Si una lo cambia, esa se detiene hasta actualizar la app y las demás siguen. La app dice quién es y no
finge ser una persona: si una plataforma no la deja entrar, te lo dice y lo intenta más tarde.

### Usarla desde el celular

![Directo, voz, dinámicas y ajustes en el celular](phone.webp)

- **Solo Android, sin computadora:** instala el APK.
- **Como control remoto** de la app de tu computadora: se explica [justo abajo](#usar-el-celular-como-control-remoto).
- **Desde cualquier lugar:** ponla en un servidor, como explica [esta guía](ALOJAR.md).

Sin computadora no hay overlays, así que la app de Android solo muestra lo que funciona con la voz: leer, canciones, sorteos, puntos y
el juego de chat con tus preguntas.

### Usar el celular como control remoto

![Control remoto: la casilla para activarlo, el dibujo para la cámara, y la dirección y el código](remote.webp)

En la computadora, ve a **Ajustes** › **Control remoto** y marca **Controlar esta app desde mi celular** (1). Si Windows pregunta,
permite las redes privadas. Después, con el celular en el mismo wifi, cualquiera de estas:

- **Con la cámara:** apúntala al dibujo (2) y abre el enlace. Sirve en cualquier celular, sin instalar nada. Guarda la página en
  favoritos: se queda con la sesión abierta.
- **Con la app de Android:** en **Más** › **Ajustes** › **Control remoto**, pulsa **Buscar mi computadora**, elígela y escribe el código (3).
  Desde entonces la app se abre como control remoto. Para volver a usar solo el celular: **Más** › **Dejar de controlar la computadora**.
- **A mano:** escribe la dirección (3) en el navegador del celular, y luego el código.

Quien tenga el código puede usar toda la app, por eso está oculto hasta que pulsas **Ver cómo conectarlo**: no lo muestres en tu
directo. Si alguien lo vio, **Cambiar el código** los saca a todos. Lo que viaja entre el celular y la computadora no va cifrado: úsalo
solo en un wifi de confianza. Desactivado, como viene, la app no escucha nada de la red.

### Elegir la voz

![La sección Voz: la voz, el volumen, la velocidad, el botón de probar y la casilla del overlay Audio](voice.webp)

1. En **Voz**, elige una. **Automática** usa la de tu computadora; **Robótica** es la que menos memoria gasta.
2. Ajusta el volumen de la voz. El de las alertas va aparte, en **Alertas** › **Volumen de los sonidos**.
3. Ajusta la velocidad.
4. Pulsa **Probar voz** para oírla.
5. Marca esto solo si agregaste el overlay «Audio» a tu programa de transmisión: la voz suena ahí y ya no en tus altavoces.

Para una más natural, baja a **Descargar más voces**:

![Descargar más voces: el idioma, solo ligeras y el botón Descargar](voice-download.webp)

1. Elige el idioma o el acento.
2. Si tu computadora tiene poca memoria, marca las ligeras.
3. Pulsa **Descargar**. Dice cuánto pesa, y puedes cancelarla. Al terminar, elígela arriba. Desde ahí funciona sin internet.

Debajo de cada una dice si puedes usarla en directos que ganan dinero. Si pide crédito, **Copiar crédito** te da el texto para tu
perfil. En **Voces propias** le das otra voz a una persona o a los regalos grandes.

### Cambiar lo que dice

En **Frases** está lo que la app dice con cada cosa. Escribe la tuya (1); los botones **+ nick** o **+ regalo** meten el dato que
cambia cada vez, y la bocina la dice en voz alta. Si la dejas vacía, no dice nada.

![Las frases del chat, los regalos, los seguidores y las suscripciones](phrases.webp)

Si dice mal un nombre o una sigla, corrígelo más abajo, en **Pronunciación**: lo que está escrito (1), cómo debe decirlo (2) y
**Agregar**.

![Pronunciación: cuando diga gg, se lee yi yi](pronunciation.webp)

**Recordatorios**, al final, dice una frase cada tantos minutos mientras estás en vivo, como «¡Sígueme para no perderte nada!». Con
**Solo si alguien escribió desde la última vez**, no se repite a un chat vacío.

### Leer menos cuando hay mucha gente

En **Qué se lee**, elige a quién se lee, apaga las entradas y los likes, y limita el largo de los mensajes.

![Qué se lee, para seguidores y quien ya regaló](read.webp)

Las entradas se anuncian solo cuando esa persona hace algo, como escribir o dar like. Para oírlas todas, apaga **Solo si
interactúan**, debajo de **Entradas**.

Cuando no da abasto, la app ayuda sola: habla un poco más rápido, los regalos van primero, y el chat que lleva más de un
minuto esperando se salta. El mismo mensaje repetido en menos de un minuto se lee una sola vez.

### Mantener limpio el chat

En **Qué se lee** › **Moderación**:

![Moderación: el nivel de cada idioma, agregar otro idioma y ver lo que bloquea](moderation.webp)

1. Elige el nivel de cada idioma: odio y amenazas, también insultos y sexo, o también groserías.
2. Con **+ Idioma** agregas 20 más, como francés, alemán o japonés. Se va solo si lo apagas.
3. Aquí ves las palabras de tu nivel.

Más abajo, escribe tus propias palabras bloqueadas (1), a quién ignorar (2) y las que la lista bloquea pero en tu directo son
normales (3):

![Palabras bloqueadas, usuarios ignorados y palabras permitidas](words.webp)

Durante el directo es más rápido hacer clic en un mensaje: ahí también puedes leerlo otra vez, o volver a mostrar su alerta. También
puedes dejar que tus moderadores usen `!saltar`, `!silenciar` y `!bloquear`.

<img src="block.webp" width="400" alt="Lo que sale al hacer clic en un mensaje: bloquear, saltar, bloquear una palabra y la voz de esa persona">

### Cuidar tu cuenta

Sobre tu cuenta solo decide la plataforma, y ninguna app puede prometer que nunca te van a sancionar. Esto baja el riesgo:

| Qué | Por qué |
|---|---|
| Elige qué lee la voz, en [Mantener limpio el chat](#mantener-limpio-el-chat) | En tu directo respondes tú por lo que se lee. Si algo se cuela, sáltalo o silencia la voz desde tu celular |
| Agradece los regalos, sin pedirlos a cada rato | Presionar a la gente para que regale te puede costar los regalos |
| En la ruleta, pon retos y canciones | Algo de valor al azar a cambio de un regalo puede contar como apuesta. Que entrar a los sorteos sea gratis |
| Usa solo música que puedas transmitir | Pueden silenciar o cerrar tu directo. Escucha Spotify con audífonos |
| Quédate ahí, platicando con la gente | Un directo solo, con una app funcionando, o una grabación pueden perder los regalos |
| No le des a nadie tu contraseña ni tu clave de transmisión | Esta app nunca te las pide |

**Cómo lee la app tu directo.** Mira lo que cualquiera puede ver, sin entrar a tu cuenta. No es una forma oficial: ante TikTok se
presenta como un navegador, las reglas de TikTok no permiten leer sus datos con programas sin su permiso, y puede dejar de funcionar.
Las [condiciones](CONDICIONES.md#3-tiktok) lo dicen completo.

Las reglas cambian, y las que valen son las de cada plataforma:
[TikTok LIVE y los regalos](https://www.tiktok.com/live/creators/en-US/rules_and_guidance/live_monetization_guidelines) y las [normas de la comunidad de TikTok](https://www.tiktok.com/community-guidelines).

### Que un regalo haga algo

1. En **Alertas**, pulsa **Agregar regla**.
2. En **Cuándo**, deja «Regalo» y escribe cuál. Vacío vale para todos.
3. Pulsa **Agregar acción** y elige qué pasa. Puedes poner varias.
4. Pulsa **Probar**, al final de la regla, para verla y oírla.

![Una regla para el regalo Galaxia, con alerta, frase y comando de Minecraft](rule.webp)

Puede ser un sonido, una imagen, una frase, una escena de OBS, un atajo de VTube Studio, teclas en tu juego, un comando de
Minecraft, una acción de Streamer.bot, un contador o la ruleta. Con **Solo para**, en esa misma lista, la regla vale únicamente para tus seguidores, suscriptores, club de fans, quienes han
regalado o moderadores.

**Un sonido distinto según lo que regalen:** agrega una regla por cada cantidad, con **Regalo** vacío y la cantidad en **Mínimo de
diamantes**. Con reglas de 1, 10 y 100, un regalo de 30 usa la de 10. Varios del mismo regalo seguidos cuentan juntos: diez rosas son 10.

Con ocho reglas o más, se ordenan por lo que las dispara, de la más barata a la más cara, y aparece un cuadro para buscarlas por regalo,
cantidad o sonido.

Quita la marca de **Encendida** para guardar una regla para otro día sin borrarla. **Duplicar** hace otra igual, para cambiar solo lo que la
hace distinta. Si una regla nunca se usaría, por ejemplo porque hay otra igual, te lo dice.

Para saludar a la gente, elige **Primer mensaje** o **Entrada**. Con el usuario de alguien, es solo para esa persona. La
espera para repetir puede ser para todos o para cada persona, y así nadie repite un comando sin parar.

El overlay **Qué hace cada regalo** le enseña tus reglas al público. Se llena solo con las de la ruleta y los contadores; en
las demás, escríbelo en **Lo que lee el público**.

**Sonido de cada momento**, en la misma sección, es para todo lo demás: metas, seguidores nuevos, el sorteo, la ruleta y más.

![Sonido de cada momento, con el de una meta de diamantes](moments.webp)

1. Elige el momento. Ya trae un sonido.
2. Cámbialo o agrega otro.
3. Escúchalo.

Puede sonar junto con la voz o en su lugar, con **Sin la voz**. Si eliges varios, se turnan, al azar o en orden, y el tono
puede variar un poco para que el mismo no canse. La app trae ocho sonidos propios, que puedes usar en tu directo sin dar
crédito a nadie.

**Para usar un sonido o una imagen tuya**, pulsa **Subir uno mío**, junto a la lista donde se elige: queda elegido de una vez. Todo lo que
subes se guarda en **Mis archivos**, en la misma sección, para usarlo de nuevo o borrarlo. Puede ser un sonido, como MP3 o WAV, o una imagen
PNG, JPG, GIF o WebP, de hasta 20 MB cada uno. Una alerta también puede mostrar un video MP4 o WebM. De un sonido se guardan los primeros
60 segundos. Puedes tener los que quieras: la app lee cada uno del disco cuando suena, así que no ocupan memoria.

**Volumen de los sonidos**, arriba, los sube o baja todos sin tocar la voz.

Para pulsar teclas (solo en Windows), escribe sus nombres unidos con `+`, como `w`, `space` o `ctrl+f5`. Las que tienen
nombre son `space` (espacio), `enter`, `esc`, `tab`, `backspace` (retroceso), `delete` (suprimir), `insert`, `home`
(inicio), `end` (fin), `pageup` y `pagedown` (avanzar y retroceder página), `left`, `up`, `right` y `down` (flechas),
`shift` (mayúsculas), `ctrl`, `alt` y de `f1` a `f12`. Pueden quedarse pulsadas hasta 10 segundos.

### Tener tus propios botones

Para lo que no depende de un regalo: un aplauso, una risa, cambiar de escena cuando tú quieras.

![Un botón propio: su nombre, qué hace y probarlo](buttons.webp)

1. En **Alertas**, pulsa **Agregar botón** y ponle nombre.
2. Elige su sonido. Con **Agregar acción** puede hacer cualquier otra cosa, igual que una [regla](#que-un-regalo-haga-algo).
3. Pulsa **Probar** para probarlo.

Queda debajo del chat, y también en el celular, en **Directo**. Ahí solo salen los botones que hagas, no los sonidos de tus demás reglas; si
son muchos, tienen un buscador. En **Ajustes** › **Atajos de teclado** puedes darle una tecla, y para un
Stream Deck hay un [comando](#para-quien-usa-comandos).

### Usar Streamer.bot

Con él, un regalo puede hacer cualquier cosa que sepa hacer [Streamer.bot](https://streamer.bot).

1. En Streamer.bot: **Servers/Clients** › **WebSocket Server** › **Start Server**. Marca **Auto Start** para que esté siempre
   encendido.
2. En **Alertas** › **Streamer.bot**, deja la dirección como está (1). La contraseña (2) solo hace falta si activaste su
   autenticación. Pulsa **Conectar y leer acciones** (3).
3. En una regla: **Agregar acción** › **Streamer.bot**, y elige una de tus acciones.

![Streamer.bot: la dirección, la contraseña y el botón para conectar](streamerbot.webp)

La acción recibe lo que pasó como argumentos, como `%nick%`, `%message%`, `%gift%`, `%count%` y `%diamonds%`.
[Todos](API.md#streamerbot).

### Jugar con tu público

Todo está en **Dinámicas**. Para que tu público lo vea, [agrega su overlay](#poner-overlays-en-tu-directo). Si la app se cierra a
mitad de un directo, ábrela otra vez: todo sigue donde iba.

![Ruleta, duelo entre dos equipos, subasta y puntos](games.webp)

Vienen **sencillas**, que es como menos memoria gastan. Arriba de **Dinámicas**, **Cómo se ven en tu directo** las cambia a **Animadas**:
pájaros que jalan una cuerda o corren por los votos, una ruleta con luces, un martillo, un podio. Cambia al momento, sin pegar ningún
enlace otra vez. Cada una gasta hasta 15 MB más en OBS, y al volver a las sencillas se liberan.

![Las mismas dinámicas, animadas](animated.webp)

#### Temporizador

<img src="timer.webp" width="400" alt="El temporizador, sus botones y cuánto suma cada cosa">

1. Pon con cuántos minutos empieza y cuánto suma cada regalo, like o seguidor.
2. Pulsa **Iniciar**. Los botones suman o quitan minutos, y también puedes escribir el tiempo exacto.

Con **Nunca más de (horas)**, lo que suma el público llega hasta ahí, para que el directo no se haga eterno. A mano se puede pasar.

No corre mientras la app está cerrada.

#### Metas

<img src="goals.webp" width="400" alt="Metas de diamantes, likes y seguidores, meta de un regalo y mensaje al alcanzarla">

1. Marca la que quieras y escribe la cantidad.
2. También puede ser de hasta seis regalos, como 50 rosas y 3 galaxias.
3. Escribe lo que dice al llegar. `{nick}` nombra a quienes más ayudaron.

#### Sorteo

<img src="giveaway.webp" width="400" alt="Sorteo: la palabra para participar y el botón Abrir">

1. Escribe la palabra para participar.
2. Pulsa **Abrir**. Entra quien la escriba en el chat. Cuando quieras, pulsa **Elegir ganador**. Desde ahí ya no entra nadie más.

**Cerrar participación** deja de recibir gente sin elegir todavía, y **Abrir otra vez** la recibe de nuevo. **Elegir otro** saca a una persona
más, nunca la misma, y abajo quedan los nombres de quienes ganaron.

#### Encuesta o predicción

<img src="poll.webp" width="400" alt="Encuesta: la pregunta, las opciones y el botón Abrir">

1. Escribe la pregunta.
2. Escribe las opciones.
3. Pulsa **Abrir**. El chat vota con el número.

Si llenas **Minutos**, se cierra sola. Al cerrarse, dice qué fue lo más votado.

Para una predicción («¿Le gano a este jefe?»), ciérrala y, cuando sepas el resultado, abre **¿Era una predicción?** y elige la
respuesta correcta: quien la eligió gana puntos. Participar es gratis, así que nadie puede perderlos.

#### Juegos de chat

<img src="chat-games.webp" width="400" alt="Juegos de chat: el juego, el botón Abrir y tus palabras y preguntas">

1. Elige palabra oculta, letras revueltas, un número del 1 al 100, cuentas rápidas o tus propias preguntas.
2. Pulsa **Abrir**. Gana quien escribe primero la respuesta. Sola empieza otra ronda, y para después de cinco sin respuesta.
3. Aquí pones tus palabras y preguntas. Si pones palabras, solo salen las tuyas.

#### Carrera de canicas

<img src="race.webp" width="400" alt="Carrera de canicas: la palabra y el botón Abrir">

1. Escribe la palabra para participar.
2. Pulsa **Abrir**. Quien la escribe tiene una canica, hasta 30 personas. Luego pulsa **Empezar la carrera**.

#### Contadores

<img src="counters.webp" width="400" alt="Contadores: el nombre y el botón Agregar">

1. Escribe qué cuentas, como «Muertes».
2. Pulsa **Agregar**. Se cambia aquí, en el celular o con una regla. Si permites los comandos de moderadores, escriben `!muertes`
   para sumar una, `!muertes -` para quitarla y `!muertes 5` para dejarlo en 5.

#### Ruleta

<img src="wheel.webp" width="400" alt="Ruleta: lo que puede salir y el botón Girar">

1. Escribe en qué puede caer y pulsa **Agregar**, una por una.
2. Pulsa **Girar**. También puede girarla un regalo, con una regla.

Es para divertirse y poner retos, no para apostar: mira las [condiciones](CONDICIONES.md#2-para-qué-no-es).

#### Duelo

<img src="duel.webp" width="400" alt="Duelo: los dos equipos, sus regalos, los minutos y el botón Abrir">

1. Escribe el nombre de cada equipo.
2. Si quieres, dale a cada uno su regalo.
3. Pon los minutos y pulsa **Abrir**. El chat se une escribiendo el nombre del equipo, y desde ahí sus regalos cuentan para él.

#### Subasta

<img src="auction.webp" width="400" alt="Subasta: qué se subasta, los minutos y el botón Abrir">

1. Escribe qué se subasta y por cuántos minutos.
2. Pulsa **Abrir**. Gana quien envíe más diamantes. Un regalo en los últimos 10 segundos la alarga.

#### Créditos al final

<img src="credits.webp" width="400" alt="Créditos al final: el botón que los empieza, la despedida y la casilla para empezarlos con el temporizador">

Antes, agrega el overlay **Créditos** a tu directo, lo más alto que puedas. Fuera de un directo, el botón muestra nombres de prueba, para
ver cómo queda.

1. Cuando vayas a terminar, pulsa **Empezar los créditos**. Los nombres de quien regaló, se suscribió, te siguió, compartió y moderó suben
   como en una película. El mismo botón los para, y en **Ajustes** › **Atajos de teclado** puedes darle una tecla.
2. Escribe tu despedida. Es lo que se queda al final.
3. Marca esto para que empiecen solos cuando el temporizador del directo termine.

Salen hasta 100 nombres de cada tipo y, de los regalos, quienes más dieron. Quien bloqueas nunca sale.

#### Marcador de batallas

Para las batallas de TikTok, agrega el overlay **Marcador de batallas**. Aparece solo cuando empieza la batalla, con los puntos de cada
lado, el tiempo que falta y quienes más te ayudan, y se va cuando termina. No hay que pulsar nada.

TikTok no siempre dice cuánto falta: entonces no sale el reloj.

#### Puntos

<img src="points.webp" width="400" alt="Puntos: activarlos, cómo se llaman, qué pueden comprar y quién tiene">

1. Actívalos. El público los gana participando.
2. Ponles nombre, como «monedas».
3. Pulsa lo que pueden comprar: un mensaje en pantalla, un giro de la ruleta, un sonido, un minuto más en el temporizador, fuegos
   artificiales o corazones. Cada uno queda arriba con su comando y su precio, y puedes cambiar los dos. **Cambiar** abre lo demás: qué
   sonido, cuánto dura, cada cuánto.
4. Aquí ves a todos, buscas a alguien por su nick o su @usuario, y das o quitas con un clic.

El público escribe esto en el chat, y la respuesta sale en el overlay **Alertas**:

| Comando | Qué hace |
| --- | --- |
| `!puntos` | Cuántos tiene y en qué lugar va |
| `!top` | Quién tiene más |
| `!tienda` | Qué pueden comprar, con su comando y su precio |
| `!dar @ana 50` | Le da a Ana 50 de los suyos |

En **Comandos del chat** puedes cambiarlos, impedir que se den puntos entre ellos o dejar las respuestas solo para la voz. Un regalo nunca
espera a estas respuestas: se quitan de la pantalla en cuanto llega.

También puedes vender cualquier otra cosa: en una regla para un comando, llena **Precio en puntos**. Las canciones tienen el suyo en
**Canciones**. Si lo que pagaron no se puede hacer, como una escena con OBS cerrado o una canción que rechazas, se devuelven.

### Usar comandos en Minecraft

Solo con un servidor de Minecraft Java.

1. En la carpeta del servidor, abre `server.properties` con el Bloc de notas. Escribe `enable-rcon=true` y una contraseña en
   `rcon.password=`. Guarda y reinicia el servidor.
2. En **Alertas** › **Minecraft**, deja la dirección (1) si el servidor está en esta computadora, escribe esa contraseña (2) y
   pulsa **Conectar** (3).
3. En una regla: **Agregar acción** › **Minecraft**, y escribe el comando sin la barra, como `effect give Steve speed 10`.

<img src="minecraft.webp" width="400" alt="Minecraft: la dirección, la contraseña y el botón Conectar">

### Que pidan canciones

En **Canciones**, marca **Recibir peticiones**. Es una lista que tú manejas; no hace falta Spotify.

<img src="requests.webp" width="400" alt="Peticiones: el comando, el regalo que hace falta, aceptar cada una y quién puede pedir">

1. El chat pide con este comando: `!cancion Hey Jude`.
2. Si escribes un regalo, cada uno da derecho a una canción.
3. Marca esto para aprobar cada una antes de que entre.
4. Elige quién puede pedir.

![La canción que suena, la lista y cómo se pide](songs.webp)

**Poner a continuación** pone una antes que las demás, y quitar una se puede deshacer. En **Overlays**, los ajustes de la canción pueden
**Mostrar las 3 siguientes**.

Para mandarlas a tu Spotify necesitas Premium y seguir [estos pasos](SPOTIFY.md), una sola vez. Deja su sonido fuera de tu directo:
ni Spotify ni TikTok permiten transmitirlo.

### Poner overlays en tu directo

![El overlay principal: el programa, agregar un overlay, copiar el enlace y la vista donde se acomodan](links.webp)

1. En **Overlays**, elige tu programa.
2. En **Agregar un overlay**, elige lo que quieras mostrar: el chat, las alertas, una meta…
3. Copia el enlace. Es uno solo para todos, y lo pegas una sola vez: desde ahí vuelve solo en cada directo.
4. Aquí [los mueves y les cambias el tamaño](#acomodar-el-overlay-principal).

#### En TikTok LIVE Studio

<img src="../studio-add.webp" width="280" alt="La lista de fuentes de LIVE Studio, con el botón Añadir fuente marcado">

1. Pulsa **Añadir fuente**.

<img src="../studio-link.webp" width="560" alt="Las fuentes que se pueden añadir, con Enlace y Añadir marcados">

2. Elige **Enlace**.
3. Pulsa **Añadir**.

<img src="../studio-address.webp" width="320" alt="La ventana Añadir enlace: el enlace, la resolución y Añadir fuente">

4. Pega el enlace que copiaste.
5. Activa **Resolución personalizada** y escribe el **Ancho y alto** del overlay principal, como 1080 y 1920.
6. Pulsa **Añadir fuente**.

Hazlo con esta app abierta. Después ya no importa el orden: si abres LIVE Studio primero, el overlay está vacío hasta que abras la app, y
entonces aparece solo.

**Activar sonido** solo hace falta con el overlay «Audio» y con las alertas de video.

#### En OBS

En **Fuentes**, pulsa **+** › **Navegador** › **Aceptar**, pega el enlace en **URL** y pon el **Ancho y alto** del
overlay principal, como 1080 y 1920.

#### Colócalo

Haz que llene todo el directo: dónde va cada cosa se elige en la app. Está vacío hasta que pasa algo: [mándate un regalo de
prueba](#probar-todo-sin-estar-en-vivo).

### Que la app maneje OBS

Para que un regalo cambie de escena, muestre algo o guarde un clip:

1. En OBS: **Herramientas** › **Ajustes del servidor WebSocket** › **Habilitar**. En **Mostrar información de conexión** está la
   contraseña: cópiala.
2. En **Overlays** › **OBS**, deja la dirección como está (1), pega la contraseña (2) y pulsa **Conectar** (3).
3. En una regla: **Agregar acción** › **OBS**. **Durante** es cuánto tarda en deshacerse.

![OBS: la dirección, la contraseña y el botón Conectar](obs.webp)

Esta app nunca pide tu clave de transmisión: esa va solo en OBS.

### Tener un avatar que hable

**Con tus imágenes**, sin instalar nada:

![Avatar sencillo: subir imágenes, boca cerrada y boca abierta](avatar.webp)

1. En **VTuber**, pulsa **Subir uno mío** debajo de **Boca cerrada** y elige esa imagen de tu personaje.
2. Haz lo mismo con la de la boca abierta. Después agrega el overlay «Avatar»: mueve la boca con la voz.

**Con VTube Studio:** en él, activa **Ajustes** › **Start API**. En **VTuber**, pulsa **Conectar y leer atajos** (1) y acepta en su
ventana. Desde ahí, una regla puede usar los atajos de tu modelo.

![VTube Studio: el botón para conectar y leer atajos](vtube-studio.webp)

### Tener todo listo para cada tipo de directo

![Perfiles: el nombre el botón para guardar lo que tienes ahora y el de restablecer](profiles.webp)

En **Ajustes** › **Perfiles**, escribe un nombre, como «Cantar» (1), y guarda lo que tienes ahora (2). Después vuelves con **Usar**.
El que está en uso lo dice. Si cambiaste algo, **Guardar aquí** lo deja en ese perfil y **Descartar cambios** vuelve a como estaba. En el
celular también puedes pasar de uno a otro.
Lo que bloqueas, las conexiones con otros programas y los contadores son los mismos en todos.

Para empezar de cero, pulsa **Restablecer los ajustes predeterminados** (3). Se quedan tu usuario, tu idioma, a quién y qué bloqueas, tus
perfiles, puntos, sonidos e imágenes. Si te arrepientes, pulsa **Deshacer**.

### Probar todo sin estar en vivo

<img src="try.webp" width="400" alt="Probar sin estar en vivo, con el botón Regalo marcado">

Abre **Probar sin estar en vivo**, junto al chat, y pulsa **Regalo** (1). Los botones mandan un regalo, un seguidor o un mensaje de mentira, y nada cuenta para
rankings ni metas. Para probar un comando, como `!cancion Hey Jude` o `!puntos`, escríbelo en **Voz**, en el cuadro junto a
**Probar voz**, y pulsa **Chat**: la app responde como lo haría en un directo. El frasco de regalos, los fuegos artificiales y
los corazones tienen su propio **Probar** en **Overlays**.

### Cambiar cómo se ve un overlay

En **Overlays**, pulsa uno en el **Overlay principal**: sus ajustes salen debajo de las capas, con el tamaño de su letra, su lado y
sus colores. En el chat eliges además qué se muestra, cuántas líneas, y si los mensajes desaparecen después de unos segundos. Cambia al
momento: no hace falta pegar el enlace otra vez.

**Aspecto**, más abajo, cambia todos a la vez. Lo más rápido es un estilo ya hecho (1): pulsa uno y todos los overlays combinan.
Si no te gusta, **Volver a como estaba**. También puedes cambiar solo el tamaño de la letra (2), el fondo (3) o los colores (4).

![Aspecto: estilos ya hechos, letra, fondo y colores](look.webp)

Los estilos ya hechos solo cambian colores, letra y esquinas: no gastan más memoria. Al pulsar uno se quitan también los colores
propios de cada overlay.

En el overlay principal cada uno tiene su propio **Tamaño de letra**, aparte del tamaño de su cuadro. Si la letra no cabe, se ve más chica y
el panel lo dice; en el chat, lo que ya no cabe es lo más antiguo.

<img src="overlay-look.webp" width="320" alt="Los ajustes del chat: tamaño de letra, lugar, líneas y qué muestra">

### Acomodar el overlay principal

El **Overlay principal**, lo primero en **Overlays**, muestra todo con un solo enlace. Los que no tienen nada que mostrar ni se cargan
hasta que lo tengan.

![El overlay principal: la vista, las capas y los ajustes del elegido](one-link.webp)

1. Elige qué mostrar en **Agregar un overlay**. Cada uno toma un lugar libre, lejos de lo sombreado si cabe: es más o menos lo que
   TikTok tapa en un celular, y los lados que el celular recorta. Con la casilla de abajo, lo sombreado se quita. Lo que se ve
   atenuado es un ejemplo, hasta que haya algo que mostrar.
2. Pulsa uno para elegirlo y arrástralo para moverlo. Por una **esquina** crece todo, también la letra. Por un **lado** solo cambia el ancho, y
   la letra se queda igual. Se pega a los bordes, al centro y a los demás; con Ctrl se mueve libre.
3. En **Capas**, el primero está delante de los demás. Arrástralos, o usa las flechas del elegido, para cambiar cuál va encima de
   cuál. El ojo oculta uno sin que pierda su lugar, el candado del elegido lo fija para no moverlo sin
   querer, y la cruz lo quita.

Abajo están los ajustes del elegido: el tamaño de su letra, su lugar y su ancho, para escribirlos, y botones para alinearlo. Las flechas del
teclado también lo mueven, y con Mayús, diez veces más. **Deshacer** y **Rehacer** están arriba de la vista.

Lo que cambies se ve al momento en tu directo, sin pegar el enlace otra vez. Cambiar **Ancho y alto** los acomoda todos de nuevo: 1080 ×
1920 es para un directo vertical, como en TikTok, y 1920 × 1080 para uno horizontal.

#### Un enlace por cada overlay

Más abajo, **Un enlace por cada overlay** los tiene sueltos, para cuando necesites uno aparte. Cada enlace es una página más abierta en
tu programa, y gasta más memoria. El overlay «Audio» solo está ahí.

### Elegir qué pasa al cerrar la ventana

La app te lo pregunta cada vez: **Seguir leyendo en segundo plano** o **Cerrar la app**. Marca **Hacer siempre esto** para
que no pregunte más. Se cambia en **Ajustes** › **Al cerrar la ventana**.

![Ajustes: idiomas, ventana, atajos de teclado y copia de seguridad](settings.webp)

En Android pregunta al salir con «Atrás» durante un directo. El botón de inicio y apagar la pantalla nunca la cierran.

### Usar atajos de teclado

En Windows, en **Ajustes** › **Atajos de teclado**:

![Atajos de teclado: encenderlos, las teclas de uno y quitarlo](shortcuts.webp)

1. Enciéndelos. Sirven desde cualquier ventana, también con el juego delante.
2. Para cambiar uno, haz clic en él y pulsa sus teclas nuevas: dos de Ctrl, Alt y Shift con otra, o una de F1 a F12.
3. Con esto lo quitas.

Tus [propios botones](#tener-tus-propios-botones) están en la misma lista. Si dice que otro programa ya las usa, elige otras. Para un Stream
Deck, usa [comandos](#para-quien-usa-comandos).

### Cambiar de computadora

![Copia de seguridad: exportar e importar](backup.webp)

En **Ajustes** › **Copia de seguridad**, pulsa **Exportar** (1). En la otra computadora, pulsa **Importar** en el mismo sitio (2). Lleva tus ajustes y los
puntos de todos. No lleva contraseñas, el permiso de Spotify, voces ni el historial.
Tampoco las direcciones de tus webhooks, porque quien tenga una puede usarla: en otra computadora, escríbelas de nuevo en tus
reglas.

![Qué exportar: con o sin información personal, todo o solo los ajustes](backup-what.webp)

- **Todo** (2) lleva también tus sonidos, imágenes y videos, en un .zip. **Solo los ajustes** (3) los deja fuera. Al importar pregunta lo mismo.
- **Incluir mi información personal** (1) es tu usuario, tus cuentas, a quién bloqueas, tus perfiles y los puntos. Para dárselo a
  alguien, quita la marca: así lleva solo los archivos que usan tus reglas, y quien lo importa conserva su información.
- Si ya hay un archivo con el mismo nombre y no es igual, se quedan los dos.
- Al importar, **Deshacer** devuelve lo que tenías.

### Actualizarla o quitarla

Cuando hay una versión nueva, el panel lo dice al abrir la app, y nada cambia hasta que pulsas el botón:

- **Windows y Linux:** **Actualizar** la descarga, comprueba que es la de su autor y vuelve a abrir la app. Tus ajustes se quedan.
  Espera a que termine tu directo. La que tenías se borra cuando la nueva ya abrió. Si la nueva no te convence, todas están en
  [Releases](https://github.com/AdairRempty/cenzontle-live/releases).
- **Microsoft Store:** la Tienda la actualiza sola. El botón la apura.
- **Android:** el botón abre su página. Descarga el APK e instálalo encima.

Si dice **Ver y descargar**, esa versión no se puede poner sola: descárgala, cierra la app y cambia el archivo.

![Actualizaciones: avisar de versiones nuevas y también de las de prueba](updates.webp)

**Ajustes** › **Actualizaciones** dice qué versión tienes. Ahí puedes hacer que no busque (1), o pedir también las **versiones de prueba** (2). Esas salen antes y
pueden fallar: no las estrenes en un directo importante.

Para quitarla, ciérrala y borra el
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
| [En el celular](#en-el-celular) | El código, la contraseña, la voz se corta |
| [Ajustes y otros programas](#ajustes-y-otros-programas) | Algo parece que no se guardó, OBS |

### Conectar con tu directo

#### Qué significa cada estado

| Ves | Significa | Qué hacer |
|---|---|---|
| «En vivo» o «Conectado» | Está conectada y lee tu chat | Nada |
| «No está en vivo» | El usuario es correcto, pero esa cuenta aún no transmite | Nada. Mira cada 45 segundos y se conecta sola |
| «Conectando…» | Está llamando a la plataforma, o lo intenta otra vez tras un corte | Espera. Reintenta sola, como mucho cada minuto |
| «Desconectado» | No sigue ningún directo | Pulsa **Conectar** |

#### «Ese usuario no existe en TikTok.»

**Por qué:** TikTok no encontró a nadie con ese usuario.

**Qué hacer:** escribe el que va después de la @ en tu perfil de TikTok. No es el nombre en letras grandes: ese puede llevar
espacios y emojis. Luego pulsa **Conectar** otra vez.

#### «Twitch: …», «YouTube: …» o «Kick: …»

Tras el nombre va lo que pasó con esa plataforma. Las demás siguen.

| Dice | Qué hacer |
|---|---|
| «ese canal no existe» o «no encuentra el canal» | Escríbelo como en la dirección de tu canal |
| «quiere comprobar que hay una persona» | YouTube no confía en tu red. Prueba desde otra, como los datos de tu celular, y sin VPN. En un servidor es lo normal |
| «no dejó entrar a la app» | Kick no confía en tu red o en la app. Espera: lo intenta otra vez sola |
| «en tu país no muestra nada hasta aceptar sus cookies» | Por ahora no se puede leer desde ahí |
| «su página cambió» o «cambió cómo funciona su chat» | Mira si hay una versión nueva en **Ajustes** › **Actualizaciones** |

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

1. ¿Está abierta la app? Los overlays salen de ella. Si pegaste el enlace con la app cerrada, ábrela y pégalo una vez más: la primera vez
   tiene que estar abierta.
2. Algunos overlays están vacíos hasta que pasa algo. Mándate un regalo en **Probar sin estar en vivo**.
3. Tu router puede bloquear los nombres que llevan a tu propia computadora. Cambia su DNS, o el de tu computadora, a 1.1.1.1
   o 8.8.8.8.

#### Un overlay se congeló o dejó de funcionar

**Por qué:** el enlace cambió: pasa si pulsas **Cambiar enlaces** o abres la app en otro puerto. Si lo agregaste con la versión 1.2.4 o una
anterior, todavía no espera a la app.

**Qué hacer:** copia otra vez su enlace y cambia el viejo, con la app abierta.

#### Un overlay no sale en otra computadora

**Por qué:** de entrada, la app solo responde a su propia computadora.

**Qué hacer:** ábrela con `--lan` y, en el enlace, cambia `127.0.0.1` por la IP de la computadora que tiene la app.

### Canciones y Spotify

#### «redirect_uri: Not matching configuration»

**Por qué:** Spotify solo vuelve a las direcciones escritas en tu app de Spotify, y esta falta o no es idéntica.

**Qué hacer:** en **Canciones**, pulsa el botón de copiar junto a la dirección, y [pégala en tu app de
Spotify](SPOTIFY.md#corregir-la-dirección).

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

#### Pide un código

**Qué hacer:** míralo en la computadora, en **Ajustes** › **Control remoto** › **Ver cómo conectarlo**. Da igual si lo escribes en
minúsculas o sin el guion. Si antes servía, alguien lo cambió ahí.

#### Pide una contraseña

**Por qué:** la app se abrió con una, para que nadie más en tu red pueda controlar tu directo.

**Qué hacer:** escribe la que pusiste después de `--password`. No es la de TikTok. Tras 10 errores sale **«Demasiados intentos.
Espera un minuto.»**: espera y prueba otra vez. Si la olvidaste, cierra la app y ábrela con una nueva.

#### «El panel solo se puede abrir desde la computadora donde corre la app.»

**Por qué:** la app se abrió sin contraseña. Por tu seguridad, entonces solo la controla su propia computadora.

**Qué hacer:** activa el [control remoto](#usar-el-celular-como-control-remoto) en la computadora y usa la dirección que muestra.

#### La página no abre

1. Revisa que la app esté abierta en la computadora y que **Ajustes** › **Control remoto** esté activado.
2. Revisa que los dos estén en el mismo wifi. El de invitados de muchas casas no deja que los aparatos se vean entre sí.
3. Mira otra vez la dirección: algunos módems le dan otra a la computadora cuando se enciende.
4. En Windows, abre **Configuración** › **Red e Internet** › las propiedades de tu wifi y elige **Red privada**. En una pública, Windows no
   deja entrar a nadie.
5. Si contestaste que no cuando Windows preguntó, busca «Permitir una aplicación a través del Firewall de Windows» en el menú Inicio y
   marca Cenzontle Live.
6. Si la computadora usa una VPN, apágala y mira otra vez la dirección.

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

#### «Parte de la configuración no se pudo leer…»

**Por qué:** el archivo se dañó, por ejemplo porque la computadora se apagó mientras se escribía. También les puede pasar a los puntos y a los
perfiles.

**Qué hacer:** la app sigue con lo que pudo leer, y el aviso dice dónde quedó el archivo anterior. Si tienes una
[copia de seguridad](#cambiar-de-computadora), importa la última.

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

Pregunta en el [Discord](https://discord.gg/PAfVr9MV6a), o [cuéntanos en GitHub](https://github.com/AdairRempty/cenzontle-live/issues), qué hiciste y qué dijo la app.
Nunca publiques contraseñas, claves ni enlaces del panel.

## Para quien usa comandos

Nada de esto hace falta para el uso normal. En Windows, pon el nombre de tu archivo en vez de `cenzontle-live`.

| Al abrirla | |
|---|---|
| `cenzontle-live usuario` | Conecta con ese directo, sin abrir el panel |
| `--port 8770` | Otro puerto. El normal es 8765 |
| `--lan` | Otras computadoras de tu red pueden abrir los overlays, pero no el panel |
| `--password "…"` | También el panel, con esa contraseña de 8 caracteres o más. Para tu celular es más fácil el [control remoto](#usar-el-celular-como-control-remoto) |
| `--no-voice` | No se lee nada: solo overlays y alertas |
| `--server` | Para una computadora sin bocinas. Pide contraseña: mira [la guía](ALOJAR.md) |
| `--bind 127.0.0.1` | En qué dirección de la computadora responde |

| Mientras está abierta | |
|---|---|
| `--command skip` | Manda una orden a la app: desde un Stream Deck, un acceso directo o un script. Con contraseña, agrega `--password` |

Las órdenes son `pause`, `mute`, `skip`, `clear`, `connect`, `disconnect`, `reset`, `quit`, `timer`, `timer-more`, `timer-less`,
`timer-reset`, `winner`, `raffle-close`, `raffle-reopen`, `raffle-remove`, `poll-close`, `poll-remove`, `wheel`, `duel-end`, `duel-remove`, `auction-end`,
`auction-remove` y `credits`. Con OBS conectado, también `obs-clip`, `obs-stream`, `obs-stream-stop`, `obs-record`, `obs-record-stop` y,
con un nombre, `"obs-scene Juego"`, `"obs-show Cámara"`, `"obs-hide Cámara"` y `"obs-mute Micro"`.
`"button Aplauso"` pulsa ese botón tuyo, y `"profile-use Cantar"` cambia a ese perfil. Qué hace cada una está en la
[API](API.md#órdenes).

| Sin abrirla | |
|---|---|
| `--test "Hola"` | Lo dice y muestra la memoria que usó. También con `--voice`, `--language es` y `--save hola.wav` |
| `--voices`, `--catalog` | Las voces que tienes, y las que puedes descargar, con lo que pesa cada una |
| `--download es_MX-…` | Descarga una de ellas |
| `--licenses`, `--help` | |

| Variable de entorno | |
|---|---|
| `TTS_PASSWORD` | Lo mismo que `--password`, sin dejarla a la vista de otros usuarios de la computadora |
| `TTS_BEHIND_PROXY` | `1` si a la app solo puede llegar un proxy de otra máquina o contenedor: se le cree quién pide cada cosa |
| `PORT` | Lo mismo que `--port` |
| `APPDATA`, `LOCALAPPDATA`, `ProgramData` (Windows); `XDG_CONFIG_HOME`, `XDG_DATA_HOME` (Linux) | Dónde van las carpetas de la app. Con otras, puede haber una segunda copia abierta, con sus propios ajustes y otro puerto |
