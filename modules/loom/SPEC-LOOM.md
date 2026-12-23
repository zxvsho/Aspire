# SPEC-LOOM — Especificación completa de Loom

> Documento maestro para la IA que construye Loom. Léelo entero antes de escribir una línea de código.
> Si algo de aquí contradice tu criterio, gana este documento. Si algo no está aquí ni lo puedes verificar, **pregunta**, no inventes.

---

## 0. Contexto y por qué se empieza de cero

**Loom** es el motor de color del rice **Aspire** (MangoWM sobre Wayland, Arch Linux). Es una app de escritorio y un CLI que:

- Extrae paletas de colores de una imagen de forma **curada** (coherente desde el primer intento).
- Permite editar esas paletas con herramientas avanzadas.
- Aplica temas de **tinty** (base16/base24), los edita y guarda los propios.
- Aplica el tema junto con el **fondo de pantalla** y los **bordes de ventana de MangoWM**.
- Busca y descarga wallpapers de **Wallhaven**.

Está inspirada en **Aether** (la GUI de temas de Omarchy), pero funciona con **tinty**, el único motor de esquemas.

**Por qué se reinicia:** intentos anteriores con otras IA produjeron una GUI con controles mal distribuidos, que **deja de responder tras unos clics o pasado un tiempo**, con código desordenado y sin separación de responsabilidades. Las causas habituales fueron trabajo bloqueante en el hilo de UI, procesos externos sin timeout, `Mutex` compartidos con la UI y lógica dentro de callbacks. **Este documento existe para que eso no se repita.**

---

## 1. Reglas de trabajo (innegociables)

1. Trabaja por **fases** (sección 15). Al terminar cada una: `cargo build`, `cargo clippy -- -D warnings`, `cargo test` limpios, demuestra el resultado con salida real y **DETENTE**. No empieces la siguiente sin mi "aprobado".
2. No escribas código de una fase futura. Nada de funciones "para después".
3. **No inventes** comandos, flags, claves de configuración ni APIs. Verifica con `--help`, documentación o código fuente real (tinty, MangoWM, API de Wallhaven, aspire-core). Si no puedes verificar, pregunta.
4. Prohibido `unwrap()` / `expect()` fuera de tests. Errores tipados con `thiserror` en la lib; `anyhow` solo en binarios.
5. Cada fase termina con: **qué hiciste, qué probaste (salida real), qué NO pudiste verificar, decisiones tomadas**.
6. Si algo falla **dos veces**, para y explica la causa en vez de seguir parcheando.
7. No aceptes "ya funciona" sin evidencia: salida de comandos, trazas del watchdog, capturas de la ventana.

---

## 2. Stack y estructura del repositorio

- **Lenguaje:** Rust (edición 2021, `rust-version` ≥ 1.89, igual que el resto del rice).
- **GUI:** Slint (`backend-winit`, `renderer-software`; añade `renderer-femtovg` solo si el software se ve mal).
- **Colores del chrome de la app:** crate `aspire-core` (`~/.dots/aspire/core`), función `aspire_core::colors::load_theme_colors`. **No borrar ni modificar** `aspire-core`, `aspire-graph` ni `aspire-bar`: pertenecen a otros proyectos.
- **Esquemas:** `tinty` como único motor.
- **Fondos:** el gestor que use el sistema (verificar en la Fase 0; no asumir).

```
loom/                       (workspace, en ~/.dots/loom o donde indique el usuario)
├── Cargo.toml              (workspace)
├── loom-core/              lib: toda la lógica. Sin UI. Sin async.
│   └── src/
│       ├── lib.rs
│       ├── error.rs        (errores tipados, thiserror)
│       ├── process.rs      run_command(programa, args, timeout)
│       ├── color.rs        sRGB ↔ OKLab/OKLCH, contraste WCAG, ajustes
│       ├── scheme.rs       modelo Scheme base16/base24, YAML tinty, validación
│       ├── tinty.rs        cliente de tinty con timeout
│       ├── extract.rs      extracción curada de paleta
│       ├── adjust.rs       ajustes globales de paleta
│       ├── wallhaven.rs    cliente Wallhaven
│       ├── wallpaper.rs    aplicar/listar fondos
│       ├── mango.rs        bordes de MangoWM (solo claves verificadas)
│       ├── store.rs        temas propios, favoritos, historial, config
│       └── apply.rs        aplicación transaccional
├── loom-cli/               bin `loom`
├── loom-gui/               bin `loom-gui` (Slint)
│   ├── build.rs
│   ├── ui/                 archivos .slint
│   └── src/                coordinador, acciones, snapshot, watchdog
├── assets/                 loom.svg, loom-symbolic.svg, loom.desktop
└── SPEC-LOOM.md
```

