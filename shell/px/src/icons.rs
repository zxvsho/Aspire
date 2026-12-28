// Iconos del tema (freedesktop: index.theme, Inherits y directorios por tamaño) y aplicaciones de
// archivos .desktop. Cada icono se dibuja una vez al tamaño necesario y se conserva en caché.

use crate::gfx::{Img, C};
use crate::theme::Theme;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum IconEdge {
    #[default]
    Soft,
    Dark,
    Off,
}

impl IconEdge {
    fn from_id(id: &str) -> IconEdge {
        match id {
            "dark" => IconEdge::Dark,
            "none" => IconEdge::Off,
            _ => IconEdge::Soft,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PixelStyle {
    pub ramp: [u32; 5],
    pub tint: bool,
    pub mix: f32,
    pub edge: IconEdge,
    pub cell: i32,
    pub vivid: f32,
    pub shade: bool,
}

impl PixelStyle {
    pub fn new(ramp: [u32; 5], tint: bool) -> PixelStyle {
        PixelStyle {
            ramp,
            tint,
            mix: 1.0,
            edge: IconEdge::Soft,
            cell: 0,
            vivid: 1.1,
            shade: true,
        }
    }

    pub fn from_json(v: &serde_json::Value, theme: &Theme) -> PixelStyle {
        let f = |key: &str, default: f32| {
            v.get(key)
                .and_then(|x| x.as_f64())
                .map_or(default, |x| x as f32)
        };
        let s = |key: &str| v.get(key).and_then(|x| x.as_str()).unwrap_or("");
        let b = |key: &str, default: bool| v.get(key).and_then(|x| x.as_bool()).unwrap_or(default);
        let tone = s("iconTone");
        let ramp = if tone == "mono" {
            theme.icon_ramp().map(|color| {
                let c = C(color);
                let (r, g, b) = c.rgbf();
                C::from_f(
                    0.299 * r + 0.587 * g + 0.114 * b,
                    0.299 * r + 0.587 * g + 0.114 * b,
                    0.299 * r + 0.587 * g + 0.114 * b,
                )
                .0
            })
        } else if tone == "duo" {
            [
                theme.icon_ramp()[0],
                crate::theme::scale_v(theme.red, 0.65).0,
                theme.red.0,
                theme.ember.0,
                crate::theme::scale_v(theme.ember, 1.25).0,
            ]
        } else if let Some(rgb) = crate::theme::parse_hex(tone) {
            let base = C::hex(rgb);
            [
                theme.icon_ramp()[0],
                crate::theme::scale_v(base, 0.52).0,
                crate::theme::scale_v(base, 0.78).0,
                base.0,
                crate::theme::scale_v(base, 1.25).0,
            ]
        } else {
            theme.icon_ramp()
        };
        PixelStyle {
            ramp,
            tint: b("iconTint", false),
            mix: f("iconMix", 1.0).clamp(0.0, 1.0),
            edge: IconEdge::from_id(s("iconEdge")),
            cell: v
                .get("iconCell")
                .and_then(|x| x.as_i64())
                .unwrap_or(0)
                .clamp(0, 6) as i32,
            vivid: f("iconVivid", 1.1).clamp(0.0, 2.0),
            shade: b("iconShade", true),
        }
    }

    fn pixel_engine(&self) -> crate::pixel::PixStyle {
        crate::pixel::PixStyle {
            ramp: self.ramp,
            tint: self.tint,
            mix: self.mix,
            edge: match self.edge {
                IconEdge::Soft => crate::pixel::Edge::Soft,
                IconEdge::Dark => crate::pixel::Edge::Dark,
                IconEdge::Off => crate::pixel::Edge::Off,
            },
            cell: self.cell,
            vivid: self.vivid,
            shade: self.shade,
        }
    }
}

struct ThemeDir {
    path: PathBuf,
    size: i32,
    scalable: bool,
    /// Posición de este tema en la cadena Inherits (0 es el seleccionado); se usa el primer tema que contiene el icono.
    theme: u16,
}

pub struct Icons {
    dirs: Vec<ThemeDir>,
    found: HashMap<(String, i32), Option<PathBuf>>,
    imgs: HashMap<(String, i32), Option<std::rc::Rc<Img>>>,
    style: PixelStyle,
    /// Representa los iconos de aplicaciones en estilo pixelado (iconPixel).
    pixel: bool,
    /// Copias pixeladas de imágenes externas (iconos de bandeja), indexadas por huella y estilo.
    pixeled: HashMap<u64, std::rc::Rc<Img>>,
}

pub fn icon_roots() -> Vec<PathBuf> {
    let h = crate::paths::home();
    let mut v = vec![crate::paths::data_dir().join("icons"), h.join(".icons")];
    v.extend(
        crate::paths::data_dirs()
            .into_iter()
            .map(|d| d.join("icons")),
    );
    v.push("/var/lib/flatpak/exports/share/icons".into());
    v
}

pub fn parse_ini(text: &str) -> Vec<(String, HashMap<String, String>)> {
    let mut out: Vec<(String, HashMap<String, String>)> = vec![];
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') && l.ends_with(']') {
            out.push((l[1..l.len() - 1].to_string(), HashMap::new()));
        } else if let Some((k, v)) = l.split_once('=') {
            if let Some(last) = out.last_mut() {
                last.1
                    .entry(k.trim().to_string())
                    .or_insert_with(|| v.trim().to_string());
            }
        }
    }
    out
}

/// Determina el tema de iconos del sistema cuando Ajustes está en «automático»: primero el de GTK (settings.ini), después
/// el de KDE (kdeglobals) y, como alternativa, Adwaita. No consulta gsettings para evitar iniciar otro proceso al arrancar.
pub fn system_theme() -> String {
    let cfg = crate::paths::config_dir();
    let mut got = None;
    for v in ["gtk-4.0", "gtk-3.0"] {
        let Ok(t) = std::fs::read_to_string(cfg.join(v).join("settings.ini")) else {
            continue;
        };
        got = t
            .lines()
            .find_map(|l| {
                l.trim().strip_prefix("gtk-icon-theme-name").map(|r| {
                    r.trim_start()
                        .trim_start_matches('=')
                        .trim()
                        .trim_matches('"')
                        .to_string()
                })
            })
            .filter(|s| !s.is_empty());
        if got.is_some() {
            break;
        }
    }
    if got.is_none() {
        if let Ok(t) = std::fs::read_to_string(cfg.join("kdeglobals")) {
            got = parse_ini(&t)
                .into_iter()
                .find(|(n, _)| n == "Icons")
                .and_then(|(_, m)| m.get("Theme").cloned())
                .filter(|s| !s.is_empty());
        }
    }
    let roots = icon_roots();
    let have = |t: &str| roots.iter().any(|r| r.join(t).join("index.theme").exists());
    got.filter(|t| have(t)).unwrap_or_else(|| {
        if have("Adwaita") {
            "Adwaita".into()
        } else {
            "hicolor".into()
        }
    })
}

