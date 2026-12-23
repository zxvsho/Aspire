// Imágenes generadas para el README en .github/assets: logotipo pixelado y tarjetas de funciones (una imagen por
// idioma), con recursos del propio proyecto: colores del sistema de temas, iconos `icon7` de `gfx.rs` en aspire-px y fuentes de
// fonts/. Comando: aspire-dev readme-art [#acento].

use crate::recolor_math::{derive, rgb as hex_rgb, wallpaper_img, P};
use ab_glyph::{point, Font, FontRef, ScaleFont};
use image::{imageops, Rgba, RgbaImage};
use regex::Regex;
use std::collections::BTreeMap;

const BAYER: [f64; 16] = [0., 8., 2., 10., 12., 4., 14., 6., 3., 11., 1., 9., 15., 7., 13., 5.];

type C = Rgba<u8>;

fn c4(h: &str) -> C {
    let (r, g, b) = hex_rgb(h);
    Rgba([r as u8, g as u8, b as u8, 255])
}

struct D<'a> {
    im: RgbaImage,
    font: FontRef<'a>,
    p: P,
    icons: BTreeMap<String, Vec<String>>,
}

impl D<'_> {
    fn col(&self, k: &str) -> C {
        c4(self.p.g(k))
    }
    fn point(&mut self, x: i64, y: i64, c: C) {
        if x >= 0 && y >= 0 && (x as u32) < self.im.width() && (y as u32) < self.im.height() {
            self.im.put_pixel(x as u32, y as u32, c);
        }
    }
    /// Dibuja un rectángulo, incluidos sus bordes.
    fn rect(&mut self, x0: i64, y0: i64, x1: i64, y1: i64, c: C) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.point(x, y, c);
            }
        }
    }
    fn notched(&mut self, x: i64, y: i64, w: i64, h: i64, c: C) {
        self.rect(x + 2, y, x + w - 3, y + h - 1, c);
        self.rect(x, y + 2, x + w - 1, y + h - 3, c);
        for (a, b) in [(x + 1, y + 1), (x + w - 2, y + 1), (x + 1, y + h - 2), (x + w - 2, y + h - 2)] {
            self.point(a, b, c);
        }
    }
    /// Dibuja un rectángulo con esquinas recortadas, borde de 1 px y sombra sólida (como `pxbox` en `gfx.rs`).
    #[allow(clippy::too_many_arguments)]
    fn pxbox(&mut self, x: i64, y: i64, w: i64, h: i64, fill: C, edge: C, shadow: Option<C>) {
        if let Some(s) = shadow {
            self.notched(x + 3, y + 3, w, h, s);
        }
        self.notched(x, y, w, h, edge);
        self.notched(x + 1, y + 1, w - 2, h - 2, fill);
    }
    fn icon(&mut self, name: &str, x: i64, y: i64, cell: i64, c: C) {
        let rows = self.icons.get(name).cloned().unwrap_or_default();
        for (j, row) in rows.iter().enumerate() {
            for (i, ch) in row.chars().enumerate() {
                if ch == '#' {
                    let (i, j) = (i as i64, j as i64);
                    self.rect(x + i * cell, y + j * cell, x + (i + 1) * cell - 1, y + (j + 1) * cell - 1, c);
                }
            }
        }
    }
    fn dissolve(&mut self, x: i64, y: i64, w: i64, h: i64, c: C) {
        for yy in 0..h {
            for xx in 0..w {
                if BAYER[((yy & 3) * 4 + (xx & 3)) as usize] / 16.0 < 1.0 - xx as f64 / w as f64 {
                    self.point(x + xx, y + yy, c);
                }
            }
        }
    }
    fn scale(&self, size: f32) -> ab_glyph::PxScale {
        // Tamaño en píxeles por em, no por altura de línea.
        let k = self.font.height_unscaled() / self.font.units_per_em().unwrap_or(1000.0);
        ab_glyph::PxScale::from(size * k)
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        let f = self.font.as_scaled(self.scale(size));
        // FreeType con hinting: el avance se redondea a píxeles enteros.
        let mut w = 0.0;
        let mut prev = None;
        for c in s.chars() {
            let id = f.glyph_id(c);
            if let Some(p) = prev {
                w += f.kern(p, id).round();
            }
            w += f.h_advance(id).round();
            prev = Some(id);
        }
        w
    }
    /// Dibuja en píxeles enteros, sin suavizado.
    fn text(&mut self, x: f32, y: f32, s: &str, size: f32, c: C) {
        let scale = self.scale(size);
        let font = self.font.clone();
        let f = font.as_scaled(scale);
        let base = y + f.ascent().ceil();
        let mut pen = x;
        let mut prev = None;
        for ch in s.chars() {
            let id = f.glyph_id(ch);
            if let Some(p) = prev {
                pen += f.kern(p, id).round();
            }
            prev = Some(id);
            let g = id.with_scale_and_position(scale, point(pen, base));
            if let Some(o) = font.outline_glyph(g) {
                let b = o.px_bounds();
                let mut hits = vec![];
                o.draw(|gx, gy, v| {
                    if v >= 0.5 {
                        hits.push((b.min.x as i64 + gx as i64, b.min.y as i64 + gy as i64));
                    }
                });
                for (a, q) in hits {
                    self.point(a, q, c);
                }
            }
            pen += f.h_advance(id).round();
        }
    }
}