`loom-cli` y `loom-gui` **no tienen lógica propia**: solo llaman a `loom-core`.

---

## 3. Arquitectura de hilos de la GUI (obligatoria)

Esta es la parte que más falló. Se cumple al pie de la letra.

```
        ┌────────────┐  Action (canal mpsc)   ┌───────────────────┐
        │  Hilo UI   │ ─────────────────────▶ │ Hilo coordinador  │
        │ (Slint)    │                        │ posee AppState    │
        │ solo pinta │ ◀───────────────────── │ procesa 1 acción  │
        └────────────┘  Snapshot inmutable    │ a la vez          │
              ▲        (invoke_from_event_loop)└────────┬──────────┘
              │                                         │ tareas pesadas
              │                                ┌────────▼──────────┐
              └────────────────────────────────│ Pool 2–4 hilos    │
                          resultado             │ extraer, red,     │
                                                │ tinty, disco      │
                                                └───────────────────┘
```

**Obligatorio**

- El hilo de UI **solo pinta y envía `Action`**. Nada más.
- El **coordinador** es dueño único de `AppState`. Procesa acciones una por una (estilo Elm: `fn update(state, action) -> (state, Vec<Effect>)`). Dos partes jamás modifican el mismo dato.
- El **pool** (2–4 hilos) ejecuta trabajo pesado y devuelve resultados al coordinador, que emite un nuevo `Snapshot`.
- El `Snapshot` se aplica a la UI con `slint::invoke_from_event_loop`, **sin `unwrap()`** e ignorando el error si la ventana ya cerró.
- Cada tarea tiene **id** y es **cancelable**. Una tarea nueva del mismo tipo (slider, búsqueda, extracción) cancela la anterior.
- **Debounce de 100 ms** en sliders; durante el arrastre, vista previa en baja resolución y cálculo completo al soltar.
- Mientras una acción está en curso, su control muestra **"cargando"** y se **deshabilita** (evita apilar tareas con clics repetidos).

**Prohibido en la GUI**

- `Mutex` / `RwLock` compartidos con el hilo de UI (usar mensajes o `Arc<ArcSwap<...>>` de solo lectura).
- `recv()`, `join()`, `sleep`, `block_on` en el hilo de UI.
- `invoke_from_event_loop` seguido de esperar su resultado en el hilo de UI.
- `Command::output()` / `status()` fuera de un hilo de trabajo.
- `Timer` de Slint que haga E/S o lance procesos.
- Lógica de color, disco, red o procesos dentro de callbacks de Slint.
- Reconstruir un `VecModel` completo en cada cambio (actualizar solo lo que cambió).
- Bucles de recarga (guardar config ↔ watcher que recarga y vuelve a guardar).

**Procesos externos y red**

- Una sola función `run_command(programa, args, timeout)` en `loom-core::process`, usada por todos.
- Timeout por defecto **5 s**; **15 s** para tinty y red. Al vencer, **mata el proceso**.
- Captura de salida limitada (p. ej. 1 MiB).

**Watchdog (desde la Fase 4, no se retira)**

Un hilo que cada 100 ms mide cuánto tarda el hilo de UI en responder (ping con `invoke_from_event_loop`). Si pasa de **50 ms**, registra `[ui-stall] Nms <última acción>`. Cada callback registra nombre y duración (`[cb] nombre 3ms`) y avisa si pasa de 16 ms. Modo `LOOM_TRACE=1` para registrar procesos externos y locks largos.

---

## 4. Estilo visual retro (definido con valores concretos)

La palabra "retro" no se interpreta: se implementa así.

**Estilo base: paneles planos con borde de 1 px, como `aspire-bar` y las apps de Aspire** (no caracteres de caja ncurses). Aspecto de terminal moderna tipo lazyvim.