impl Icons {
    pub fn new(theme: &str) -> Icons {
        let mut ic = Icons {
            dirs: vec![],
            found: HashMap::new(),
            imgs: HashMap::new(),
            style: PixelStyle::new(
                [0xff000000, 0xff404040, 0xff808080, 0xffb0b0b0, 0xffe0e0e0],
                false,
            ),
            pixel: false,
            pixeled: HashMap::new(),
        };
        let roots = icon_roots();
        let mut order: Vec<String> = vec![];
        let mut queue: Vec<String> = vec![if theme.is_empty() {
            system_theme()
        } else {
            theme.to_string()
        }];
        while let Some(t) = queue.pop() {
            if order.contains(&t) || t.is_empty() || t.contains('/') || t == "." || t == ".." {
                continue;
            }
            order.push(t.clone());
            let n = order.len() as u16 - 1;
            // Usa index.theme del primer directorio raíz que lo contenga; busca los directorios del tema en todas las raíces
            // (los iconos propios de ~/.local/share/icons/hicolor pueden existir sin su propio index.theme).
            let Some(txt) = roots
                .iter()
                .find_map(|r| std::fs::read_to_string(r.join(&t).join("index.theme")).ok())
            else {
                if queue.is_empty() && !order.iter().any(|x| x == "hicolor") {
                    queue.push("hicolor".into());
                }
                continue;
            };
            let ini = parse_ini(&txt);
            let head = ini.iter().find(|(n, _)| n == "Icon Theme");
            let mut inherits: Vec<String> = head
                .and_then(|(_, m)| m.get("Inherits"))
                .map(|s| s.split(',').map(|x| x.trim().to_string()).collect())
                .unwrap_or_default();
            inherits.reverse();
            queue.extend(inherits);
            let dirs: Vec<String> = head
                .and_then(|(_, m)| m.get("Directories"))
                .map(|s| {
                    s.split(',')
                        .map(|x| x.trim().to_string())
                        .filter(|x| !x.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            for d in dirs {
                // Evita recorridos de directorios introducidos por un index.theme de terceros.
                if Path::new(&d).components().any(|c| {
                    matches!(
                        c,
                        std::path::Component::ParentDir
                            | std::path::Component::RootDir
                            | std::path::Component::Prefix(_)
                    )
                }) {
                    continue;
                }
                let Some((_, m)) = ini.iter().find(|(n, _)| *n == d) else {
                    continue;
                };
                let size = m.get("Size").and_then(|s| s.parse().ok()).unwrap_or(48);
                let scale: i32 = m.get("Scale").and_then(|s| s.parse().ok()).unwrap_or(1);
                if scale != 1 {
                    continue;
                }
                let ctx = m.get("Context").map(|s| s.as_str()).unwrap_or("");
                if !matches!(
                    ctx,
                    "Applications"
                        | "Apps"
                        | "Status"
                        | "Devices"
                        | "Places"
                        | "Actions"
                        | "Panel"
                        | "Categories"
                        | ""
                ) {
                    continue;
                }
                let scalable = m.get("Type").map(|t| t == "Scalable").unwrap_or(false);
                for r in &roots {
                    let path = r.join(&t).join(&d);
                    if path.is_dir() {
                        ic.dirs.push(ThemeDir {
                            path,
                            size,
                            scalable,
                            theme: n,
                        });
                    }
                }
            }
            if queue.is_empty() && !order.iter().any(|x| x == "hicolor") {
                queue.push("hicolor".into());
            }
        }
        ic.dirs.push(ThemeDir {
            path: "/usr/share/pixmaps".into(),
            size: 48,
            scalable: false,
            theme: u16::MAX,
        });
        ic
    }

    /// Busca el archivo del icono al tamaño `want`: prioriza el primer tema de la cadena que lo contiene y, dentro de este,
    /// el tamaño exacto, el vectorial (para tamaños pequeños se rasteriza manualmente entre 16 y 24 px) o el tamaño mayor más cercano.
    /// Los iconos más pequeños que el solicitado se consideran al final, ya que ampliarlos produciría desenfoque o bloques.
    pub fn find(&mut self, name: &str, want: i32) -> Option<PathBuf> {
        if name.is_empty() || name.contains('\0') || name.contains("..") {
            return None;
        }
        let key = (name.to_string(), want);
        if let Some(p) = self.found.get(&key) {
            return p.clone();
        }
        let r = if name.starts_with('/') {
            Path::new(name).is_file().then(|| PathBuf::from(name))
        } else if name.contains('/') {
            None
        } else {
            let mut best: Option<(i32, u16, PathBuf)> = None;
            for d in &self.dirs {
                if let Some((_, th, _)) = &best {
                    if *th != d.theme {
                        break;
                    }
                }
                let Some(p) = ["svg", "png"]
                    .iter()
                    .map(|e| d.path.join(format!("{name}.{e}")))
                    .find(|p| p.exists())
                else {
                    continue;
                };
                let score = if d.scalable {
                    if want > 24 {
                        0
                    } else {
                        3
                    }
                } else if d.size == want {
                    0
                } else if d.size > want {
                    1 + (d.size - want) / 16
                } else {
                    100 + want - d.size
                };
                if best.as_ref().map(|(s, _, _)| score < *s).unwrap_or(true) {
                    best = Some((score, d.theme, p));
                }
            }
            best.map(|b| b.2)
        };
        if self.found.len() > 2048 {
            self.found.clear();
        }
        self.found.insert(key, r.clone());
        r
    }

    fn cache_img(&mut self, key: (String, i32), img: Option<std::rc::Rc<Img>>) {
        if self.imgs.len() > 512 {
            self.imgs.retain(|k, _| k.0.starts_with('\0'));
            if self.imgs.len() > 512 {
                self.imgs.clear();
            }
        }
        self.imgs.insert(key, img);
    }

    /// Carga un icono por nombre o ruta al tamaño indicado; devuelve None si no existe.
    pub fn get(&mut self, name: &str, size: i32) -> Option<std::rc::Rc<Img>> {
        let key = (name.to_string(), size);
        if let Some(i) = self.imgs.get(&key) {
            return i.clone();
        }
        let img = self
            .find(name, size)
            .and_then(|p| load_file(&p, size))
            .map(std::rc::Rc::new);
        self.cache_img(key, img.clone());
        img
    }

    /// Carga un icono desde un archivo (IconThemePath de las aplicaciones de bandeja), con caché por ruta y fecha de modificación
    /// para no leerlo y decodificarlo en cada redibujado de la barra.
    pub fn file(&mut self, p: &Path, size: i32) -> Option<std::rc::Rc<Img>> {
        let at = std::fs::metadata(p).ok()?.modified().ok()?;
        let key = (format!("\u{1}{}\u{1}{at:?}", p.display()), size);
        if let Some(i) = self.imgs.get(&key) {
            return i.clone();
        }
        let img = load_file(p, size).map(std::rc::Rc::new);
        self.cache_img(key, img.clone());
        img
    }

    /// Define el estilo de los iconos: colores, dibujo pixelado y sus opciones de celda, tono y contorno.
    pub fn set_style(&mut self, style: PixelStyle, pixel: bool) {
        if (self.style, self.pixel) != (style, pixel) {
            (self.style, self.pixel) = (style, pixel);
            self.imgs.retain(|k, _| !k.0.starts_with('\0'));
            self.pixeled.clear();
        }
    }

    /// Convierte una imagen ya preparada (icono de bandeja) al estilo pixelado de las aplicaciones; conserva las copias por
    /// huella de píxeles y estilo para que la barra no las recalcule cada segundo.
    pub fn pixeled(&mut self, img: &Img, size: i32) -> std::rc::Rc<Img> {
        let edge = match self.style.edge {
            IconEdge::Soft => 0,
            IconEdge::Dark => 1,
            IconEdge::Off => 2,
        };
        let mut h = crate::fnv(
            crate::FNV0,
            &[
                size as u32,
                self.style.tint as u32,
                self.style.cell as u32,
                self.style.mix.to_bits(),
                self.style.vivid.to_bits(),
                self.style.shade as u32,
                edge,
            ]
            .map(u32::to_le_bytes)
            .concat(),
        );
        for p in self.style.ramp.iter().chain(img.px.iter()) {
            h = crate::fnv(h, &p.to_le_bytes());
        }
        if let Some(i) = self.pixeled.get(&h) {
            return i.clone();
        }
        // Los iconos de bandeja cambian (parpadean o muestran contadores); evita acumular copias antiguas.
        if self.pixeled.len() > 64 {
            self.pixeled.clear();
        }
        let out = std::rc::Rc::new(pixelate(img, size, &self.style));
        self.pixeled.insert(h, out.clone());
        out
    }

    /// Devuelve el icono de una aplicación original o pixelado (cuadrícula nítida; véase pixelate). Si no existe en el tema ni
    /// hay un icono de respaldo, devuelve una ventana sencilla en tonos de la paleta para evitar un hueco en el dock.
    pub fn app(&mut self, name: &str, size: i32) -> Option<std::rc::Rc<Img>> {
        if !self.pixel {
            return self.app_raw(name, size).or_else(|| self.generic(size));
        }
        let key = (format!("\0{name}"), size);
        if let Some(i) = self.imgs.get(&key) {
            return i.clone();
        }
        // No almacena la imagen fuente grande en caché: guardar 192² píxeles por aplicación consumiría memoria innecesaria.
        let src = crate::pixel::source_size(size, &self.style.pixel_engine());
        let img = self
            .app_path(name, src)
            .and_then(|p| load_file(&p, src))
            .map(|r| std::rc::Rc::new(pixelate(&r, size, &self.style)))
            .or_else(|| self.generic(size));
        self.cache_img(key, img.clone());
        img
    }

    /// Busca el archivo del icono con alternativas: nombre original, nombre en minúsculas e icono genérico de aplicación.
    fn app_path(&mut self, name: &str, size: i32) -> Option<PathBuf> {
        let low = name.to_lowercase();
        self.find(name, size)
            .or_else(|| {
                if low != name {
                    self.find(&low, size)
                } else {
                    None
                }
            })
            .or_else(|| self.find("application-x-executable", size))
    }

    fn app_raw(&mut self, name: &str, size: i32) -> Option<std::rc::Rc<Img>> {
        let key = (name.to_string(), size);
        if let Some(i) = self.imgs.get(&key) {
            return i.clone();
        }
        let img = self
            .app_path(name, size)
            .and_then(|p| load_file(&p, size))
            .map(std::rc::Rc::new);
        self.cache_img(key, img.clone());
        img
    }

    /// Genera un icono de respaldo: una ventana con barra de título y cuadrícula en tonos de la paleta.
    fn generic(&mut self, size: i32) -> Option<std::rc::Rc<Img>> {
        const ART: [&str; 12] = [
            "oooooooooooo",
            "o3333333232o",
            "o3333333333o",
            "oooooooooooo",
            "o1111111111o",
            "o1222222221o",
            "o1211111121o",
            "o1211111121o",
            "o1222222221o",
            "o1111111111o",
            "o1111111111o",
            "oooooooooooo",
        ];
        let key = ("\0\0generic".to_string(), size);
        if let Some(i) = self.imgs.get(&key) {
            return i.clone();
        }
        if size <= 0 || size > 4096 {
            return None;
        }
        let cell = (size / 14).max(1);
        let off = (size - 12 * cell) / 2;
        let len = (size as usize).checked_mul(size as usize)?;
        let mut px = vec![0u32; len];
        for (y, row) in ART.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                let c = match ch {
                    b'o' => self.style.ramp[0],
                    b'1' => self.style.ramp[1],
                    b'2' => self.style.ramp[2],
                    _ => self.style.ramp[3],
                } | 0xff000000;
                for dy in 0..cell {
                    for dx in 0..cell {
                        let (px_, py) = (off + x as i32 * cell + dx, off + y as i32 * cell + dy);
                        if px_ >= 0 && py >= 0 && px_ < size && py < size {
                            px[(py * size + px_) as usize] = c;
                        }
                    }
                }
            }
        }
        let img = (size > 0).then(|| {
            std::rc::Rc::new(Img {
                w: size,
                h: size,
                px,
            })
        });
        self.imgs.insert(key, img.clone());
        img
    }

    pub fn drop_cache(&mut self) {
        self.imgs.clear();
        self.found.clear();
    }
}

/// Calcula la cuadrícula del icono pixelado de tamaño `size`: (celdas por lado, píxeles por celda). El tamaño de celda aumenta
/// por intervalos para que el icono tenga entre 16 y 30 celdas y no se vea borroso.
pub fn grid(size: i32) -> (i32, i32) {
    grid_with(size, 0)
}

fn grid_with(size: i32, requested: i32) -> (i32, i32) {
    let cell = match size {
        ..=29 => 1,
        30..=59 => 2,
        60..=89 => 3,
        _ => 4,
    };
    let cell = if requested > 0 {
        requested.min((size / 8).max(1))
    } else {
        cell
    };
    ((size / cell.max(1)).max(1), cell.max(1))
}

fn vivid(c: [u8; 3], strength: f32) -> [u8; 3] {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    [r, g, b].map(|v| {
        ((gray + (v - gray) * strength.clamp(0.0, 2.0)).clamp(0.0, 1.0) * 255.0).round() as u8
    })
}

fn shade(c: u32, factor: f32) -> u32 {
    let (r, g, b) = C(c).rgbf();
    C::from_f(r * factor, g * factor, b * factor).0
}

/// Convierte una imagen en un icono pixelado `size×size`: conserva las cuadrículas nativas y reduce imágenes suaves
/// mediante votos por área y paletas OKLab. Mantiene el quantizador anterior como respaldo para fuentes válidas.
pub fn pixelate(src: &Img, size: i32, style: &PixelStyle) -> Img {
    let upgraded = crate::pixel::pixelate(src, size, &style.pixel_engine());
    if upgraded.w == size && upgraded.h == size {
        return upgraded;
    }
    let valid_source = src.w > 0
        && src.h > 0
        && src.w <= 4096
        && src.h <= 4096
        && usize::try_from(src.w)
            .ok()
            .and_then(|w| usize::try_from(src.h).ok().and_then(|h| w.checked_mul(h)))
            .is_some_and(|len| src.px.len() >= len);
    if size <= 0 || size > 4096 || !valid_source {
        return upgraded;
    }
    // Respaldo de compatibilidad para una fuente válida si el conversor actualizado no puede producir un lienzo.
    let (g, cell) = grid_with(size, style.cell);
    let ramp = &style.ramp;
    let (w, h) = (src.w.max(1), src.h.max(1));
    let gu = g as usize;
    // 1. Promedio por área (canales premultiplicados).
    let mut cells = vec![[0u32; 4]; gu * gu];
    for ty in 0..g {
        let (y0, y1) = (
            ((ty as i64 * h as i64) / g as i64) as i32,
            ((((ty + 1) as i64 * h as i64) / g as i64) as i32)
                .max(((ty as i64 * h as i64) / g as i64) as i32 + 1)
                .min(h),
        );
        for tx in 0..g {
            let (x0, x1) = (
                ((tx as i64 * w as i64) / g as i64) as i32,
                ((((tx + 1) as i64 * w as i64) / g as i64) as i32)
                    .max(((tx as i64 * w as i64) / g as i64) as i32 + 1)
                    .min(w),
            );
            let mut s = [0u32; 4];
            let mut n = 0u32;
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = src.px.get((y * src.w + x) as usize).copied().unwrap_or(0);
                    s[0] += p >> 24;
                    s[1] += (p >> 16) & 255;
                    s[2] += (p >> 8) & 255;
                    s[3] += p & 255;
                    n += 1;
                }
            }
            cells[ty as usize * gu + tx as usize] = if n > 0 { s.map(|v| v / n) } else { [0; 4] };
        }
    }
    // 2. Silueta: umbral de cobertura del 50 %; elimina salientes y rellena huecos aislados.
    let raw: Vec<bool> = cells.iter().map(|c| c[0] >= 128).collect();
    let at =
        |m: &[bool], x: i32, y: i32| x >= 0 && y >= 0 && x < g && y < g && m[(y * g + x) as usize];
    let n4 = |m: &[bool], x: i32, y: i32| {
        at(m, x - 1, y) as u8
            + at(m, x + 1, y) as u8
            + at(m, x, y - 1) as u8
            + at(m, x, y + 1) as u8
    };
    let mut solid = raw.clone();
    for y in 0..g {
        for x in 0..g {
            let k = n4(&raw, x, y);
            let i = (y * g + x) as usize;
            if raw[i] && k <= 1 {
                solid[i] = false;
            } else if !raw[i] && k >= 3 {
                solid[i] = true;
            }
        }
    }
    // 3. Colores originales (sin alfa premultiplicado), reducidos a `k` mediante median cut.
    let mut cols: Vec<[u8; 3]> = Vec::new();
    let mut at_col: Vec<usize> = vec![usize::MAX; gu * gu];
    for (i, c) in cells.iter().enumerate() {
        if solid[i] {
            let a = c[0].max(1);
            let un = |v: u32| (v * 255 / a).min(255) as u8;
            at_col[i] = cols.len();
            cols.push(vivid([un(c[1]), un(c[2]), un(c[3])], style.vivid));
        }
    }
    let k = (g / 3).clamp(5, 10) as usize;
    let (pal, which) = median_cut(&cols, k);
    let lum = |c: &[u8; 3]| 299 * c[0] as u32 + 587 * c[1] as u32 + 114 * c[2] as u32;
    let tone: Vec<u32> = if style.tint {
        // Asigna tonos según luminosidad: el más oscuro del icono recibe ramp[1] y el más claro, ramp[4].
        let mut idx: Vec<usize> = (0..pal.len()).collect();
        idx.sort_by_key(|&i| lum(&pal[i]));
        let n = idx.len().max(2) - 1;
        let mut t = vec![0u32; pal.len()];
        for (r, &i) in idx.iter().enumerate() {
            let original =
                C::hex((pal[i][0] as u32) << 16 | (pal[i][1] as u32) << 8 | pal[i][2] as u32);
            let target = C(ramp[1 + (r * 3 + n / 2) / n] | 0xff000000);
            t[i] = original.lerp(target, style.mix).0;
        }
        t
    } else {
        pal.iter()
            .map(|c| 0xff000000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
            .collect()
    };
    // 4. Dibuja las celdas de `cell` píxeles y el contorno exterior de la silueta.
    let edge = ramp[0] | 0xff000000;
    let off = (size - g * cell) / 2;
    let Some(len) = (size as usize).checked_mul(size as usize) else {
        return Img {
            w: 0,
            h: 0,
            px: vec![],
        };
    };
    let mut px = vec![0u32; len];
    for y in 0..g {
        for x in 0..g {
            let i = (y * g + x) as usize;
            let inside = solid[i];
            let mut c = if inside {
                which
                    .get(at_col[i])
                    .and_then(|&j| tone.get(j))
                    .copied()
                    .unwrap_or(edge)
            } else {
                let beside = at(&solid, x - 1, y)
                    || at(&solid, x + 1, y)
                    || at(&solid, x, y - 1)
                    || at(&solid, x, y + 1);
                if !beside || style.edge == IconEdge::Off {
                    continue;
                }
                match style.edge {
                    IconEdge::Soft => ramp[1] | 0xff000000,
                    IconEdge::Dark => edge,
                    IconEdge::Off => continue,
                }
            };
            if inside && style.shade {
                let vertical = if g > 1 {
                    y as f32 / (g - 1) as f32
                } else {
                    0.5
                };
                c = shade(c, 1.12 - 0.28 * vertical);
            }
            for dy in 0..cell {
                let row = (off + y * cell + dy) * size + off + x * cell;
                for dx in 0..cell {
                    if let Some(p) = px.get_mut((row + dx) as usize) {
                        *p = c;
                    }
                }
            }
        }
    }
    Img {
        w: size,
        h: size,
        px,
    }
}