const CARDS: [[&str; 7]; 10] = [
    ["ram", "~15 MB shell", "bar, dock, launcher, widgets: one Rust binary", "for MangoWM", "шелл на 15 МБ", "бар, док, лаунчер, виджеты: один бинарь", "на Rust для MangoWM"],
    ["drop", "one accent", "pick a colour: Qt, KDE, GTK, kitty, browser,", "the cursor and the login screen follow", "один акцент", "выбери цвет: Qt, KDE, GTK, kitty, браузер,", "курсор и экран входа перекрасятся"],
    ["lock", "login screen", "our own greeter in Rust: the lock screen's", "face; greetd checks the password", "экран входа", "свой, на Rust: лицо экрана блокировки;", "пароль проверяет greetd"],
    ["play", "made for games", "own MangoWM config; notifications wait and", "power goes to max while you play", "для игр", "свой MangoWM; уведомления ждут,", "уведомления ждут, питание на максимум"],
    ["folder", "files and player", "aspire-files: tabs, split view, trash and the", "apps get file dialogs; aspire-view and play", "файлы и плеер", "aspire-files: вкладки, корзина и диалог", "выбора файлов для всех; просмотр, плеер"],
    ["camera", "screenshots", "area, window or screen; loupe, colour picker,", "pen, arrows, mosaic, numbered badges", "скриншоты", "область, окно или экран; лупа, пипетка,", "перо, стрелки, мозаика, номерки"],
    ["eye", "stream curtain", "viewers of a stream see a frozen, blurred", "screen while you keep working", "шторка стрима", "зрители видят размытый стоп-кадр,", "а ты спокойно работаешь дальше"],
    ["down", "signed updates", "one click or aspire-shell update; built locally", "tags checked by the author's key, rollback", "обновления", "в один клик или aspire-shell update, сборка", "из исходников, подпись автора, откат"],
    ["screen", "any distro", "Arch, Fedora, Debian, openSUSE, Void, Alpine,", "Gentoo: one installer; NixOS: a flake", "8 дистрибутивов", "Arch, Fedora, Debian, openSUSE, Void, Alpine,", "Gentoo — установщик; NixOS — flake"],
    ["text", "eight languages", "en ru pt-BR es de fr uk pl,", "switched live, the login screen too", "восемь языков", "en ru pt-BR es de fr uk pl,", "на лету, экран входа тоже"],
];

