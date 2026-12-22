# Contador anónimo de usuarios

Óxido puede contar cuánta gente lo usa sin saber quién es nadie.
Es **automático, sin preguntar**, y se puede apagar en el menú
**Nube (U)**. Al abrir manda **una sola petición en su vida** (una
por instalación) que suma 1 a un contador en línea. Además, una vez
por semana manda solo el **nombre de los juegos jugados esa semana**
(un contador por juego y semana, por ejemplo
`juego-2026-w52-nes-tetris`), para saber qué se juega. No se manda
nombre de usuario, correo ni ningún identificador. El servidor del
contador ve la IP de la petición, como cualquier página web, y nada
más. Apagando el contador en **Nube (U)** no se anota ni se manda
nada, ni instalaciones ni juegos.

## Activarlo (una sola vez, gratis)

El contador vive en [CounterAPI](https://counterapi.dev), gratis.
Hace falta la cuenta del dueño del proyecto:

1. Crear cuenta en <https://counterapi.dev/signup> y verificar el correo.
2. En el dashboard, crear un **workspace** (por ejemplo `oxido`).
3. Generar un **token** con permisos de lectura y escritura.
4. Crear el archivo `contador.txt` junto a la app (carpeta de datos)
   con:

   ```
   workspace=oxido
   token=TU_TOKEN
   ```

   Ese archivo está en `.gitignore`: no se sube al repo.

5. Abrir Óxido: se cuenta solo. En el menú **Nube (U)** se ve el
   total de usuarios contados y ahí se puede apagar.

Sin ese archivo el contador no manda nada y el menú avisa que falta
activarlo.

## Juegos de la semana

Al jugar se anota localmente en `juegos-semana.txt` (carpeta de
datos): semana ISO, consola y archivo, sin duplicados. Al abrir
Óxido se mandan en segundo plano los juegos de las semanas ya
terminadas y se borran del archivo; si falla la red se reintenta en
la siguiente apertura, sin bloquear la app. El corte de semana se
calcula en UTC, así que puede correrse unas horas según la zona
horaria. Es un conteo aproximado de qué se juega cada semana, no un
registro de quién juega qué: no hay forma de ligar un juego a una
persona.

## Token publicado en la app

El workspace y el token van publicados en la app (constantes
`WORKSPACE_PUBLICADO` y `TOKEN_PUBLICADO` en `src/contador.rs`),
para que las copias de otra gente cuenten instalaciones y juegos
semanales sin crear cuenta ni pegar ningún archivo. El conteo es
**aproximado**: quien extraiga el token del código o del binario
puede inflar los números, así que es una referencia de uso, no una
auditoría. Las descargas de GitHub Releases también cuentan
descargas sin ningún rastreo, como referencia cruzada.

Como opción futura queda el servidorcito contador
(`servidor-contador/`, un Cloudflare Worker gratis que guarda
workspace y token como secretos): si algún día se despliega, se
pone su URL en la constante `URL_SERVIDOR` de `src/contador.rs`
o como línea `contador_url=https://...` en `config.txt`, y la app
suma por ahí sin usar el token publicado. Pasos exactos en
`servidor-contador/README.md`.