/// Reduce los colores a un máximo de `k` mediante median cut (promedio por grupo) y devuelve el grupo de cada color.
fn median_cut(cols: &[[u8; 3]], k: usize) -> (Vec<[u8; 3]>, Vec<usize>) {
    if cols.is_empty() {
        return (vec![], vec![]);
    }
    let range = |b: &[usize]| {
        (0..3)
            .map(|ch| {
                let (lo, hi) = b.iter().fold((255u8, 0u8), |(lo, hi), &i| {
                    (lo.min(cols[i][ch]), hi.max(cols[i][ch]))
                });
                (hi.saturating_sub(lo), ch)
            })
            .max()
            .unwrap_or((0, 0))
    };
    let mut boxes: Vec<Vec<usize>> = vec![(0..cols.len()).collect()];
    while boxes.len() < k {
        // Divide el grupo con mayor dispersión para conservar los colores raros pero vivos.
        let Some((bi, (r, ch))) = boxes
            .iter()
            .enumerate()
            .filter(|(_, b)| b.len() > 1)
            .map(|(i, b)| (i, range(b)))
            .max_by_key(|(_, (r, _))| *r)
        else {
            break;
        };
        if r < 8 {
            break;
        }
        let mut b = boxes.swap_remove(bi);
        b.sort_by_key(|&i| cols[i][ch]);
        let rest = b.split_off(b.len() / 2);
        boxes.push(b);
        boxes.push(rest);
    }
    let mut which = vec![0usize; cols.len()];
    for (bi, b) in boxes.iter().enumerate() {
        for &i in b {
            which[i] = bi;
        }
    }
    // Calcula los promedios de los grupos y realiza tres iteraciones de k-means: asigna cada color al centro más cercano,
    // no a su grupo original (de lo contrario, los reflejos poco frecuentes se mezclarían y perderían intensidad).
    let mut pal = vec![[0u8; 3]; boxes.len()];
    let dist = |a: &[u8; 3], b: &[u8; 3]| {
        let d = |c: usize, w: i32| w * (a[c] as i32 - b[c] as i32).pow(2);
        d(0, 3) + d(1, 4) + d(2, 2)
    };
    for pass in 0..4 {
        let mut sum = vec![[0u32; 4]; pal.len()];
        for (i, c) in cols.iter().enumerate() {
            let s = &mut sum[which[i]];
            for ch in 0..3 {
                s[ch] += c[ch] as u32;
            }
            s[3] += 1;
        }
        for (j, s) in sum.iter().enumerate() {
            if let Some(c) = std::num::NonZeroU32::new(s[3]) {
                let d = c.get();
                pal[j] = [s[0] / d, s[1] / d, s[2] / d].map(|v| v as u8);
            }
        }
        if pass == 3 {
            break;
        }
        for (i, c) in cols.iter().enumerate() {
            which[i] = (0..pal.len())
                .min_by_key(|&j| dist(c, &pal[j]))
                .unwrap_or(0);
        }
    }
    (pal, which)
}