| Aspecto | Valor |
|---|---|
| Esquinas | **Cuadradas siempre** (`border-radius: 0`) |
| Bordes | 1 px sólido; el borde de la ventana y de los paneles usa el rol `selected` del tema, alpha 1.0 |
| Fondo de ventana | rol `background_alt` del tema, alpha 1.0 |
| Texto principal | rol `foreground` |
| Texto atenuado / etiquetas | rol `color8` |
| Acento único | rol `active` (selección, foco, botón primario) |
| Error / urgente | rol `urgent` |
| Fuente | **JetBrainsMono Nerd Font** (configurable en una sola variable); fallback monoespaciada del sistema |
| Tamaños de texto | cuerpo 12 px · etiquetas de sección 10 px MAYÚSCULAS con espaciado de letras +1 px · valores hex 11 px · títulos de vista 13 px semibold |
| Espaciado | rejilla de 4 px; padding de panel 12 px; separación entre controles 8 px; filas de lista 28 px |
| Densidad | alta (como Aether): poco aire, mucha información |
| Animaciones | **ninguna pesada**. Solo cambio de color en hover (≤ 80 ms). Nada de sombras ni desenfoques |
| Íconos | glifos de Nerd Font, no imágenes |
| Foco con teclado | contorno de 1 px en `active`, siempre visible |

**Regla crítica de colores**

- El **chrome de la app** (barras, botones, fondos, textos) usa la paleta del **tema actual del sistema** vía `aspire-core`, y se actualiza en vivo si el tema cambia.
- La **paleta candidata** que el usuario edita (la que sale de extraer o de un tema de tinty) **NO cambia el aspecto de la app**. Solo la usan los swatches y el panel de vista previa.
- Ningún color fijo en el chrome. Fallbacks solo si `aspire-core` no entrega el rol.

**Componentes reutilizables (un solo archivo `components.slint`)**

Botón, botón primario, botón de ícono, interruptor, slider (con degradado opcional), campo hex, campo de texto, chip (activable), pestaña, swatch (etiqueta, hex, insignia AA/AAA), tira de swatches (8 colores), sección plegable (etiqueta en mayúsculas), lista con `VecModel`, tarjeta de miniatura, barra de estado, diálogo de confirmación, menú contextual, tooltip. Todos con estados **normal / hover / foco / activo / deshabilitado / cargando** coherentes.

---

## 5. Distribución general de la ventana

Inspirada en Aether (capturas adjuntas: **míralas y descríbelas con tus palabras antes de dibujar**).

```
┌────────────────────────────────────────────────────────────────────────────┐
│ ▦ LOOM │ Editor │ Wallhaven │ Local │ Temas │ Favoritos │ [Ctrl+P buscar…] ⚙ ? │ 44 px
├──────────────┬───────────────────────────────────────────┬─────────────────┤
│ BARRA        │                                           │ INSPECTOR       │
│ LATERAL      │            CENTRO (flexible)              │ (solo con color │
│ 270 px       │                                           │  seleccionado)  │
│ con scroll   │                                           │ 290 px          │
├──────────────┴───────────────────────────────────────────┴─────────────────┤
│ TARGETS  [zed] [vscode] [neovim] [kitty] [rofi] [waybar] [gtk] …        ✕  │ 40 px
├────────────────────────────────────────────────────────────────────────────┤
│ ▤ Importar▾ Exportar Guardar  ↶ ↷   tinty vX.Y.Z   [Live ▢] [Aplicar tema ⌃↵] │ 48 px
└────────────────────────────────────────────────────────────────────────────┘
```

- **Tamaño mínimo 1100×700.** Nada se sale del área visible; el centro scrollea verticalmente.
- Bajo **1300 px** de ancho, el inspector **se superpone** al centro en vez de empujarlo.
- Las pestañas superiores cambian el contenido de las zonas barra lateral + centro (+ inspector). Barra TARGETS y pie son **globales**.

---

## 6. Pestaña EDITOR

### 6.1 Barra lateral izquierda (270 px, scroll, secciones plegables)

Etiquetas de sección: 10 px MAYÚSCULAS, color atenuado, con contador a la derecha cuando aplica.

