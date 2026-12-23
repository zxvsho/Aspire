# aspire-core

Núcleo compartido de las apps `aspire-*`. Lógica sin GUI (cero deps de
GTK/gdk). Contiene el motor de color y la lectura de la paleta.

## Módulos

- `theme_engine`: único motor Tinty; resuelve esquemas, genera paletas desde
  imágenes, publica plantillas y aplica colores a MangoWM, Mako y terminales.
- `native_colors`: generación local de esquemas; no requiere el binario `tinty`.
- `color_settings`: modo, variante, overrides semánticos/ANSI y destinos de
  aplicaciones.
- `editor_targets`: aplicación de colores a Zed y VS Code cuando están
  habilitados; la plantilla de Neovim también respeta su destino.
- `colors`: lectura de roles semánticos y slots ANSI publicados en
  `~/.config/theme-engine/current/colors.rasi`.
- `mango_config`: edición TOML estructurada de `~/.config/mango/config.toml`,
  conservando comentarios y creando backup antes de escribir. Solo usa
  `config.conf` cuando no existe `config.toml`, como compatibilidad heredada.

Tras publicar los colores, `theme_engine` ejecuta las notificaciones de
`~/.config/theme-engine/targets.toml`. Mango se recarga con
`mmsg dispatch reload_config` y Waybar con `SIGUSR2`; no se repiten esas
acciones cuando están declaradas como destinos. El borde enfocado de Mango
usa el rol `focus` en `focus_color`; si no se define, se usa el acento Tinty
`base0D`. El rojo `urgent` solo se escribe en `urgent_color`. Ambos valores se
escriben como hexadecimal en el TOML con comentarios explicativos. Los errores
al actualizar Mango se propagan para no reportar un cambio de paleta exitoso
cuando la config TOML no pudo escribirse.

## Dueño de la paleta

Aspire BG aplica fondos y solicita la paleta Tinty; este crate contiene el
renderizado y la aplicación compartidos para que las interfaces no dupliquen
lógica ni dependan entre sí.

## Plantillas

Se leen archivos `~/.config/theme-engine/templates/<app>.tpl`. Cada
archivo se renderiza en Rust; todos los resultados se validan en staging
y `~/.config/theme-engine/current` se cambia como symlink con `rename`.
Los temporales y el render anterior se limpian al confirmar la aplicación.
La aplicación de paquetes conserva un snapshot temporal para restaurar los
archivos si un paso falla; no es un historial seleccionable de temas. Las
plantillas pueden usar `${bg}`, `${fg}`, los roles semánticos y
`${color0}`–`${color15}`. Los slots ANSI proceden del esquema Tinty. Si no
hay directorio `templates/`, se conserva el flujo de paleta anterior hasta
que se instalen plantillas.

Los esquemas Tinty y personalizados permanecen como datos en
`~/.local/share/tinted-theming/tinty/`; no se guardan bajo `current/`.

## Dependencias

- `anyhow`, `dirs`, `serde`, `serde_json`, `toml`, `toml_edit` e `image`.
- Aspire Core no depende de binarios de motores de color externos.

## Uso

```toml
aspire-core = { path = "../core" }
```

```rust
use aspire_core::colors::load_theme_colors;
use aspire_core::theme_engine;
```