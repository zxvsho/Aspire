// Apariencia del módulo: colores, estilo, fuente, idioma y animaciones. Se aplican estas fuentes en orden:
//   ~/.config/aspire-shell/style.json        apariencia compartida de todos los módulos (la escribe la shell, la configuración inicial o la persona usuaria);
//   ~/.config/aspire-shell/style.<app>.json  apariencia propia del módulo, solo con diferencias;
//   si falta style.json pero existen los ajustes de la shell, los usa mientras la shell genera el archivo;
//   si no existe ninguna fuente, aplica el preset plain: aspecto neutro y tema claro u oscuro según el sistema.
// Vuelve a leer los archivos cuando cambian para actualizar los colores de los módulos sin reiniciarlos.

use crate::style::{self, Corners, Shadow, Style};
use crate::theme::{parse_hex, Theme, PRESETS};
use serde_json::{Map, Value};
use std::time::SystemTime;

/// Acento predeterminado del aspecto neutro si no se especifica uno.
const PLAIN_ACCENT: u32 = 0x3584e4;

#[derive(Clone)]
pub struct Look {
    pub theme: Theme,
    pub style: Style,
    /// Idioma: "" (usa el del sistema), "ru", "en" o "pt-BR".
    pub lang: String,
    pub animations: bool,
    pub anim_speed: f32,
    pub icon_theme: String,
    pub blur: bool,
    /// Representa los iconos de aplicaciones en estilo pixelado con la paleta.
    pub icon_pixel: bool,
    /// Colorea los iconos pixelados con los tonos de la paleta en vez de sus colores originales.
    pub icon_tint: bool,
    /// Ajustes visuales compartidos para iconos pixelados.
    pub icon_style: crate::icons::PixelStyle,
    /// Fuentes de la shell, el gestor de archivos y el visor ("" usa la fuente de la shell).
    pub font_shell: String,
    pub font_files: String,
    pub font_view: String,
    /// Comando externo para «usar como fondo» cuando no está Aspire Shell: {} se sustituye por la ruta; vacío oculta la opción.
    pub wallpaper_cmd: String,
    /// El preset neutro tiene su propia fuente predeterminada.
    plain: bool,
    /// Módulo que lee los ajustes (style.<app>.json).
    app: String,
    stamp: [Option<SystemTime>; 3],
}

fn mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

fn stamp(app: &str) -> [Option<SystemTime>; 3] {
    [
        mtime(&crate::paths::style_file()),
        mtime(&crate::paths::style_app_file(app)),
        mtime(&crate::paths::shell_settings()),
    ]
}

fn read_json(p: &std::path::Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

/// Detecta si el tema del sistema es claro: comprueba GTK y luego gsettings; si no encuentra datos, asume un tema oscuro.
fn system_light() -> bool {
    let cfg = crate::paths::config_dir();
    for v in ["gtk-4.0", "gtk-3.0"] {
        let Ok(t) = std::fs::read_to_string(cfg.join(v).join("settings.ini")) else {
            continue;
        };
        for l in t.lines() {
            let Some((k, val)) = l.split_once('=') else {
                continue;
            };
            let val = val.trim().to_lowercase();
            match k.trim() {
                "gtk-application-prefer-dark-theme" => return val == "0" || val == "false",
                "gtk-theme-name" if val.contains("dark") => return false,
                _ => {}
            }
        }
    }
    let out = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .stderr(std::process::Stdio::null())
        .output();
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("prefer-light"))
}

/// Combina `own` sobre `base`: reemplaza cada clave completa, excepto los colores, que se fusionan individualmente.
fn merge(base: &mut Map<String, Value>, own: Map<String, Value>) {
    for (k, v) in own {
        match (k.as_str(), base.get_mut(&k), v) {
            ("colors", Some(Value::Object(b)), Value::Object(o)) => b.extend(o),
            (_, _, v) => {
                base.insert(k, v);
            }
        }
    }
}

impl Look {
    pub fn load(app: &str) -> Look {
        Look::load_mode(app, None)
    }

