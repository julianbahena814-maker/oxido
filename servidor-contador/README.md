# Servidorcito contador de Óxido

Proxy chiquito (Cloudflare Worker, gratis) entre la app y CounterAPI.
La app **no** trae el token de CounterAPI: le habla a este servidorcito
y él, que guarda el token como secreto, suma en CounterAPI. Así el
código publicado en GitHub no expone el token y nadie puede inflar o
borrar contadores con él.

## Qué hace

- `POST /instalacion` — suma 1 instalación, devuelve `{"total":N}`.
- `GET /instalaciones` — lee el total de instalaciones.
- `POST /juego?semana=2026-w52&consola=nes&juego=tetris` — suma 1 a
  ese juego de esa semana (solo nombres, sin usuario).

Valida semana ISO y slugs ASCII con límites de tamaño, exige la
cabecera `X-Oxido: 1` (filtro básico de bots, no es un secreto) y
responde JSON chico. Sin CORS: la app es nativa, no un navegador.

## Desplegarlo (una sola vez, gratis)

1. Crear cuenta gratis en <https://dash.cloudflare.com/sign-up> y
   verificar el correo.
2. Instalar wrangler (la herramienta de Cloudflare):
   `npm install -g wrangler` — o usar `npx wrangler` en cada comando.
3. Desde esta carpeta, iniciar sesión: `wrangler login`
   (abre el navegador y pide autorizar).
4. Poner los secretos (pide el valor y lo guarda cifrado en
   Cloudflare; nunca quedan en el código ni en GitHub):

   ```
   wrangler secret put COUNTERAPI_WORKSPACE
   wrangler secret put COUNTERAPI_TOKEN
   ```

   El workspace es el de tu cuenta de CounterAPI (por ejemplo
   `oxido`) y el token el que ya tienes en tu `contador.txt`.
   No pegues el token en chats, fotos ni commits.
5. Desplegar: `wrangler deploy`
6. Al terminar imprime la URL, algo como
   `https://oxido-contador.<tu-cuenta>.workers.dev`.
   Esa URL se pega en la app: en `src/contador.rs`, constante
   `URL_SERVIDOR`, o sin recompilar en `config.txt` de la carpeta
   de datos con la línea `contador_url=https://...`.

Con la URL puesta, la app usa el servidorcito y ya no necesita
`contador.txt`; sin URL, sigue como hoy con `contador.txt`.

## Anti-abuso extra (opcional, gratis)

En el dashboard de Cloudflare, tu Worker → Settings → Rate limiting:
una regla por IP (por ejemplo 60 peticiones por minuto) frena a quien
quiera inflar números a mano. El conteo sigue siendo aproximado: quien
conozca la URL puede sumar instalaciones falsas, pero ya no tiene el
token para borrar o alterar contadores.

## Probarlo

```
curl -H "X-Oxido: 1" https://oxido-contador.<tu-cuenta>.workers.dev/instalaciones
```

Debe responder `{"total":N}`.
