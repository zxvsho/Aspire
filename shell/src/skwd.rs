// skwd-wall (github.com/liixini/skwd-wall): selección de fondos y motor para ellos (imágenes, video, escenas
// Wallpaper Engine) con su propia paleta. El shell no cambia nada en sus configuraciones, sino que lee lo que
// skwd-wall escribe él mismo: ~/.cache/skwd-wall-v2/last-wallpaper.json — qué se seleccionó (tipo, ruta,
// marco de vista previa), colors.json — paleta actual (primary — acento del shell, fondo — tema claro u oscuro
// tema). ¿Dibuja skwd-paper los fondos?, visible por su capa en el compositor: en tal monitor sus fondos el shell
// oculta. No hay capa (modo «solo selección», skwd-paper no iniciado) — la imagen la dibuja el shell, en sus
// celdas y tonos (en video y escenas — marco de vista previa). La misma imagen — en la pantalla de bloqueo y de entrada.
// i18n: inline pairs

use crate::app::{App, SKind, State};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

#[derive(Default)]
pub struct Skwd {
    /// momento en que cambia last-wallpaper.json y colors.json en la última lectura
    stamp: (Option<SystemTime>, Option<SystemTime>),
    /// qué se eligió: imagen para el shell (la propia imagen o marco de vista previa) y tipo: static | video | we
    pub pick: Option<(PathBuf, String)>,
    /// monitores en los que skwd-paper dibuja los fondos (MangoWM no se consulta)
    pub drawn: Vec<String>,
    /// paleta de skwd-wall: acento y si el tema es claro
    pub colors: Option<(u32, bool)>,
    /// dónde está colors.json (paths.cache en su config.json) — se busca cada medio minuto
    colors_at: Option<(PathBuf, Instant)>,
}

/// carpeta donde skwd-walld escribe last-wallpaper.json (siempre $XDG_CACHE_HOME/skwd-wall-v2)
fn cache() -> PathBuf {
    aspire_px::paths::cache_dir().join("skwd-wall-v2")
}

fn config_dir() -> PathBuf {
    std::env::var_os("SKWD_WALL_V2_CONFIG").filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| crate::config::config_dir().join("skwd-wall-v2"))
}

/// carpeta de paleta: SKWD_WALL_V2_CACHE, si no paths.cache de su config.json, si no como last-wallpaper
fn colors_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("SKWD_WALL_V2_CACHE").filter(|v| !v.is_empty()) {
        return PathBuf::from(d);
    }
    let set: Option<String> = std::fs::read_to_string(config_dir().join("config.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.pointer("/paths/cache").and_then(Value::as_str).map(str::to_string))
        .filter(|s| !s.trim().is_empty());
    match set {
        Some(s) => {
            let s = s.trim();
            let p = aspire_px::paths::expand(s);
            if p.is_absolute() {
                p
            } else {
                cache()
            }
        }
        None => cache(),
    }
}

/// skwd-wall existe en esta máquina: sus programas o sus carpetas
pub fn installed() -> bool {
    let w = crate::doctor::which;
    w("skwd-wall-v2") || w("skwd-walld") || w("skwd-paper-v2") || cache().is_dir() || config_dir().is_dir()
}

impl State {
    /// los fondos ahora los lleva skwd-wall (su elección existe y está activada)
    pub fn skwd_drives(&self) -> bool {
        self.set.wall_skwd && self.skwd.pick.is_some()
    }
}

fn decodable(p: &str) -> bool {
    crate::wall::decodable(Path::new(p))
}

/// last-wallpaper.json → imagen para el shell y tipo. Imagen — la propia; video, escena y formatos que
/// el shell no lee, — marco de vista previa, que skwd-wall guarda junto
pub fn parse_pick(text: &str) -> Option<(PathBuf, String)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let kind = v.get("type").and_then(Value::as_str).unwrap_or("static").to_string();
    let path = v.get("path").and_then(Value::as_str).unwrap_or("");
    let thumb = v.get("thumb").and_then(Value::as_str).unwrap_or("");
    let img = if kind == "static" && decodable(path) {
        path
    } else if decodable(thumb) {
        thumb
    } else {
        return None;
    };
    let p = PathBuf::from(img);
    (p.is_absolute() && p.is_file()).then_some((p, kind))
}

/// "#rrggbb" o "#rrggbbaa" → 0xrrggbb
fn hex(v: &Value, k: &str) -> Option<u32> {
    let s = v.get(k)?.as_str()?.trim();
    let s = if s.len() == 9 && s.is_char_boundary(7) { &s[..7] } else { s };
    crate::theme::parse_hex(s)
}