1. **Modo de paleta**: selector `[Oscuro | Claro]` (más «Auto» en el selector de extracción).
2. **GENERAR**
   - **Modo de extracción** (desplegable, valor actual a la derecha: «Auto Detect»). Cada opción de la lista lleva a la derecha una **tira de 8 colores** de vista previa (calculada en hilo de trabajo, con la imagen actual).
   - Opciones agrupadas y plegables:
     - **ESTILO (5):** Pastel, Apagado (muted), Brillante (bright), Colorido (colorful), Material.
     - **TEORÍA DEL COLOR (6):** Monocromática, Análoga, Complementaria, Tríada, Split-complementaria, Tetrádica.
     - **AMBIENTE (9):** Fuego, Océano, Bosque, Tierra, Neón, Atardecer, Vaporwave, Medianoche, Aurora.
     - **PRÁCTICO (2):** (definir en Fase 0 con el usuario; p. ej. «Alto contraste», «Fiel a la imagen»).
   - Algoritmo de cuantización: k-means++ (OKLab), median cut, histograma por matiz.
3. **Presets** (contador): lista de **esquemas de tinty** (base16/base24) con buscador, filtro claro/oscuro y tira de 8 colores. Aplicar un preset lo carga como paleta candidata.
4. **Paleta desde un color**: elegir un color y generar una paleta armónica.
5. **Degradado**: generar paleta interpolando entre 2–3 colores (en OKLCH).
6. **AJUSTAR → Ajustes de color** (plegable)
   - **Curva** con histograma de la imagen (editable con puntos; reset).
   - Botones rápidos: `-H` `+H` `-S` `+S` `Frío` `Cálido` `Reset`.
   - Sliders (rango −100…100, valor a la derecha, 0 centrado): Vibración, Saturación, Contraste, Brillo, Sombras, Luces, Desplazamiento de matiz, Temperatura, Tinte, Punto negro, Punto blanco, **Gamma** (0.5–2.0, por defecto 1.0).
   - Por defecto se muestran 6; enlace «Mostrar los 12» / «Mostrar menos».
   - Debounce de 100 ms; baja resolución al arrastrar.
7. **Iconos de escritorio**: interruptor + selector (Automático = tema de iconos que combine con la paleta).
8. **Accesibilidad**: resumen «7 de 7 pasan AA» → abre detalle de pares (texto/fondo, acentos/fondo) con ratio y marca AA/AAA/fallo.
9. **BORDES DE MANGOWM** (sección propia de Loom; ver sección 12).
10. **Tema de Neovim**: «Por defecto» (selector).
11. **Plantillas de app**: abre el editor de plantillas (sección 13).

### 6.2 Centro

De arriba abajo:

1. **Imagen** (alto máximo ≈ 40 % de la ventana, con barras negras si no cubre):
   - Pie izquierdo: nombre de archivo, resolución, ruta.
   - Pie derecho: botones de ícono (ver original, editar imagen, gota = extraer solo del área, recargar) y botón primario **«Extraer»**.
   - Sin imagen: estado vacío con «Elegir imagen…», «Arrastra una imagen aquí», atajo a Wallhaven y Local.
2. **Paleta** («16 colores · Modo»): botones `Azar` y `Mezclar`.
   - Rejilla de 2 filas × 8 columnas. Fila 1: **BG, Rojo, Verde, Amarillo, Azul, Magenta, Cian, FG**. Fila 2: variantes (**DIM, RD+, GR+, YL+, BL+, MG+, CY+, FG+**).
   - Cada swatch: etiqueta (arriba izq.), **insignia AAA/AA/fallo** (arriba der.), hex (abajo). Texto sobre el swatch con color que contraste.
   - Línea de ayuda: *clic = editar · Shift+clic = seleccionar · Ctrl+clic = copiar · arrastrar a un override de plantilla · L = bloquear · C = copiar*.
   - Candidatas: 3–4 variantes de extracción lado a lado (mini tiras) con su puntaje de contraste y coherencia; clic para elegir.
3. **Colores semánticos** («Derivados automáticamente. Clic en un tono para fijarlo»), cuatro tarjetas:
   - **Fondo:** más oscuro, oscuro, base, más claro.
   - **Texto:** atenuado, oscuro, base, claro, brillante.
   - **Acento:** naranja, marrón (anchos).
   - **UI:** acento, cursor, texto de selección, fondo de selección.
4. **Overrides por plantilla**: chips (Alacritty, Btop, Chromium, Colors .toml, Foot, Ghostty, Hyprland, Hyprlock, Icons, Kitty, Mako, Neovim, SwayOSD, Vencord, Walker, Warp, Waybar, Wofi, Zed, Zellij… **los que existan realmente en los dotfiles y en tinty**) + una rejilla de los 16 colores ANSI de esa plantilla donde se puede soltar un color arrastrado para sobrescribirlo solo en esa app.
5. **Imágenes adicionales** («Se mezclan con Extraer todo»): zona punteada «+ Añadir imagen».

