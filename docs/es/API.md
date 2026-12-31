# API

[English](../API.md) · [OpenAPI](../openapi.yaml)

Para hacer un juego, un bot o un botón con lo que pasa en tu directo. Con la app abierta:

```
curl -N http://127.0.0.1:8765/events
```

Cada cosa que pasa llega al momento, en una línea:

```
data: {"count":1,"diamonds":5,"gift":"Rose","host":"test","id":"100","kind":"gift","nick":"Ana", …}
```

Y para que la app haga algo (en Windows, [con PowerShell](#órdenes)):

```
curl -X POST -H "X-Panel: 1" -d '{"text":"Hola a todos"}' http://127.0.0.1:8765/say
```

Hay ejemplos que funcionan tal cual en [`examples/`](../../examples): [Python](../../examples/python/events.py),
[Node](../../examples/node/events.mjs) y [un juego en una página web](../../examples/web/game.html).

## Quién puede entrar

| Cómo abriste la app | Desde la misma computadora | Desde otra |
|---|---|---|
| Normal | Todo, sin contraseña | Nada |
| Con `--lan` | Todo, sin contraseña | Solo leer, usando la IP |
| Con **Ajustes** › **Control remoto** | Todo, sin contraseña | En su propio puerto (8766), todo con su código en vez de la contraseña. No tiene clave de lectura |
| Con `--password` o `--server` | Con contraseña o clave de lectura | Con contraseña o clave de lectura |

- **Contraseña:** en la cabecera `X-Password`. Permite todo.
- **Clave de lectura:** al final de la dirección, `/events?k=…`. Solo permite leer. Es lo que va después
  de `k=` en los enlaces de los overlays que da el panel. No cambia aunque cambies la contraseña.

Todo `POST` lleva además la cabecera `X-Panel: 1`: impide que una página web ajena mande órdenes.

## Eventos

`GET /events` no termina nunca: es
[server-sent events](https://developer.mozilla.org/es/docs/Web/API/Server-sent_events), y en un navegador
basta con `new EventSource(…)`. Un trozo:

```
retry: 2000

id: 1
data: {"host":"test","kind":"connection","live":true}

id: 2
data: {"blocked":false,"host":"test","id":"100","kind":"chat","message":"¡hola!","nick":"Ana","photo":"https://…","roles":{"club":0,"follow":true,"gifter":false,"host":false,"moderator":true,"subscriber":false},"text":"Ana: ¡hola!","username":"ana_1"}

id: 4
data: {"blocked":false,"count":3,"diamonds":15,"gift":"Rose","gift_id":5655,"gift_image":"https://…","gift_text":"3 Roses","host":"test","id":"100","kind":"gift","nick":"Ana","photo":"https://…","roles":{…},"text":"Ana sent 3 Roses!","username":"ana_1"}
```

| `kind` | Qué pasó | Campos propios |
|---|---|---|
| `connection` | Llega al conectarte, y cuando empieza o se corta el directo | `live` |
| `chat` | Un mensaje | `message` |
| `gift` | Un regalo. Una racha llega una sola vez, al terminar | `gift`: nombre que manda TikTok; `gift_id`; `gift_text`: «3 Rosas»; `count`; `diamonds`: el total; `gift_image`: su dibujo, puede venir vacía |
| `likes` | Likes seguidos de una persona | `count` |
| `subscription` | | `months` |
| `follow`, `share`, `join` | | |
| `viewers` | Cuánta gente hay viendo | `count` |
| `goal` | Se alcanzó una meta del panel | `text` |
| `wheel` | La ruleta se detuvo | `nick`: quién la giró, puede venir vacío; `result` |
| `duel` | Terminó un duelo | `winner`: el nombre del equipo, `null` si empataron |
| `raffle` | Un sorteo eligió a alguien | `nick` |
| `auction` | Terminó una subasta | `item`; `nick` y `diamonds` de quien ganó, vacío y 0 si nadie envió nada |
| `quiz` | Alguien ganó una ronda de un juego de chat | `nick`, `answer` |
| `poll` | Se cerró una encuesta | `option`: la más votada, `null` si hubo empate; `percent`. Sin votos no llega |
| `button` | Se pulsó uno de los botones propios del panel | `name` |
| `prediction` | Se dio la respuesta correcta de una encuesta | `answer`, `count` |
| `race` | Alguien ganó la carrera de canicas | `nick` |
| `battle` | Empezó o terminó una batalla de TikTok | `ended`; `sides`: cada lado con `nick`, `points` y `ours` |

Todos traen `host`, el usuario del directo; con varias cuentas, el de la primera. Los que hace una persona traen además:

| Campo | |
|---|---|
| `id` | Siempre el mismo para cada persona. Es texto porque no cabe en un número de JavaScript. `"0"` en las pruebas del panel |
| `nick` | El nombre que se ve. Lo puede cambiar cuando quiera |
| `username` | Su @, sin la arroba |
| `platform` | `tiktok`, `twitch`, `youtube` o `kick`. Solo TikTok manda algo más que `chat` |
| `photo` | Dirección de su foto. Caduca: no la guardes. Puede venir vacía |
| `roles` | `follow`, `subscriber`, `moderator`, `host`, `gifter` (ya regaló en este directo) y `club`: su nivel en el club de fans, 0 si no está |
| `text` | Frase lista para mostrar, con las frases y nombres de regalo del panel |
| `blocked` | La persona o el mensaje están bloqueados en el panel: no lo muestres en pantalla |

El nick y el mensaje los escribe cualquiera: en una página, ponlos con `textContent`, nunca con `innerHTML`.

### Si se corta la conexión

Vuelve a conectarte y manda en la cabecera `Last-Event-ID` el último número de evento (la línea `id:`) que
recibiste: si vuelves antes de un minuto, llega lo que te perdiste, hasta 50 eventos. `EventSource` lo hace
solo, menos si la app contesta con un error.

Si no pasa nada, cada 20 segundos llega una línea que empieza por `:` y se ignora. Un minuto en silencio
es que la conexión se cortó.

## Órdenes

`POST`, con los datos en JSON. Contestan cómo quedó la voz:

```json
{"config":0,"muted":false,"paused":false,"pending":1}
```

| Ruta | Datos | Qué hace |
|---|---|---|
| `/say` | `{"text":"Hola"}` | Lo lee en voz alta, sin emojis ni símbolos. Admite `voice`, `speed` y `pitch` solo para esta vez |
| `/try-sound` | `{"files":[":bell","a-mio.wav"],"vary":1}` | Toca uno de ellos. Los incluidos son `:bell`, `:coin`, `:chime`, `:fanfare`, `:pop`, `:drums`, `:sad` y `:applause`; los demás, archivos subidos. Admite `in_order`, `vary` (de 0 a 2) y `volume`, igual que `sounds` en los ajustes |
| `/pause` | | Pausa la voz o la reanuda |
| `/mute` | | Silencia la voz o la activa. En silencio no se acumula nada, tampoco lo de `/say` |
| `/skip`, `/clear` | | Salta el mensaje que suena, o todos |
| `/block` | `{"id":"100","username":"ana_1","nick":"Ana"}` o `{"word":"spam"}` | Bloquea a alguien o una palabra. Con `"remove":true`, lo deshace |
| `/person-voice` | `{"id":"100","username":"ana_1","nick":"Ana","voice":"robot","speed":1.2,"pitch":1}` | Le da una voz propia. Con `"remove":true`, se la quita |
| `/connect` | `{"username":"ana"}` | Sigue las cuentas encendidas en el panel. Con datos, ese directo de TikTok en vez del guardado, sin cambiarlo |
| `/disconnect` | | Deja de seguirlo |
| `/quit` | | Cierra la app. Solo desde su propia computadora |
| `/reset` | | Guarda las cuentas del directo en el historial y empieza de cero |
| `/timer` | | Lo inicia o lo pausa. `/timer-set` con `{"seconds": 5400}` pone el tiempo exacto, y con `{"add": -60}` lo cambia. También `/timer-more` y `/timer-less` (5 minutos) y `/timer-reset` |
| `/raffle` | `{"word":"yo"}` | Abre un sorteo. `/winner` elige a alguien, nunca dos veces a la misma persona, y `/raffle-remove` lo quita. `/raffle-close` deja de recibir gente y `/raffle-reopen` la recibe otra vez |
| `/poll` | `{"question":"¿Qué jugamos?","options":["Ajedrez","Damas"],"minutes":2}` | De 2 a 9 opciones. Se vota en el chat con el número o el texto exacto. Con `minutes` se cierra sola. Después, `/poll-close` y `/poll-remove` |
| `/poll-answer` | `{"option":1,"points":50}` | Para predicciones: dice cuál opción era la correcta, cierra la votación y da esos puntos a quien la eligió, si están activados. Participar no cuesta nada |
| `/wheel` | | Gira la ruleta del panel. Si ya está girando, espera turno |
| `/duel` | `{"teams":[{"name":"Rojo"},{"name":"Azul","gift":"Rose"}],"minutes":3}` | Dos equipos compiten con regalos, hasta 24 horas. Después, `/duel-end` y `/duel-remove` |
| `/auction` | `{"item":"Un dibujo","minutes":2}` | Gana quien más envíe. Un regalo en los últimos 10 segundos la alarga. Después, `/auction-end` y `/auction-remove` |
| `/quiz` | `{"game":"word"}` | Un juego de chat: `word` (palabra oculta), `letters` (letras revueltas), `number` (adivina el número), `sum` (cuentas) o `questions` (tus preguntas). Gana quien responde primero, y sigue otra ronda. Después, `/quiz-end` y `/quiz-remove` |
| `/credits` | | Empieza los créditos del final, o los para |
| `/race` | `{"word":"corre"}` | Una carrera de canicas: entran las primeras 30 personas que escriban la palabra. Después, `/race-start` y `/race-remove` |
| `/points` | `{"id":"100","give":50}` | Da puntos a esa persona; con un número negativo, se los quita. `/points-reset` borra los de todos, y `/points-undo` los devuelve |
| `/counter` | `{"name":"Muertes","add":1}` | Suma a ese contador; con un número negativo, le resta, y con `{"value":0}` lo deja ahí. `/counter-new`, que admite también su valor (`value`) y su lugar en la lista (`at`), y `/counter-delete`, con `name` |
| `/button` | `{"name":"Aplauso"}` | Pulsa ese botón del panel. `heard` dice si algo va a sonar |
| `/test-rule` | `{"rule":0}` | Prueba esa regla, por su lugar en los ajustes, sin contar nada. Admite `message`. `instead` es la que iría primero en un directo, o `null` |
| `/again` | `{"n":12}` | Lee esa línea del chat del panel y muestra su alerta otra vez |
| `/song-first` | `{"n":3}` | Pone esa canción pedida antes que las demás |
| `/profile-use` | `{"name":"Cantar"}` | Cambia a ese perfil. `/profile-save` guarda los ajustes actuales con ese nombre, o lo que traiga `profile`, y `/profile-delete` lo borra |
| `/restore-undo` | | Devuelve lo que cambió la última copia importada |
| `/factory-settings` | | Deja los ajustes como venían, menos el usuario, el idioma y a quién y qué se bloquea |
| `/obs-scene`, `/obs-show`, `/obs-hide`, `/obs-mute` | `{"value":"Juego"}` | Con OBS conectado: va a esa escena, muestra u oculta esa fuente, o silencia ese audio y lo activa |
| `/obs-clip`, `/obs-stream`, `/obs-record` | | Guarda un clip, empieza a transmitir o empieza a grabar. `/obs-stream-stop` y `/obs-record-stop` paran |
| `/visit-tiktok` | | Abre la página de TikTok en la computadora de la app. Mira [abajo](#cuando-tiktok-quiere-comprobar-que-hay-una-persona) |
| `/try-effect` | `{"overlay":"jar"}` | Mueve una vez el frasco (`jar`), los fuegos (`fireworks`) o los corazones (`hearts`), para verlo. Tiene que estar encendido |
| `/simulate` | `{"kind":"gift","gift":"Rose","count":3,"diamonds":3}` | Un evento de mentira, para probar. No suma en las cuentas |

`/simulate` admite `chat` (con `message`), `first` (el primer mensaje de alguien), `gift`, `likes`, `follow`, `share`, `join` y `subscription`. Un `chat` que
empieza por `!` ejecuta además el comando, como `!cancion` o `!puntos`, para probarlos sin un directo. La persona se llama
«Test», o lo que diga `who`, y tiene todos los roles.

Las órdenes sin datos también se pueden dar con el propio programa, por ejemplo desde un botón de Stream
Deck: `cenzontle-live --command skip`. Las de OBS, `button` y `profile-use` llevan un nombre: `--command "button Aplauso"`. Si la app tiene contraseña, se añade `--password` o se pone en la
variable `TTS_PASSWORD`. En AutoHotkey 2:

```
F8::Run("cenzontle-live.exe --command skip",, "Hide")
```

En PowerShell:

```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:8765/say -Headers @{'X-Panel'='1'} -Body '{"text":"¡Qué bien!"}'
```

### Cuando TikTok quiere comprobar que hay una persona

A veces TikTok solo da su cookie de visitante anónimo, `ttwid`, después de ver a una persona. Entonces `robot` es `true` en
`GET /panel`, y la app sigue intentando sola. Con permiso para todo, `POST /visit-tiktok` abre la página real de TikTok en una ventana pequeña, en la computadora donde
corre la app. Se cierra sola en cuanto hay cookie. Contesta al momento, sin esperarla. Solo se abre una a la vez.

Contesta 400 si no hay pantalla donde mostrar la página: un servidor, o un Linux sin Chrome,
Chromium, Edge ni Brave. `can_visit`, en `GET /config`, lo dice antes.

## Consultas

`GET /api`: la versión y cómo va todo. `host` es `null` si no sigue ninguno.

```json
{"api":1,"host":"test","live":true,"muted":false,"paused":false,"pending":0,"program":"cenzontle-live","stats":{"diamonds":110,"followers":2,"likes":30,"messages":6,"shares":0,"subscriptions":2,"viewers":117},"version":"1.0.0"}
```

`GET /state?m=…`: los datos de un overlay, en `data`. Para enterarte al momento usa `/events`; esto es
para preguntar de vez en cuando. Trae además `language`, el idioma del directo. Los valores de `m` que no están en esta lista
son de los overlays.

| `m` | `data` |
|---|---|
| `gifters`, `likes` | Los 5 primeros: `[{"nick":"Beto 🔥","photo":"https://…","value":30}]` |
| `points` | Los 5 primeros, o `null` si los puntos están apagados: `[{"id":"101","nick":"Beto 🔥","value":298}]` |
| `goals` | `[{"current":110,"goal":0,"helped":[],"what":"diamonds"},{"current":30,"goal":0,"helped":[],"what":"likes"},{"current":2,"goal":0,"helped":[],"what":"followers"}]` y, por cada regalo con meta, `{"current":4,"goal":50,"helped":[],"name":"Rosa","what":"gift"}`. `helped`: ya cumplida, los tres que más ayudaron. |
| `viewers` | `117` |
| `timer` | `{"remaining":3596802,"running":true}`, en milisegundos |
| `raffle` | `{"open":true,"participants":3,"left":2,"winner":"Ana","winners":["Ana"],"word":"yo"}`. `left`: quienes todavía pueden ganar. `winners`: los últimos |
| `poll` | `{"open":true,"options":[{"text":"Chess","votes":0},{"text":"Checkers","votes":1}],"question":"What do we play?","right":null,"t":55000}`. `right` es la posición de la respuesta correcta, desde 0. `t`: milisegundos que quedan, o `null` si no se cierra sola |
| `wheel` | `{"n":1,"nick":"Ana","options":["Sing","Dance"],"result":1,"t":5576}`. `result` es la posición en `options`, y `t` los milisegundos desde que empezó: se para en 5000. `null` si está quieta |
| `duel` | `{"open":true,"t":174396,"teams":[{"gift":"","members":4,"name":"Red","total":0},{"gift":"Rose","members":2,"name":"Blue","total":5}]}`. `t`: milisegundos que quedan. `null` si no hay |
| `auction` | `{"item":"A drawing","open":true,"t":114395,"top":[{"nick":"Ana","photo":"","value":5}]}`. `null` si no hay |
| `quiz` | `{"game":"number","open":true,"t":52000,"text":"","between":[21,69]}`. Al terminar la ronda trae `answer` y `winner`, vacío si nadie acertó. `null` si no hay |
| `throne` | Quien envió el mayor regalo: `{"diamonds":1000,"nick":"Ana","photo":"","text":"Galaxia","what":"biggest"}`, o `null` |
| `battle` | `{"open":true,"t":125000,"sides":[{"nick":"Me","points":12500,"ours":true},{"nick":"Rival","points":9800,"ours":false}],"helpers":["Ana","Beto"]}`. `t` es `null` si TikTok no dice cuánto falta, y `nick` va vacío si no se sabe. `null` si no hay |
| `credits` | `{"n":81250,"t":3000,"lasts":15300,"message":"","parts":[{"what":"gifts","names":["Ana","Beto"]}]}`. `t` y `lasts` en milisegundos. `message` va vacío si nadie escribió uno. `what`: `gifts`, `subscriptions`, `follows`, `shares` o `moderators`. `null` si no están en pantalla |
| `race` | `{"word":"corre","open":false,"runners":[{"nick":"Ana","photo":""},{"nick":"Beto","photo":""}],"order":[1,0],"t":3000,"finished":false}`. `order` es `null` hasta que empieza. `null` si no hay |
| `jar` | Los últimos regalos, hasta 120: `[{"n":7,"image":"https://…","diamonds":1}]`, o `null` si está apagado, igual que los dos siguientes |
| `fireworks` | `[{"n":8,"nick":"Ana","photo":"","image":"https://…","diamonds":1000}]` |
| `hearts` | `{"likes":120}` |
| `counters` | `[{"name":"Muertes","value":12}]` |
| `gifts` | Qué hace cada regalo y comando, según las reglas: `[{"cost":"","does":"Gira la ruleta","min":0,"name":"Rosa"}]`. `min`: diamantes desde los que se aplica; `cost`: su precio en puntos |

`GET /history`, solo con permiso para todo: los últimos 100 directos, el más nuevo primero. `start` y
`end` son hora Unix.

```json
[{"diamonds":110,"end":1798112741,"followers":2,"likes":30,"max_viewers":117,"messages":6,"shares":0,"start":1798112727,"subscriptions":2,"top_gifters":[{"nick":"Dani","value":110}],"top_likes":[{"nick":"Beto 🔥","value":30}],"username":"test"}]
```

`GET /config` y `GET /panel`, solo con permiso para todo, son del panel. Solo dos de sus campos están pensados para otros:
`can_visit` y `robot`, [explicados arriba](#cuando-tiktok-quiere-comprobar-que-hay-una-persona).

`GET /profiles`, solo con permiso para todo: `{"names":["Cantar"],"used":"Cantar","changed":false}`. Con `?name=Cantar`, lo que guarda ese.

`GET /points?q=ana&n=20`, solo con permiso para todo: las personas con puntos cuyo nick o @usuario contenga ese texto, o las que
más tienen si va vacío. `n` es cuántas, hasta 1000. `blocked` dice si esa persona está bloqueada.

## Webhooks

Al revés: la app avisa a tu programa. En el panel, Alertas › Agregar acción › Webhook, pon una dirección en una regla.
Recibe un `POST` con lo mismo que el evento, más `event` (igual que `kind`) y `value` (diamantes o likes).
`text` es la frase de la regla, y los likes llegan sumados al terminar la racha. Una meta llega con
`nick` vacío y `value` 0.

```json
{"blocked":false,"count":1,"diamonds":5,"event":"gift","gift":"Rose","gift_id":5655,"gift_text":"Rose","host":"test","id":"103","kind":"gift","nick":"Dani","photo":"","text":"Dani sent Rose!","username":"dani_3","value":5}
```

## Streamer.bot

Una regla puede ejecutar una de sus acciones. La acción recibe como argumentos lo mismo que un webhook, todo al primer
nivel: `nick` se lee allí como `%nick%`, y `roles.moderator` como `%roles_moderator%`. No se mandan `user` ni los otros que
Streamer.bot llena con otros servicios.

## Desde una página web

El navegador solo deja leer `/events`, `/state` y `/api`, nunca mandar órdenes, y solo si:

- la app no tiene contraseña y la página se abre desde `http://localhost` en la misma computadora
  (`python3 -m http.server` sirve; abrir el archivo con doble clic, no), o
- la app tiene contraseña y la dirección lleva `k`. Entonces la página puede estar en cualquier sitio.

## Errores

El código dice qué pasó y el cuerpo es una frase para mostrar, en texto plano.

| Código | |
|---|---|
| 400 | Falta un dato o no se entiende |
| 401 | Falta la contraseña o no es correcta. Tras 10 fallos hay que esperar un minuto |
| 403 | La clave de lectura no permite eso, o falta `X-Panel: 1` |
| 404, 405 | No existe, o no es `GET` ni `POST` |
| 409 | OBS no está conectado |
| 411 | El cuerpo llegó en trozos (`Transfer-Encoding: chunked`): hay que mandarlo con `Content-Length` |
| 413 | Más de 20 MB, o más de 1 KB sin contraseña o sin `X-Panel: 1` |
| 500 | No se pudo guardar en el disco |

## Límites

- 32 conexiones abiertas a la vez, contando los overlays de voz, el panel y `/events`. De más, se cierran sin
  respuesta: reintenta.
- Quien no lee a tiempo pierde eventos a partir de 200 en espera. Si falta un número en `id:`, es eso.
- Un webhook que no contesta retrasa a los siguientes; con 50 en espera, los demás se pierden.

## Qué no va a cambiar

Mientras `api` valga 1, lo que dice esta página sigue funcionando. Pueden aparecer campos y tipos de evento
nuevos: ignora los que no conozcas. Las rutas que no salen aquí son del panel y cambian sin aviso.

## Seguridad

- Quien tenga la `k` puede leer tu chat. No la enseñes en pantalla ni la publiques en una página.
- No abras el puerto a internet sin contraseña, y ponle HTTPS delante (Caddy, nginx o Cloudflare): sin él,
  la contraseña viaja sin cifrar.
- Con `--lan`, cualquiera de tu red puede leer los eventos.
