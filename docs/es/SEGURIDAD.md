# Seguridad

[English](../../SECURITY.md)

## Avisar de un problema

No abras un issue público. Usa **Security › Report a vulnerability** en este repositorio. Di qué versión usas, cómo se
reproduce y qué se puede conseguir con ello. Solo se corrige la última versión.

## De qué protege la app

| Riesgo | Qué hace |
|---|---|
| El chat escribe HTML o scripts | Todo entra en las páginas como texto, nunca como HTML |
| Otra página web manda órdenes a la app | Las órdenes necesitan la cabecera `X-Panel`, que los navegadores no dejan enviar a otros sitios, y se revisa la dirección pedida |
| Alguien de la red abre el panel | De entrada solo escucha en la misma computadora. Con `--lan`, los demás solo pueden leer |
| Alguien adivina la contraseña | Al menos 8 caracteres, y un minuto de espera tras 10 fallos desde la misma red. A un proxy se le cree por quién habla solo si está en la misma computadora, o con `TTS_BEHIND_PROXY=1` |
| Alguien del wifi usa el control remoto | Está apagado hasta que lo activas, en otro puerto que solo contesta con su código al azar: 8 letras y cifras, con el mismo límite de intentos. Solo la propia computadora puede activarlo, apagarlo o cambiar el código, y eso saca a todos |
| Se ve el enlace de un overlay en el directo | Su clave solo permite leer, y «Cambiar enlaces» la deja inservible |
| Las reglas llegan a la red interna de un servidor | Con `--server`, los webhooks tienen que ser HTTPS, con un certificado válido, y no hay teclas, Minecraft, Streamer.bot ni VTube Studio |
| El chat manda comandos a Minecraft | Lo que escribe la gente pierde todos los símbolos que significan algo para el juego |
| El chat elige qué hace Streamer.bot | La acción es siempre la escrita en la regla. Lo que escribe la gente llega como argumento, tal cual: cuidado con las acciones que lo usen para abrir programas o direcciones |
| Un regalo con un número enorme, o una avalancha de mensajes | Cada lista, cola y tamaño tiene un límite |
| Alguien lee muy despacio para bloquear la app | Quien no recibe la respuesta al momento espera aparte de los demás |
| Alguien llega al navegador por la ventana de TikTok | Esa ventana tiene un perfil temporal, vacío, que se borra después. Está más abajo |
| Cambian una voz o su motor por el camino | Se descargan por HTTPS y se comparan con el SHA-256 escrito en la app |

`tests/security.py` ataca el programa terminado en cada cambio, y `cargo test` comprueba lo demás, también con miles de mensajes
rotos de cada plataforma. Las bibliotecas que usa se comparan cada vez con la lista pública de fallos conocidos.

## La ventana de TikTok

A veces TikTok quiere comprobar que hay una persona. Entonces la app ofrece abrir la página real de TikTok en una ventana
pequeña:

- Se abre solo si la persona lo pide, nunca sola.
- **Nadie tiene que iniciar sesión.** La app solo lee `ttwid`, la cookie que TikTok da a cualquier visitante anónimo. No es
  una sesión ni da acceso a ninguna cuenta.
- Usa un perfil propio, aparte del navegador del usuario. Se borra al cerrar la ventana.
- En Linux la app habla con ese navegador por un canal al que no llega ningún otro programa, y solo se queda con una cookie
  de `tiktok.com`.
- Si la app se cierra, la ventana se cierra con ella.
- El valor se revisa antes de guardarlo: va en una cabecera, y no puede colarse nada raro.

Quien decide si da la cookie es TikTok, y puede que sus reglas no permitan usarla para leer un directo desde un programa.

## Versiones nuevas

Al abrirse, la app le pregunta una vez a GitHub la dirección de la última versión. No manda nada de ti ni de tu directo; como
cualquier página web, GitHub ve tu dirección IP. Se apaga en **Ajustes** › **Actualizaciones**.

Solo se cambia a sí misma si pulsas **Actualizar**, en Windows y Linux. Un actualizador es una puerta a todas las computadoras que
tienen la app, así que este no confía en nada que venga de internet, ni siquiera de GitHub:

- Cada versión lleva una lista con la huella de cada archivo, firmada (Ed25519) con una clave que no está en GitHub: está en la
  computadora de su autor, detrás de una contraseña. La app lleva la mitad pública. Sin una firma válida, el botón ni se ofrece.
- La lista firmada dice de qué versión es: una vieja no puede pasar por nueva, y la app nunca vuelve atrás.
- El archivo se compara con la lista en memoria, antes de descomprimirlo o ejecutarlo, y otra vez ya en su lugar.
- Tiene que abrir y decir que es esa versión. Si algo falla, la que tenías se queda o regresa.
- No se hace durante un directo, desde otro dispositivo, en una carpeta donde escriban otros usuarios ni en un servidor.

Si alguien robara esa clave, una versión falsa podría pasar por buena. Si notas algo raro, repórtalo como se explica arriba.

## De qué no protege

- Los programas que ya corren en tu computadora con tu usuario pueden usar la app: también pueden leer tus archivos.
- Sin HTTPS delante, la contraseña y el código del control remoto viajan sin cifrar. En internet, usa siempre un proxy, y el control
  remoto solo en un wifi de confianza.
- El CSS propio y las reglas se dan por buenos: recupera solo copias tuyas.
- «Pulsar teclas» escribe en la ventana que esté delante.

## Qué guarda

Solo en tu dispositivo: ajustes, historial, puntos (número, @usuario, nick y total) y los archivos que subas. Las contraseñas de OBS,
Minecraft y Streamer.bot y los permisos de Spotify y VTube Studio están en archivos aparte, que en Linux solo puede leer tu usuario y que
nunca van en la copia de seguridad. Tampoco van las direcciones de tus webhooks, la cookie de visitante de TikTok ni el secreto del que salen los enlaces de
los overlays. Dónde está cada archivo: [ARQUITECTURA.md](ARQUITECTURA.md#7-despliegue). La app nunca pide tu contraseña de
TikTok ni tu clave de transmisión.