/// Límites para imágenes externas (iconos de notificación, portadas e iconos de bandeja): tamaño del archivo y memoria del decodificador.
pub const MAX_FILE: u64 = 16 << 20;
pub const MAX_DECODE: u64 = 64 << 20;

/// Decodifica una imagen con límites de memoria y dimensiones: una «bomba» (100000×100000 en un PNG pequeño) no
/// disparará el consumo de memoria; el decodificador la rechazará.
pub fn decode(data: &[u8], max_alloc: u64) -> Option<image::DynamicImage> {
    let mut rd = image::ImageReader::new(std::io::Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(max_alloc);
    lim.max_image_width = Some(8192);
    lim.max_image_height = Some(8192);
    rd.limits(lim);
    rd.decode().ok()
}

/// Limpia la caché de miniaturas: elimina las que llevan 120 días sin abrir y limita el total a 512 MB; se ejecuta una vez al día en segundo plano.
pub fn thumbs_tidy() {
    crate::paths::tidy(
        &crate::paths::cache_dir().join("aspire-shell/thumbs"),
        120,
        512 << 20,
    );
}

/// where thumbnails live (~/.cache/aspire-shell/thumbs); key: path, modification time and size
pub fn thumb_path(path: &Path, mtime: i64, size: i32) -> PathBuf {
    let h = crate::fnv(
        crate::FNV0,
        format!("{}|{}|{}", path.display(), mtime, size).as_bytes(),
    );
    crate::paths::cache_dir()
        .join("aspire-shell/thumbs")
        .join(format!("{h:016x}.png"))
}

/// Genera una miniatura cuya dimensión mayor no excede `size`. aspire-files y el selector de fondos comparten la caché,
/// así que no vuelven a decodificar la imagen. No decodifica imágenes gigantes de más de 40 megapíxeles.
pub fn thumb(path: &Path, mtime: i64, size: i32) -> Option<image::RgbaImage> {
    use std::io::{BufReader, Seek, SeekFrom};
    if size <= 0 || size > 4096 {
        return None;
    }
    let cp = thumb_path(path, mtime, size);
    if let Some(img) = crate::paths::read_capped(&cp, MAX_FILE).and_then(|d| decode(&d, MAX_DECODE))
    {
        // Actualiza la fecha de acceso de la miniatura como máximo una vez por semana, no en cada lectura, para que
        // la limpieza de la caché (paths::tidy) solo elimine las imágenes que llevan mucho tiempo sin abrirse.
        if let Ok(m) = std::fs::metadata(&cp).and_then(|m| m.modified()) {
            if m.elapsed()
                .map(|d| d.as_secs() > 7 * 86_400)
                .unwrap_or(false)
            {
                let _ = std::fs::File::options()
                    .write(true)
                    .open(&cp)
                    .and_then(|f| f.set_modified(std::time::SystemTime::now()));
            }
        }
        return Some(img.into_rgba8());
    }
    // O_NONBLOCK + fstat evita que FIFO y archivos especiales bloqueen el proceso de miniaturas; no se vuelve a abrir la ruta.
    let mut f = crate::paths::open_regular(path, 64 << 20)?;
    let (w, h) = image::ImageReader::new(BufReader::new(&mut f))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()?;
    if (w as u64).saturating_mul(h as u64) > 40_000_000 {
        return None;
    }
    f.seek(SeekFrom::Start(0)).ok()?;
    let mut rd = image::ImageReader::new(BufReader::new(f))
        .with_guessed_format()
        .ok()?;
    let mut lim = image::Limits::default();
    lim.max_image_width = Some(16384);
    lim.max_image_height = Some(16384);
    lim.max_alloc = Some(256 << 20);
    rd.limits(lim);
    let t = rd
        .decode()
        .ok()?
        .thumbnail(size as u32, size as u32)
        .to_rgba8();
    let _ = std::fs::create_dir_all(cp.parent()?);
    let tmp = thumb_tmp(&cp);
    if t.save_with_format(&tmp, image::ImageFormat::Png).is_ok() {
        let _ = std::fs::rename(&tmp, &cp);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
    Some(t)
}

/// Ruta temporal para escribir una miniatura antes de terminar. aspire-files y el selector de fondos comparten la caché, por lo que un archivo
/// parcial (leído por la otra aplicación mientras se escribe, o dejado por una escritura interrumpida) no debe usar el nombre definitivo.
pub fn thumb_tmp(cp: &Path) -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    cp.with_extension(format!(
        "{}-{}.part",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ))
}

pub fn load_file(p: &Path, size: i32) -> Option<Img> {
    let data = crate::paths::read_capped(p, MAX_FILE)?;
    if p.extension()
        .map(|e| e == "svg" || e == "svgz")
        .unwrap_or(false)
    {
        return svg(&data, size);
    }
    Some(fit(decode(&data, MAX_DECODE)?.to_rgba8(), size))
}

#[cfg(feature = "svg")]
pub fn svg(data: &[u8], size: i32) -> Option<Img> {
    use resvg::{tiny_skia, usvg};
    use std::io::Read;
    if size <= 0 || size > 4096 {
        return None;
    }
    // Limita la descompresión de svgz antes de analizar el XML para evitar que una bomba gzip agote la memoria.
    let unpacked;
    let xml_bytes: &[u8] = if data.starts_with(&[0x1f, 0x8b]) {
        let mut buf = Vec::new();
        flate2::read::GzDecoder::new(data)
            .take(MAX_FILE + 1)
            .read_to_end(&mut buf)
            .ok()?;
        if buf.len() as u64 > MAX_FILE {
            return None;
        }
        unpacked = buf;
        &unpacked
    } else {
        if data.len() as u64 > MAX_FILE {
            return None;
        }
        data
    };
    let xml = std::str::from_utf8(xml_bytes).ok()?;
    // Desactiva la carga de href/URI de datos externos; por ejemplo, no lee <image href="/dev/zero"/> ni FIFO.
    let opt = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(xml, &opt).ok()?;
    let s = tree.size();
    let side = s.width().max(s.height());
    if !side.is_finite() || side <= 0.0 {
        return None;
    }
    let k = size as f32 / side;
    let dx = (size as f32 - s.width() * k) / 2.0;
    let dy = (size as f32 - s.height() * k) / 2.0;
    if !k.is_finite() || k <= 0.0 || !dx.is_finite() || !dy.is_finite() {
        return None;
    }
    let mut pm = tiny_skia::Pixmap::new(size as u32, size as u32)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_row(k, 0.0, 0.0, k, dx, dy),
        &mut pm.as_mut(),
    );
    let px = pm
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| (c[3] as u32) << 24 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32)
        .collect();
    Some(Img {
        w: size,
        h: size,
        px,
    })
}

