# Conectar tu Spotify

[English](../SPOTIFY.md)

Para que las canciones que pide tu público entren en tu propia cola. Toma unos cinco minutos y se hace una sola vez.
Necesitas **Spotify Premium**. Sin Spotify, la sección Canciones funciona igual, como una lista que marcas a mano.

> La app es solo un control remoto: no reproduce ni transmite nada. Spotify es para uso personal y no da derecho a
> transmitir su música. **Escúchala con audífonos y deja su sonido fuera del directo.** Lee las
> [condiciones](CONDICIONES.md).

## Por qué creas una app tuya

Spotify pide a cada programa una identificación, el «Client ID». Con uno propio no dependes del límite de nadie, y
ningún servidor nuestro ve lo que escuchas. No es una contraseña, pero tampoco hace falta compartirlo.

## 1. Créala

Entra en [developer.spotify.com/dashboard](https://developer.spotify.com/dashboard) con tu cuenta de siempre. La página
está en inglés. Pulsa **Create app** (1):

![La página principal, con el botón Create app marcado](../spotify-dashboard.webp)

Llena el formulario:

<img src="../spotify-create.webp" width="560" alt="El formulario Create app: nombre, descripción, Redirect URI, Add, la casilla de las condiciones y Save">

1. **App name:** el nombre que quieras, por ejemplo «Cenzontle Live».
2. **App description:** cualquier frase. **Website** se deja vacío.
3. **Redirect URI:** pega la dirección que sale en Cenzontle Live, en **Canciones** › **Spotify**. Normalmente es esta:

   ```
   http://127.0.0.1:8765/spotify
   ```

4. Pulsa **Add**. La dirección tiene que quedar en la lista.
5. Lee las condiciones de Spotify y, si estás de acuerdo, marca la casilla.
6. Pulsa **Save**. Si pregunta qué API vas a usar, elige **Web API**.

## 2. Conéctala

1. En la página que sale al guardar, copia el **Client ID** con este botón. El «Client secret» no hace falta: no lo copies ni se lo
   enseñes a nadie.

![La página de tu app en Spotify, con el botón para copiar el Client ID](../spotify-id.webp)

<img src="spotify.webp" width="400" alt="La parte de Spotify en Canciones: la dirección, el Client ID y el botón para conectar">

2. En Cenzontle Live, abre **Canciones**, activa las peticiones y pégalo en **Pega aquí su Client ID**.
3. Lee las condiciones, marca la casilla y pulsa **Conectar Spotify**.
4. Se abre Spotify. Pulsa **Aceptar** y listo.

Para probarlo, pon algo en Spotify, escribe una canción en **Canciones** y agrégala.

## Corregir la dirección

Si Spotify dice `redirect_uri: Not matching configuration`, la dirección falta o no es idéntica:

1. En el [Dashboard](https://developer.spotify.com/dashboard), abre tu app, baja hasta **App details** y pulsa **Edit**.
2. En **Redirect URIs**, pega la que copia el botón de **Canciones**, pulsa **Add** y guarda.

![App details, con el botón Edit y Redirect URIs marcados](../spotify-edit.webp)

## Si algo falla

| Lo que ves | Qué hacer |
|---|---|
| `redirect_uri: Not matching configuration` | La dirección falta en tu app de Spotify o no es idéntica. No sirve con `localhost`, con `https` ni con una `/` al final. [Corrígela así](#corregir-la-dirección) |
| `INVALID_CLIENT` | El Client ID está incompleto o es de una app que borraste. Cópialo otra vez |
| Se conecta, pero no entra ninguna canción | Spotify tiene que estar abierto y sonando en algún dispositivo |
| La cuenta que suena es otra | Agrégala en **User Management**, en tu app de Spotify |
| Dejó de funcionar después de meses | El permiso dura 6 meses. Vuelve a conectar |
| Abriste Cenzontle Live con otro puerto | La dirección cambia con él: copia la nueva desde **Canciones** y agrégala también |
| La alojas en un servidor | Spotify exige HTTPS: abre el panel por tu dominio y copia la dirección que muestra |

## Retirar el permiso

Pulsa **Desconectar Spotify** en la app, o quítalo en [spotify.com/account/apps](https://www.spotify.com/account/apps).
El permiso se guarda solo en la computadora donde corre la app.
