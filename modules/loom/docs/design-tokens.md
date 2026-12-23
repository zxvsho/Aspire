# Referencia visual de Aether y propuesta para Loom

## Alcance y fuente

La referencia está fijada al commit `fd54ed6d197c301830a0587aab82534cf497b512`
(`Detect display resolution for Wallhaven`, 2026-11-20), que es el `baseRefOid`
del PR [#148](https://github.com/omacom/aether/pull/148), anterior al rediseño.
Checkout local: `~/.cache/loom-ref/aether`. Se extrajeron medidas y estructura;
no se copiaron colores ni código. Cuando una medida difiere de SPEC-LOOM §4–§6,
prevalece Loom.

Las referencias de origen siguientes son relativas a ese checkout y llevan
líneas para que puedan verificarse.

## A1. Medidas y estructura observadas en Aether

| Área | Medida / estructura observada | Fuente |
|---|---|---|
| Forma y tipografía | Radio global 0. Fuente de cuerpo 13 px; mono prioriza JetBrains Mono y luego JetBrainsMono Nerd Font. | `frontend/src/app.css:48-50,60-74` |
| Cabecera | 44 px en la variante normal (`h-11`); 50 px en macOS. Tabs alineadas en una fila, con indicador inferior activo de 2 px y transición de color de 100 ms. | `frontend/src/lib/components/layout/HeaderBar.svelte:102-135` |
| Panel lateral del editor | 284 px, no se encoge; contiene modo de paleta, generación, presets, color, degradado, ajustes, iconos, accesibilidad y temas/plantillas. | `frontend/src/lib/components/editor/ThemeEditor.svelte:31-38`; `frontend/src/lib/components/sidebar/SettingsSidebar.svelte:31-54` |
| Centro | Flexible, mínimo cero, con scroll vertical. Padding horizontal 24 px, superior 20 px, separación vertical 28 px; ancho máximo 1280 px. | `frontend/src/lib/components/editor/ThemeEditor.svelte:40-60` |
| Paleta | 8 columnas por 2 filas (normal y bright por columna); separación horizontal 8 px, vertical 6 px. Swatch de 68 px de alto, etiqueta de rol arriba, insignia de contraste y hex en la parte inferior. | `frontend/src/lib/components/editor/ColorPaletteGrid.svelte:164-180`; `frontend/src/lib/components/editor/ColorSwatch.svelte:190-234` |
| Inspector de color | Panel derecho condicional de 304 px, no siempre visible. Cabecera con eyedropper/bloqueo/cerrar; área interior con padding 16 px y gap 22 px; muestra 68×68 px, campo hex 34 px y copia 26 px; ratios; canales RGB/HSL/OKLCH; armonía en 5 columnas; tonos; recientes en 12 columnas con gap 3 px. | `frontend/src/lib/components/editor/ThemeEditor.svelte:62-70`; `frontend/src/lib/components/color-picker/ColorPickerDialog.svelte:424-490,493-594,596-723` |
| TARGETS | Chips de 24 px, gap 4 px, fila flexible, control de cierre 24×24 px. Con `py-2` y borde superior de 1 px, la banda ocupa aproximadamente 41 px. | `frontend/src/lib/components/layout/TargetAppsStrip.svelte:42-76` |
| Pie global | 48 px; botones habituales de 30 px y acción primaria de 32 px. | `frontend/src/lib/components/layout/ActionBar.svelte:364-366,397-428,592-608` |
| Ajustes | 12 sliders configurables; cada uno tiene etiqueta/valor y pista de 2 px con thumb de 10 px. Seis visibles inicialmente; los restantes aparecen al expandir o al modificar uno oculto. | `frontend/src/lib/components/sidebar/ColorAdjustments.svelte:49-72,170-240`; `frontend/src/lib/components/sidebar/AdjustmentSlider.svelte:77-139`; `frontend/src/app.css:190-205` |
| Secciones | Cabecera plegable en mayúsculas de 10 px, tracking 0.12em; secciones completas con borde inferior. | `frontend/src/lib/components/shared/ExpandableSection.svelte:45-92` |
| Tarjetas y acciones | Tarjeta 16:9 con metadatos de 32 px. Al hover/foco aparecen `Extra`, favorito, aplicar/usar, solo fondo, vista ampliada y abrir enlace; la acción principal mide 30 px. | `frontend/src/lib/components/shared/WallpaperTile.svelte:76-108,113-160,175-222` |
| Scroll, foco y estados | Scrollbar de 9 px; foco visible de 1 px; disabled reduce opacidad. Hay transiciones de 100–180 ms, swatches con transición de 120 ms y overlay de tarjeta de 150 ms. El loader presenta estado explícito. | `frontend/src/app.css:80-89,159-188`; `frontend/src/lib/components/editor/ColorSwatch.svelte:190-206`; `frontend/src/lib/components/shared/WallpaperTile.svelte:108`; `frontend/src/lib/components/shared/LoadingState.svelte:1-8` |

El diseño de Aether también usa sombras, blur, transformaciones y transiciones
mayores de 80 ms en algunos controles. No se trasladan: SPEC-LOOM §4 los
restringe. La fuente también contiene colores propios; no se trasladó ningún
valor cromático.

## A4. Comparación y propuesta

| Token / medida | Aether pre-#148 | Loom actual inspeccionado | Propuesta para Loom |
|---|---|---|---|
| Cabecera | 44 px normal; 50 px macOS | 44 px | 44 px fijo (SPEC §5) |
| Lateral / inspector | 284 px / 304 px | 270 px / 290 px | 270 px / 290 px (SPEC §5 y corrección aprobada) |
| Centro | Flexible; padding 24 px; gap vertical 28 px | Flexible; padding 12 px; gap 8 px | Flexible; padding 12 px; gap 8 px (SPEC §4) |
| TARGETS / pie | ≈41 px / 48 px | 40 px / 48 px | 40 px / 48 px (SPEC §5) |
| Filas / botones | Chips 24 px; acciones de 30–32 px | Varios tamaños 24–30 px | Control común de 28 px; iconos 24–28 px (corrección aprobada) |
| Tipografía | Cuerpo 13 px; mono JetBrains primero | JetBrainsMono Nerd Font; componentes mezclan 10–13 px | Cuerpo 12 px; sección 10 px uppercase +1 px; hex 11 px; título 13 px semibold (SPEC §4) |
| Swatches de paleta | 68 px; rejilla 2×8 | 54 px; dos filas de 8 | 68 px como base visual; mantener 2×8, etiqueta, badge y hex |
| Swatch inspector | 68×68 px | 108 px de alto | 108 px; dentro del rango aprobado 96–120 px |
| Slider | Pista 2 px; thumb 10×10 px | Control 34 px; pista 4 px; thumb 10×12 px | Pista 4 px; thumb cuadrado 10–12 px; propiedades explícitas para etiqueta, valor, unidad y rango |
| Hover/foco | Hover 100–180 ms en varios lugares; foco 1 px | Sin límite visual centralizado; `ScrollView` toolkit | Solo cambio de color ≤80 ms; foco 1 px `active` siempre visible |
| Scrollbars | 9 px, track transparente y thumb visible al desplazarse | `ScrollView` con política `always-on`; `ScrollTrack` declarado pero no conectado a offset | Propias, 8–10 px; track `background_alt`, thumb `selected`, hover `active` |
| Inspector | Panel condicional de 304 px; swatch 68 px; canales/armonía/tonos/recientes | Panel 290 px; swatch 108 px; varios canales deshabilitados y armonías/tonos aún no son cálculos independientes | 290 px; orden y swatch 108 px de SPEC/corrección; cálculos fuera del hilo UI |
| Tarjetas | Miniatura + meta; acciones sobre hover/foco | Tarjetas actuales sin todas las acciones exigidas | Conservar estructura y acciones pedidas, pero sin blur/sombra y con estados explícitos |

Fuentes Loom de la columna actual: `loom-gui/ui/components.slint:1-13,118-154`,
`loom-gui/ui/main.slint:12-15,66-72,106-110,147-208,265-325` y
`loom-gui/ui/views/editor.slint:62-68,160-183,199-239`.

La decisión de mostrar el inspector superpuesto bajo 1300 px y en columna a
partir de 1300 px procede de la corrección aprobada para Loom; Aether no usa
ese breakpoint para su selector de color.
