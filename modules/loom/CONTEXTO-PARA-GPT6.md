# Contexto de Loom para continuar con otro modelo

Actualizado: 2026-12-26

> **Histórico y supersedido (2026-12-26).** Las fases, restricciones de
> snapshot y dependencias descritas abajo pertenecen a una etapa anterior y
> ya no gobiernan el proyecto. La arquitectura vigente está en `README.md` y
> `DESARROLLO.md`: LOOM genera y guarda YAML local; Aspire Shell aplica los
> temas; LOOM no usa Tinty para generar/aplicar ni enlaza `aspire-core` o
> `aspire-graph`.

Este documento resume el objetivo, las decisiones aprobadas, el estado real y
las condiciones para retomar el trabajo. Léelo junto con `SPEC-LOOM.md`; la
SPEC y el resto de este documento son referencias históricas, no requisitos
vigentes.

## Objetivo

Construir Loom, el motor de color del rice Aspire (MangoWM/Wayland, Arch), en
este directorio. El workspace contiene `loom-core`, `loom-cli` y `loom-gui`.
Loom usa tinty como único motor de esquemas y delega publicación en
`aspire-core`. Se trabaja por fases y no se comienza una fase futura sin
aprobación explícita.

## Estado actual y bloqueo inmediato

- Fases 0, 1, 2 y 3 fueron aprobadas/completadas. La Fase 4 sigue abierta.
- El reconocimiento de la Etapa A de Fase 4 está documentado en
  `docs/design-tokens.md`, `docs/wallhaven-contract.md` y `NOTICE`.
- El usuario dio un **OK condicional para Etapa B**: primero exige una copia
  completa de `loom/` en `/tmp/loom-preB-<fecha>.tgz`, que debe conservarse
  hasta la aprobación final.
- Se intentó crear `/tmp/loom-preB-2026-12-04.tgz`. Falló con
  `gzip: stdout: Se ha excedido la cuota de disco`. `loom/` ocupa alrededor de
  15 GiB, casi todo en `target/`. El archivo parcial de 3.1 GiB se eliminó.
  **No hay snapshot válido.**
- Por tanto, **Etapa B no comenzó**. No reintentar el snapshot, no cambiar la
  ruta ni excluir `target/` sin aprobación del usuario: la condición exige
  archivar solo el directorio `loom/` completo en `/tmp`.
- El usuario luego pidió “elimina todo” y un documento de contexto. No se
  borró el workspace: eliminar recursivamente el directorio raíz del proyecto
  no es una operación segura. Este archivo cumple la petición de traspaso.
- Próximo paso: el usuario/GPT que retome debe resolver explícitamente el
  bloqueo del snapshot (por ejemplo, pedir autorización para otra ubicación
  con espacio suficiente o para una excepción de contenido) antes de editar
  código. No asumir que una de esas alternativas está autorizada.

## Reglas permanentes

Consultar `SPEC-LOOM.md` entero antes de implementar. En particular:

- UI Slint solo pinta y emite `Action`; un coordinador es dueño único del
  `AppState` y genera snapshots inmutables mediante
  `slint::invoke_from_event_loop`.
- Pool de 2–4 hilos para trabajo pesado. Nada de E/S, procesos ni lógica de
  color en callbacks/hilo UI. Sin `Mutex`/`RwLock` compartidos con UI,
  `recv`, `join`, `sleep`, `block_on` o esperas en UI.
- Debounce de sliders de 100 ms; cálculo de menor resolución durante arrastre
  y cálculo completo al soltar. Watchdog activo.
- No `unwrap()`/`expect()` en producción. `thiserror` en la biblioteca;
  `anyhow` solo en binarios.
- Sin nuevas dependencias, cambios de renderer/features, tráfico de red de
  Wallhaven en Fase 4, ni implementación de fases futuras.
- No modificar `aspire-core`, `aspire-bar`, `aspire-graph` ni configuración
  real de MangoWM. Todo fuera de `loom/` es solo lectura.
- Las escrituras de app solo van en el XDG de Loom. Pruebas con HOME/XDG
  temporales; nada de escritura en HOME/XDG real.