#[cfg(not(feature = "svg"))]
pub fn svg(_data: &[u8], _size: i32) -> Option<Img> {
    None
}

/// Ajusta la imagen a `mw×mh`, mantiene la proporción y no agrega márgenes (vista previa de captura de pantalla).
pub fn fit_in(img: image::RgbaImage, mw: i32, mh: i32) -> Img {
    let (w, h) = (img.width().max(1) as f32, img.height().max(1) as f32);
    let k = (mw as f32 / w).min(mh as f32 / h).min(1.0);
    let (nw, nh) = (
        ((w * k).round() as u32).max(1),
        ((h * k).round() as u32).max(1),
    );
    let r = image::imageops::resize(&img, nw, nh, image::imageops::FilterType::Triangle);
    let px = r
        .pixels()
        .map(|p| {
            let [cr, cg, cb, ca] = p.0;
            let a = ca as u32;
            let m = |v: u8| (v as u32 * a + 127) / 255;
            a << 24 | m(cr) << 16 | m(cg) << 8 | m(cb)
        })
        .collect();
    Img {
        w: nw as i32,
        h: nh as i32,
        px,
    }
}

/// Ajusta la imagen a un cuadrado de tamaño `size` sin suavizado (los píxeles siguen siendo píxeles).
pub fn fit(img: image::RgbaImage, size: i32) -> Img {
    let (w, h) = (img.width() as i32, img.height() as i32);
    if size <= 0 || size > 4096 || w <= 0 || h <= 0 {
        return Img {
            w: 0,
            h: 0,
            px: vec![],
        };
    }
    let k = size as f32 / w.max(h) as f32;
    let (nw, nh) = (
        ((w as f32 * k).round() as i32).clamp(1, size),
        ((h as f32 * k).round() as i32).clamp(1, size),
    );
    let filter = if k < 1.0 {
        image::imageops::FilterType::Triangle
    } else {
        image::imageops::FilterType::Nearest
    };
    let r = image::imageops::resize(&img, nw as u32, nh as u32, filter);
    let mut px = vec![0u32; (size as usize).saturating_mul(size as usize)];
    let (ox, oy) = ((size - nw) / 2, (size - nh) / 2);
    for (x, y, p) in r.enumerate_pixels() {
        let [cr, cg, cb, ca] = p.0;
        let a = ca as u32;
        let m = |v: u8| (v as u32 * a + 127) / 255;
        let idx = ((y as i32 + oy) * size + x as i32 + ox) as usize;
        if idx < px.len() {
            px[idx] = a << 24 | m(cr) << 16 | m(cg) << 8 | m(cb);
        }
    }
    Img {
        w: size,
        h: size,
        px,
    }
}

