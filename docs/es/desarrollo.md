# Contribuir

[English](../../CONTRIBUTING.md)

Las ideas, los avisos de errores y los cambios son bienvenidos. Una regla va antes que las demás: **la app tiene que seguir
siendo diminuta**. Una función entra si no sube la RAM ni la CPU de quien no la usa.

## Formas de ayudar

Casi ninguna pide saber programar ni instalar nada. Para cambiar un archivo, ábrelo en GitHub y pulsa el lápiz: hace tu copia y la
propuesta por ti.

| Quieres | Cómo |
|---|---|
| Preguntar, o ayudar a otros | Entra al [Discord](https://discord.gg/PAfVr9MV6a) |
| Avisar de algo que falla | [Llena el formulario](https://github.com/AdairRempty/cenzontle-live/issues/new?template=bug.yml): qué hiciste, qué pasó y en qué sistema |
| Proponer una función | [Cuéntanos la idea](https://github.com/AdairRempty/cenzontle-live/issues/new?template=idea.yml) y para qué la usarías. No tienes que hacerla tú |
| Corregir una traducción o una errata | Los textos de la app están en [`src/web/languages`](../../src/web/languages), y las guías, en [`docs`](..) |
| Traducir la app a tu idioma | Copia [`pt.json`](../../src/web/languages/pt.json) y traduce lo de la derecha de cada línea: mira [Agregar cosas](#agregar-cosas) |
| Corregir el nombre de un regalo | [`src/gifts_es.tsv`](../../src/gifts_es.tsv), en español |
| Corregir cómo suena un nombre en otro alfabeto | [Dinos](https://github.com/AdairRempty/cenzontle-live/issues/new?template=bug.yml) cómo se escribe y cómo se dice |
| Probar las versiones de prueba | Descarga la pre-release en el [README](README.md) y cuéntanos cómo te fue en un directo real |
| Arreglar un error o hacer una función | Sigue leyendo |

Tu nombre queda en la historia del proyecto con tu cambio, que sale con la licencia del proyecto, la
[GNU GPL, versión 3 o posterior](../../LICENSE).

## Cómo entra un cambio

Cualquiera puede proponer un cambio. **Nada entra hasta que lo revisa quien lleva el proyecto,
[@AdairRempty](https://github.com/AdairRempty)**, por pequeño que sea.

1. Si es grande o cambia cómo funciona algo, abre antes un [aviso](https://github.com/AdairRempty/cenzontle-live/issues), para
   que nadie trabaje en balde. Para arreglar algo pequeño, pasa directo al siguiente paso.
2. Haz tu propia copia con **Fork**, y en ella una rama con un solo cambio.
3. Pruébalo como se explica [abajo](#pruebas) y abre un **pull request**. El formulario pide lo necesario.
4. GitHub lo prueba en Windows, Linux y Android. La primera vez que contribuyes, quien lleva el proyecto tiene que permitir
   que empiece.
5. Quien lleva el proyecto lo revisa. Puede pedir cambios, o decir que no si no encaja: no es nada personal.
6. Con la aprobación y las pruebas en verde, quien lleva el proyecto lo fusiona, como un solo commit con tu nombre. Sale en
   la siguiente versión.

Puedes escribir en español o en inglés. Puedes usar una IA, pero respondes por lo que mandas: entiéndelo y pruébalo. Trata
bien a los demás: hay un [código de conducta](CONDUCTA.md).

**Un problema de seguridad** no se cuenta en público: mira [SEGURIDAD.md](SEGURIDAD.md).

## Compilar

Con [Rust](https://rustup.rs): `cargo build --release`. En Linux hacen falta además `libssl-dev` y `pkg-config`. La app de
Android se compila con `android/build.sh`, que dice qué le falta.

## Probar sin un directo

```
python3 tests/fake_tiktok.py
TTS_TEST_SERVER=127.0.0.1:9000 cenzontle-live prueba
```

La primera línea se queda abierta: usa otra terminal para la segunda. El directo de `apagado` nunca empieza, y el de `short`
termina a los pocos segundos. Con `python3 tests/fake_tiktok.py 9000 2 demo robot`, TikTok pide antes su comprobación. Para
Spotify, `python3 tests/fake_spotify.py` y `TTS_TEST_SPOTIFY=127.0.0.1:9001`. `fake_twitch.py`, `fake_youtube.py` y `fake_kick.py` van
con `TTS_TEST_TWITCH`, `TTS_TEST_YOUTUBE` y `TTS_TEST_KICK`. Para probar 40 segundos un chat de verdad:
`TRY=twitch:canal cargo test --lib try_a_real_one -- --ignored --nocapture`.

En PowerShell: `$env:TTS_TEST_SERVER="127.0.0.1:9000"` antes de abrir la app.

## Pruebas

| Prueba | Qué comprueba |
|---|---|
| `cargo test` | La lógica: regalos, frases, colas, protocolo, reglas, dinámicas, idiomas |
| `python3 tests/smoke.py <programa>` | La app entera contra el directo de mentira, su RAM, y que exista la API documentada |
| `python3 tests/security.py <programa>` | Contraseñas, inyecciones, páginas ajenas, direcciones internas, y Streamer.bot contra `fake_streamerbot.py` |
| `python3 tests/songs.py <programa>` | Las canciones, contra un TikTok y un Spotify de mentira |
| `python3 tests/sounds.py <programa>` | Qué tan fuerte suenan las alertas, aparte de la voz |
| `python3 tests/platforms.py <programa>` | Los chats de Twitch, YouTube y Kick junto a un directo de TikTok, todos de mentira, y que lo apagado no deje nada en marcha |
| `python3 tests/obs.py <programa>` | El control de OBS, contra `fake_obs.py` |
| `python3 tests/visit.py [programa]` | TikTok quiere comprobar que hay una persona: su ventana se abre, da la cookie y no deja nada. En Linux necesita Chrome |
| `python3 tests/load.py <programa>` | Un directo enorme: 300,000 eventos en 30 segundos de 200,000 personas, con límites de RAM y CPU. Solo en Linux |
| `node tests/pages.js [programa]` | Todas las páginas en un navegador, en los dos idiomas. Necesita Playwright |
| `node tests/controls.js [programa]` | Cada control del panel, y cada overlay en el principal con cajas de varios tamaños, buscando errores. Necesita Playwright |
| `node tests/accessibility.js [programa]` | Lo que estorba a personas con discapacidad, en todas las páginas. Necesita Playwright y axe-core |
| `bash tests/container.sh` | La imagen del contenedor, sola y con HTTPS |
| `python3 android/test.py [apk]` | La app de Android en un emulador |
| `node tests/screenshots.js` | Hace otra vez las imágenes del README y las guías |
| `node tests/help-pictures.js` | Después de esa: deja copias pequeñas en la ayuda de la app |

`python3 tools/icon.py` dibuja otra vez el icono para cada sistema.

Todas menos la de carga y la de las imágenes corren solas en GitHub con cada cambio, en Windows, Linux x64 y Linux ARM, junto
con el formato, `clippy`, la documentación del código y la lista de licencias. OBS, las páginas y el contenedor se prueban
solo en Linux.

Antes de mandar un cambio:

```
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

Si cambian las dependencias, `python3 tools/licenses.py` hace otra vez `THIRD-PARTY-LICENSES.txt`.

## Estilo

- El código, los comentarios y los commits, en inglés. Los comentarios dicen **por qué**, o lo que no se ve en el código.
- Cada módulo empieza con un `//!` que dice para qué sirve; lo público que no es obvio lleva un `///`.
  `cargo doc --document-private-items --open` lo muestra todo junto.
- Sin motor asíncrono, sin framework en las páginas, sin dependencias para lo que cabe en unas líneas.
- Todo lo que crece con el público tiene un límite con nombre (`MAX_…`).
- Lo que la gente escribe en el chat es hostil hasta que se demuestre lo contrario: en las páginas entra con `textContent`.
- Poco texto en pantalla. Las explicaciones van en la ayuda, en todos los idiomas.

## Agregar cosas

- **Un idioma sin compilar nada:** pon su archivo JSON, como `fr.json`, en la carpeta `languages` dentro de la
  [carpeta de ajustes](ARQUITECTURA.md#7-despliegue). Va antes que el que trae la app. Es la forma más fácil de probarlo.
- **Un idioma:** copia `src/web/languages/pt.json` con su código como nombre, tradúcelo y agrégalo a `BUILT_IN`, en
  `src/languages.rs`. Las pruebas dicen qué falta. Sin el grupo `texts`, solo lo habla el directo y los menús quedan en inglés.
- **Nombres de regalos:** `src/gifts_es.tsv` en español: nombre original, uno con su artículo, y varios. Para otro idioma,
  agrega su tabla en `table`, en `src/gifts.rs`.
- **Cómo suenan los caracteres chinos y japoneses:** `tools/characters.py` hace `src/pinyin.txt` y `src/kanji.txt`; los demás
  alfabetos están en `src/phonetics.rs`.
- **Una versión ligera de una voz:** `tools/quantize.py` la hace y escribe la línea para `src/voices.tsv`.
- **Una palabra a la moderación, u otro idioma:** `src/web/languages/`. Español e inglés están en su propio archivo y los demás en
  `word-lists.json`; al cambiar ese, `python3 tools/word_lists.py` lo prepara y dice qué palabras normales bloquearía.
- **Qué permite la licencia de una voz:** `src/licenses.tsv`, con la fuente.
- **Un overlay:** sus datos en `State::public`, su dibujo en `paint`, en `src/web/overlay.html`, y su nombre en `OVERLAYS`, en
  `src/web/panel.html`.

Los textos de la app se escriben en inglés y se traducen en `src/web/languages/es.json`: si falta alguno, las pruebas lo dicen.

## Publicar una versión

Para quien mantiene el proyecto:

La próxima versión se hace en una rama con su número, por ejemplo `1.2.0`, con todo y documentos. Sus versiones de prueba salen de
ahí, así que `main` siempre explica la versión que descarga todo el mundo. Cuando una de prueba está lista para ser la definitiva, la
rama entera pasa a `main` de una vez.

1. Escribe qué cambió en `CHANGELOG.md` y en `docs/es/CAMBIOS.md`, cambia `version` en `Cargo.toml` y ejecuta
   `cargo check`, que actualiza `Cargo.lock`. Si es una versión de prueba, ponla junto a la estable en la tabla de descargas
   de los dos README; en la final, quita esa columna. Una prueba lo comprueba.
2. Ensaya: Actions > Release > Run workflow. Compila y prueba todo igual, sin publicar.
3. Sube el cambio y una etiqueta con la misma versión y una `v` delante, como `v0.3.0`. Al terminar deja en Releases un
   borrador, que solo ves tú, con los programas, la app de Android, la imagen del contenedor y `SHA256SUMS.txt`. Se publica exactamente lo que se probó. Una
   versión `0.3.0-rc.1` queda marcada como de prueba y no sustituye a la última. Las de prueba terminan siempre en `-rc.` y un
   número: son las únicas que busca la app.
4. Descarga `SHA256SUMS.txt` del borrador. En tu computadora, `python tools/sign.py 0.3.0` lo firma y deja `SHA256SUMS.sig`.
5. Edita el borrador, agrega `SHA256SUMS.sig` a sus archivos y pulsa **Publish release**. Tiene que ser en ese orden: una versión
   publicada ya no se puede cambiar. Sin la firma, la app solo ofrece descargar esa versión a mano.

La clave para firmar se hace una vez, con `python tools/sign.py --new-key`, y nunca sale de tu computadora: no la tienen ni el
repositorio ni GitHub, así que quien entre en ellos no puede actualizarle nada a nadie. Su mitad pública va en `KEY`, en
`src/updates.rs`. Guarda aparte una copia del archivo y su contraseña: si se pierden, todos tendrán que descargar a mano la
versión siguiente.

Para Microsoft Store, cada ejecución en GitHub deja un paquete `microsoft-store` sin firmar, hecho por `windows/package.ps1` y
ya probado ahí: súbelo en Partner Center y la tienda lo firma. Acepta versiones desde la 1.0. Quién lo publica va en las
variables del repositorio `STORE_NAME`, `STORE_PUBLISHER` y `STORE_PUBLISHER_NAME`, tal como las da Partner Center; sin ellas,
el paquete es solo para probar.

La app de Android se firma con una clave guardada en dos secretos del repositorio, `ANDROID_KEY_BASE64` (un archivo PKCS12 cuya
clave se llama `app`) y `ANDROID_KEY_PASSWORD`. Si se pierde, nadie que tenga la app podrá actualizarla. Cada copia del
proyecto (fork) necesita una propia.

Cómo funciona por dentro está en [ARQUITECTURA.md](ARQUITECTURA.md).

Al mandar un cambio aceptas que se publique con la [licencia](../../LICENSE) del proyecto.