### 6.3 Inspector derecho (290 px, aparece al seleccionar un color, se cierra con ✕ o Esc)

- Cabecera: nombre del rol («Verde (2)»), subtítulo («Slot ANSI 2 · GR»), botones editar y bloquear/desbloquear, cerrar.
- Vista del color grande + **campo hex** (con botón copiar) + contraste «11.0 AAA vs fondo · 1.5 fallo vs texto».
- **CANALES:** pestañas `RGB | HSL | OKLCH`; sliders con degradado de fondo y valor numérico (p. ej. L 85.8 % · C 0.109 · H 143°).
- **ARMONÍAS:** 5 swatches (análogo−, tríada+, complementario, tríada−, análogo+); clic aplica.
- **TONOS:** escala de 11 tonos del color; clic aplica.
- **RECIENTES:** últimos 12 colores usados.

---

## 7. Pestaña WALLHAVEN

- Barra superior: campo de búsqueda («Buscar wallpapers…»), desplegable de **orden** (Top List, Más recientes, Relevancia, Aleatorio, Vistas, Favoritos), botón de dirección asc/desc, botón primario **Buscar**.
- Chips: **General · Anime · People** (categorías activables) | **SFW · Sketchy · NSFW** (pureza; NSFW deshabilitado si no hay API key) | desplegable de **resolución mínima** (1920×1080+, 2560×1440+, 3840×2160+) | enlace «Más filtros» (colores, relación de aspecto, rangos, paginado).
- Contador «603 resultados».
- **Tamaño de cuadrícula S / M / L** (arriba a la derecha).
- **Cuadrícula virtualizada** (solo se instancian las visibles; reciclado). Cada tarjeta: miniatura, resolución y peso abajo. **Al pasar el ratón**: botón **«Usar →»** (descarga y lo manda al editor), corazón (favorito), icono de monitor (aplicar solo como fondo), icono de expandir (vista previa grande), icono de abrir en navegador, insignia «+ Extra» (añadir como imagen adicional).
- Pie: estado («Sin API key. Añade una en los filtros de búsqueda» / errores de red / «N resultados») y botón **«Ir al editor»**.
- Miniaturas con **carga perezosa y caché en disco** (límite configurable, p. ej. 500 MB), nunca en el hilo de UI. Paginado infinito al llegar al final.
- Estados: vacío (sin búsqueda), cargando (esqueleto), error de red (mensaje + Reintentar), sin resultados.
- Reutiliza `loom-core::wallhaven`. API key opcional guardada en la config.

## 8. Pestaña LOCAL

- Carpeta(s) de wallpapers del usuario (configurables; por defecto la que use el sistema, verificar en Fase 0).
- Misma cuadrícula (S/M/L), buscador por nombre, orden (nombre, fecha, tamaño), «Elegir carpeta…», «Abrir imagen…», arrastrar y soltar.
- Acciones por imagen: usar en el editor, aplicar solo como fondo, favorito, abrir carpeta, eliminar (con confirmación).
- Fondo actual marcado con insignia.

## 9. Pestaña TEMAS (reemplaza «Presets» + «Blueprints» de Aether)

Tres sub-pestañas: **Tinty** · **Míos** · (Favoritos aparte como pestaña principal).

- **Tinty:** todos los esquemas disponibles (base16/base24) con buscador, filtro claro/oscuro, filtro de sistema, vista previa de 16 swatches. Acciones: **aplicar**, **duplicar y editar** (crea copia en «Míos»; **nunca modifica el original**), favorito, ver detalle.
- **Míos:** temas creados o guardados (con su imagen/fondo asociado si lo hay). Acciones: aplicar, editar, renombrar, duplicar, exportar (YAML base16/24), importar, borrar (solo los propios, con confirmación).
- **Favoritos:** temas favoritos de cualquier origen y wallpapers favoritos.
- **Overrides por tema:** cada tema (de tinty o propio) puede guardar ajustes propios —color de borde de foco, activar/desactivar el borde, targets activos, fondo asociado— que se reaplican automáticamente al aplicar ese tema.
- **Sincronizar/instalar esquemas de tinty:** solo si los comandos existen (verificar con `tinty --help`).