/// Convierte la imagen tal cual (fondo de pantalla o portada) a ARGB premultiplicado.
pub fn from_rgba(img: &image::RgbaImage) -> Img {
    let px = img
        .pixels()
        .map(|p| {
            let [r, g, b, a] = p.0;
            let a32 = a as u32;
            let m = |v: u8| (v as u32 * a32 + 127) / 255;
            a32 << 24 | m(r) << 16 | m(g) << 8 | m(b)
        })
        .collect();
    Img {
        w: img.width() as i32,
        h: img.height() as i32,
        px,
    }
}

// ── Aplicaciones ────────────────────────────────────────────────────────────
#[derive(Clone, Debug, Default)]
pub struct App {
    pub id: String,
    pub name: String,
    pub generic: String,
    pub comment: String,
    pub keywords: String,
    pub icon: String,
    pub exec: String,
    pub terminal: bool,
    pub wm_class: String,
    /// MimeType de .desktop: tipos de archivo que puede abrir la aplicación.
    pub mime: Vec<String>,
    /// `Exec` contiene %f/%F/%u/%U; la aplicación acepta archivos.
    pub takes_files: bool,
}

fn app_dirs() -> Vec<PathBuf> {
    let mut v = vec![crate::paths::data_dir().join("applications")];
    v.extend(
        crate::paths::data_dirs()
            .into_iter()
            .map(|d| d.join("applications")),
    );
    v.push("/var/lib/flatpak/exports/share/applications".into());
    v.push(crate::paths::data_dir().join("flatpak/exports/share/applications"));
    v
}