/// Usa el acento de la paleta de la shell, igual que en las capturas; si no hay ajustes, usa «blood».
fn accent(root: &std::path::Path) -> String {
    let st: serde_json::Value = std::env::var_os("HOME").and_then(|h| std::fs::read_to_string(std::path::Path::new(&h).join(".config/aspire-shell/shell.json")).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let choices = std::fs::read_to_string(root.join("installer/choices.sh")).unwrap_or_default();
    let list = |name: &str| Regex::new(&format!(r"{name}=\(([^)]*)\)")).ok().and_then(|r| r.captures(&choices).map(|m| m[1].split_whitespace().map(String::from).collect::<Vec<_>>())).unwrap_or_default();
    let (ids, hexes) = (list("PAL_ID"), list("PAL_HEX"));
    let own = st["accent"].as_str().unwrap_or("").trim_start_matches('#').to_string();
    if own.len() == 6 && own.bytes().all(|b| b.is_ascii_hexdigit()) {
        return format!("#{own}");
    }
    let want = st["palette"].as_str().unwrap_or("blood");
    format!("#{}", ids.iter().zip(hexes.iter()).find(|(i, _)| i.as_str() == want).map_or("c4161c", |(_, h)| h.as_str()))
}

/// Obtiene los iconos de 7×7 de la biblioteca aspire-px (`shell/px` de este repositorio).
fn icons(root: &std::path::Path) -> BTreeMap<String, Vec<String>> {
    let src = std::fs::read_to_string(root.join("shell/px/src/gfx.rs")).unwrap_or_default();
    let block = Regex::new(r#""(\w+)" => &\[((?:"[.#]{7}",? ?){7})\]"#).unwrap();
    let row = Regex::new(r#""([.#]{7})""#).unwrap();
    block.captures_iter(&src).map(|m| (m[1].to_string(), row.captures_iter(&m[2]).map(|r| r[1].to_string()).collect())).collect()
}

/// Reúne todas las tarjetas en una ventana: cabecera, fondo punteado y cuadrícula de 2×N, en una sola imagen.
fn features(d: &mut D, lang: &str) -> Result<RgbaImage, String> {
    let (w, pad, gap, hh, ch) = (452i64, 10i64, 8i64, 18i64, 60i64);
    let cw = (w - 2 * pad - gap) / 2;
    let rows = (CARDS.len() as i64 + 1) / 2;
    let h = hh + pad + rows * ch + (rows - 1) * gap + pad;
    d.im = RgbaImage::new((w + 4) as u32, (h + 4) as u32);
    let (bg, border, surface, panel, accent, bright, on_accent, code, text, dim, faint) = (d.col("bg"), d.col("border"), d.col("surface"), d.col("panel"), d.col("accent"), d.col("bright"), d.col("onAccent"), d.col("codeBg"), d.col("text"), d.col("textDim"), d.col("textFaint"));
    d.pxbox(0, 0, w, h, bg, border, Some(Rgba([0, 0, 0, 160])));
    // Cuadrícula de puntos, como en el fondo de pantalla.
    for yy in (hh + 6..h - 2).step_by(8) {
        for xx in (6..w - 2).step_by(8) {
            d.point(xx, yy, surface);
        }
    }
    d.rect(2, 1, w - 3, hh - 1, panel);
    d.rect(1, 2, w - 2, hh - 1, panel);
    d.rect(1, hh, w - 2, hh, border);
    d.rect(10, hh / 2 - 3, 15, hh / 2 + 2, accent);
    let (title, sub) = if lang == "en" { ("aspire", "a pixel desktop shell for Wayland") } else { ("aspire", "пиксельный шелл для Wayland") };
    d.text(22.0, 4.0, title, 8.0, text);
    let tw = d.width(title, 8.0);
    d.text(24.0 + tw, 4.0, sub, 8.0, faint);
    d.dissolve(w - 130, 2, 120, hh - 3, surface);
    for (k, c) in CARDS.iter().enumerate() {
        let k = k as i64;
        let (t, l1, l2) = if lang == "en" { (c[1], c[2], c[3]) } else { (c[4], c[5], c[6]) };
        let (x, y) = (pad + (k % 2) * (cw + gap), hh + pad + (k / 2) * (ch + gap));
        let room = (cw - 46 - 8) as f32;
        let up = t.to_uppercase();
        for (s, size) in [(up.as_str(), 16.0), (l1, 8.0), (l2, 8.0)] {
            if d.width(s, size) > room {
                return Err(format!("readme-art: «{s}» is {:.0} px wide, the card has {room}", d.width(s, size)));
            }
        }
        d.pxbox(x, y, cw, ch, panel, border, Some(code));
        d.pxbox(x + 10, y + 10, 25, 25, accent, bright, None);
        d.icon(c[0], x + 12, y + 12, 3, on_accent);
        d.text((x + 46) as f32, (y + 6) as f32, &up, 16.0, text);
        d.rect(x + 46, y + 27, x + 46 + 15, y + 28, accent);
        d.text((x + 46) as f32, (y + 33) as f32, l1, 8.0, dim);
        d.text((x + 46) as f32, (y + 44) as f32, l2, 8.0, dim);
    }
    Ok(imageops::resize(&d.im, d.im.width() * 2, d.im.height() * 2, imageops::FilterType::Nearest))
}

/// Vista previa para el enlace (GitHub → Settings → Social preview, 1280×640): fondo de la paleta y logotipo de Aspire.
fn social(d: &mut D) -> RgbaImage {
    let (w, h) = (640i64, 320i64);
    let wall = wallpaper_img(&d.p, w as u32, h as u32);
    d.im = image::DynamicImage::ImageRgb8(wall).to_rgba8();
    let (text, dim, faint, accent) = (d.col("text"), d.col("textDim"), d.col("textFaint"), d.col("accent"));
    d.text(56.0, 120.0, "ASPIRE", 30.0, accent);
    let tx = 240.0;
    d.text(tx, 104.0, "Aspire Shell", 42.0, text);
    d.rect(tx as i64, 160, tx as i64 + 31, 163, accent);
    d.text(tx, 176.0, "a pixel-art desktop shell for Wayland", 16.0, dim);
    d.text(tx, 204.0, "MangoWM · Rust · own file manager · one accent for every app", 8.0, faint);
    imageops::resize(&d.im, (w * 2) as u32, (h * 2) as u32, imageops::FilterType::Nearest)
}

pub fn run(args: &[String]) -> i32 {
    let root = crate::root();
    let out = root.join(".github/assets");
    let _ = std::fs::create_dir_all(&out);
    let acc = args.first().cloned().unwrap_or_else(|| accent(&root));
    let tiny = match std::fs::read(root.join("fonts/Tiny5.ttf")) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("readme-art: fonts/Tiny5.ttf: {e}");
            return 1;
        }
    };
    let Ok(font) = FontRef::try_from_slice(&tiny) else { return 1 };
    let p = derive(&acc, 1.0, false);
    let mut d = D { im: RgbaImage::new(1, 1), font, p, icons: icons(&root) };
    if std::fs::copy(out.join("aspire-logo.svg"), out.join("logo.svg")).is_err() {
        return 1;
    }
    for lang in ["en", "ru"] {
        match features(&mut d, lang) {
            Ok(im) => {
                if !save_png(&out.join(format!("features-{lang}.png")), im.width(), im.height(), im.as_raw(), image::ExtendedColorType::Rgba8) {
                    return 1;
                }
            }
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        }
    }
    let soc = social(&mut d);
    let soc = image::DynamicImage::ImageRgba8(soc).to_rgb8();
    if !save_png(&out.join("social.png"), soc.width(), soc.height(), soc.as_raw(), image::ExtendedColorType::Rgb8) {
        return 1;
    }
    println!("readme-art: logo, features-{{en,ru}}.png ({} cards) and social.png in .github/assets", CARDS.len());
    0
}

/// Guarda PNG con compresión alta: `save()` de image 0.25 es rápido, pero genera archivos entre 4 y 15 veces mayores que se guardan en Git.
fn save_png(path: &std::path::Path, w: u32, h: u32, data: &[u8], color: image::ExtendedColorType) -> bool {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    use image::ImageEncoder;
    let Ok(f) = std::fs::File::create(path) else { return false };
    PngEncoder::new_with_quality(std::io::BufWriter::new(f), CompressionType::Best, FilterType::Adaptive).write_image(data, w, h, color).is_ok()
}
