# Contrato legacy de Wallhaven para Loom (Fase 8)

## Estado de esta inspección

Contrato reconstruido de lectura local; no se hicieron solicitudes a
Wallhaven. En Fase 4 la búsqueda sigue siendo sembrada y sin red. La
implementación real queda para `loom-core::wallhaven` en Fase 8, según la
decisión del usuario.

Fuentes principales:

- `~/.dots/aspire/aspire-bg/src/wallhaven.rs`
- `~/.dots/aspire/aspire-bg/src/main.rs`
- `~/.dots/aspire/aspire-bg/README.md`
- Configuración local `~/.config/aspire-bg/config.ini` (la clave se inspeccionó
  sin mostrar su contenido).

## Endpoint y parámetros

| Campo / comportamiento | Evidencia y estado |
|---|---|
| Método y endpoint | **Verificado:** GET `https://wallhaven.cc/api/v1/search`. `src/wallhaven.rs:26-40`. |
| `q` | **Verificado:** el texto se recorta y se omite si queda vacío. Campo de búsqueda legacy; README documenta debounce de 350 ms. `src/wallhaven.rs:59-62`; `README.md:115-120`. |
| `sorting` | **Verificado:** Hot → `hot`; Toplist → `toplist`; Uploads → `date_added`; Random → `random`; Views → `views`. Fallback del cliente → `relevance`. `src/main.rs:3318-3333`; opciones UI en `main.rs:2897-2900`. |
| `topRange` | **Verificado:** Hot añade `1d`; Toplist añade `1M`. `src/wallhaven.rs:44-55`. |
| `categories` | **Verificado:** el cliente fija `011`; no hay control de categorías en la UI legacy. README describe el valor como General y Anime, pero no se verificó contra documentación oficial qué bit corresponde a cada categoría. `src/main.rs:49-50,3283-3289`; `README.md:115-120`. |
| `purity` / NSFW | **Verificado:** se fija en `100` y no se expone en la UI legacy. La configuración actual contiene `purity = 100`. El significado exacto de cada bit y el requisito real de API key para NSFW: **no verificado con el servicio**. `src/main.rs:171-176,193-199,2933-2936,3335-3347`. |
| `ratios` | **Verificado:** valor constante `16x9`. No hay control de relación de aspecto en la UI legacy. `src/wallhaven.rs:37-41`. |
| `atleast` | **Verificado:** se envía si no está vacío; el valor local actual es `1920x1080`. `src/wallhaven.rs:42-44`; `main.rs:174-176`; configuración, sección `[wallhaven]` en líneas 48–52. |
| `page` | **Verificado:** primera búsqueda página 1; `More` solicita `st.page + 1`; solo continúa si `page < last_page`. `src/main.rs:3286-3306`; `wallhaven.rs:37-41,132-145`; `main.rs:968-969`. |
| `seed` | **Verificado:** se lee de `meta.seed`; solo se reenvía para orden Random en páginas posteriores. `src/wallhaven.rs:136-145`; `src/main.rs:3318-3333`. |
| Ascendente/descendente | **No verificado/no implementado en el cliente legacy:** no se encontró un parámetro de dirección en la construcción del request. |
| Chips S/M/L | **No verificado/no implementado en el cliente legacy:** no se encontró un mapeo de tamaños en código. No asumir parámetros ni rangos hasta verificar la API durante Fase 8. |

## Respuesta, miniaturas y página completa

| Elemento | Evidencia y estado |
|---|---|
| Resultados | **Verificado:** consume `data`; `meta.last_page` y `meta.seed` se convierten a estado local. Si falta `last_page`, usa la página solicitada. `src/wallhaven.rs:70-145`. |
| URL completa | **Verificado:** usa `data[].path`; si está vacío/ausente, cae a `data[].url`. `src/wallhaven.rs:95-113`. |
| URL de thumbnail | **Verificado:** intenta `thumbs.original`, luego `thumbs.large`, luego `thumbs.small`. El README dice `large` y luego `small`, así que su descripción está desactualizada respecto del código. `src/wallhaven.rs:114-123`; `README.md:129-132`. |
| Caché de thumbnail | **Verificado:** nombre `wh-<hash>.<ext>` bajo `~/.cache/aspire-bg`; recorte a 200 archivos o 50 MiB. No adoptar esta ruta para Loom: las escrituras de Loom deben quedar en su XDG de aplicación. `src/wallhaven.rs:155-177,246-271`; `README.md:133-135`. |
| Descarga completa | **Verificado:** se guarda como `wallhaven-<id>.<ext>` bajo `~/.config/aspire-bg/wallhaven/`; el código protege hasta 30 archivos al recortar. No se adopta esa ubicación para Loom. `src/wallhaven.rs:204-235,274-285`; `src/main.rs:3165-3172`. |

## Tiempo límite, clave y límites del servicio

- **Timeout verificado:** el agente `ureq` tiene timeout global de 15 s:
  `src/wallhaven.rs:19-23`.
- **API key verificada:** la lee de `[wallhaven].api_key` y solo añade la
  cabecera `X-API-Key` si no está vacía: `src/main.rs:193-199`,
  `src/wallhaven.rs:63-67`. La clave local se encontró vacía; no se incluye
  ningún valor secreto en este documento.
- **Rate limit:** HTTP 429 se convierte en error visible; no se encontró
  limitador, backoff ni reintento automático: `src/wallhaven.rs:68-77`.
  El comportamiento/rate limit impuesto por el servidor no se probó.
- **Categorías/pureza actuales:** `011`/`100` son valores fijos en el cliente
  legacy, no controles editables: `README.md:115-120,187-189`.
- **Mapeo futuro de chips, cuota por usuario y endpoint de detalle:** no
  verificados. Confirmarlos con documentación oficial y pruebas controladas
  cuando se abra Fase 8; no inferirlos en Fase 4.

## Búsqueda en otras fuentes locales

- `~/.dots/scripts`: sin coincidencias relevantes en fuentes y documentos
  (`wallhaven` o `api/v1`).
- `~/Proyectos/aspire-files`: ruta ausente.
- `git -C ~/.dots log --all -S wallhaven` no puede ejecutarse: `~/.dots` no es
  un repositorio Git. `~/.dots/aspire/aspire-bg` tampoco tiene metadatos Git.
- Configuración `~/.config/aspire-bg/config.ini`: `[wallhaven]` existe; clave
  vacía, `atleast=1920x1080`, `purity=100`, `categories=011`. No se revela la
  clave ni se modifica el archivo.