fn localized(m: &HashMap<String, String>, key: &str) -> String {
    let lang = std::env::var("LANG").unwrap_or_default();
    let short: String = lang
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    for k in [
        format!("{key}[{}]", lang.split('.').next().unwrap_or("")),
        format!("{key}[{short}]"),
        key.to_string(),
    ] {
        if let Some(v) = m.get(&k) {
            return v.clone();
        }
    }
    String::new()
}

pub fn load_apps() -> Vec<App> {
    let desktops = current_desktops();
    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut out = vec![];
    for d in app_dirs() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        // Incluye subdirectorios (kde4/…) hasta un nivel.
        let subs: Vec<PathBuf> = files.iter().filter(|p| p.is_dir()).cloned().collect();
        for s in subs {
            if let Ok(rd) = std::fs::read_dir(&s) {
                files.extend(rd.flatten().map(|e| e.path()));
            }
        }
        for p in files {
            if p.extension().map(|e| e != "desktop").unwrap_or(true) {
                continue;
            }
            let id = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            if seen.contains_key(&id) {
                continue;
            }
            seen.insert(id.clone(), ());
            let Ok(txt) = std::fs::read_to_string(&p) else {
                continue;
            };
            let ini = parse_ini(&txt);
            let Some((_, m)) = ini.iter().find(|(n, _)| n == "Desktop Entry") else {
                continue;
            };
            if m.get("Type").map(|t| t != "Application").unwrap_or(false) {
                continue;
            }
            let yes = |k: &str| m.get(k).map(|v| v == "true").unwrap_or(false);
            if yes("NoDisplay") || yes("Hidden") {
                continue;
            }
            if !desktop_allowed(
                m.get("OnlyShowIn").map(|s| s.as_str()),
                m.get("NotShowIn").map(|s| s.as_str()),
                &desktops,
            ) {
                continue;
            }
            out.push(App {
                id,
                name: localized(m, "Name"),
                generic: localized(m, "GenericName"),
                comment: localized(m, "Comment"),
                keywords: localized(m, "Keywords").replace(';', " "),
                icon: m.get("Icon").cloned().unwrap_or_default(),
                exec: m.get("Exec").cloned().unwrap_or_default(),
                terminal: yes("Terminal"),
                wm_class: m.get("StartupWMClass").cloned().unwrap_or_default(),
                mime: m
                    .get("MimeType")
                    .map(|v| {
                        v.split(';')
                            .filter(|x| !x.is_empty())
                            .map(|x| x.to_string())
                            .collect()
                    })
                    .unwrap_or_default(),
                takes_files: m
                    .get("Exec")
                    .map(|e| {
                        let clean = e.replace("%%", "");
                        ["%f", "%F", "%u", "%U"].iter().any(|c| clean.contains(c))
                    })
                    .unwrap_or(false),
            });
        }
    }
    // Calcula la clave de orden una vez por aplicación, en vez de crear dos cadenas por comparación.
    out.sort_by_cached_key(|a| a.name.to_lowercase());
    out
}

/// Busca el icono de una ventana por app_id: archivo .desktop con el mismo nombre, StartupWMClass o último segmento del id.
pub fn icon_for(apps: &[App], app_id: &str) -> String {
    if app_id.is_empty() {
        return String::new();
    }
    if let Some(n) = app_id.strip_prefix("steam_app_") {
        return format!("steam_icon_{n}");
    }
    let low = app_id.to_lowercase();
    let tail = low.rsplit('.').next().unwrap_or(&low).to_string();
    let hit = apps
        .iter()
        .find(|a| a.id.to_lowercase() == low)
        .or_else(|| apps.iter().find(|a| a.wm_class.to_lowercase() == low))
        .or_else(|| {
            apps.iter()
                .find(|a| a.id.to_lowercase().rsplit('.').next() == Some(&tail))
        })
        .or_else(|| apps.iter().find(|a| a.name.to_lowercase() == low));
    match hit {
        Some(a) if !a.icon.is_empty() => a.icon.clone(),
        _ => app_id.to_string(),
    }
}

