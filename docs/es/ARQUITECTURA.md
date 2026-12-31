# Arquitectura

[English](../ARCHITECTURE.md)

Sigue las secciones de [arc42](https://arc42.org) que aquí aportan algo, con diagramas [C4](https://c4model.com).

## 1. Objetivos y requisitos

### Qué tiene que hacer

| Requisito | Dónde se cumple | Qué lo comprueba |
|---|---|---|
| Seguir un directo sabiendo solo el usuario, esperar a que empiece y volver tras un corte | `connection.rs`, `tiktok.rs` | `cargo test`, `smoke.py` |
| Leer en voz alta lo que se elija, a quien se elija y con la voz que se elija | `people.rs`, `queue.rs`, `voice.rs` | `cargo test`, `smoke.py` |
| Ocultar y saltar lo que no se quiere, también en pantalla | `moderation.rs`, `people.rs` | `cargo test` |
| Veintiocho overlays que cualquier programa acepta por enlace | `web/overlay.html`, `State::public` | `pages.js` |
| Reglas: pasa algo, se hace algo | `state.rs`, `actions.rs`, `game.rs`, `obs.rs` | `cargo test`, `obs.py` |
| Dinámicas y puntos | `games.rs`, `quiz.rs`, `ranking.rs`, `points.rs` | `cargo test`, `pages.js` |
| Peticiones de canciones, como lista o con Spotify | `songs.rs`, `spotify.rs` | `songs.py` |
| Una API para otros programas | `server.rs`, `openapi.yaml` | `smoke.py`: cada ruta del archivo tiene que existir |
| Probar todo sin un directo | `State::simulate` | `cargo test` |
| Todos los menús, la ayuda y los mensajes en inglés y español | `languages.rs`, `web/languages/` | `cargo test`, `pages.js` |

### Cómo de bien, por orden

| Prioridad | Calidad | Qué significa aquí |
|---|---|---|
| 1 | Eficiencia | Menos de 10 MB de RAM con un directo movido y casi nada de CPU cuando no pasa nada |
| 2 | Independencia | Un archivo. Sin cuenta, sin servidor nuestro, sin servicio de firmas |
| 3 | Facilidad de uso | Escribir un usuario y pulsar un botón. Accesible con teclado y lector de pantalla |
| 4 | Portabilidad | Windows, Linux (x64 y ARM), Android y un contenedor, con el mismo código |
| 5 | Seguridad | El chat lo escriben desconocidos, y el panel puede estar en internet |

## 2. Restricciones

- TikTok no ofrece ninguna forma oficial de leer un directo. El protocolo es el que usa su página web, y puede cambiar.
- Tampoco Twitch, YouTube ni Kick ofrecen una forma documentada de leer un chat sin cuenta. Cada una se lee como hace su página con un visitante.
- TikTok LIVE Studio solo acepta overlays por enlace: por eso son páginas web.
- Las voces conservan su propia licencia: se descargan, no van incluidas.

## 3. Contexto

```mermaid
flowchart LR
  streamer([Quien transmite]) -->|panel en el navegador o celular| app[Cenzontle Live]
  viewers([Público]) -->|chat y regalos| tiktok[TikTok LIVE]
  tiktok -->|WebSocket| app
  viewers -->|chat| others[Twitch / YouTube / Kick]
  others -->|WebSocket, HTTP| app
  app -->|overlays por enlace| studio[LIVE Studio / OBS]
  app -->|escenas, clips| obs[OBS WebSocket]
  app -->|atajos| vts[VTube Studio]
  app -->|comandos| mc[Minecraft RCON]
  app -->|acciones| bot[Streamer.bot]
  app -->|cola, qué suena| spotify[API web de Spotify]
  app -->|voces, si se piden; versión nueva, al abrir o si la pides| hub[GitHub / Hugging Face]
  app <-->|eventos, órdenes, webhooks| other[Otros programas]
```

Solo hace falta donde se transmite. Con los demás se habla únicamente si quien transmite los configura.

## 4. Estrategia

Un proceso con hilos y entrada y salida bloqueante. Un hilo que espera cuesta unos KB y nada de CPU, y hay pocos: un motor
asíncrono pesaría más de lo que ahorra. La app no dibuja nada: el panel es una página que ella misma sirve, así que dibuja
un navegador, y los overlays, la vista del celular y el panel comparten el código.

En Windows está la mayoría de la gente, y ahí sí tiene un icono junto al reloj. Su panel se abre como una ventana del Edge o
Chrome ya instalado, con un perfil propio. Al cerrarla terminan esos procesos y devuelven su memoria.

## 5. Piezas

```mermaid
flowchart TB
  subgraph process [proceso cenzontle-live]
    conn[connection, network, tiktok, protobuf<br>siguen el directo] --> state[state<br>todo lo que está vivo]
    state --> queue[queue<br>qué leer y cuándo]
    queue --> voice[voice, neural, audio]
    state --> actions[actions, game, obs<br>otros programas]
    songs[songs, spotify] <--> state
    server[server, access, web/<br>panel, overlays, API] <--> state
    server --> visit[visit<br>la página de TikTok]
    visit -->|cookie ttwid| conn
  end
  voice --> engine[[motor de voz<br>proceso aparte]]
  visit --> page[[WebView2 o navegador<br>proceso aparte]]
```

| Archivos | Tarea |
|---|---|
| `tiktok.rs`, `protobuf.rs` | Protocolo del directo. Sin servidor de firmas: solo la cookie anónima `ttwid` |
| `network.rs`, `connection.rs` | HTTP y WebSocket bloqueantes, latidos y reconexión |
| `platforms.rs`, `twitch.rs`, `youtube.rs`, `kick.rs` | Los chats de las demás, cada uno en su archivo y en su propio hilo, que solo existe mientras su cuenta está encendida. Todos dan los mismos eventos que TikTok, con su procedencia |
| `visit.rs` | Muestra la página de TikTok cuando quiere comprobar que hay una persona. En Android, `Panel.java` |
| `people.rs`, `moderation.rs` | A quién se lee, a quién se bloquea, palabras bloqueadas, comandos de moderadores |
| `notices.rs`, `gifts.rs`, `text.rs`, `phonetics.rs`, `languages.rs` | Qué se dice, y cómo, en cada idioma |
| `queue.rs`, `voice.rs`, `neural.rs`, `audio.rs`, `downloads.rs` | En qué orden, con qué voz, y sus archivos |
| `state.rs`, `ranking.rs`, `games.rs`, `quiz.rs`, `race.rs`, `credits.rs`, `battle.rs`, `effects.rs`, `points.rs`, `counters.rs` | Rankings, metas, reglas, temporizador, sorteo, encuesta, ruleta, duelo, subasta, juegos de chat, carrera de canicas, créditos, batallas, efectos, puntos y contadores |
| `actions.rs`, `game.rs`, `obs.rs`, `streamerbot.rs` | VTube Studio, webhooks, teclas, Minecraft, OBS y Streamer.bot |
| `songs.rs`, `spotify.rs` | Canciones que pide el público |
| `shutdown.rs` | Linux: guarda cuando le piden terminar (`SIGTERM`, `SIGINT`) |
| `server.rs`, `access.rs`, `web/` | Panel, vista del celular, overlays, API y contraseña |
| `remote.rs`, `qr.rs` | El control remoto: un segundo puerto para la red de casa, solo mientras está activado, con su código y su dibujo. En Android, buscar la computadora |
| `window.rs`, `hotkeys.rs` | Solo en Windows: el icono junto al reloj, la ventana del panel y los atajos de teclado |
| `backup.rs`, `updates.rs` | La copia de los ajustes, sin direcciones de webhooks, también para compartir (sus sonidos e imágenes los empaqueta el panel, en `web/copies.js`), y las versiones nuevas: el aviso, y ponerla en su lugar si su firma es buena |
| `config.rs`, `profiles.rs`, `lib.rs`, `main.rs`, `android.rs`, `paths.rs`, `memory.rs` | Ajustes, arranque, una sola copia a la vez y lo que cambia en cada sistema |
| `gifts_es.tsv`, `voices.tsv`, `licenses.tsv` | Datos: nombres de los regalos en español, las voces que se pueden descargar y qué permite cada una |
| `android/` | La pantalla de la app, el servicio que la mantiene viva y la voz del celular, en Java y sin Gradle |
| `windows/` | El paquete para Microsoft Store |

## 6. En marcha

**Llega un regalo.**

```mermaid
sequenceDiagram
  participant T as TikTok
  participant C as connection
  participant S as state
  participant Q as queue
  participant P as páginas
  T->>C: regalo, uno de una racha
  C->>S: evento
  S->>S: espera a que termine la racha
  S->>S: ¿bloqueado? puntos, rankings, metas, dinámicas
  S->>S: la regla más específica que se cumple
  S->>Q: frase y sonido
  S-->>P: despierta a quien esperaba
  Q->>Q: abre el motor de voz si estaba cerrado
```

**TikTok quiere ver a una persona.** Para entrar en un directo, TikTok pide `ttwid`, la cookie que da a cualquier visitante
anónimo. Se guarda en la carpeta de ajustes y se usa siempre, porque pedir una nueva en cada conexión hace que TikTok
sospeche. Si dos conexiones seguidas no traen nada, se tira.

```mermaid
sequenceDiagram
  participant P as panel
  participant C as connection
  participant V as visit
  participant T as TikTok
  C->>T: pide su página
  T-->>C: una comprobación, sin la cookie
  C-->>P: robot: true. Sigue intentando, como mucho cada minuto
  P->>V: POST /visit-tiktok
  V->>T: página real, en una ventana con un perfil temporal
  Note over V,T: si TikTok pide algo, lo hace la persona
  T-->>V: ttwid
  V->>V: se cierra y borra el perfil
  V->>C: ttwid
  C->>T: se conecta
```

En Windows la ventana es WebView2, en un proceso hijo (`--visit-child`): al terminar devuelve su memoria, y si la app
termina, él también. En Linux es un Chrome, Chromium, Edge o Brave instalado, al que se le piden sus cookies por un
canal que solo tiene la app (`--remote-debugging-pipe`). En Android es un WebView encima del panel.
Nadie inicia sesión, y solo se lee esa cookie. Un servidor no tiene pantalla, así que solo sigue intentando.

**Las páginas** no preguntan cada segundo. Preguntan «¿hay algo después de la versión N?» y la respuesta espera a que lo haya
(long polling). `/events` deja la conexión abierta, y agrupa lo que pasa en 10 ms.
Los overlays abiertos en un mismo programa comparten un worker (`web/together.js`) que pregunta una vez por todos y despierta
a cada uno solo cuando cambia lo que muestra. Sin ese worker, o si se termina, cada uno pregunta por su cuenta. Los que van
con la voz siempre lo hacen: no pueden esperar a los demás.

**El overlay espera a la app.** Los programas de transmisión suelen abrirse antes que la app, y piden el enlace una sola vez. Por eso la página
de un overlay y sus scripts son lo único que la app les deja guardar (`Cache-Control: max-age`): con su propia copia, la página abre sin la app y
pregunta hasta que contesta. Cada respuesta trae `edition`, un resumen de esos archivos. Si no es el de la página, se carga de nuevo, y así una
actualización nunca deja una vieja. El panel, los ajustes y todo lo demás van con `no-store`.

**La escena** son varios overlays en una página, `/overlay?m=scene`, cada uno en su propio marco. Solo esa página pregunta, por
todos a la vez: un navegador mantiene como mucho seis peticiones abiertas al mismo sitio, contando todas sus páginas, y la
séptima esperaría. La app compara lo que verían cada 700 ms y contesta cuando algo es distinto.

**El sueño.** En la escena, un overlay sin nada que mostrar no tiene marco: un sorteo que no está abierto, o las alertas cuando no
hay. Tras un minuto así, su marco se quita con toda su memoria. Despierta cuando cambian sus datos y parte de lo último que vio,
así que nada se pierde ni se repite. También se probó vaciar el lienzo o recargar la página: el navegador se quedaba con la
memoria.

**El motor de voz** es otro proceso, que se cierra tras 45 segundos de silencio: es la única forma segura de que su RAM vuelva
al sistema. Hay como mucho dos abiertos, para que dos voces que se turnan no arranquen uno con cada mensaje.

**Una sola copia.** Dos copias con los mismos ajustes se los pisarían y leerían todo dos veces. El archivo `open` queda
bloqueado mientras la app corre, y `open-port` dice dónde. Al abrirla otra vez se muestra el panel de la primera.

**Hilos.** Uno para el directo, uno para la voz, uno que sirve páginas y reparte eventos, uno para lo que toca a una hora y
uno para las acciones en otros programas. OBS y Spotify tienen el suyo solo mientras se usan. Las peticiones que pueden ser
lentas las llevan hilos de vida corta.

**Bloqueos.** `State.inner` y después `Songs.inner`, siempre en ese orden. Con ellos tomados no se hace nada que espere a la
red o al disco.

## 7. Despliegue

| Dónde | Cómo | Diferencias |
|---|---|---|
| Windows, Linux | Un programa | Suena por sí solo |
| Microsoft Store | El mismo programa de Windows en un paquete MSIX, que firma la tienda | `cenzontle-live` funciona desde cualquier consola |
| Android | APK: un WebView sobre el mismo código en Rust como biblioteca | La voz del celular; un servicio la mantiene viva con la pantalla apagada |
| Servidor | `--server`, o el contenedor detrás de Caddy | Contraseña obligatoria. La voz suena en el celular o navegador. Sin programas de la computadora |

| Carpeta | Windows | Linux |
|---|---|---|
| Ajustes | `%APPDATA%\cenzontle-live` | `$XDG_CONFIG_HOME` o `~/.config`, `/cenzontle-live` |
| Voces | `%LOCALAPPDATA%\cenzontle-live`. Si el nombre del usuario lleva acentos, `%ProgramData%\cenzontle-live`: el motor no abre esas rutas | `$XDG_DATA_HOME` o `~/.local/share`, `/cenzontle-live` |
| Programas y ventanas | `%LOCALAPPDATA%\cenzontle-live` | La misma de las voces |

En Android todo está en la carpeta privada de la app, y en el contenedor, en `/data`.

| En la carpeta de ajustes | |
|---|---|
| `config.json` | Todo lo elegido en el panel. Si una parte no se entiende, esa parte toma sus valores de fábrica, queda una copia en `config.json.damaged` y el panel lo dice |
| `history.jsonl`, `session.json` | Los directos pasados, y el actual por si se corta |
| `live.json` | Cuentas y dinámicas del directo actual, para seguir si la app se vuelve a abrir. Se escribe cada minuto y al cerrar |
| `points.json` | Puntos: número, nick, total y @usuario de cada persona, y si ya ganó los de seguir |
| `files/`, `languages/` | Sonidos e imágenes subidos, e idiomas agregados a mano |
| `secret` | Con contraseña o control remoto: de él salen la clave de los overlays y las sesiones |
| `remote-code` | El código del control remoto. Mientras existe, la app se abre con él activado |
| `ttwid` | La cookie de visitante de TikTok |
| `obs.password`, `minecraft.password`, `streamerbot.password`, `spotify.json`, `vtube-studio.token` | Permisos de otros programas, cada uno aparte y fuera de la copia de seguridad |
| `open`, `open-port` | La copia que está abierta |

| En las otras dos | |
|---|---|
| `voices/` | Una carpeta por voz, y las reglas de pronunciación |
| `engine/` | El motor de voz, por versión |
| `window/` (Windows) | Perfil de la ventana del panel |
| `visit/` | Perfil de la ventana de TikTok. Solo existe mientras está abierta |

## 8. Ideas que cruzan todo

- **Límites.** Todo lo que el público puede hacer crecer tiene un máximo. Cuando es imposible leerlo todo, lo que costó dinero
  va primero.
- **El texto de la gente** nunca es HTML, nunca es una ruta y nunca es una orden.
- **Idiomas.** El inglés es la base y la clave de cada texto. Un idioma es un archivo JSON. El de los menús y el del directo
  son independientes.
- **Los ajustes** son un archivo JSON en el que todo es opcional: lo que falta o no se entiende toma su valor de fábrica, así
  que los archivos viejos siguen sirviendo.

## 9. Calidad, medida

| Qué | Límite en las pruebas | Medido en Linux x64 |
|---|---|---|
| RAM privada en el pico de 10,000 eventos por segundo | 20 MB | 16.5 MB |
| RAM privada después: 300,000 eventos de 200,000 personas | 9 MB | 8.5 MB |
| Cuando empieza otro directo | 4 MB | 3.8 MB |
| CPU por cada 10,000 eventos | 0.5 s | 0.47 s |
| En reposo, sin directo | | 1 MB privado, 8 residentes, 0 despertares por segundo |
| Tamaño del programa | | 5.3 MB, 1.3 de ellos las imágenes de la ayuda |

Una voz natural suma de 100 a 190 MB en su propio proceso, solo mientras habla.

## 10. Riesgos y deudas

| Riesgo | Qué se hace |
|---|---|
| TikTok cambia su protocolo | Está todo en dos archivos, con pruebas sobre bytes reales. La app lo dice y sigue intentando |
| TikTok pide una comprobación que tiene que hacer una persona | Se le muestra a la persona su propia página. No funciona siempre, y puede que las reglas de TikTok no lo permitan. En un servidor no hay pantalla |
| Twitch, YouTube o Kick cambian sus páginas, o no permiten leerlas así | Un archivo cada una, aparte del resto. La app dice quién es, no manda cookies y no rodea sus comprobaciones: si dicen que no, se lo cuenta a la persona y espera |
| TikTok limita a los servidores de centros de datos | No está comprobado con cada proveedor: haz antes un directo de prueba |
| Windows avisa de un editor desconocido | No está firmado. Se explica en el manual y en las notas de cada versión. El paquete para Microsoft Store lo firma la tienda |
| Las pruebas automáticas solo usan imitaciones | TikTok, Twitch, YouTube, Kick, OBS, Streamer.bot y Spotify se imitan en `tests/`. Los chats se compararon además con otros reales, pero LIVE Studio, VTube Studio, Minecraft, Streamer.bot y un celular físico solo se pueden comprobar a mano |