- Si algo falla dos veces, parar y explicar la causa. Mantener el código y
  documentos actuales salvo que el usuario autorice cambios.
- Al cerrar Etapa C, entregar evidencia completa y detenerse esperando
  «aprobado». No avanzar de fase.

## Decisiones aprobadas

- Estrategia híbrida: `loom-core` es dueño de color, esquemas, tinty,
  almacén, CLI y GUI; `aspire-core` publica plantillas, MangoWM, recargas y
  fondos.
- tinty es el único motor. Evidencia local de Etapa A: `active=tinty`,
  `tinty --version` = `0.35.0`. La contradicción documental con el manual
  queda como deuda para Fase 12; no editar manual ni `aspire-bg`.
- Convención de temas propios: `loom-<slug>`, patrón
  `^[a-z0-9]+(-[a-z0-9]+)*$`, máximo 64 caracteres; no migrar/borrar temas
  existentes. La convención aprobada se detalla en el historial previo.
- Modos PRÁCTICO: “Fiel a la imagen” y “Alto contraste”; este último requiere
  texto ≥10:1 y acentos ≥6:1.
- Fase 4 Wallhaven es demo sembrada, cero red. Filas “no verificado” en el
  contrato no se implementan hasta Fase 8.
- `aspire-thumb` no está disponible según el reconocimiento; miniaturas con
  caché propia de Loom y límites de la SPEC.
- La marca dentro de la app es solo texto estático `LOOM_`; los logos quedan
  para iconos de escritorio. El app-id/título es `loom`.
- El editor debe conservar chrome de
  `aspire_core::colors::load_theme_colors`; la paleta candidata no altera el
  chrome. Roles: `background_alt`, `foreground`, `color8`, `active`,
  `selected`, `urgent`, con fallback solo si falta el rol y recarga por
  watcher en hilo de trabajo.
- SPEC §4/§6 prevalece sobre referencias Aether y el anexo del editor cuando
  haya contradicción. No inventar medidas, estados, targets ni datos; verificar
  o preguntar.

## Fase 4: alcance B aprobado condicionalmente

La Etapa B solo se inicia cuando se resuelva el snapshot obligatorio.

1. Navegación real: Editor, Wallhaven, Local, Temas y Favoritos cambian
   contenido lateral/centro/inspector; Ctrl+1…5; TARGETS/pie globales; estados
   vacío/cargando/error con reintento/éxito.
2. Datos solo lectura en pool: tinty/esquemas Loom reales; carpeta de fondos
   verificada; miniaturas perezosas/caché XDG; diálogos desde pool; selección
   de imagen vuelve al Editor con preview real. Wallhaven continúa sembrado y
   sin red.
3. Editor con ajustes reales reutilizando `loom-core::adjust` y `color`, sin
   modificar lógica de Fase 3: paleta, sliders, hex, canales, armonías, tonos,
   accesibilidad, semánticos, candidatas y estados de interacción; tareas
   pesadas fuera de UI.
4. Paridad de estructura con Aether según `docs/design-tokens.md` y anexo de
   paridad del Editor del usuario. Sidebar de 270 px, inspector de 290 px,
   cabecera 44 px, TARGETS 40 px, pie 48 px; editor con imagen, paleta 2×8,
   semánticos, overrides y adicionales. Inspector ordenado, swatch grande
   96–120 px, doble contraste, canales, 5 armonías, 11 tonos y 12 recientes.
5. Controles de acuerdo a SPEC/anexo: doce sliders con propiedades
   configurables, seis inicialmente visibles, curva, acciones rápidas,
   undo/redo, foco/hover/disabled/cargando y atajos; nada de literales de
   demo. No dejar controles que aparenten funcionar sin efecto real.
6. Scroll/clip correcto, scrollbars propias visibles; layout responsivo:
   inspector superpuesto bajo 1300 px, en columna desde 1300 px.
7. Assets e instalador según §19 y anexo; sin logo dentro de la UI.
8. Acciones globales, TARGETS ocultable/recuperable, Live y primario con
   estado y motivo de deshabilitación.