/// Convierte Exec de .desktop en argumentos; procesa comillas y escapes con barra invertida según la especificación Desktop Entry.
/// No usa un intérprete de comandos: inicia la aplicación directamente y no interpreta nombres de archivo como órdenes.
fn exec_words(exec: &str) -> Vec<String> {
    let mut v = vec![];
    let mut cur = String::new();
    let mut q = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => q = !q,
            '\\' if q => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ' ' if !q => {
                if !cur.is_empty() {
                    v.push(std::mem::take(&mut cur));
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        v.push(cur);
    }
    v
}

/// Expande códigos % dentro de un argumento Exec: %% → %, %f/%u → ruta/URI; elimina los demás códigos.
fn expand_exec_arg(arg: &str, file: Option<&str>, uri: Option<&str>) -> String {
    let mut out = String::with_capacity(arg.len());
    let mut it = arg.chars();
    while let Some(c) = it.next() {
        if c == '%' {
            match it.next() {
                Some('%') => out.push('%'),
                Some('f') => {
                    if let Some(f) = file {
                        out.push_str(f);
                    }
                }
                Some('u') => {
                    if let Some(u) = uri {
                        out.push_str(u);
                    }
                }
                Some(_) => {}
                None => out.push('%'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Devuelve los argumentos de Exec sin códigos %.
pub fn exec_argv(exec: &str) -> Vec<String> {
    exec_words(exec)
        .into_iter()
        .filter_map(|a| {
            if a == "%%" {
                return Some("%".into());
            }
            if a.len() == 2 && a.starts_with('%') {
                return None;
            }
            let s = expand_exec_arg(&a, None, None);
            (!s.is_empty()).then_some(s)
        })
        .collect()
}

/// Construye los argumentos de Exec con archivos: %f/%u crea una ejecución por archivo; %F/%U agrega todos en una sola;
/// si no hay códigos de archivo, los añade al final.
pub fn exec_with(exec: &str, files: &[PathBuf]) -> Vec<Vec<String>> {
    let raw = exec_words(exec);
    let uri = |p: &PathBuf| file_uri(p);
    let path = |p: &PathBuf| p.to_string_lossy().to_string();
    let multi = raw.iter().any(|a| a == "%F" || a == "%U");
    let has_code = |a: &str, code: char| {
        let mut it = a.chars();
        while let Some(c) = it.next() {
            if c == '%' {
                match it.next() {
                    Some('%') => {}
                    Some(x) if x == code => return true,
                    _ => {}
                }
            }
        }
        false
    };
    let single = raw.iter().any(|a| has_code(a, 'f') || has_code(a, 'u'));
    let build = |set: &[PathBuf]| -> Vec<String> {
        let fp = set.first().map(path);
        let fu = set.first().map(uri);
        let mut out = vec![];
        for a in &raw {
            match a.as_str() {
                "%F" => out.extend(set.iter().map(path)),
                "%U" => out.extend(set.iter().map(uri)),
                "%f" => out.extend(fp.clone()),
                "%u" => out.extend(fu.clone()),
                "%%" => out.push("%".into()),
                x if x.len() == 2 && x.starts_with('%') => {}
                x => {
                    let s = expand_exec_arg(x, fp.as_deref(), fu.as_deref());
                    if !s.is_empty() {
                        out.push(s);
                    }
                }
            }
        }
        out
    };
    if multi || files.is_empty() {
        vec![build(files)]
    } else if single {
        files
            .iter()
            .map(|f| build(std::slice::from_ref(f)))
            .collect()
    } else {
        let mut v = build(&[]);
        v.extend(files.iter().map(path));
        vec![v]
    }
}

/// Convierte una ruta al formato file:// con codificación porcentual.
pub fn file_uri(p: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut s = String::from("file://");
    // Conserva los bytes originales de la ruta para que los nombres que no sean UTF-8 no se conviertan en «�».
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Devuelve los entornos de escritorio actuales de XDG_CURRENT_DESKTOP o MangoWM.
fn current_desktops() -> Vec<String> {
    let mut v: Vec<String> = std::env::var("XDG_CURRENT_DESKTOP")
        .unwrap_or_default()
        .split(':')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    if v.is_empty() && std::env::var_os("MANGO_INSTANCE_SIGNATURE").is_some() {
        v.push("mango".into());
    }
    v
}

/// Comprueba OnlyShowIn / NotShowIn según la especificación freedesktop Desktop Entry.
fn desktop_allowed(only: Option<&str>, not: Option<&str>, desktops: &[String]) -> bool {
    let matches_any = |list: &str| {
        list.split(';')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .any(|x| desktops.iter().any(|d| d.eq_ignore_ascii_case(x)))
    };
    if let Some(o) = only {
        if !o.split(';').any(|x| !x.trim().is_empty()) {
            // Un OnlyShowIn vacío no impone restricciones.
        } else if !matches_any(o) {
            return false;
        }
    }
    if let Some(n) = not {
        if matches_any(n) {
            return false;
        }
    }
    true
}

/// Convierte una URI file:// a ruta; devuelve None para otros esquemas y hosts remotos.
pub fn uri_path(u: &str) -> Option<PathBuf> {
    let rest = u.trim().strip_prefix("file://")?;
    let rest = if rest.starts_with('/') {
        rest
    } else {
        rest.strip_prefix("localhost/")?
    };
    let b = rest.as_bytes();
    let mut out = Vec::with_capacity(b.len() + 1);
    if !rest.starts_with('/') {
        out.push(b'/');
    }
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) =
                u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16)
            {
                if v == 0 {
                    return None;
                }
                out.push(v);
                i += 3;
                continue;
            }
        }
        if b[i] == 0 {
            return None;
        }
        out.push(b[i]);
        i += 1;
    }
    use std::os::unix::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
}

#[cfg(test)]
mod tests {
    use super::{desktop_allowed, pixelate, uri_path, IconEdge, PixelStyle};
    use crate::gfx::Img;

    #[test]
    fn desktop_entry_only_and_not_show_in() {
        let mango = vec!["mango".to_string()];
        // Un «;» final en OnlyShowIn=GNOME; no debe permitir todas las aplicaciones.
        assert!(!desktop_allowed(Some("GNOME;"), None, &mango));
        assert!(desktop_allowed(Some("mango;"), None, &mango));
        assert!(desktop_allowed(Some("mango;MangoWM;"), None, &mango));
        assert!(!desktop_allowed(None, Some("mango;"), &mango));
        assert!(desktop_allowed(None, Some("GNOME;"), &mango));
    }

    #[test]
    fn uri_path_rejects_remote_host() {
        assert_eq!(
            uri_path("file:///tmp/a%20b.png").as_deref(),
            Some(std::path::Path::new("/tmp/a b.png"))
        );
        assert_eq!(
            uri_path("file://localhost/tmp/a.png").as_deref(),
            Some(std::path::Path::new("/tmp/a.png"))
        );
        assert!(uri_path("file://evil.example/etc/passwd").is_none());
        assert!(uri_path("file:///tmp/a%00b.png").is_none());
    }

    #[test]
    fn pixel_icon_style_reads_tone_and_rendering_controls() {
        let theme = crate::theme::Theme::new(0x7daea3, 1.0, 0.9, 0.0, 1.0, false);
        let value = serde_json::json!({"iconTone":"duo", "iconTint":true, "iconMix":0.4, "iconEdge":"dark", "iconCell":5, "iconVivid":1.7, "iconShade":false});
        let style = PixelStyle::from_json(&value, &theme);
        assert_eq!(style.edge, IconEdge::Dark);
        assert_eq!(style.cell, 5);
        assert_eq!(style.mix, 0.4);
        assert_eq!(style.vivid, 1.7);
        assert!(!style.shade);
        assert!(style.tint);
        assert_eq!(style.ramp[2], theme.red.0);
    }

    #[test]
    fn pixelate_edge_can_be_disabled_and_requested_cell_size_is_used() {
        let mut px = vec![0; 64 * 64];
        for y in 16..48 {
            for x in 16..48 {
                px[y * 64 + x] = 0xffe02030;
            }
        }
        let src = Img { w: 64, h: 64, px };
        let base = PixelStyle {
            ramp: [0xff101010, 0xff303030, 0xff606060, 0xff909090, 0xffc0c0c0],
            tint: false,
            mix: 1.0,
            edge: IconEdge::Dark,
            cell: 2,
            vivid: 1.0,
            shade: false,
        };
        let dark = pixelate(&src, 32, &base);
        let plain = pixelate(
            &src,
            32,
            &PixelStyle {
                edge: IconEdge::Off,
                ..base
            },
        );
        assert_eq!((dark.w, dark.h, dark.px.len()), (32, 32, 1024));
        assert!(
            dark.px.iter().filter(|&&c| c != 0).count()
                > plain.px.iter().filter(|&&c| c != 0).count()
        );
        assert!(dark.px.contains(&base.ramp[0]));
    }

    #[test]
    fn exec_percent_and_inline_codes() {
        assert_eq!(
            super::exec_argv("app %% --file=%f %U"),
            vec!["app", "%", "--file="]
        );
        let files = vec![std::path::PathBuf::from("/tmp/a.png")];
        assert_eq!(
            super::exec_with("app --file=%f %%", &files),
            vec![vec!["app", "--file=/tmp/a.png", "%"]]
        );
    }

    #[cfg(feature = "svg")]
    #[test]
    fn svg_blocks_external_href_and_bad_size() {
        let evil = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><image href="/dev/zero" width="16" height="16"/></svg>"#;
        let img = super::svg(evil, 16).expect("renders without reading /dev/zero");
        assert_eq!((img.w, img.h), (16, 16));
        assert!(super::svg(evil, 0).is_none());
        assert!(super::svg(evil, -10).is_none());
        assert!(super::svg(evil, 99999).is_none());
    }
}