## 10. Barra TARGETS (40 px, global)

- Chips activables por aplicación: los que existan en los dotfiles del usuario y en tinty (Neovim, Zed, VS Code, Alacritty, Btop, Foot, Ghostty, Kitty, Mako, Rofi, Waybar/aspire-bar, GTK, Qt, Walker, Zellij…). **Lista real determinada en la Fase 0**, no inventada.
- Chip activo = relleno `active`; inactivo = borde `selected` y texto atenuado. Clic alterna. Botón ✕ para ocultar la barra.
- Estado «sin soporte» en gris si la app no está instalada.

## 11. Pie global (48 px)

- Izquierda: **Importar ▾** (YAML/TOML/JSON, tinty, desde imagen), **Exportar**, **Guardar** (en «Míos»), **Deshacer / Rehacer** (historial ilimitado de la sesión de edición).
- Centro: «tinty vX.Y.Z» (versión detectada) y estado de la última operación.
- Derecha: interruptor **Live** (aplica cambios al escritorio mientras editas, con debounce y sin bloquear) y botón primario **«Aplicar tema (Ctrl+Enter)»** con menú ▾ (solo paleta, solo fondo, solo bordes, vista previa de cambios / dry-run).

## 12. Bordes de ventana de MangoWM

> **No implementar hasta verificar** en la Fase 0 las claves reales de MangoWM (nombres exactos, formato de color, cómo se recarga). Mostrar al usuario las líneas encontradas en sus dotfiles y esperar su OK.

Controles (sección de la barra lateral, y también overrides por tema):