    /// `Some` fuerza el tema claro u oscuro sobre los ajustes (capturas `shot --theme light`).
    pub fn load_mode(app: &str, light: Option<bool>) -> Look {
        let shared = read_json(&crate::paths::style_file())
            .or_else(|| read_json(&crate::paths::shell_settings()))
            .unwrap_or_else(|| serde_json::json!({ "preset": "plain" }));
        let mut map = match shared {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        if let Some(Value::Object(own)) = read_json(&crate::paths::style_app_file(app)) {
            merge(&mut map, own);
        }
        let mut l = Look::from_json(&Value::Object(map), light);
        l.app = app.to_string();
        l.stamp = stamp(app);
        l
    }

    /// Crea la apariencia desde JSON: style.json, los ajustes de la shell (sin clave preset significa aspecto Aspire) o una copia
    /// que la shell prepara para la pantalla de inicio de sesión.
    pub fn from_json(v: &Value, light: Option<bool>) -> Look {
        let f = |k: &str, d: f32| {
            v.get(k)
                .and_then(|x| x.as_f64())
                .map(|x| x as f32)
                .unwrap_or(d)
        };
        let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let b = |k: &str, d: bool| v.get(k).and_then(|x| x.as_bool()).unwrap_or(d);
        let plain = s("preset") == "plain";
        let base = if plain { Style::PLAIN } else { Style::PIXEL };
        let corners = Corners::from_id(&s("corners")).unwrap_or(base.corners);
        // «redondeadas» sin radio explícito: el píxel base tiene radio 0 y no redondearía nada
        let radius = v
            .get("radius")
            .and_then(|x| x.as_i64())
            .map(|x| x.clamp(0, 64) as u8)
            .unwrap_or(if corners == Corners::Round && base.radius == 0 {
                Style::PLAIN.radius
            } else {
                base.radius
            });
        let style = Style {
            corners,
            radius,
            shadow: Shadow::from_id(&s("shadow")).unwrap_or(base.shadow),
            bevel: b("bevel", base.bevel),
            cells: b("cells", base.cells),
            smooth: b("smooth", base.smooth),
        };
        style::set(style);
        let reveal = s("reveal");
        let reveal = if reveal.is_empty() && plain {
            "fade"
        } else {
            &reveal
        };
        crate::gfx::set_reveal(
            crate::gfx::Reveal::from_id(reveal),
            v.get("revealGrain").and_then(|x| x.as_i64()).unwrap_or(1) as i32,
        );
        let palette = s("palette");
        let accent = parse_hex(&s("accent")).unwrap_or_else(|| {
            match PRESETS.iter().find(|p| p.id == palette) {
                Some(p) => p.accent,
                None if plain => PLAIN_ACCENT,
                None => PRESETS[0].accent,
            }
        });
        let is_light = light
            .or_else(|| v.get("light").and_then(|x| x.as_bool()))
            .unwrap_or_else(|| plain && system_light());
        let mut theme = Theme::new(
            accent,
            f("tint", if plain { 0.6 } else { 1.0 }),
            f("glass", if plain { 1.0 } else { 0.55 }),
            f("lift", if plain { 0.25 } else { 0.0 }),
            f("inner", 1.0),
            is_light,
        );
        if let Some(c) = v.get("colors").and_then(|x| x.as_object()) {
            theme.override_colors(c);
        }
        theme = theme.apply();
        let icon_style = crate::icons::PixelStyle::from_json(v, &theme);
        let lite = b("lite", false);
        let font = s("font");
        Look {
            theme,
            style,
            lang: s("lang"),
            // El modo ligero de la shell (para equipos lentos o máquinas virtuales) también desactiva las animaciones aquí.
            animations: b("animations", true) && !lite,
            anim_speed: f("animSpeed", 1.0).clamp(0.1, 10.0),
            icon_theme: s("iconTheme"),
            blur: b("blur", b("blurShell", !plain)) && !lite,
            icon_pixel: b("iconPixel", !plain),
            icon_tint: b("iconTint", false),
            icon_style,
            font_shell: if font.is_empty() {
                s("fontShell")
            } else {
                font
            },
            font_files: s("fontFiles"),
            font_view: s("fontView"),
            wallpaper_cmd: s("wallpaperCmd"),
            plain,
            app: String::new(),
            stamp: [None; 3],
        }
    }

    /// Devuelve la fuente de la aplicación, propia o compartida; una fuente compartida vacía usa Tiny5 en Aspire y la fuente del sistema en el aspecto neutro.
    pub fn font(&self, app: &str) -> &str {
        let own = match app {
            "files" => &self.font_files,
            "view" => &self.font_view,
            _ => &self.font_shell,
        };
        match (own.is_empty(), self.font_shell.is_empty()) {
            (false, _) => own,
            (true, false) => &self.font_shell,
            (true, true) if self.plain => "sans",
            (true, true) => "",
        }
    }

    /// Indica si los ajustes de apariencia han cambiado desde la última carga.
    pub fn stale(&self) -> bool {
        stamp(&self.app) != self.stamp
    }

    /// Calcula la duración de la animación con la velocidad de Ajustes; devuelve 0 si las animaciones están desactivadas.
    pub fn dur(&self, ms: f32) -> f32 {
        if self.animations {
            ms * self.anim_speed.clamp(0.1, 10.0)
        } else {
            0.0
        }
    }

    /// Indica si se puede usar una imagen como fondo: mediante Aspire Shell o un comando propio en style.json.
    pub fn can_set_wallpaper(&self) -> bool {
        crate::paths::shell_settings().exists() || !self.wallpaper_cmd.is_empty()
    }
}

/// Acción «usar como fondo» desde el gestor de archivos y el visor. Si existen los ajustes de la shell, escribe allí la ruta y no toca nada más
/// (la shell detecta el cambio y prepara la imagen, wall.rs). Si no está la shell, usa el comando propio de style.json
/// (por ejemplo, «swww img {}»); pasa la ruta como argumento independiente, sin intérprete de comandos.
pub fn set_wallpaper(p: &std::path::Path, cmd: &str) -> bool {
    let abs = std::fs::canonicalize(p).unwrap_or_else(|_| {
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            std::env::current_dir()
                .map(|d| d.join(p))
                .unwrap_or_else(|_| p.to_path_buf())
        }
    });
    let path = crate::paths::shell_settings();
    if let Some(mut v) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
    {
        let Some(o) = v.as_object_mut() else {
            return false;
        };
        o.insert(
            "wallpaper".into(),
            Value::String(abs.to_string_lossy().to_string()),
        );
        return crate::paths::write_atomic(
            &path,
            &(serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"),
        )
        .is_ok();
    }
    let mut args = cmd.split_whitespace();
    let Some(prog) = args.next() else {
        return false;
    };
    let a: Vec<std::ffi::OsString> = args
        .map(|x| {
            if x == "{}" {
                abs.clone().into_os_string()
            } else {
                x.into()
            }
        })
        .collect();
    let Ok(mut ch) = std::process::Command::new(prog)
        .args(a)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };
    std::thread::spawn(move || {
        let _ = ch.wait();
    });
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn settings_without_a_preset_keep_the_aspire_look() {
        let l = Look::from_json(&json!({ "palette": "ash" }), Some(false));
        assert_eq!(l.style, Style::PIXEL);
        assert_eq!(l.font("files"), "");
        assert!(l.icon_pixel);
    }

