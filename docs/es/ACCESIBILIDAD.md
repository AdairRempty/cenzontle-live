# Accesibilidad

[English](../../ACCESSIBILITY.md)

Cenzontle Live empezó leyendo un chat con las voces de accesibilidad de Windows. Queremos que cualquiera pueda preparar y llevar su directo
con ella, también con un lector de pantalla, solo con el teclado o con baja visión. La meta es
[WCAG 2.2](https://www.w3.org/TR/WCAG22/), nivel AA.

## Qué hay

- **Teclado:** todo el panel se puede usar con él, y siempre se marca dónde estás. Lo que se mueve arrastrando también se
  mueve con las flechas, con botones o escribiendo su lugar.
- **Lectores de pantalla:** los botones, campos y dibujos tienen nombre, y los avisos importantes se anuncian. Los mensajes nuevos del chat
  no, porque la app ya los lee en voz alta.
- **Ver:** las letras tienen contraste suficiente, las páginas se agrandan con el zoom del navegador y nada se dice solo con el color.
- **Oír:** el overlay **Subtítulos** escribe lo que dice la voz.
- **Movimiento:** la vista del celular quita sus animaciones si tu sistema pide menos movimiento.
- **Entender:** frases cortas, en español e inglés, con un [manual paso a paso](MANUAL.md) que describe sus imágenes.

## Dónde se comprueba

| | |
|---|---|
| En cada cambio | Cada página del panel, la vista del celular y la ayuda, en los dos idiomas, con [axe](https://github.com/dequelabs/axe-core) en Chromium: `tests/accessibility.js` |
| Hecha para | La ventana de la app en Windows, Android 6 o posterior, y un Chrome, Edge o Firefox al día |

Una revisión automática solo encuentra parte de los problemas.

## Qué sabemos que falta

- No se ha probado a fondo con NVDA, Narrador, TalkBack ni otros lectores de pantalla. **Si usas uno, tu opinión vale mucho.**
- Los overlays se mueven, y no siguen la petición del sistema de menos movimiento: los dibuja el programa de transmisión. Los fuegos
  artificiales pueden molestar a personas sensibles a los destellos. Están apagados hasta que los agregas.
- Los colores que eliges para tus overlays son tuyos: la app avisa si se ven poco, pero no te lo impide.
- La página de TikTok, cuando quiere comprobar que hay una persona, no depende de nosotros.

## Si algo te lo impide

[Cuéntanoslo](https://github.com/AdairRempty/cenzontle-live/issues/new?template=bug.yml), en español o en inglés: qué querías hacer, qué
pasó y qué usas, como tu lector de pantalla o tu navegador. No hace falta saber la causa. Lo que impide usar la app a alguien se arregla
antes que las funciones nuevas.