No añadir lógica de fases posteriores, excepto lo autorizado expresamente en
B2 del prompt consolidado.

## Reconocimiento de Etapa A ya realizado

- Aether MIT se fijó en `fd54ed6d197c301830a0587aab82534cf497b512`, commit
  pre-redesign/base de PR #148, en `~/.cache/loom-ref/aether`. Solo se
  documentaron medidas/estructura, no colores ni código. Ver
  `docs/design-tokens.md`; la atribución está en `NOTICE`.
- El contrato Wallhaven legacy está en `docs/wallhaven-contract.md`. No se
  hicieron peticiones de red. El antiguo cliente fija `categories=011`,
  `purity=100`, `ratios=16x9`, usa `q`, `sorting`, `topRange`, `page`, y
  `seed` para páginas Random posteriores; timeout de 15 s, header
  `X-API-Key` si configurada, trata 401/429 como error. Los mapeos S/M/L,
  asc/desc y semántica exacta de bits no están verificados.
- `~/.dots` y `aspire-bg` no son repositorios Git; no existe
  `~/Proyectos/aspire-files`. No editar esos recursos.
- Configuración legacy se inspeccionó sin revelar secretos ni cambiarla.

## Estado de código y pruebas heredado

Cambios ya presentes de trabajo anterior (no asumir que están completos ni
revertirlos):

- `loom-gui/src/app.rs`: ajuste de test del mapeo de Gamma.
- `loom-gui/src/theme.rs`: watcher publica snapshot inicial y registra roles
  cargados/fallbacks.
- `loom-gui/src/stress.rs`: driver usa eventos de puntero/tecla en lugar de
  invocar directamente la acción UI.
- `loom-gui/src/bin/headless_layout.rs`: fixture determinista de tokens y
  colores, asserts de offset, geometría y tiempos.
- `loom-gui/ui/main.slint`: propiedades de scroll, viewports explícitos y
  política de scrollbar always-on.

Validación previa reportada para esos cambios, pero no necesariamente para el
estado actual:

- `cargo run -p loom-gui --bin headless_layout -- /tmp/loom-fase4-headless`
  pasó: 1100×700 body 568; 1299×700 overlay; 1300×700 docked; offsets 0.
  First render reportado 1,617,657 µs; renders siguientes 1,582,472,
  88,697 y 91,724 µs.
- Antes de las últimas modificaciones: tests CLI 22, loom-core 60 (1
  ignorado), GUI 5; `cargo clippy --workspace -- -D warnings`,
  `cargo fmt --all -- --check` y `cargo build --workspace --release`
  pasaron. Estos resultados no son validación del HEAD actual.
- PNG headless inicial negro fue corregido al inicializar tokens/colores, pero
  la última imagen tras ajustes de viewport quedó pendiente de inspección.
- Búsqueda previa no encontró literales prohibidos en `loom-gui/ui` ni
  `unwrap()`/`expect()` en `loom-gui/src`; volver a verificar al cerrar.
- La validación completa de Etapa C sigue pendiente: compositor real y
  readbacks, barrido headless/PNG/first-render, estrés 300 s por input real,
  capturas, fmt/clippy/tests/release, conteos de líneas, aislamiento XDG y
  procesos residuales. No inventar ni afirmar evidencia no recogida.

## Entrega requerida al final de Etapa C

Reportar:

- Cambios realizados y decisiones.
- Tabla A4: token → valor final → fuente SPEC o `docs/design-tokens.md`.
- Filas Wallhaven usadas vs diferidas/no verificadas.
- Motor tinty-only y deuda documental para Fase 12.
- Evidencia completa de la Etapa C, con logs/capturas persistidos hasta la
  aprobación: geometrías pedidas/readback, PNG y tiempos exactos, estrés 300 s
  con 0 `[ui-stall]`, máximo `[cb]` y `[cb-slow]`, roles de tema, pruebas y
  aislamiento.
- Qué no se pudo verificar, sin sustituirlo por estimaciones.
- Detenerse y esperar «aprobado».