- Interruptor **«Borde de foco»** (activar/desactivar).
- Color **normal**, color **con foco**, color **urgente**: cada uno puede **seguir un rol de la paleta** (p. ej. foco = base0D) o ser **personalizado** (#RRGGBB).
- **Grosor** en px.
- Vista previa en la maqueta (ventana enfocada y no enfocada).
- Guardar como override del tema actual («Solo para este tema»).

## 13. Plantillas

- Tinty aplica las plantillas que tenga instaladas. Para apps que tinty no cubra, Loom tiene **plantillas propias editables** (variables de la paleta, vista previa, guardado en `~/.config/loom/templates`).
- Editor sencillo con resaltado de variables y botón «Probar» (renderiza a un archivo temporal, sin tocar el real).

## 14. Paleta de comandos (Ctrl+P) y atajos

Paleta de comandos con búsqueda difusa: cambiar de pestaña, aplicar tema X, abrir imagen, activar/desactivar un target, cambiar modo, etc.

| Atajo | Acción |
|---|---|
| Ctrl+P | Paleta de comandos |
| Ctrl+Enter | Aplicar tema |
| Ctrl+S | Guardar en «Míos» |
| Ctrl+Z / Ctrl+Y | Deshacer / Rehacer |
| Ctrl+E | Extraer |
| Ctrl+1…5 | Cambiar de pestaña |
| / | Buscar en la vista actual |
| L | Bloquear color seleccionado |
| C | Copiar hex del color seleccionado |
| Esc | Cerrar inspector / diálogo / paleta |
| Tab / Shift+Tab | Navegar controles (foco visible siempre) |

**Estados obligatorios en cada vista:** vacío, cargando, error (con acción de reintento) y éxito. Los errores se muestran en la barra de estado/diálogos de la UI, **nunca solo por stderr**, y nunca con un pánico.

---

## 15. Extracción de color «curada» (`loom-core::extract`)

Objetivo: paleta **coherente desde el primer intento**, sin tener que arreglarla a mano.

1. Reducir la imagen a ≤ 256 px de lado largo (en hilo de trabajo).
2. Trabajar en **OKLab/OKLCH**, no en RGB.
3. Cuantizar con el algoritmo elegido: **k-means++ determinista** (semilla fija), **median cut**, o **histograma por rangos de matiz**.
4. Descartar píxeles casi grises o clipeados (salvo para fondo y texto).
5. Agrupar por matiz y puntuar por saliencia (área × croma), penalizando tonos muy parecidos.
6. **Asignar roles:**
   - Fondo y texto: del extremo de luminosidad de la imagen, ajustados a un rango legible.
   - Acentos por **matiz objetivo** (rojo, naranja, amarillo, verde, cian, azul, magenta): el color más cercano de la imagen; si falta un matiz, **sintetizarlo** con la luminosidad y el croma medios de la paleta para mantener armonía.
7. **Restricciones obligatorias:**
   - Contraste `base05` sobre `base00` **≥ 7:1**; acentos sobre fondo **≥ 4.5:1**.
   - Escalón de luminosidad ordenado en `base00`–`base07`.
   - Los acentos con luminosidad y croma parecidos entre sí (tolerancia configurable).
8. **Estilos:** fiel, equilibrado, vivo, pastel · **Modos:** oscuro, claro, auto.
9. **Determinista:** misma imagen + mismos ajustes → misma paleta. Se muestra el algoritmo y la semilla en la UI.
10. Devuelve **3–4 candidatas** con puntaje de contraste y coherencia.
11. Pruebas con imágenes sintéticas: oscura, clara, monocromática, muy colorida; cada una debe cumplir las restricciones.

## 16. Aplicación transaccional (`loom-core::apply`)

- Pasos: guardar estado previo → aplicar esquema (tinty) → aplicar fondo → aplicar bordes de MangoWM → recargar lo necesario.
- Si cualquier paso falla, **restaurar solo el estado previo** y mostrar el error. Nunca dejar el sistema a medias.
- `--dry-run`: muestra qué se escribiría sin tocar nada.
- `--only paleta|fondo|bordes`.
- Historial de los últimos aplicados (fecha, nombre) y **revertir** con un clic / `loom revert [N]`.

## 17. CLI (`loom`)

Mismo núcleo que la GUI. `clap` derive.

```
loom theme   list | current | use X | copy X SLUG | edit X baseXX #HEX | rename | delete | import | export | fav
loom extract IMAGEN [--algo kmeans|mediancut|hue] [--mode dark|light|auto]
                    [--style faithful|balanced|vivid|pastel] [--candidates N] [--seed N] [--pick N] [--save NOMBRE]
loom adjust  [--hue N] [--sat N] [--light N] [--contrast N] [--temp N]
loom wall    status | list | set IMG | random | folder | fill | color | search [CONSULTA] [--page N] [--sort …] | apply-wallhaven ID
loom border  status | on | off | color normal|focus|urgent ROL|#HEX | width N      (solo con claves verificadas)
loom targets list | set zed|vscode|neovim|…  on|off
loom apply   [--dry-run] [--only paleta|fondo|bordes]
loom revert  [N]
loom history
loom preview [ESQUEMA]     # swatches truecolor + muestra ANSI + ratios de contraste
loom status                # resumen: tema actual, fondo, targets
loom config  get|set CLAVE [VALOR]
loom color   set ROL #HEX
loom doctor
loom gui [editor|wallhaven|local|temas|favoritos]
loom completions bash|zsh|fish
```

Calidad: `--json` en comandos de lectura; datos por stdout, errores por stderr; códigos de salida **0** ok · **1** uso · **2** sistema/externo · **3** falta dependencia; respeta `NO_COLOR` y TTY; `--quiet`/`--verbose`; nombre de esquema por coincidencia aproximada si es único; en scripts `extract` exige `--pick`. Editar un tema de tinty lo duplica a «Míos». Tests de integración con `assert_cmd` y `HOME` temporal.

## 18. Persistencia

- Rutas XDG: config `~/.config/loom`, datos `~/.local/share/loom`, caché `~/.cache/loom`.
- Escritura atómica (tmp + rename). Archivo roto → defaults **sin pisar** el original. Preservar claves desconocidas (`toml_edit`).
- Se guarda: preferencias, temas propios, favoritos, overrides por tema, historial, API key de Wallhaven (opcional), caché de miniaturas con límite, plantillas propias.

---

## 19. Logo e integración con el escritorio

**Concepto:** un telar (*loom*): una trama de hilos entrelazados en cuadrícula, estilo píxel retro, con los colores de una paleta. Fondo oscuro, borde de 4 px, esquinas cuadradas. Archivos entregados en `assets/`:

- `loom.svg` — icono a color (128×128), 6×6 celdas, hilos verticales en 6 colores y horizontales en tono crema, patrón sobre-bajo.
- `loom-symbolic.svg` — versión monocroma para bandejas y temas simbólicos.
- `loom.desktop` — entrada de aplicación (`Exec=loom-gui`, `Icon=loom`, `StartupWMClass=loom`).

**Instalación (script `scripts/install.sh`, sin sudo por defecto):**

```
~/.local/share/icons/hicolor/scalable/apps/loom.svg
~/.local/share/icons/hicolor/symbolic/apps/loom-symbolic.svg
~/.local/share/applications/loom.desktop
~/.local/bin/loom  y  ~/.local/bin/loom-gui
```

Luego `gtk-update-icon-cache -f ~/.local/share/icons/hicolor` y `update-desktop-database ~/.local/share/applications` si existen.

- El **app-id / título** de la ventana Slint debe ser `loom` (para que MangoWM y el lanzador asocien el icono).
- El icono es de **marca fija** (no sigue el tema, porque un icono de escritorio no puede). Es el único color fijo permitido.
- El mismo logo (versión mono, 16 px) aparece en la barra superior de la app, a la izquierda de «LOOM».

---

## 20. Fases (una por conversación; aprobación explícita entre fases)

| Fase | Entrega | Criterio de aceptación |
|---|---|---|
| **0** | Informe de reconocimiento (solo lectura): API de colores de aspire-core; `tinty --help` y subcomandos, dónde guarda esquemas, formato YAML, versión; en `~/.dots`: gestor de fondos, terminal, rofi, barra, **claves y recarga de bordes de MangoWM con las líneas exactas**; lista real de targets | Sin código. Todo verificado o marcado «no verificado» |
| **1** | `loom-core` completo (process, color, scheme, tinty, store, apply) | `cargo test` verde; casos de error: tinty ausente, timeout, YAML roto, disco de solo lectura |
| **2** | `loom-cli` | Tests `assert_cmd`; `--dry-run` no escribe; `revert` restaura; `--json` parsea |
| **3** | Extracción curada + ajustes en core y CLI | Pruebas con 4 imágenes sintéticas cumplen restricciones; determinismo verificado |
| **4** | GUI esqueleto con datos falsos: layout, componentes, modelo de hilos, watchdog. **Antes de codificar: describir las capturas de Aether y entregar wireframe ASCII + lista de componentes; esperar aprobación** | Abre al instante; redimensiona bien; 5 min de clics frenéticos sin `[ui-stall]` > 50 ms |
| **5** | Pestaña Temas (tinty + Míos + favoritos) | Prueba de estrés: 500 esquemas |
| **6** | Editor: paleta, inspector, deshacer/rehacer | Sin congelamientos al editar sin parar |
| **7** | Extracción y ajustes en la GUI (candidatas, sliders con debounce) | Imagen 8000×6000 sin congelar la UI |
| **8** | Wallhaven y Local (cuadrícula virtualizada, miniaturas perezosas con caché) | Scroll fluido; sin descargas en el hilo de UI |
| **9** | Targets, Live, Apply transaccional con revertir | Fallo simulado restaura el estado |
| **10** | Bordes de MangoWM (solo con claves verificadas) | Cambios visibles en el compositor y revertibles |
| **11** | Paleta de comandos, atajos, logo/instalación, pulido | `LOOM_STRESS=1`: 2000 acciones a 50/s durante 10 min, sin hilos acumulados ni crecimiento de memoria |
| **12** | Documentación (`README` y página de `.dots/Manual`) | Solo al final, cuando el software esté estable |

## 21. Criterios globales de aceptación

- La UI **nunca** se congela más de 50 ms (traza del watchdog como evidencia).
- Cada zona de la ventana tiene **una sola función** y se entiende sin documentación.
- Se puede: elegir imagen → extraer → ajustar → editar → previsualizar → aplicar paleta + fondo + bordes → revertir; y aplicar un tema de tinty → duplicarlo → editarlo → guardarlo en «Míos».
- `cargo build --release`, `cargo clippy -- -D warnings`, `cargo test` limpios.
- Uso de CPU en reposo ≈ 0 %.

## 22. Anti-patrones (lo que NO debes hacer)

- Escribir código antes de que el diseño de la fase esté aprobado.
- Meter lógica de color, disco o red en callbacks de Slint.
- Compartir `Mutex` con el hilo de UI o esperar resultados en él.
- Lanzar procesos sin timeout.
- Cambiar el aspecto de la app con la paleta candidata.
- Inventar claves de MangoWM, flags de tinty o campos de la API de Wallhaven.
- Declarar "listo" sin salida real de pruebas.
- Tocar `aspire-bar`, `aspire-core` o `aspire-graph`.