    #[test]
    fn plain_is_neutral_and_every_part_can_be_changed() {
        let l = Look::from_json(&json!({ "preset": "plain" }), Some(false));
        assert_eq!(l.style, Style::PLAIN);
        assert_eq!(l.font("files"), "sans");
        assert!(!l.icon_pixel);
        let l = Look::from_json(
            &json!({ "preset": "plain", "corners": "square", "shadow": "none", "radius": 99, "font": "Inter" }),
            Some(false),
        );
        assert_eq!(
            (l.style.corners, l.style.shadow, l.style.radius),
            (Corners::Square, Shadow::Off, 64)
        );
        assert_eq!(l.font("view"), "Inter");
    }

    #[test]
    fn round_corners_without_a_radius_get_the_plain_radius() {
        // preset píxel + esquinas redondeadas y sin radio guardado: antes el radio 0 dejaba las esquinas cuadradas
        let l = Look::from_json(&json!({ "corners": "round" }), Some(false));
        assert_eq!(l.style.corners, Corners::Round);
        assert_eq!(l.style.radius, Style::PLAIN.radius);
        let l = Look::from_json(&json!({ "corners": "round", "radius": 0 }), Some(false));
        assert_eq!(l.style.radius, 0);
    }

    #[test]
    fn full_pixel_style_value_with_round_corners_reaches_the_canvas() {
        // la forma completa que style_value() del shell entrega: preset píxel + esquinas redondeadas
        let l = Look::from_json(
            &json!({
                "preset": "aspire", "palette": "blood", "accent": "#3788b3", "corners": "round",
                "tint": 1.0, "glass": 0.55, "lift": 0.0, "inner": 1.0, "light": false, "lang": "es",
                "reveal": "fade", "animations": true, "animSpeed": 1.0, "lite": false,
                "iconTheme": "Papirus-Dark", "blurShell": true, "iconPixel": true, "iconTint": false,
            }),
            Some(false),
        );
        assert_eq!(l.style.corners, Corners::Round);
        assert_eq!(l.style.radius, Style::PLAIN.radius);
        // y un canvas con ese estilo pinta la esquina redondeada sin pintar (sin tocar el estático: tests en paralelo)
        let mut buf = vec![0u32; 40 * 30];
        {
            let mut cv = crate::gfx::Canvas::new(&mut buf, 40, 30);
            cv.style = l.style;
            cv.pxbox(
                crate::gfx::R::new(2, 2, 36, 26),
                &crate::gfx::BoxStyle::new(crate::gfx::C(0xffffffff), crate::gfx::C(0xffffffff)),
            );
        }
        assert_eq!(buf[2 * 40 + 2], 0, "corner must stay unpainted");
        assert_ne!(buf[15 * 40 + 20], 0, "center painted");
    }

    #[test]
    fn own_colours_win_and_merge_key_by_key() {
        let mut base = json!({ "colors": { "bg": "#101010", "text": "#eeeeee" }, "radius": 4 })
            .as_object()
            .unwrap()
            .clone();
        let own = json!({ "colors": { "bg": "#202020" }, "radius": 12 })
            .as_object()
            .unwrap()
            .clone();
        merge(&mut base, own);
        let l = Look::from_json(&Value::Object(base), Some(false));
        assert_eq!(l.style.radius, 12);
        assert_eq!(l.theme.bg.hex_str().to_lowercase(), "#202020");
        assert_eq!(l.theme.text.hex_str().to_lowercase(), "#eeeeee");
    }
}