/// colors.json → acento (primary) y si el tema es claro (por brillo del fondo)
pub fn parse_colors(text: &str) -> Option<(u32, bool)> {
    let v: Value = serde_json::from_str(text).ok()?;
    let accent = hex(&v, "primary")?;
    let light = hex(&v, "background").or_else(|| hex(&v, "surface")).map(|c| {
        let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
        (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) / 255.0 > 0.5
    });
    Some((accent, light.unwrap_or(false)))
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl App {
    /// cada segundo desde tick: elegimos otros fondos, cambió la paleta, skwd-paper arrancó o
    /// cerró. Solo lectura de dos archivos (stat) — barato; las capas del compositor — en el hilo
    pub fn skwd_tick(&mut self) {
        let s = &self.st.set;
        if !s.wall_skwd {
            if self.st.skwd.pick.is_some() || !self.st.skwd.drawn.is_empty() {
                self.st.skwd = Skwd::default();
                self.ensure_output_surfaces();
                self.sync_wall();
            }
            return;
        }
        let k = &mut self.st.skwd;
        // caché de la ruta por 30 s (incluyendo el caso de archivo ausente — sin escaneo cada segundo)
        let fresh = |at: &Option<(PathBuf, Instant)>| at.as_ref().is_some_and(|(_, t)| t.elapsed().as_secs() < 30);
        if !fresh(&k.colors_at) {
            k.colors_at = Some((colors_dir().join("colors.json"), Instant::now()));
        }
        let wp = cache().join("last-wallpaper.json");
        let cp = k.colors_at.as_ref().map(|c| c.0.clone()).unwrap_or_default();
        let stamp = (mtime(&wp), mtime(&cp));
        if stamp.0 != k.stamp.0 {
            k.stamp.0 = stamp.0;
            let pick = std::fs::read_to_string(&wp).ok().and_then(|t| parse_pick(&t));
            if pick != k.pick {
                k.pick = pick;
                self.sync_wall();
                self.dirty(&SKind::Modal);
            }
        }
        let k = &mut self.st.skwd;
        if stamp.1 != k.stamp.1 {
            k.stamp.1 = stamp.1;
            k.colors = std::fs::read_to_string(&cp).ok().and_then(|t| parse_colors(&t));
            self.skwd_colors();
        }
    }

    /// paleta de skwd-wall → acento y tema del shell (todo lo demás se vuelve a pintar solo)
    pub fn skwd_colors(&mut self) {
        let s = &mut self.st.set;
        let Some((a, light)) = self.st.skwd.colors.filter(|_| s.wall_skwd && s.wall_skwd_colors) else { return };
        let hex = format!("#{a:06x}");
        if hex != s.accent || light != s.light {
            s.accent = hex.clone();
            s.light = light;
            self.st.hex.set(&hex);
            self.settings_changed();
        }
    }

    /// sus propios fondos en este monitor no son necesarios: los dibuja skwd-paper
    pub fn skwd_draws(&self, out: &str) -> bool {
        self.st.set.wall_skwd && self.st.skwd.drawn.iter().any(|o| o == out)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn picks_an_image_or_its_frame() {
        let d = std::env::temp_dir().join(format!("aspire-skwd-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (img, th) = (d.join("a.png"), d.join("t.jpg"));
        std::fs::write(&img, b"x").unwrap();
        std::fs::write(&th, b"x").unwrap();
        let p = super::parse_pick(&json!({"type": "static", "path": img, "thumb": th}).to_string()).unwrap();
        assert_eq!(p.0, img);
        let p = super::parse_pick(&json!({"type": "video", "path": d.join("v.mp4"), "thumb": th}).to_string()).unwrap();
        assert_eq!((p.0, p.1.as_str()), (th.clone(), "video"));
        // GIF — imagen estática (primer marco); el marco de vista previa solo se necesita para tipos no soportados
        let gif = d.join("a.gif");
        std::fs::write(&gif, b"x").unwrap();
        assert_eq!(super::parse_pick(&json!({"type": "static", "path": gif, "thumb": th}).to_string()).unwrap().0, gif);
        assert!(super::parse_pick(&json!({"type": "we", "path": "", "thumb": ""}).to_string()).is_none());
        assert!(super::parse_pick(&json!({"type": "static", "path": "rel.png"}).to_string()).is_none());
        assert!(super::parse_pick("not json").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn colors_and_mode() {
        assert_eq!(super::parse_colors(r##"{"primary":"#ffb4a8","background":"#1a1110"}"##), Some((0xffb4a8, false)));
        assert_eq!(super::parse_colors(r##"{"primary":"#8f4a3f","surface":"#fff8f6"}"##), Some((0x8f4a3f, true)));
        assert_eq!(super::parse_colors(r##"{"primary":"#8f4a3fff"}"##), Some((0x8f4a3f, false)));
        assert!(super::parse_colors(r##"{"primary":"red"}"##).is_none());
    }
}
