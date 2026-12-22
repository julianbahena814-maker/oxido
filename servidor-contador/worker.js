// Servidorcito contador de Oxido (Cloudflare Worker, sin dependencias).
//
// La app NO trae el token de CounterAPI: le habla a este Worker y el
// Worker, que guarda workspace y token como secretos, suma en
// CounterAPI. Asi el codigo publicado en GitHub no expone el token.
//
// Endpoints (respuestas JSON chicas):
//   POST /instalacion   suma 1 instalacion, devuelve {"total":N}
//   GET  /instalaciones lee el total, devuelve {"total":N}
//   POST /juego?semana=2026-w52&consola=nes&juego=tetris
//                       suma 1 a ese juego de esa semana
//
// Secretos del Worker (wrangler secret put, nunca en el codigo):
//   COUNTERAPI_WORKSPACE, COUNTERAPI_TOKEN
//
// Anti-abuso basico: solo metodos exactos, validacion estricta de
// parametros y cabecera X-Oxido obligatoria (filtro de bots, no es
// un secreto). Para limite por IP usar una regla de Rate Limiting
// de Cloudflare (ver README.md).

const BASE_COUNTERAPI = "https://api.counterapi.dev/v2";
const SEMANA = /^\d{4}-w(0[1-9]|[1-4]\d|5[0-3])$/;
const SLUG = /^[a-z0-9]+(-[a-z0-9]+)*$/;

function json(datos, estado = 200) {
  return new Response(JSON.stringify(datos), {
    status: estado,
    headers: { "content-type": "application/json" },
  });
}

// El total viene como up_count (v2), count o value segun el endpoint.
function parsearTotal(datos) {
  const d = datos && datos.data ? datos.data : datos;
  if (!d) return null;
  for (const clave of ["up_count", "count", "value"]) {
    if (typeof d[clave] === "number") return d[clave];
  }
  return null;
}

async function counterApi(env, nombre, subir) {
  const url = `${BASE_COUNTERAPI}/${env.COUNTERAPI_WORKSPACE}/${nombre}${subir ? "/up" : ""}`;
  const respuesta = await fetch(url, {
    headers: { authorization: `Bearer ${env.COUNTERAPI_TOKEN}` },
  });
  if (!respuesta.ok) return null;
  return parsearTotal(await respuesta.json().catch(() => null));
}

export default {
  async fetch(peticion, env) {
    if (!env.COUNTERAPI_WORKSPACE || !env.COUNTERAPI_TOKEN) {
      return json({ error: "contador sin configurar" }, 500);
    }
    if (peticion.headers.get("x-oxido") !== "1") {
      return json({ error: "no" }, 403);
    }
    const url = new URL(peticion.url);

    if (url.pathname === "/instalacion" && peticion.method === "POST") {
      const total = await counterApi(env, "instalaciones", true);
      return total === null
        ? json({ error: "sin respuesta del contador" }, 502)
        : json({ total });
    }
    if (url.pathname === "/instalaciones" && peticion.method === "GET") {
      const total = await counterApi(env, "instalaciones", false);
      return total === null
        ? json({ error: "sin respuesta del contador" }, 502)
        : json({ total });
    }
    if (url.pathname === "/juego" && peticion.method === "POST") {
      const semana = url.searchParams.get("semana") || "";
      const consola = url.searchParams.get("consola") || "";
      const juego = url.searchParams.get("juego") || "";
      const nombre = `juego-${semana}-${consola}-${juego}`;
      if (
        !SEMANA.test(semana) ||
        consola.length > 30 ||
        !SLUG.test(consola) ||
        juego.length > 60 ||
        !SLUG.test(juego) ||
        nombre.length > 90
      ) {
        return json({ error: "parametros invalidos" }, 400);
      }
      const total = await counterApi(env, nombre, true);
      return total === null
        ? json({ error: "sin respuesta del contador" }, 502)
        : json({ ok: true, total });
    }
    return json({ error: "ruta no encontrada" }, 404);
  },
};
