# Cambios

[English](../../CHANGELOG.md)

El formato sigue [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) y las versiones, el
[versionado semántico](https://semver.org).

## [1.2.5] - 2026-12-31

### Agregado

- **El enlace del overlay se pega una sola vez.** Si LIVE Studio u OBS se abren antes que la app, el overlay espera y aparece solo. Pégalo una
  última vez con esta versión abierta.
- **Tus propios botones**, en **Alertas**: un sonido, una alerta o cualquier cosa que haga una regla, con un toque. Están debajo del chat, en
  el celular, en los atajos de teclado y en `--command "button <nombre>"`. Si son muchos, tienen un buscador.
- Las reglas se pueden apagar, duplicar y probar una por una. Un mensaje se puede leer otra vez, y una alerta volver a mostrarse.
- Los sorteos pueden cerrar la participación, abrirla otra vez y listar a quienes ganaron. Las encuestas pueden cerrarse solas y dicen lo más
  votado. El temporizador puede tener un límite.
- **Deshacer** para lo que se quita o se reemplaza: reglas, recordatorios, contadores, puntos, perfiles y una copia importada.
- Los perfiles dicen cuál está en uso y si tiene cambios. También están en el celular.
- Una canción se puede poner a continuación, y su overlay puede mostrar las tres siguientes. Un recordatorio puede esperar a que alguien
  escriba.
- La descarga de una voz dice cuánto pesa, muestra una barra y se puede cancelar.
- La ayuda tiene imágenes de los pasos, como los de LIVE Studio y Spotify, y un buscador. El programa pesa cerca de 1.3 MB más por ellas, y no
  usan memoria hasta que abres un tema.

### Cambiado

- **El editor del overlay principal es nuevo.** Por una esquina crece todo, también la letra; por un lado, solo el ancho. La letra, el lugar y
  el ancho también se pueden escribir. Se puede deshacer, alinear, fijar en su lugar, y se pega a los bordes y a los demás. Lo que ya tenías
  acomodado se ve igual hasta que lo muevas.
- La app dice lo que antes callaba: cuando la voz está silenciada o en pausa, qué no se lee y por qué, una regla que nunca se usaría, colores
  que se ven poco, y archivos que no se pudieron leer o guardar.
- Lo que está en marcha se ve en el menú, y Minecraft ahora está en **Alertas**.

### Corregido

- En el editor, el resaltado de un elemento se encimaba en la barra de arriba al bajar la página.
- Las reglas para una meta ignoraban los efectos, el temporizador y los contadores.
- Dos mensajes urgentes seguidos se oían en el orden equivocado.
- Varios avisos solo salían en inglés.

Si vuelves a la 1.2.4, tus botones no funcionan ahí, las reglas que apagaste se encienden otra vez, y los elementos pierden su letra exacta.

## [1.2.4] - 2026-12-30

### Agregado

- La ruleta, los duelos, las subastas, las encuestas, los sorteos, los juegos de chat, la carrera de canicas y el marcador de batallas
  pueden ser **animados**: pájaros que jalan una cuerda o corren por los votos, una ruleta con luces, un martillo, un podio. Vienen
  sencillos, que es como menos memoria gastan, y se cambia en **Dinámicas**. Cada uno gasta hasta 15 MB más en OBS.
- **Los puntos sirven para más cosas**, listas con un clic: un mensaje en pantalla, la ruleta, un sonido, un minuto más en el temporizador,
  fuegos artificiales o corazones. Las canciones también pueden tener precio, y se devuelve si no van a sonar.
- Comandos para el chat, con la respuesta en pantalla: `!top`, `!tienda`, `!dar @ana 50`, y `!puntos` con el lugar en el que va.
- Dos acciones nuevas para cualquier regla: sumar tiempo al temporizador, y fuegos artificiales o corazones.

### Cambiado

- En una regla para un comando, `{mensaje}` ya no incluye el comando: con `!decir hola`, es «hola».
- En el overlay principal, el cuadro rodea lo que se ve, y no el espacio vacío de al lado: se arrastra hasta cualquier orilla, y por una
  esquina crece completo. Lo que ya estaba acomodado se queda en su lugar hasta que lo muevas.
- La copia de seguridad dice **Exportar** e **Importar**, y pregunta si incluir tu información personal, en vez de para quién es.

### Corregido

- Cerrar la app justo cuando se abría la ventana de TikTok podía dejar atrás esa ventana, o sus datos.
- Abrir una sección justo cuando cargaba el panel podía dejarla a medio llenar.
- En Windows, muy rara vez, se perdía algo que llegaba en mal momento, y esa conexión de la app se cortaba.

## [1.2.3] - 2026-12-28

### Agregado

- Con ocho reglas o más, se separan en secciones, de la más barata a la más cara, y se pueden buscar. Cerrada, cada una dice qué hace.
- **Mis archivos** también se puede buscar, y sale poco a poco. Pulsar **Escuchar** otra vez para el sonido.
- La copia de seguridad también puede llevar tus sonidos, imágenes y videos. Pregunta si quieres todo o solo los ajustes, al guardarla y
  al recuperarla.
- Una copia **para otra persona**, sin tu usuario, tus cuentas, a quién bloqueas, tus perfiles ni los puntos. Quien la recupera conserva
  lo suyo.
- El Discord de la comunidad, en **Ayuda**.

### Cambiado

- El panel ya no se traba con muchas reglas y sonidos. Con 100 reglas y 300 sonidos, cada cambio tarda 5 ms en vez de 212.

## [1.2.2] - 2026-12-27

### Agregado

- **Capas** en el overlay principal: una lista donde el primero está delante de los demás. Arrástralos, o usa las flechas, para elegir cuál
  va encima de cuál. También puedes ocultar uno sin que pierda su lugar.

### Cambiado

- **Varios en un solo enlace** ahora es el **Overlay principal**: va primero en **Overlays**, abierto y con su enlace a la vista. Los
  sueltos están abajo, plegados en **Un enlace por cada overlay**. Los enlaces que ya usas siguen funcionando.
- El overlay principal es más fácil de acomodar: los overlays se agregan desde una sola lista, quitar uno se puede deshacer, y la vista
  previa muestra un ejemplo atenuado de los que todavía no tienen nada que mostrar. Las flechas del teclado mueven el elegido, y con Mayús,
  más lejos.
- Los overlays se estiran por cualquier esquina o lado, y su letra crece y se achica con ellos, también en el chat. **Tamaño de letra** la
  cambia aparte. Si ya usabas **Varios en un solo enlace**, dale una mirada: alguna letra puede haber cambiado de tamaño.
- En la vista previa, lo sombreado se volvió a medir con directos reales: el chat de TikTok empieza más abajo, y los celulares recortan los
  lados, donde ya no se coloca nada. Cada parte dice qué es, y lo sombreado se puede quitar.
- La guía de inicio pone el chat, las alertas y la meta en el overlay principal, con un solo enlace que pegar.
- En el frasco de regalos, mientras más vale un regalo, más espacio ocupa. Los más caros llenan más de la mitad del ancho y empujan a los
  chicos.

### Corregido

- En **Varios en un solo enlace** a 1920 × 1080, los créditos y los fuegos artificiales se marcaban pero no salían ni se guardaban.
- En **Varios en un solo enlace**, un overlay debajo de otros, como los créditos, no se podía mover. Ahora lo eliges en **Capas**.
- **Probar**, pulsado justo después de activar un efecto, decía que estaba apagado. Mientras está apagado, ya no se puede pulsar.
- En **Varios en un solo enlace**, los créditos y la carrera de canicas no cambiaban de tamaño con su caja, y una parte se cortaba.
- En **Varios en un solo enlace**, la canción, la ruleta y los créditos seguían gastando memoria en tu programa después de terminar.
- En el filtro de palabras, volver a **Elegir** en **+ Idioma** daba un error.
- Los regalos que llegaban mientras el frasco estaba detrás de otra ventana se quedaban en el aire, sin caer.

## [1.2.1] - 2026-12-26

### Cambiado

- **Tus propios sonidos e imágenes** se suben justo donde los eliges, con **Subir uno mío**, y quedan elegidos solos. **Mis archivos** los
  guarda aparte, con una miniatura de cada uno y cuáles se están usando. También puedes arrastrarlos ahí.
- La guía de inicio se puede abrir otra vez desde **Ajustes**.

### Corregido

- El volumen de la voz también bajaba las alertas. Ahora los sonidos tienen el suyo, en **Alertas** y en el celular. Al actualizar, todo
  suena igual de fuerte que antes hasta que lo muevas.

## [1.2.0] - 2026-12-26

Lo mismo que su versión de prueba, explicada abajo. Lo principal desde la 1.1.1: los chats de Twitch, YouTube y Kick, el control desde
cualquier celular, estilos ya hechos, una guía para la primera vez, créditos al final, un marcador de batallas, cómo cuidar tu cuenta y
una licencia nueva: la GNU GPL.

## [1.2.0-rc.1] - 2026-12-26

### Agregado

- **Twitch, YouTube y Kick**: también se leen sus chats, solos o junto al de TikTok. Basta tu usuario en los nuevos
  **Ajustes** › **Mis cuentas**. Cada plataforma puede tener su voz y a quién leer, y con varias cada mensaje lleva el dibujo de la
  suya, en el panel y en el overlay. No son formas oficiales de leer: pueden dejar de funcionar hasta actualizar la app.
- **Ajustes** › **Control remoto**: controla la app de tu computadora desde cualquier celular en el mismo wifi. Apunta la cámara al
  dibujo, o deja que la app de Android encuentre la computadora. Está apagado hasta que lo activas.
- **Estilos ya hechos** en **Overlays** › **Aspecto**: Clásico, Noche, Mar, Neón, Retro, Pastel, Papel y Cómic. Un clic y todos los
  overlays combinan, y otro los deja como estaban.
- **Una guía para la primera vez**: tu usuario, la voz, qué lee y qué no debe leer nunca, el estilo, el chat en tu directo, una alerta
  para los regalos y una meta. Se puede omitir cada paso, o todos, y se vuelve a abrir desde **Ayuda**.
- **Créditos al final**, un overlay nuevo: los nombres de quien regaló, se suscribió, te siguió, compartió y moderó suben como en una
  película, con tu despedida. Empiezan con un botón en **Dinámicas**, un atajo de teclado, o solos cuando el temporizador termina. Quien
  bloqueas nunca sale.
- **Marcador de batallas**, un overlay nuevo para las batallas de TikTok: los puntos de cada lado, el tiempo que falta y quienes más te
  ayudan. Aparece y se va solo. Falta verlo en una batalla real: si algo no coincide, abre un issue.
- **Cuidar tu cuenta**, en la ayuda y en el manual: qué baja el riesgo de una sanción y cómo lee la app tu directo.
- Una [declaración de accesibilidad](ACCESIBILIDAD.md), con todas las páginas revisadas en cada cambio, y un
  [código de conducta](CONDUCTA.md).

### Cambiado

- **Nueva licencia: la GNU GPL, versión 3 o posterior.** La app ahora es de código abierto. Quien se la dé a otra persona, con cambios o
  sin ellos, tiene que darle también el código, con la misma licencia. Las versiones hasta la 1.1.1 conservan la que tenían.
- Las condiciones, la ayuda y la ruleta ya lo dicen: las dinámicas son para divertirse, no para apostar.
- El usuario está ahora en **Ajustes** › **Mis cuentas**. Arriba se ve qué cuentas están encendidas y cómo va cada una.
- API: los eventos de una persona traen `platform`, y `/panel` trae `platforms`.
- La app de Android por sí sola ya no muestra lo que necesita un overlay: temporizador, encuesta, carrera de canicas, contadores,
  ruleta, duelo, subasta y los juegos de chat que no se dicen en voz alta.

### Corregido

- En Android, el botón para abrir TikTok también funciona desde los ajustes.

## [1.1.1] - 2026-12-26

### Cambiado

- **Ajustes** › **Actualizaciones** dice qué versión tienes. Antes solo lo decía el final de la ayuda.
- Al actualizar, la versión anterior se borra cuando la nueva ya abrió, para que no haya dos programas entre los que elegir.

## [1.1.0] - 2026-12-26

Todo lo de sus tres versiones de prueba, explicado más abajo. Lo principal desde la 1.0.1: perfiles, juegos de chat, predicciones,
contadores, trono, carrera de canicas, varios overlays en un solo enlace, Streamer.bot, moderación en 20 idiomas más, nombres en otros
alfabetos leídos por cómo suenan y una app que se actualiza con un clic.

### Corregido

- Una versión de prueba solo se anuncia cuando ya se puede descargar.

## [1.1.0-rc.3] - 2026-12-26

### Agregado

- En Windows y Linux, el aviso de versión nueva actualiza la app con un clic: la descarga, comprueba que la firmó su autor, la pone
  en su lugar y se vuelve a abrir como estaba. Nunca durante un directo, y la versión anterior queda al lado. La Microsoft Store y
  Android siguen actualizando las suyas.
- **Ajustes** › **Actualizaciones** también puede avisarte de las versiones de prueba. Está apagado hasta que lo enciendas.
- Moderación en 20 idiomas más, cada uno con su nivel: alemán, árabe, checo, chino, coreano, danés, finlandés, francés, hindi,
  húngaro, italiano, japonés, neerlandés, noruego, persa, polaco, portugués, ruso, sueco y turco. Se agregan en **Qué se lee** y
  hasta entonces no hacen nada. No bloquean palabras normales del idioma de tu directo.
- En Windows, eliges las teclas de cada atajo en **Ajustes** › **Atajos de teclado**. Hay tres nuevos: el temporizador, elegir ganador y
  girar la ruleta. Valen al momento, sin volver a abrir la app.
- **Restablecer los ajustes predeterminados**, en **Ajustes** › **Perfiles**. Pregunta antes, se puede deshacer, y se queda a quién y qué
  bloqueas.
- El [manual](MANUAL.md) explica cómo configurar cada parte con imágenes numeradas, para quien nunca ha usado un programa así.

### Seguridad

- En un servidor, muchas conexiones sin contraseña podían dejar fuera del panel por un momento a su dueño, si su petición llegaba un poco
  tarde. Ahora no comparten lugar.

## [1.1.0-rc.2] - 2026-12-26

### Agregado

- Al abrirse, la app busca una vez en GitHub si hay una versión nueva y te avisa, con un botón a su página. En la versión de la
  Microsoft Store, el botón abre la Tienda. Nunca instala nada por su cuenta, y se apaga en **Ajustes** › **Actualizaciones**.
- Si cierras la app a mitad de un directo, al abrirla todo sigue donde iba: cuentas, metas, temporizador, sorteo, encuesta,
  duelo y subasta. Si se va la luz, se pierde como mucho el último minuto.
- En español e inglés, la voz lee por cómo suenan los nombres y mensajes en japonés, chino, coreano, ruso y otros idiomas con cirílico,
  griego, árabe e hindi: «さくら» es «sakura». No usa más RAM y se apaga en **Ajustes** › **Idiomas**.
- **Probar**, junto al frasco de regalos, los fuegos artificiales y los corazones, para verlos sin esperar un regalo.
- Puntos: también se busca por @usuario, se ve a todos y no solo a 20, se puede deshacer, cada persona tiene −10 y +10, y eliges
  cómo se llama uno solo («1 moneda»).

### Cambiado

- Si TikTok quiere comprobar que hay una persona, el botón para abrir su página sale a los dos intentos y no a los cuatro.
- La copia de seguridad sale sin las direcciones de tus webhooks, porque quien tenga una puede usarla. En la misma computadora
  vuelven solas; en otra, escríbelas de nuevo.

### Corregido

- La voz se trababa con nombres y mensajes en otro alfabeto, como el japonés, diciendo «japonés símbolo» por cada letra. Ahora dice
  cómo suenan, o le dice «Alguien» a quien escribe en un alfabeto que no puede leer. También lee nicks decorados como «ᴀɴᴀ».
- En un cuadro pequeño los overlays se cortaban, sobre todo el de canciones y el duelo. Ahora la letra se achica hasta que todo
  cabe, y en **Varios en un solo enlace** también crece con su cuadro.
- Los puntos se devuelven si lo que pagaron no se pudo hacer, como una escena con OBS cerrado.
- Con mucha gente, se podían perder los puntos de alguien que acababa de participar. Seguir una y otra vez ya no da puntos cada
  vez.
- Una copia hecha con los puntos apagados no los llevaba.
- El filtro de palabras bloqueaba algunas inocentes, como «shiitake» o «Mitsubishi Pajero», y dejaba pasar «pu ta» o una palabra con
  letras de otro alfabeto que se ven iguales.
- Los regalos para un invitado o un rival salen con el nombre de quien los recibe y ya no cuentan como tuyos. Empieza después
  del primer regalo para ti en ese directo, que es cuando la app puede distinguirlos.

## [1.1.0-rc.1] - 2026-12-26

### Agregado

- **Streamer.bot**: una regla puede ejecutar una de sus acciones, con quién lo hizo y qué como argumentos. Se conecta en
  **Alertas**, y sus acciones se sugieren por nombre.
- Al cerrar la ventana en Windows, o al salir con «Atrás» durante un directo en Android, la app pregunta si sigue leyendo en
  segundo plano o se cierra, y puede recordarlo.
- Una sección de **Ajustes** en el panel y en el celular: idiomas, ventana, atajos de teclado y copia de seguridad, que
  estaban repartidos en otras.
- **Perfiles**: todo listo para cada tipo de directo, y cambias de uno a otro con un clic.
- **Contadores** de muertes, victorias o lo que sea, a mano, desde el chat o con una regla, y su overlay.
- **Juegos de chat**: palabra oculta, letras revueltas, adivina el número, cuentas rápidas y tus propias preguntas.
- **Predicciones**: di cuál opción de una encuesta era la correcta, y quien la eligió gana puntos. Participar es gratis.
- Un **trono** para quien envió el mayor regalo, hasta que alguien lo supere.
- **Varios overlays en un solo enlace**, que se acomodan arrastrando o con controles, con lo que TikTok tapa sombreado. Con doce, los que no tienen nada que
  mostrar ni se cargan: en reposo suman 6 MB al navegador en vez de 25.
- **Carrera de canicas** para hasta 30 personas del chat.
- **Frasco de regalos**, **fuegos artificiales** con el nombre para los regalos grandes y **corazones** con los likes. Están
  apagados hasta que los enciendes, y junto a cada uno dice cuánta memoria pide.
- **Video** en las alertas, MP4 o WebM.
- Un overlay con **qué hace cada regalo**, que se llena solo con las reglas.
- **Un sonido para cada momento**, como metas, seguidores o el sorteo, con la voz o en su lugar. Si hay varios se turnan, el
  tono puede variar, y ya vienen ocho sonidos.
- Metas para hasta seis regalos, como 50 rosas y 3 galaxias. Una meta cumplida muestra quién ayudó más, y con `{nick}` su
  mensaje los nombra.
- Reglas solo para seguidores, suscriptores, club de fans, quienes han regalado o moderadores; para el primer mensaje de
  alguien en el directo; para una sola persona, y con una espera para cada quien.

### Cambiado

- Más ligera en el programa de transmisión: los overlays abiertos en él le preguntan juntos a la app. Nueve en reposo pasaron de
  5.6 % de un núcleo del procesador a 0.1 % y, a los 9 minutos, de 194 MB que seguían subiendo a 80 MB fijos.
- Más ligera en directos grandes: 20 % menos de CPU con un chat muy rápido, y el temporizador ya no despierta la computadora
  cada segundo.
- Hasta 50,000 personas en un sorteo o una encuesta, como en los duelos.

### Corregido

- «OBS u otro programa», en Overlays, salía siempre en inglés.
- Los nuevos Super Fans, como TikTok llama ahora a los suscriptores de un directo, se ignoraban. Cuentan como suscripciones.
- Una racha de regalos se perdía si la conexión se cortaba antes de que terminara.
- No se leían las preguntas de la caja de preguntas de TikTok.
- Al cambiar la dirección del servidor de Minecraft, los comandos seguían yendo al anterior, y solo se avisaba del primer
  comando mal escrito.
- En encuestas, sorteos, duelos y comandos, «si» no contaba como «sí». Los acentos ya no importan.
- Si dos personas empataban en una subasta, ganaba la primera por orden alfabético y no quien llegó antes.
- Si en un sorteo había dos personas con el mismo apodo, no se sabía cuál había ganado.
- Probar un comando durante un directo podía meter a «Test» en el sorteo.
- Una regla en espera callaba también a la general, y una regla para «Rose» podía quitarle el lugar a la de «Rose Hand».
- Se cobraban puntos por una ruleta que no iba a girar.
- El filtro de palabras bloqueaba «Kike» y números como 455, y dejaba pasar «pu.ta» o tus propias palabras escritas «m4la».
  Si el archivo de ajustes se dañaba, quedaba apagado hasta cambiar algo.
- Dos mensajes repetidos que se turnaban se leían una y otra vez.
- «no no no nos vemos» se leía «nononos vemos».
- Un moderador podía bloquear a otro, o a quien transmite.
- Con el panel abierto en dos dispositivos, uno podía deshacer lo que se cambiaba en el otro.
- Lo que acababas de agregar en el panel podía desaparecer si en ese momento llegaba un cambio de otro lado.
- Cuando no cabía todo, el overlay del chat escondía los mensajes nuevos en vez de los viejos.
- Al escribir otro usuario durante un directo, la app seguía con el anterior.
- Los nombres largos, las cifras grandes y las listas largas de canciones movían lo demás de su lugar, sobre todo en el
  celular; y los nombres que se escriben de derecha a izquierda volteaban el resto de la línea.
- Si al abrir no se podían leer los ajustes, o había un solo valor que no se entendía, se cambiaban todos por los de
  fábrica. Ahora se conserva lo que sirve, queda una copia del archivo anterior y el panel lo dice. Igual con los puntos.
- Con el disco lleno, subir un sonido destruía el anterior del mismo nombre, y se podían perder los ajustes y el resumen de
  un directo.
- En Linux y en el contenedor, al cerrar se perdía hasta un minuto de puntos y del directo.
- Los sonidos con nombres sin letras latinas se reemplazaban entre sí.
- Si un antivirus quitaba parte del motor de voz, descargar otra vez una voz no lo reparaba.
- La API tomaba por vacío un cuerpo enviado en partes (chunked). Ahora responde 411.
- Cuando TikTok suspendía un directo, la app seguía intentando como si hubiera fallado la conexión.

### Seguridad

- Si fallaba un webhook, el panel y el registro mostraban su dirección completa, que puede llevar una clave. Ahora solo se ve
  el sitio.
- «Cambiar enlaces» también corta los overlays y programas que ya estaban conectados con los anteriores.
- Otra página abierta en el navegador podía cortar la voz que sonaba en los altavoces de la computadora.

## [1.0.1] - 2026-12-25

### Corregido

- El botón de cerrar y la memoria en uso salían cortados en la parte de abajo del panel durante un directo.
- En Windows, el panel dice también cuánta memoria ocupa su propia ventana.
- Las imágenes del README mostraban mensajes de error.

## [1.0.0] - 2026-12-25

La primera versión pública. Comparada con el proyecto en .NET del que viene, está escrita desde cero en Rust.

### Agregado

- Lee en voz alta el chat, los regalos, los seguidores, las suscripciones, los likes, los compartidos y las entradas, con
  frases que se pueden editar.
- Voces del sistema, robótica y más de 300 naturales para descargar, con una etiqueta de lo que permite su licencia.
- Menús en inglés y español, y directos en inglés, español o portugués, elegidos por separado.
- Más de mil regalos con su nombre en español, con plural y género, y los plurales en inglés.
- Dieciocho overlays para TikTok LIVE Studio, OBS o cualquier programa que acepte enlaces.
- Reglas que unen lo que pasa con sonidos, imágenes, frases, OBS, VTube Studio, teclas (Windows), Minecraft, webhooks y la
  ruleta.
- Temporizador, metas, sorteo, encuesta, ruleta, duelo entre equipos, subasta, puntos y recordatorios.
- Peticiones de canciones, como lista o con tu propio Spotify.
- Moderación por niveles en cada idioma, a quién se lee, y comandos para moderadores.
- Control de OBS desde el panel y el celular.
- Windows, Linux, Android y un servicio web en un contenedor.
- Copia de seguridad de ajustes y puntos.
- API con eventos en vivo, órdenes y webhooks.
- Cuando TikTok quiere comprobar que hay una persona, un botón muestra su página real en una ventana pequeña, que se cierra
  sola (Windows, Linux con un navegador Chromium, y Android).
- El tiempo del temporizador se puede poner a mano, o cambiar en 1, 5 o 10 minutos.
- Una sola copia abierta a la vez: al abrirla otra vez se muestra la que ya estaba.
- Los comandos se pueden probar desde el panel sin un directo, y no se agregan canciones que no se parecen en nada a lo pedido.
- Enlaces de overlays que TikTok LIVE Studio acepta, y ajustes para cada overlay: tamaño, lugar, colores, qué se muestra y si
  los mensajes desaparecen.
- Una guía para conectar Spotify, y respuestas para cuando algo no funciona, en el manual y en la ayuda.
- Un paquete del programa de Windows para Microsoft Store.
- En Windows, una ventana propia para el panel, aparte del navegador del usuario, y un icono junto al reloj.
