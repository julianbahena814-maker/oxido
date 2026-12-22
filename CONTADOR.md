# Contador anónimo de usuarios

Óxido puede contar cuánta gente lo usa sin saber quién es nadie.
Es **automático, sin preguntar**, y se puede apagar en el menú
**Nube (U)**. Al abrir manda **una sola petición en su vida** (una
por instalación) que suma 1 a un contador en línea. No se manda nombre, correo, juegos ni ningún
identificador. El servidor del contador ve la IP de la petición,
como cualquier página web, y nada más.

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

## Antes de publicar

Para que cuente en las copias de otra gente, el workspace y el token
tienen que viajar con la app: rellenar `WORKSPACE_PUBLICADO` y
`TOKEN_PUBLICADO` en `src/contador.rs` o enviar `contador.txt` con el
instalador. Ojo: quien tenga el token puede inflar el número, así
que es una cuenta aproximada de instalaciones que aceptaron contarse,
no una auditoría. Las descargas de GitHub Releases también cuentan
descargas sin ningún rastreo, como referencia cruzada.
