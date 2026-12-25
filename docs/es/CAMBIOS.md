# Cambios

[English](../../CHANGELOG.md)

El formato sigue [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) y las versiones, el
[versionado semántico](https://semver.org).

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
