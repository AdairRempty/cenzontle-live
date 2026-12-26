# Alojar el servicio web

[English](../HOSTING.md)

Para usar la app desde cualquier celular, en tu propio dominio. Usa menos de 10 MB de RAM, y de 100 a 190 más mientras
lee con una voz natural: sirve el servidor más barato. Haz antes un directo de prueba: no está comprobado cómo responde
TikTok a cada proveedor.

**Para tus propios directos, es mejor en casa.** La computadora con la que transmites ya está encendida, no cuesta nada más y
tiene pantalla, así que puedes contestarle a TikTok cuando quiere comprobar que hay una persona.

## En casa, y desde cualquier sitio

La app corre en tu computadora con contraseña, y un túnel gratuito le da una dirección con HTTPS. No se abre ningún puerto en
el módem:

```
cenzontle-live --password "una contraseña larga"
```

Si otras personas tienen cuenta en esa computadora, usa mejor la variable `TTS_PASSWORD`: ahí no pueden verla.

- **Solo para ti:** [Tailscale](https://tailscale.com/docs/features/tailscale-serve) en la computadora y en el celular, y
  luego `tailscale serve 8765`. Nadie más puede llegar a esa dirección.
- **Con tu dominio:** un [túnel de Cloudflare](https://developers.cloudflare.com/tunnel/) hacia `http://localhost:8765`. No
  sus «quick tunnels»: son solo para pruebas y cortan los eventos en vivo.

## En un servidor con tu dominio

Necesitas un servidor Linux con [Docker](https://docs.docker.com/engine/install/), los puertos 80 y 443 abiertos y un
dominio (registro A) que apunte a él:

```bash
mkdir tts && cd tts
curl -O https://raw.githubusercontent.com/AdairRempty/cenzontle-live/main/compose.yml
curl -o .env https://raw.githubusercontent.com/AdairRempty/cenzontle-live/main/.env.example
nano .env                # tu dominio y tu contraseña
docker compose up -d     # el certificado HTTPS se pide solo
```

Para actualizar: `docker compose pull && docker compose up -d`.

## Si no conecta con TikTok

A veces TikTok quiere comprobar que hay una persona antes de dejar entrar a un visitante. En tu computadora o celular la app
puede mostrar su página, pero un servidor no tiene pantalla: solo sigue intentando, como mucho cada minuto, y recuerda el
permiso cuando lo consigue. Si no lo logra, puede que TikTok no confíe en la red de ese proveedor. La salida es
abrir la app [en casa](#en-casa-y-desde-cualquier-sitio).

## Sin Docker

Detrás de cualquier proxy con HTTPS en la misma máquina, como Caddy. Si el proxy está en otra, pon `TTS_BEHIND_PROXY=1` y que
nadie más pueda llegar a la app. Sin él, la contraseña viaja a la vista:

```
TTS_PASSWORD='una contraseña larga' ./cenzontle-live --server --bind 127.0.0.1
```

En un servidor la app no maneja programas de la computadora: ni OBS, ni VTube Studio, ni Minecraft, ni Streamer.bot,
ni teclas. Los webhooks tienen que empezar por `https://`.

## Sin servidor propio

También sirven los servicios que ejecutan imágenes de contenedor, con `ghcr.io/adairrempty/cenzontle-live`. Piden las
variables `TTS_PASSWORD` y `TTS_BEHIND_PROXY=1` y, para guardar ajustes y voces, un volumen en `/data`.

| | [Render](https://render.com/docs/free), plan gratuito | [Railway](https://docs.railway.com/reference/pricing/plans), 5 USD al mes |
|---|---|---|
| Se apaga | Tras 15 minutos sin visitas. Con el celular o un overlay abierto, no | No |
| Guarda ajustes y voces | No: se pierden al apagarse | Sí, con un volumen en `/data` y la variable `RAILWAY_RUN_UID=0` |
