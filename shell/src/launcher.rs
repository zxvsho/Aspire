// Меню программ (стиль style1 из Aspire-dots: поиск с лупой и шесть строк без шапки)
// y буфер обмена (панель aspire-clip: слева список, справа предпросмотр целиком) —
// две отдельные поверхности; Tab переключает одну другой. Частые программы — выше.
// В поиске ещё и действия системы
// («сон», «заблокировать», «настройки»…), открытые окна, места в настройках («vrr» → экраны)
// и калькулятор («2+2»). Префиксы: «=» считать, «>» команда в терминале, «/» файлы в домашней
// папке, «?» только настройки. В буфере: закреплённое сверху (хранится копией, переживает
// очистку и ротацию cliphist), Ctrl+P — закрепить, Del — удалить. Ctrl+A выделяет поиск,
// Ctrl+C копирует выделенное (или ответ калькулятора).

use crate::app::{App, Modal, Msg, SKind, State};
use crate::config;
use crate::font::PX;
use crate::gfx::{BoxStyle, C, Img, R};
use crate::icons::{exec_argv, App as DApp};
use crate::wm::Win;
use crate::ui::{Act, Cur, Field, Tone, Ui};
use calloop::channel::Sender;
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// programas (clásico): ventana estrecha y centrada, seis líneas visibles
pub const SIZE: (i32, i32) = (520, 304);
/// tarjetas: tarjetas más altas y elevadas, seis visibles
pub const SIZE_CARD: (i32, i32) = (540, 384);
/// panel de imagen y lista compacta con nueve filas
pub const SIZE_STYLE5: (i32, i32) = (820, 460);
/// cuadrícula centrada de dos columnas y nueve filas
pub const SIZE_POWER3: (i32, i32) = (760, 482);
/// cuadrícula de cinco columnas por tres filas de mosaicos
pub const SIZE_POWER5: (i32, i32) = (740, 400);
/// panel de mosaicos centrado, con búsqueda y cuadrícula de dos columnas
pub const SIZE_BOTTOM: (i32, i32) = (760, 400);
/// ancho del panel de imagen de style5 y medidas de su banner (coinciden con el marco útil)
pub const STYLE5_IMG_W: i32 = 340;
const STYLE5_BANNER: (u32, u32) = (340, 452);
const STYLE5_STEP: i32 = 48;
const STYLE5_ROW: i32 = 44;
/// portapapeles (aspire-clip): panel ancho de dos columnas
pub const CLIP_SIZE: (i32, i32) = (960, 540);
/// altura de fila en programas (clásico: icono de 20 px con aire alrededor)
const ROW_A: i32 = 36;
/// altura de las tarjetas del estilo «tarjetas»
const ROW_CARD: i32 = 44;
/// altura de fila en el portapapeles (aspire-clip)
const ROW_C: i32 = 36;
/// строк, видимых у программ (clásico, tarjetas, style5, power3) и у буфера
const ROWS_A: usize = 6;
const ROWS_CARD: usize = 6;
const ROWS_STYLE5: usize = 9;
const ROWS_POWER3: usize = 9;
const COLS_POWER3: usize = 2;
const MIN_ROWS_POWER3: usize = 5;
const ROWS_BOTTOM: usize = 5;
const COLS_BOTTOM: usize = 2;
/// columnas y filas visibles de la cuadrícula power5
const POWER5_COLS: usize = 5;
const POWER5_ROWS: usize = 3;
const ROWS_C: usize = 11;
/// миниатюра картинки из буфера в строке списка
const TW: i32 = 48;
const TH: i32 = 24;
/// предпросмотр картинки в правой панели буфера: вписать с сохранением пропорций
const PREV_W: u32 = 510;
const PREV_H: u32 = 480;
/// отступы предпросмотра буфера от краёв правой панели
pub const CLIP_PAD: i32 = 20;
/// ширина левой панели буфера (список) от полной ширины кадра
pub fn clip_left_w(fr_w: i32) -> i32 {
    fr_w * 42 / 100
}
/// ширина текста предпросмотра буфера (колесо считает предел прокрутки той же шириной)
pub fn clip_preview_w(fr_w: i32) -> i32 {
    (fr_w - clip_left_w(fr_w) - CLIP_PAD * 2).max(120)
}

fn fit_clip_image(img: image::DynamicImage) -> Img {
    let (src_w, src_h) = (img.width(), img.height());
    if src_w == 0 || src_h == 0 {
        return crate::icons::from_rgba(&image::RgbaImage::new(0, 0));
    }
    let scale = (PREV_W as f64 / src_w as f64).min(PREV_H as f64 / src_h as f64).min(1.0);
    let (dst_w, dst_h) = (
        ((src_w as f64 * scale).round() as u32).clamp(1, PREV_W),
        ((src_h as f64 * scale).round() as u32).clamp(1, PREV_H),
    );
    let resized = if (dst_w, dst_h) == (src_w, src_h) {
        img
    } else {
        img.resize_exact(dst_w, dst_h, image::imageops::FilterType::Lanczos3)
    };
    crate::icons::from_rgba(&resized.to_rgba8())
}

/// больше картинок за одно открытие не декодируем
const MAX_THUMBS: usize = 60;

#[derive(Clone, Debug)]
pub enum Kind {
    App(usize),
    Clip(String),
    Pin(String),
    Sys(&'static str),
    /// ответ калькулятора (текст, который копируется)
    Calc(String),
    /// открытое окно композитора
    Win(u64),
    /// вкладка настроек
    Setting(&'static str),
    /// команда в терминале
    Cmd(String),
    /// elegir un color visible de la pantalla y copiarlo
    PickColor,
    File(PathBuf),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
    pub sub: String,
    pub icon: String,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
pub struct Pin {
    pub id: String,
    pub file: String,
    pub mime: String,
    pub image: bool,
    pub name: String,
    pub ts: i64,
}

#[derive(Default)]
pub struct LState {
    pub field: Field,
    pub cur: usize,
    pub scroll: usize,
    pub clip: bool,
    pub clip_lines: Vec<String>,
    pub pins: Vec<Pin>,
    pub confirm_wipe: Option<Instant>,
    pub items: Vec<Item>,
    pub counts: HashMap<String, u32>,
    /// найденные файлы для «/»: запрос, на который они найдены, и сами пути
    pub files: (String, Vec<PathBuf>),
    /// номер поиска файлов: старые нити видят, что их запрос устарел, и бросают обход
    pub fgen: Arc<AtomicU64>,
    /// миниатюры картинок буфера (ключ — thumb_key; None — не картинка или не декодируется).
    /// Только в памяти и только пока лаунчер открыт: на диске картинка пережила бы `cliphist wipe`
    pub thumbs: HashMap<String, Option<Img>>,
    /// номер нити миниатюр: закрыли лаунчер — старая нить бросает работу
    pub tgen: Arc<AtomicU64>,
    /// предпросмотр выбранной записи буфера (правая панель): ключ записи и содержимое
    pub preview_key: String,
    pub preview: Option<Preview>,
    /// прокрутка текста предпросмотра, пикселей экрана
    pub preview_scroll: i32,
    /// номер нити предпросмотра: сменили выбор — старая нить бросает работу
    pub pgen: Arc<AtomicU64>,
    /// volver a Ajustes → Escritorio → Lanzador al cerrar el lanzador abierto desde ahí
    pub return_settings: bool,
    /// campo de la carpeta de imágenes del launcher (Ajustes → Lanzador, y foco de edición)
    pub img_dir_field: Field,
    /// imagen del panel izquierdo de style5: se carga al abrir y se suelta al cerrar
    pub banner: Option<Img>,
    /// número de carga del banner: una imagen tardía de otra apertura no se aplica
    pub bgen: u64,
    /// filas y columnas visibles del estilo actual (para desplazamiento y navegación)
    pub rows: usize,
    pub cols: usize,
    /// estilo con el que se abrió el lanzador
    pub style: String,
    /// estilo elegido en Ajustes → Lanzador a la espera de «aplicar estilo»
    pub style_pick: Option<String>,
    /// estilo guardado temporalmente mientras se prueba la selección desde Ajustes
    pub preview_restore_style: Option<String>,
}

/// содержимое предпросмотра буфера: текст целиком или картинка под правую панель
#[derive(Clone)]
pub enum Preview {
    Text(String),
    Image(Img),
}

/// откуда взять картинку для миниатюры
enum Src {
    Line(String),
    File(PathBuf),
}

/// у картинки из cliphist в списке вместо текста «[[ binary data 23 KiB png 1920x1080 ]]»
fn is_binary(name: &str) -> bool {
    name.starts_with("[[ binary")
}

/// «[[ binary data 23 KiB png 1920x1080 ]]» → «png 1920x1080 · 23 KiB»
fn binary_label(name: &str) -> Option<String> {
    let inner = name.trim().strip_prefix("[[ binary data")?.strip_suffix("]]")?.trim();
    let mut it = inner.split_whitespace();
    let size = format!("{} {}", it.next()?, it.next()?);
    let rest = it.collect::<Vec<_>>().join(" ");
    Some(if rest.is_empty() { size } else { format!("{rest} · {size}") })
}

fn fit_clip_label<'a>(ui: &mut Ui<'_, '_>, text: &'a str, maxw: i32) -> std::borrow::Cow<'a, str> {
    let ellipsis = "…";
    let text_width = maxw.saturating_sub(ui.f.width(PX, ellipsis));
    let mut shortened = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        shortened.push(ch);
        let width = ui.f.width(PX, &shortened);
        if width > text_width {
            if chars.next().is_none() && width <= maxw {
                return std::borrow::Cow::Borrowed(text);
            }
            shortened.pop();
            shortened.push_str(ellipsis);
            return std::borrow::Cow::Owned(shortened);
        }
    }
    std::borrow::Cow::Borrowed(text)
}

/// ключ миниатюры строки списка: у записи cliphist — её номер, у закреплённой — «p:» и id
pub fn thumb_key(l: &LState, k: &Kind) -> Option<String> {
    match k {
        Kind::Clip(line) if is_binary(line.split_once('\t').map(|x| x.1).unwrap_or(line)) => Some(line.split('\t').next().unwrap_or("").to_string()),
        Kind::Pin(id) if l.pins.iter().any(|p| p.id == *id && p.image) => Some(format!("p:{id}")),
        _ => None,
    }
}

const SYS: &[(&str, &str, &str)] = &[
    ("lock", "заблокировать", "lock"),
    ("sleep", "сон", "moon"),
    ("logout", "выйти из сеанса", "exit"),
    ("reboot", "перезагрузка", "reboot"),
    ("poweroff", "выключить", "power"),
    ("settings", "настройки шелла", "gear"),
    ("clipboard", "буфер обмена", "copy"),
    ("edit", "расставить виджеты", "grid"),
];

fn clip_dir() -> std::path::PathBuf {
    config::data_dir().join("aspire-clip")
}

/// папка закреплённого: только своя (0700) — там бывают пароли и ключи; старая папка с правами
/// по умолчанию закрывается при первой записи
fn clip_dir_private() -> std::path::PathBuf {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    let d = clip_dir();
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&d);
    let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
    d
}

fn score(hay: &str, q: &str) -> i32 {
    let hay = hay.to_lowercase();
    if q.is_empty() {
        return 1;
    }
    if hay.starts_with(q) {
        return 100;
    }
    if let Some(i) = hay.find(q) {
        let prev = hay[..i].chars().last();
        if matches!(prev, Some(' ') | Some('-') | Some('_') | Some('.')) {
            return 80;
        }
        return 60;
    }
    let qc: Vec<char> = q.chars().collect();
    let mut j = 0;
    for ch in hay.chars() {
        if j < qc.len() && ch == qc[j] {
            j += 1;
        }
    }
    if j == qc.len() {
        20
    } else {
        0
    }
}

impl LState {
    pub fn preview_pending_style(&mut self, settings: &mut config::Settings) {
        self.preview_restore_style.get_or_insert_with(|| settings.launcher_style.clone());
        if let Some(style) = &self.style_pick {
            settings.launcher_style = style.clone();
        }
    }

    pub fn restore_preview_style(&mut self, settings: &mut config::Settings) {
        if let Some(style) = self.preview_restore_style.take() {
            settings.launcher_style = style;
        }
    }

    /// Ajusta filas y columnas visibles al estilo elegido (y al modo portapapeles).
    pub fn set_style(&mut self, style: &str) {
        self.style = style.to_string();
        if self.clip {
            (self.rows, self.cols) = (ROWS_C, 1);
        } else {
            (self.rows, self.cols) = match style {
                "card" => (ROWS_CARD, 1),
                "style5" => (ROWS_STYLE5, 1),
                "power3" => (ROWS_POWER3, COLS_POWER3),
                "power5" => (POWER5_ROWS, POWER5_COLS),
                "bottom" => (ROWS_BOTTOM, COLS_BOTTOM),
                _ => (ROWS_A, 1),
            };
        }
    }

    pub fn open(&mut self, clip: bool, apps: &[DApp], wins: &[Win]) {
        if self.rows == 0 {
            self.set_style("classic");
        }
        self.field.clear();
        self.cur = 0;
        self.scroll = 0;
        self.clip = clip;
        self.confirm_wipe = None;
        self.counts = std::fs::read_to_string(config::state_dir().join("launch.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        self.load_pins();
        self.files = (String::new(), vec![]);
        self.preview_key.clear();
        self.preview = None;
        self.preview_scroll = 0;
        self.refresh(apps, wins);
    }
    /// выбранная строка всегда в видимой части списка (в cuadrícula, por filas completas)
    pub fn keep_visible(&mut self) {
        let rows = self.rows.max(1);
        let cols = self.cols.max(1);
        if cols <= 1 {
            if self.cur < self.scroll {
                self.scroll = self.cur;
            }
            if self.cur >= self.scroll + rows {
                self.scroll = self.cur + 1 - rows;
            }
        } else {
            let cur_row = self.cur / cols;
            let mut first = self.scroll / cols;
            if cur_row < first {
                first = cur_row;
            }
            if cur_row >= first + rows {
                first = cur_row + 1 - rows;
            }
            self.scroll = first * cols;
        }
    }
    /// миниатюры картинок, которых ещё нет: одна нить по очереди, сначала закреплённые
    pub fn thumbs_start(&mut self, tx: Sender<Msg>) {
        let pins = self.pins.iter().filter(|p| p.image).map(|p| (format!("p:{}", p.id), Src::File(clip_dir().join(&p.file))));
        let lines = self.clip_lines.iter().filter_map(|l| thumb_key(self, &Kind::Clip(l.clone())).map(|k| (k, Src::Line(l.clone()))));
        let jobs: Vec<(String, Src)> = pins.chain(lines).filter(|(k, _)| !self.thumbs.contains_key(k)).take(MAX_THUMBS).collect();
        if jobs.is_empty() {
            return;
        }
        let my = self.tgen.fetch_add(1, Ordering::Relaxed) + 1;
        let gen = self.tgen.clone();
        let _ = std::thread::Builder::new().name("clip-thumbs".into()).spawn(move || {
            for (k, src) in jobs {
                if gen.load(Ordering::Relaxed) != my {
                    break;
                }
                let data = match &src {
                    Src::Line(l) => cliphist(&["decode"], l),
                    Src::File(p) => aspire_px::paths::read_capped(p, crate::icons::MAX_FILE).unwrap_or_default(),
                };
                let img = mime_of(&data).0.starts_with("image/").then(|| crate::icons::decode(&data, crate::icons::MAX_DECODE)).flatten().map(|d| {
                    // «как обложка»: середина картинки в пропорциях клетки
                    let (x, y, cw, ch) = crate::wall::cover_rect(d.width(), d.height(), TW as u32, TH as u32);
                    crate::icons::from_rgba(&d.crop_imm(x, y, cw, ch).thumbnail_exact(TW as u32, TH as u32).to_rgba8())
                });
                drop(data);
                if tx.send(Msg::ClipThumb(k, img)).is_err() {
                    break;
                }
            }
            aspire_px::trim_heap();
        });
    }
    /// лаунчер закрыт: миниатюры — из памяти, нить — бросить
    pub fn thumbs_free(&mut self) {
        self.tgen.fetch_add(1, Ordering::Relaxed);
        self.thumbs = HashMap::new();
        self.pgen.fetch_add(1, Ordering::Relaxed);
        self.preview_key.clear();
        self.preview = None;
        self.preview_scroll = 0;
        self.banner = None;
        self.bgen = self.bgen.wrapping_add(1);
    }

    /// carga la imagen del panel izquierdo de style5 desde la carpeta de imágenes del launcher
    /// (hilo: la imagen no bloquea la apertura y se suelta al cerrar; solo se guarda ya recortada)
    pub fn load_banner(&mut self, dir: &std::path::Path, tx: Sender<Msg>) {
        self.banner = None;
        self.bgen = self.bgen.wrapping_add(1);
        let gen = self.bgen;
        let files: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_file() && crate::wall::decodable(p) && !p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(false))
                    .filter(|p| std::fs::metadata(p).map(|m| m.len() <= crate::icons::MAX_FILE).unwrap_or(false))
                    .collect()
            })
            .unwrap_or_default();
        if files.is_empty() {
            return;
        }
        // selección estable pero variada: cambia en cada apertura sin recorrer toda la carpeta
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
        let picked = files[seed % files.len()].clone();
        let _ = std::thread::Builder::new().name("launcher-banner".into()).spawn(move || {
            let img = aspire_px::paths::read_capped(&picked, crate::icons::MAX_FILE)
                .and_then(|data| crate::icons::decode(&data, crate::icons::MAX_DECODE))
                .map(|d| {
                    let (x, y, cw, ch) = crate::wall::cover_rect(d.width(), d.height(), STYLE5_BANNER.0, STYLE5_BANNER.1);
                    let cropped = d.crop_imm(x, y, cw, ch).resize_exact(STYLE5_BANNER.0, STYLE5_BANNER.1, image::imageops::FilterType::Triangle);
                    crate::icons::from_rgba(&cropped.to_rgba8())
                });
            let _ = tx.send(Msg::LauncherBanner(gen, img));
            aspire_px::trim_heap();
        });
    }

    /// ключ предпросмотра записи: у cliphist — номер строки, у закреплённой — «p:» и id
    fn preview_key_of(it: &Item, pins: &[Pin]) -> Option<String> {
        match &it.kind {
            Kind::Clip(line) => Some(format!("c:{}", line.split('\t').next().unwrap_or(""))),
            Kind::Pin(id) if pins.iter().any(|p| p.id == *id) => Some(format!("p:{id}")),
            _ => None,
        }
    }

    /// предпросмотр выбранной записи буфера: нить декодирует текст целиком или картинку
    /// под правую панель (уменьшенную с сохранением пропорций). Смена выбора гасит старую нить.
    pub fn preview_start(&mut self, tx: Sender<Msg>) {
        if !self.clip {
            return;
        }
        let Some(it) = self.items.get(self.cur).cloned() else { return };
        let Some(key) = Self::preview_key_of(&it, &self.pins) else { return };
        if key == self.preview_key {
            return;
        }
        self.preview_key = key.clone();
        self.preview = None;
        self.preview_scroll = 0;
        let src = match &it.kind {
            Kind::Clip(line) => Src::Line(line.clone()),
            Kind::Pin(id) => match self.pins.iter().find(|p| p.id == *id) {
                Some(p) => Src::File(clip_dir().join(&p.file)),
                None => return,
            },
            _ => return,
        };
        let my = self.pgen.fetch_add(1, Ordering::Relaxed) + 1;
        let gen = self.pgen.clone();
        let _ = std::thread::Builder::new().name("clip-preview".into()).spawn(move || {
            if gen.load(Ordering::Relaxed) != my {
                return;
            }
            let data = match &src {
                Src::Line(l) => cliphist(&["decode"], l),
                Src::File(p) => aspire_px::paths::read_capped(p, crate::icons::MAX_FILE).unwrap_or_default(),
            };
            if data.is_empty() {
                let _ = tx.send(Msg::ClipPreview(key, None));
                return;
            }
            let prev = if mime_of(&data).0.starts_with("image/") {
                crate::icons::decode(&data, crate::icons::MAX_DECODE).map(|img| Preview::Image(fit_clip_image(img)))
            } else {
                let mut s = String::from_utf8_lossy(&data).into_owned();
                s.truncate(200_000);
                Some(Preview::Text(s))
            };
            drop(data);
            if gen.load(Ordering::Relaxed) == my {
                let _ = tx.send(Msg::ClipPreview(key, prev));
            }
            aspire_px::trim_heap();
        });
    }

    pub fn load_pins(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let d = clip_dir();
        // папка от старых версий (права по умолчанию) закрывается и без новой записи
        if std::fs::metadata(&d).is_ok_and(|m| m.permissions().mode() & 0o077 != 0) {
            let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
        }
        self.pins = std::fs::read_to_string(d.join("index.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    }

    pub fn refresh(&mut self, apps: &[DApp], wins: &[Win]) {
        let q = self.field.text.trim().to_lowercase();
        let mut out: Vec<Item> = vec![];
        if !self.clip {
            if let Some(items) = self.prefixed(&q) {
                self.items = items;
                self.cur = self.cur.min(self.items.len().saturating_sub(1));
                return;
            }
            if !q.is_empty() && ["pipeta", "pipette", "eyedropper", "dropper", "color picker", "colour picker", "pick-color", "cuentagotas"].iter().any(|word| score(word, &q) > 0) {
                out.push(Item { kind: Kind::PickColor, name: crate::tf!("пипетка", "colour picker", "pipeta"), sub: crate::tf!("точка экрана в буфер обмена", "copy from the screen", "copiar da tela"), icon: "dropper".into() });
            }
        }
        if self.clip {
            for p in &self.pins {
                if q.is_empty() || p.name.to_lowercase().contains(&q) {
                    out.push(Item { kind: Kind::Pin(p.id.clone()), name: p.name.clone(), sub: if p.image { "картинка".into() } else { String::new() }, icon: "pin".into() });
                }
            }
            let same = |n: &str| self.pins.iter().any(|p| p.name == n || (n.chars().count() > 40 && p.name.starts_with(&n.chars().take(40).collect::<String>())));
            for l in &self.clip_lines {
                let name = l.split_once('\t').map(|x| x.1).unwrap_or(l).split_whitespace().collect::<Vec<_>>().join(" ");
                if (!q.is_empty() && !name.to_lowercase().contains(&q)) || same(&name) {
                    continue;
                }
                let img = is_binary(&name);
                out.push(Item { kind: Kind::Clip(l.clone()), name, sub: if img { "картинка".into() } else { String::new() }, icon: String::new() });
                if out.len() > 120 {
                    break;
                }
            }
        } else {
            let mut scored: Vec<(f32, usize)> = vec![];
            for (i, a) in apps.iter().enumerate() {
                let s = (score(&a.name, &q) as f32)
                    .max(score(&a.generic, &q) as f32 * 0.8)
                    .max(score(&a.keywords, &q) as f32 * 0.6)
                    .max(score(&a.comment, &q) as f32 * 0.3)
                    .max(score(&a.id, &q) as f32 * 0.5);
                if s > 0.0 {
                    let used = *self.counts.get(&a.id).unwrap_or(&0) as f32;
                    scored.push((s + used.min(40.0) * if q.is_empty() { 1.0 } else { 0.25 }, i));
                }
            }
            scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(apps[a.1].name.cmp(&apps[b.1].name)));
            if !q.is_empty() {
                if crate::calc::looks_like(&q) {
                    out.extend(calc_item(&q));
                }
                for (id, name, icon) in SYS {
                    if score(name, &q) >= 60 || score(crate::i18n::tr(name), &q) >= 60 {
                        out.push(Item { kind: Kind::Sys(id), name: name.to_string(), sub: "система".into(), icon: icon.to_string() });
                    }
                }
            }
            for (_, i) in scored.into_iter().take(80) {
                let a = &apps[i];
                out.push(Item { kind: Kind::App(i), name: a.name.clone(), sub: if a.generic.is_empty() { a.comment.clone() } else { a.generic.clone() }, icon: a.icon.clone() });
            }
            if !q.is_empty() {
                // открытые окна — по заголовку и программе; после программ: запуск чаще
                for w in wins.iter().filter(|w| score(&w.title, &q) >= 60 || score(&w.app_id, &q) >= 60).take(8) {
                    out.push(Item { kind: Kind::Win(w.id), name: w.title.clone(), sub: crate::tf!("окно · {}", "window · {}", "janela · {}", w.app_id), icon: crate::icons::icon_for(apps, &w.app_id) });
                }
                out.extend(settings_items(&q, 60).into_iter().take(3));
            }
        }
        self.items = out;
        self.cur = self.cur.min(self.items.len().saturating_sub(1));
    }
}

impl LState {
    /// строки для запроса с префиксом (= > / ?); None — префикса нет, обычный поиск
    fn prefixed(&self, q: &str) -> Option<Vec<Item>> {
        let mut c = q.chars();
        let p = c.next()?;
        let rest = c.as_str().trim();
        Some(match p {
            '=' => calc_item(q).into_iter().collect(),
            '>' if !rest.is_empty() => {
                // команду показываем как набрана (без нижнего регистра)
                let cmd = self.field.text.trim().trim_start_matches('>').trim().to_string();
                vec![Item { kind: Kind::Cmd(cmd.clone()), name: cmd, sub: "выполнить в терминале".into(), icon: "term".into() }]
            }
            '>' => vec![],
            '?' => settings_items(rest, 20),
            '/' => {
                if self.files.0 != rest {
                    return Some(vec![]);
                }
                self.files.1.iter().map(|f| {
                    let shown = aspire_px::paths::pretty(f);
                    let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                    Item { kind: Kind::File(f.clone()), name, sub: shown, icon: if f.is_dir() { "folder".into() } else { "copy".into() } }
                }).collect()
            }
            _ => return None,
        })
    }
}

fn calc_item(q: &str) -> Option<Item> {
    let v = crate::calc::eval(q)?;
    let s = crate::calc::format(v);
    Some(Item { kind: Kind::Calc(s.clone()), name: format!("= {s}"), sub: "Enter — скопировать".into(), icon: "calc".into() })
}

/// вкладки настроек, подходящие к запросу: по названию (на обоих языках) и словам вкладки
fn settings_items(q: &str, min: i32) -> Vec<Item> {
    let mut hits: Vec<(i32, Item)> = vec![];
    for tb in crate::settings::tabs() {
        let (id, name, icon, words) = (&tb.id, tb.name, tb.icon, tb.find);
        let s = if q.is_empty() {
            1
        } else {
            score(name, q).max(score(crate::i18n::tr(name), q)).max(words.split(' ').map(|w| score(w, q)).max().unwrap_or(0))
        };
        if s >= min {
            hits.push((s, Item { kind: Kind::Setting(id), name: crate::tf!("настройки → {}", "settings → {}", "configurações → {}", crate::i18n::tr(name)), sub: String::new(), icon: icon.to_string() }));
        }
    }
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    hits.into_iter().map(|h| h.1).collect()
}

/// поиск файлов по имени в домашней папке: обход без скрытых папок, не глубже 8 уровней и не
/// больше 60 тысяч записей; результат — Msg::LFiles. Новый запрос гасит старый обход.
pub fn find_files(tx: Sender<Msg>, gen: Arc<AtomicU64>, q: String) {
    let my = gen.fetch_add(1, Ordering::Relaxed) + 1;
    if q.is_empty() {
        let _ = tx.send(Msg::LFiles(q, vec![]));
        return;
    }
    std::thread::spawn(move || {
        // чуть подождать: пока набирают слово, обходить диск незачем
        std::thread::sleep(std::time::Duration::from_millis(120));
        let ql = q.to_lowercase();
        let mut found: Vec<(i32, PathBuf)> = vec![];
        let mut stack = vec![(config::home(), 0u32)];
        let mut seen = 0u32;
        while let Some((dir, depth)) = stack.pop() {
            if gen.load(Ordering::Relaxed) != my {
                return;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for e in rd.flatten() {
                seen += 1;
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let s = score(&name, &ql);
                if s >= 60 {
                    found.push((s, e.path()));
                }
                // ссылки на папки не обходим: петли и чужие диски
                if depth < 8 && e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                    stack.push((e.path(), depth + 1));
                }
            }
            if seen > 60_000 || found.len() > 400 {
                break;
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.as_os_str().len().cmp(&b.1.as_os_str().len())));
        if gen.load(Ordering::Relaxed) == my {
            let _ = tx.send(Msg::LFiles(q, found.into_iter().take(60).map(|f| f.1).collect()));
        }
    });
}

pub fn load_clip(tx: Sender<Msg>) {
    std::thread::spawn(move || {
        let o = std::process::Command::new("cliphist").arg("list").output();
        let lines = o.map(|o| String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default();
        let _ = tx.send(Msg::Clip(lines));
    });
}

fn mime_of(d: &[u8]) -> (&'static str, &'static str) {
    if d.starts_with(b"\x89PNG") {
        ("image/png", "png")
    } else if d.starts_with(&[0xff, 0xd8, 0xff]) {
        ("image/jpeg", "jpg")
    } else if d.starts_with(b"GIF8") {
        ("image/gif", "gif")
    } else if d.len() > 12 && &d[..4] == b"RIFF" && &d[8..12] == b"WEBP" {
        ("image/webp", "webp")
    } else {
        ("text/plain;charset=utf-8", "txt")
    }
}

fn cliphist(args: &[&str], input: &str) -> Vec<u8> {
    use std::io::{Read, Write};
    let Ok(mut c) = std::process::Command::new("cliphist")
        .args(args)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return vec![];
    };
    if let Some(mut i) = c.stdin.take() {
        let _ = i.write_all(input.as_bytes());
    }
    let mut out = Vec::new();
    if let Some(stdout) = c.stdout.take() {
        // потолок 16 МБ: огромная запись буфера не раздует память шелла
        let _ = stdout.take(crate::icons::MAX_FILE).read_to_end(&mut out);
    }
    let _ = c.wait();
    out
}

fn save_pins(p: &[Pin]) {
    let _ = config::write_atomic(&clip_dir_private().join("index.json"), &serde_json::to_string_pretty(p).unwrap_or_default());
}

pub(crate) fn wl_copy(data: Vec<u8>, mime: &str) {
    use std::io::Write;
    if let Ok(mut c) = std::process::Command::new("setsid")
        .args(["-f", "--", "wl-copy", "--type", mime])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        if let Some(mut i) = c.stdin.take() {
            let _ = i.write_all(&data);
        }
        let _ = c.wait();
    }
}

impl App {
    fn lrefresh(&mut self) {
        self.st.launcher.refresh(&self.st.apps, &self.st.wm.wins);
        self.st.launcher.preview_start(self.tx.clone());
        self.dirty(&SKind::Modal);
    }

    pub fn launcher_run(&mut self, i: usize) {
        let Some(it) = self.st.launcher.items.get(i).cloned() else { return };
        match it.kind {
            Kind::App(ai) => {
                if let Some(a) = self.st.apps.get(ai).cloned() {
                    *self.st.launcher.counts.entry(a.id.clone()).or_insert(0) += 1;
                    let _ = config::write_atomic(&config::state_dir().join("launch.json"), &serde_json::to_string(&self.st.launcher.counts).unwrap_or_default());
                    let mut argv = exec_argv(&a.exec);
                    if a.terminal {
                        argv = crate::proc::in_term(argv);
                    }
                    App::spawn(&argv);
                }
            }
            Kind::Clip(line) => {
                std::thread::spawn(move || {
                    let data = cliphist(&["decode"], &line);
                    let (mime, _) = mime_of(&data);
                    wl_copy(data, mime);
                });
            }
            Kind::Pin(id) => {
                if let Some(p) = self.st.launcher.pins.iter().find(|p| p.id == id) {
                    let path = clip_dir().join(&p.file);
                    let mime = p.mime.clone();
                    std::thread::spawn(move || {
                        if let Ok(d) = std::fs::read(path) {
                            wl_copy(d, &mime);
                        }
                    });
                }
            }
            Kind::Sys(a) => {
                self.close_modal();
                self.sys_action(a);
                return;
            }
            Kind::Calc(s) => {
                std::thread::spawn(move || wl_copy(s.into_bytes(), "text/plain;charset=utf-8"));
            }
            Kind::Win(id) => self.st.wm.focus_window(id),
            Kind::Setting(tab) => {
                self.close_modal();
                self.toggle_modal(Modal::Settings, false);
                self.settings_click(&Act::STab(tab));
                self.dirty(&SKind::Modal);
                return;
            }
            Kind::Cmd(cmd) => {
                // окно не закрывается само: ответ команды виден, Enter закрывает
                let line = format!("{cmd}; printf '\\n[Enter]'; read _");
                App::spawn(&crate::proc::in_term(vec!["sh".into(), "-c".into(), line]));
            }
            Kind::PickColor => self.dropper(),
            Kind::File(p) => {
                let path = p.to_string_lossy().into_owned();
                let ext = p.extension().map(|x| x.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
                if ext == "appimage" {
                    use std::os::unix::fs::PermissionsExt;
                    if let Ok(metadata) = std::fs::metadata(&p) {
                        let mut permissions = metadata.permissions();
                        if permissions.mode() & 0o100 == 0 {
                            permissions.set_mode(permissions.mode() | 0o100);
                            let _ = std::fs::set_permissions(&p, permissions);
                        }
                    }
                    App::spawn(&[path]);
                } else if matches!(ext.as_str(), "zip" | "tar" | "tgz" | "gz" | "bz2" | "xz" | "zst" | "7z" | "rar" | "lz4" | "cpio" | "jar") {
                    if crate::proc::have("aspire-files") {
                        App::spawn(&["aspire-files".into(), "--extract".into(), path]);
                    } else {
                        App::spawn(&["xdg-open".into(), path]);
                    }
                } else {
                    App::spawn(&["xdg-open".into(), path]);
                }
            }
        }
        self.close_modal();
    }

    pub fn sys_action(&mut self, a: &str) {
        match a {
            "lock" => self.lock_now(),
            "sleep" => {
                self.lock_now();
                App::sh("sleep 0.6; systemctl suspend");
            }
            "logout" => self.st.wm.act(serde_json::json!({"Quit": {"skip_confirmation": true}})),
            "reboot" => App::spawn(&["systemctl".into(), "reboot".into()]),
            "poweroff" => App::spawn(&["systemctl".into(), "poweroff".into()]),
            "settings" => self.toggle_modal(Modal::Settings, false),
            "clipboard" => self.toggle_modal(Modal::Launcher, true),
            "edit" => self.set_editing(true),
            _ => {}
        }
    }

    pub fn launcher_pin(&mut self, i: usize) {
        let Some(it) = self.st.launcher.items.get(i).cloned() else { return };
        match it.kind {
            Kind::Pin(id) => {
                let mut pins = self.st.launcher.pins.clone();
                if let Some(p) = pins.iter().find(|p| p.id == id) {
                    let _ = std::fs::remove_file(clip_dir().join(&p.file));
                }
                pins.retain(|p| p.id != id);
                save_pins(&pins);
            }
            Kind::Clip(line) => {
                let data = cliphist(&["decode"], &line);
                if data.is_empty() {
                    return;
                }
                let id = format!("{:016x}", aspire_px::fnv(aspire_px::FNV0, &data));
                let mut pins = self.st.launcher.pins.clone();
                if pins.iter().any(|p| p.id == id) {
                    return;
                }
                let (mime, ext) = mime_of(&data);
                let file = format!("{id}.{ext}");
                let _ = std::fs::write(clip_dir_private().join(&file), &data);
                let name = if ext == "txt" {
                    String::from_utf8_lossy(&data).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect()
                } else {
                    line.split_once('\t').map(|x| x.1.trim().to_string()).unwrap_or_default()
                };
                let ts = unsafe { libc::time(std::ptr::null_mut()) };
                pins.insert(0, Pin { id, file, mime: mime.into(), image: ext != "txt", name, ts });
                save_pins(&pins);
            }
            _ => return,
        }
        self.st.launcher.load_pins();
        self.st.launcher.thumbs_start(self.tx.clone());
        self.lrefresh();
    }

    pub fn launcher_del(&mut self, i: usize) {
        let Some(it) = self.st.launcher.items.get(i).cloned() else { return };
        match it.kind {
            Kind::Pin(_) => self.launcher_pin(i),
            Kind::Clip(line) => {
                cliphist(&["delete"], &line);
                self.st.launcher.clip_lines.retain(|l| *l != line);
                self.lrefresh();
            }
            _ => {}
        }
    }

    /// elegir la carpeta de imágenes del panel de style5 (Aspire Files o diálogo del sistema)
    pub fn launcher_img_dir_ask(&mut self) {
        let from = if self.st.set.launcher_img_dir.trim().is_empty() {
            aspire_px::paths::pictures()
        } else {
            aspire_px::paths::expand(&self.st.set.launcher_img_dir)
        };
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::tf!("папка изображений", "image folder", "pasta de imagens");
        std::thread::spawn(move || {
            let got = crate::proc::files_pick("dir", &from, &["--title", &title]);
            let _ = tx.send(Msg::LauncherDir(got));
        });
    }

    /// respuesta del selector de carpeta de imágenes: guarda la ruta y vuelve a Ajustes → Lanzador
    pub fn launcher_dir_picked(&mut self, got: Option<String>) {
        if let Some(d) = got {
            self.st.set.launcher_img_dir = d;
        }
        let cur = self.st.set.launcher_img_dir.clone();
        self.st.launcher.img_dir_field.set(&cur);
        self.open_settings_tab("launcher");
        self.dirty(&SKind::Modal);
    }

    pub fn launcher_wipe(&mut self) {
        match self.st.launcher.confirm_wipe {
            Some(t) if t.elapsed().as_secs() < 3 => {
                self.st.launcher.confirm_wipe = None;
                cliphist(&["wipe"], "");
                self.st.launcher.clip_lines.clear();
                self.lrefresh();
            }
            _ => {
                self.st.launcher.confirm_wipe = Some(Instant::now());
                self.dirty(&SKind::Modal);
            }
        }
    }

    pub fn launcher_key(&mut self, e: &KeyEvent) {
        // Tab: две отдельные панели — закрыть эту и открыть другую (поверхность поменяется)
        if matches!(e.keysym, Keysym::Tab | Keysym::ISO_Left_Tab) {
            let c = !self.st.launcher.clip;
            self.toggle_modal(Modal::Launcher, c);
            return;
        }
        let grid = !self.st.launcher.clip && self.st.launcher.cols > 1;
        let (gcols, grows) = (self.st.launcher.cols.max(1), self.st.launcher.rows.max(1));
        let l = &mut self.st.launcher;
        let n = l.items.len();
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::Return | Keysym::KP_Enter => {
                let c = l.cur;
                self.launcher_run(c);
            }
            Keysym::Down => l.cur = (l.cur + if grid { gcols } else { 1 }).min(n.saturating_sub(1)),
            Keysym::Up => l.cur = l.cur.saturating_sub(if grid { gcols } else { 1 }),
            Keysym::Left if grid => {
                if l.cur < n && !l.cur.is_multiple_of(gcols) {
                    l.cur -= 1;
                }
            }
            Keysym::Right if grid => {
                if l.cur < n && l.cur % gcols + 1 < gcols && l.cur + 1 < n {
                    l.cur += 1;
                }
            }
            Keysym::Page_Down => l.cur = (l.cur + gcols * grows).min(n.saturating_sub(1)),
            Keysym::Page_Up => l.cur = l.cur.saturating_sub(gcols * grows),
            Keysym::Delete if l.clip && l.field.cur == l.field.text.chars().count() => {
                let c = l.cur;
                self.launcher_del(c);
            }
            // Ctrl+P и Ctrl+C — в любой раскладке (keys::latin_letter)
            _ if self.mods.ctrl && l.clip && crate::keys::latin_letter(e) == Some('P') => {
                let c = l.cur;
                self.launcher_pin(c);
            }
            // Ctrl+C: выделенный поиск или ответ калькулятора
            _ if self.mods.ctrl && crate::keys::latin_letter(e) == Some('C') => {
                let text = l.field.selected().map(String::from).or_else(|| match l.items.get(l.cur).map(|i| &i.kind) {
                    Some(Kind::Calc(s)) => Some(s.clone()),
                    _ => None,
                });
                if let Some(t) = text {
                    std::thread::spawn(move || wl_copy(t.into_bytes(), "text/plain;charset=utf-8"));
                }
            }
            _ => {
                let mods = self.mods;
                if App::edit_field(&mut self.st.launcher.field, e, &mods) {
                    self.launcher_typed();
                }
            }
        }
        self.st.launcher.keep_visible();
        self.st.launcher.preview_start(self.tx.clone());
        self.dirty(&SKind::Modal);
    }

    /// запрос поменялся (набрали или пришёл `msg launcher ТЕКСТ`): список с начала, `/` ищет файлы
    pub fn launcher_typed(&mut self) {
        let l = &mut self.st.launcher;
        l.cur = 0;
        l.scroll = 0;
        let q = l.field.text.trim();
        if !l.clip && q.starts_with('/') {
            let rest = q[1..].trim().to_lowercase();
            if rest != l.files.0 {
                find_files(self.tx.clone(), l.fgen.clone(), rest);
            }
        }
        l.refresh(&self.st.apps, &self.st.wm.wins);
        self.st.launcher.preview_start(self.tx.clone());
    }
}

pub const STYLES: &[(&str, &str)] = &[
    ("classic", "classic"),
    ("card", "cards"),
    ("style5", "panel & list"),
    ("power3", "Grid"),
    ("power5", "tiles"),
    ("bottom", "mosaic panel"),
];

/// Tamaño de la ventana del lanzador; ajusta la cuadrícula al número de resultados disponibles.
pub fn size_for_items(style: &str, clip: bool, item_count: usize) -> (i32, i32) {
    if clip {
        return CLIP_SIZE;
    }
    match style {
        "card" => SIZE_CARD,
        "style5" => SIZE_STYLE5,
        "power3" => {
            let rows = item_count.div_ceil(COLS_POWER3).clamp(MIN_ROWS_POWER3, ROWS_POWER3) as i32;
            let grid_h = rows * 42 + (rows - 1) * 4;
            (SIZE_POWER3.0, grid_h + 84)
        }
        "power5" => SIZE_POWER5,
        "bottom" => SIZE_BOTTOM,
        _ => SIZE,
    }
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if st.launcher.clip {
        draw_clip(ui, st, w, h);
    } else {
        draw_apps(ui, st, w, h);
    }
}

/// Nombre visible de cada estilo del lanzador (los identificadores guardados no cambian con el idioma).
fn style_name(id: &str) -> String {
    match id {
        "card" => crate::tf!("карточки", "cards", "cartões"),
        "style5" => crate::tf!("панель и список", "panel & list", "painel e lista"),
        "power3" => crate::tf!("сетка", "Grid", "grade"),
        "power5" => crate::tf!("плитки", "tiles", "blocos"),
        "bottom" => crate::tf!("панель с плитками", "mosaic panel", "painel de blocos"),
        _ => crate::tf!("классический", "classic", "clássico"),
    }
}

/// Pestaña Ajustes → Escritorio → Lanzador: selector de estilo, carpeta de imágenes y vista previa en vivo.
pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let cur = st.launcher.style_pick.as_deref().unwrap_or(st.set.launcher_style.as_str());
    let cur_key = if STYLES.iter().any(|(id, _)| *id == cur) { cur } else { "classic" };
    let mut y = crate::settings::title(ui, b.x, b.y, b.w, &crate::tf!("estilo del lanzador", "launcher style", "estilo do lançador"));
    let bw = (b.w - 16) / 3;
    for (i, (id, _)) in STYLES.iter().enumerate() {
        let col = (i % 3) as i32;
        let row = (i / 3) as i32;
        let r = R::new(b.x + col * (bw + 8), y + row * 34, bw, 28);
        let active = cur_key == *id;
        let act = match *id {
            "card" => Act::SCycle("lstyle_card"),
            "style5" => Act::SCycle("lstyle_style5"),
            "power3" => Act::SCycle("lstyle_power3"),
            "power5" => Act::SCycle("lstyle_power5"),
            "bottom" => Act::SCycle("lstyle_bottom"),
            _ => Act::SCycle("lstyle_classic"),
        };
        let label = style_name(id);
        ui.button(r, &label, if active { "check" } else { "search" }, if active { Tone::Primary } else { Tone::Plain }, active, true, act);
    }
    y += 78;
    let desc = match cur_key {
        "card" => crate::tf!(
            "Карточки выше и выразительнее, выделенный результат обведён цветом акцента.",
            "Taller elevated cards, with an accent border on the selected result.",
            "Cartões mais altos e elevados, com borda de destaque na seleção."
        ),
        "style5" => crate::tf!(
            "Большая панель изображения слева и список справа; использует выбранную папку изображений.",
            "Large image panel on the left and list on the right; uses the image folder.",
            "Painel de imagem grande à esquerda e lista à direita; usa a pasta de imagens."
        ),
        "power3" => crate::tf!(
            "Сетка приложений по центру: два столбца и девять рядов.",
            "Centered app grid with two columns and nine rows.",
            "Grade de apps centralizada com duas colunas e nove linhas."
        ),
        "power5" => crate::tf!(
            "Округлённое окно с сеткой плиток в пять столбцов.",
            "Rounded window with a five-column tile grid.",
            "Janela arredondada com grade de mosaicos em cinco colunas."
        ),
        "bottom" => crate::tf!(
            "Широкая панель по центру с поиском и сеткой приложений в два столбца.",
            "Centered wide panel with search and a two-column app grid.",
            "Painel largo centralizado com busca e grade de apps em duas colunas."
        ),
        _ => crate::tf!(
            "Классический вид Aspire с поиском сбоку и чётким выделением.",
            "Classic Aspire layout with side search icon and crisp selection.",
            "Visual clássico do Aspire com lupa lateral e seleção nítida."
        ),
    };
    y += ui.wrap(PX, R::new(b.x, y, b.w, 36), &desc, t.text_dim, 2) + 8;

    // carpeta de imágenes: solo tiene efecto en el estilo de panel y lista
    if cur_key == "style5" {
        let focused = st.field_focus == Some("launcher_img_dir");
        ui.cv.icon("folder", b.x + 2, y + 9, 2, t.text_faint);
        let image_label = crate::tf!("картинка", "image", "imagem");
        let save_label = crate::tf!("сохранить", "save", "salvar");
        let pick_label = crate::tf!("папка…", "folder…", "pasta…");
        let placeholder = crate::tf!("папка · пусто = обои", "folder · empty = wallpaper", "pasta · vazio = fundo");
        let lw = ui.text_in(PX, R::new(b.x + 22, y, 120, 30), &image_label, t.text_faint);
        let save_w = ui.w(PX, &save_label) + 40;
        let pick_w = ui.w(PX, &pick_label) + 40;
        let fx = b.x + 22 + lw + 12;
        let field_w = (b.right() - fx - save_w - pick_w - 16).max(120);
        ui.field(R::new(fx, y, field_w, 30), &st.launcher.img_dir_field, &placeholder, focused, false, Act::SField("launcher_img_dir"));
        ui.button(R::new(fx + field_w + 8, y + 2, save_w, 26), &save_label, "check", Tone::Plain, false, true, Act::SCycle("launcher_img_save"));
        ui.button(R::new(fx + field_w + 8 + save_w + 8, y + 2, pick_w, 26), &pick_label, "folder", Tone::Plain, false, crate::proc::files_pick_available(), Act::SCycle("launcher_img_pick"));
        y += 40;
    }

    // Vista previa en vivo del estilo seleccionado (solo primitivas: 0 RAM extra)
    let pv = R::new(b.x, y, b.w, 168);
    ui.cv.pxbox(pv, &BoxStyle::new(t.bg.lerp(t.surface, 0.35), t.border));
    let pw = (pv.w - 40).min(430);
    let px = pv.x + (pv.w - pw) / 2;
    let py = pv.y + 16;
    let pr = R::new(px, py, pw, pv.h - 32);
    draw_preview(ui, pr, cur_key);
    y += 180;

    let half = (b.w - 12) / 2;
    let apply_label = crate::tf!("aplicar estilo", "apply style", "aplicar estilo");
    ui.button(R::new(b.x, y, half, 30), &apply_label, "check", Tone::Primary, cur_key != st.set.launcher_style.as_str(), true, Act::SCycle("launcher_style_apply"));
    ui.button(R::new(b.x + half + 12, y, half, 30), &crate::tf!("abrir lanzador", "open launcher", "abrir lançador"), "search", Tone::Plain, false, true, Act::SCycle("launcher_open"));
    y += 42;
    y = crate::settings::title(
        ui,
        b.x,
        y,
        b.w,
        &crate::tf!("свои значки приложений", "custom desktop app icons", "ícones personalizados de apps de desktop"),
    );
    if let Some(app) = st.apps.iter().find(|app| app.id == st.app_icon_id).or_else(|| st.apps.first()) {
        let icon_box = R::new(b.x, y, 36, 36);
        ui.cv.pxbox(icon_box, &BoxStyle::new(t.surface, t.border));
        ui.app_icon(&app.icon, icon_box.x + 4, icon_box.y + 4, 28, 1.0);
        ui.text_in(PX, R::new(b.x + 44, y, b.w - 180, 20), &app.name, t.text);
        ui.text_in(PX, R::new(b.x + 44, y + 18, b.w - 180, 18), &app.id, t.text_faint);
        ui.button(
            R::new(b.right() - 128, y + 4, 128, 28),
            &crate::tf!("дальше", "next app", "próximo app"),
            "right",
            Tone::Plain,
            false,
            !st.apps.is_empty(),
            Act::SCycle("app_icon_next"),
        );
        y += 42;
        let focused = st.field_focus == Some("app_icon");
        let field_w = b.w - 142;
        ui.field(
            R::new(b.x, y, field_w, 30),
            &st.app_icon_field,
            &crate::tf!("имя значка или путь PNG/SVG", "icon name or PNG/SVG path", "nome do ícone ou caminho PNG/SVG"),
            focused,
            false,
            Act::SField("app_icon"),
        );
        ui.button(
            R::new(b.x + field_w + 8, y + 2, 134, 26),
            &crate::tf!("выбрать значок…", "choose icon…", "escolher ícone…"),
            "folder",
            Tone::Plain,
            false,
            crate::proc::files_pick_available(),
            Act::SCycle("app_icon_pick"),
        );
        y += 38;
        let half = (b.w - 12) / 2;
        ui.button(R::new(b.x, y, half, 28), &crate::tf!("сохранить значок", "save icon", "salvar ícone"), "check", Tone::Primary, false, true, Act::SCycle("app_icon_apply"));
        ui.button(R::new(b.x + half + 12, y, half, 28), &crate::tf!("вернуть исходный", "restore original", "restaurar original"), "reset", Tone::Plain, false, true, Act::SCycle("app_icon_reset"));
        y += 32;
        if !st.app_icon_note.is_empty() {
            ui.text_in(PX, R::new(b.x, y, b.w, 20), &st.app_icon_note, t.text_dim);
        }
    } else {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("нет приложений рабочего стола", "no desktop applications found", "nenhum aplicativo de desktop encontrado"), t.text_faint);
    }
}

fn pv_row(ui: &mut Ui, r: R, label: &str, cur: bool, fill: C, fg: C, edge: Option<C>) {
    if let Some(e) = edge {
        ui.cv.pxbox(r, &BoxStyle::new(fill, e));
    } else if cur {
        ui.cv.fill(r, fill);
    }
    ui.cv.text_in(ui.f, PX, R::new(r.x + 10, r.y, r.w - 20, r.h), label, fg);
}

fn draw_preview(ui: &mut Ui, fr: R, style: &str) {
    let t = ui.t;
    let sel_fill = t.selected_fill_on(t.panel);
    let sel_fg = t.selected_foreground(sel_fill);
    let red_fg = t.selected_foreground(t.red);
    match style {
        "card" => {
            ui.cv.pxbox(fr, &BoxStyle::new(t.bg.lerp(t.panel, 0.45).alpha(t.glass), t.border).shadow(4));
            ui.cv.icon("search", fr.x + 12, fr.y + 11, 2, t.text_dim);
            ui.cv.text_in(ui.f, PX, R::new(fr.x + 30, fr.y + 8, fr.w - 44, 20), "Search...", t.text_faint);
            let y0 = fr.y + 34;
            for (i, label) in ["Kitty", "Firefox", "Aspire Files"].iter().enumerate() {
                let r = R::new(fr.x + 10, y0 + i as i32 * 34, fr.w - 20, 28);
                let cur = i == 0;
                let fill = if cur { sel_fill } else { t.surface };
                let edge = if cur { t.red } else { t.border };
                pv_row(ui, r, label, cur, fill, if cur { sel_fg } else { t.text }, Some(edge));
            }
        }
        "style5" => {
            let lw = fr.w * 44 / 100;
            for j in 0..10 {
                let k = j as f32 / 9.0;
                ui.cv.fill(R::new(fr.x, fr.y + j * fr.h / 10, lw, fr.h / 10 + 1), t.bg.lerp(t.red, 0.18 + 0.48 * k));
            }
            ui.cv.icon("aspire", fr.x + (lw - 28) / 2, fr.y + fr.h / 2 - 20, 4, t.text_hi.fade(0.88));
            ui.cv.pxbox(R::new(fr.x + 8, fr.y + 8, lw - 16, 24), &BoxStyle::new(t.surface.lerp(t.bg, 0.25).alpha(t.glass), t.border));
            ui.cv.text_in(ui.f, PX, R::new(fr.x + 14, fr.y + 10, lw - 24, 20), "Search...", t.text_dim);
            let rx = fr.x + lw;
            ui.cv.fill(R::new(rx, fr.y, fr.w - lw, fr.h), t.bg.lerp(t.panel, 0.35).alpha(t.glass));
            let y0 = fr.y + 4;
            let row_h = 12;
            let step = (fr.h - 8) / 9;
            for i in 0..9 {
                let r = R::new(rx + 5, y0 + i * step, fr.w - lw - 10, row_h);
                let cur = i == 0;
                let fill = if cur { sel_fill } else { t.bg.lerp(t.panel, 0.35).alpha(t.glass) };
                if cur {
                    ui.cv.pxbox(r, &BoxStyle::new(fill, t.red));
                } else {
                    ui.cv.fill(r, fill);
                }
            }
        }
        "power3" => {
            let r = R::new(fr.x + 2, fr.y + 2, fr.w - 4, fr.h - 4);
            ui.cv.fill(r, t.glass_bg());
            let search = R::new(r.x + 8, r.y + 8, r.w - 16, 28);
            ui.cv.fill(search, t.surface);
            ui.cv.icon("search", search.x + 8, search.y + 7, 2, t.text_dim);
            ui.cv.text_in(ui.f, PX, R::new(search.x + 28, search.y, search.w - 36, search.h), "Search...", t.text_faint);
            let cols = COLS_POWER3 as i32;
            let gap = 4;
            let x0 = r.x + 8;
            let y0 = search.bottom() + 6;
            let tile_w = (r.w - 16 - gap * (cols - 1)) / cols;
            let selected_fill = t.selected_fill_on(t.bg);
            let selected_text = t.selected_foreground(selected_fill);
            for i in 0..10i32 {
                let col = i % cols;
                let row = i / cols;
                let tile = R::new(x0 + col * (tile_w + gap), y0 + row * 16, tile_w, 14);
                let cur = i == 0;
                ui.cv.fill(tile, if cur { selected_fill } else { t.surface });
                ui.cv.text_in(ui.f, PX, R::new(tile.x + 5, tile.y, tile.w - 10, tile.h), ["Kitty", "Firefox", "Files", "Terminal", "Settings", "Music", "Editor", "Browser", "Media", "Store"][i as usize], if cur { selected_text } else { t.text });
            }
        }
        "bottom" => {
            let r = R::new(fr.x + 2, fr.y + 2, fr.w - 4, fr.h - 4);
            ui.cv.pxbox(r, &BoxStyle::new(t.bg.lerp(t.panel, 0.35).alpha(t.glass), t.border).shadow(4));
            let p = R::new(r.x + 10, r.y + 8, r.w - 20, 24);
            ui.cv.pxbox(p, &BoxStyle::new(t.surface, t.border));
            ui.cv.icon("search", p.x + 8, p.y + 5, 2, t.text_dim);
            ui.cv.text_in(ui.f, PX, R::new(p.x + 26, p.y, p.w - 34, p.h), "Search...", t.text_faint);
            let cols: i32 = 2;
            let gap = 4;
            let tw = (r.w - 20 - gap) / cols;
            let selected_fill = t.selected_fill_on(t.panel);
            let selected_text = t.selected_foreground(selected_fill);
            for i in 0..4usize {
                let col = (i % cols as usize) as i32;
                let row = (i / cols as usize) as i32;
                let tile = R::new(r.x + 10 + col * (tw + gap), p.bottom() + 6 + row * 34, tw, 30);
                let cur = i == 0;
                ui.cv.pxbox(tile, &BoxStyle::new(if cur { selected_fill } else { t.surface }, if cur { t.red } else { t.border }));
                ui.cv.icon(["term", "search", "folder", "gear"][i], tile.x + 8, tile.y + 8, 2, if cur { selected_text } else { t.text_dim });
                ui.cv.text_in(ui.f, PX, R::new(tile.x + 28, tile.y, tile.w - 34, tile.h), ["Kitty", "Firefox", "Files", "Settings"][i], if cur { selected_text } else { t.text });
            }
        }
        "power5" => {
            let r = R::new(fr.x + 2, fr.y + 2, fr.w - 4, fr.h - 4);
            ui.cv.pxbox(r, &BoxStyle::new(t.bg.lerp(t.panel, 0.32).alpha(t.glass), t.border));
            let p = R::new(r.x + 12, r.y + 10, 24, 24);
            ui.cv.fill(p, t.red);
            ui.cv.icon("search", p.x + 5, p.y + 5, 2, red_fg);
            let f = R::new(p.right() + 8, p.y, r.right() - 12 - (p.right() + 8), 24);
            ui.cv.pxbox(f, &BoxStyle::new(t.surface, t.border));
            ui.cv.text_in(ui.f, PX, R::new(f.x + 8, f.y, f.w - 14, f.h), "Search...", t.text_faint);
            let cols = 5;
            let gap = 6;
            let x0 = r.x + 12;
            let tw = (r.w - 24 - gap * (cols - 1)) / cols;
            let th = 34;
            let y0 = p.bottom() + 8;
            for i in 0..10 {
                let col = i % cols;
                let row = i / cols;
                let tile = R::new(x0 + col * (tw + gap), y0 + row * (th + gap), tw, th);
                let cur = i == 0;
                if cur {
                    ui.cv.pxbox(tile, &BoxStyle::new(t.red, t.red));
                    ui.app_icon("kitty", tile.x + (tile.w - 18) / 2, tile.y + (tile.h - 18) / 2, 18, 1.0);
                } else {
                    ui.cv.pxbox(tile, &BoxStyle::new(t.surface, t.border));
                    let ic = ["term", "search", "folder", "gear", "image", "calc", "music", "sun", "moon", "grid"][(i as usize) % 10];
                    ui.cv.icon(ic, tile.x + (tile.w - 14) / 2, tile.y + (tile.h - 14) / 2, 2, t.text_dim);
                }
            }
        }
        _ => {
            ui.cv.pxbox(fr, &BoxStyle::new(t.glass_bg(), t.border).shadow(4));
            ui.cv.icon("search", fr.x + 12, fr.y + 11, 2, t.text_dim);
            ui.cv.text_in(ui.f, PX, R::new(fr.x + 30, fr.y + 8, fr.w - 44, 20), "Search...", t.text_faint);
            let y0 = fr.y + 34;
            for (i, label) in ["Kitty", "Firefox", "Aspire Files"].iter().enumerate() {
                let r = R::new(fr.x + 12, y0 + i as i32 * 28, fr.w - 24, 24);
                pv_row(ui, r, label, i == 0, sel_fill, if i == 0 { sel_fg } else { t.text }, None);
            }
        }
    }
}

fn empty_msg(l: &LState) -> &'static str {
    let q = l.field.text.trim();
    if q.starts_with('/') && q.len() > 1 && l.files.0 != q[1..].trim().to_lowercase() {
        "ищу файлы…"
    } else if q == "/" {
        "/имя — файлы в домашней папке"
    } else if q == ">" {
        ">команда — выполнить в терминале"
    } else {
        "ничего не нашлось"
    }
}

/// Contenido de una fila de lista: icono, nombre y (según el estilo) el subtítulo.
#[allow(clippy::too_many_arguments)]
fn row_content(ui: &mut Ui, it: &Item, r: R, fg: C, sub_fg: C, accent: C, icon: i32, cell: i32, show_sub: bool) {
    let mut x = r.x + 10;
    let cy = r.cy();
    match &it.kind {
        Kind::Pin(_) => {
            let s = 7 * cell;
            ui.cv.icon("pin", x + (icon - s) / 2, cy - s / 2, cell, accent);
            x += icon + 8;
        }
        Kind::App(_) | Kind::Win(_) => {
            ui.app_icon(&it.icon, x, cy - icon / 2, icon, 1.0);
            x += icon + 10;
        }
        Kind::Clip(_) => {}
        _ => {
            let s = 7 * cell;
            ui.cv.icon(&it.icon, x + (icon - s) / 2, cy - s / 2, cell, accent);
            x += icon + 8;
        }
    }
    // nombres de programas, ventanas, archivos y comandos — tal cual, sin traducir
    let raw = !matches!(it.kind, Kind::Sys(_));
    let sub_w = if show_sub && !it.sub.is_empty() { 90 } else { 0 };
    let maxw = (r.right() - x - 10 - sub_w).max(30);
    let nw = if raw { ui.f.width(PX, &it.name) } else { ui.w(PX, &it.name) }.min(maxw.max(40));
    if raw {
        ui.cv.text_in(ui.f, PX, R::new(x, r.y, nw, r.h), &it.name, fg);
    } else {
        ui.text_in(PX, R::new(x, r.y, nw, r.h), &it.name, fg);
    }
    if show_sub && !it.sub.is_empty() {
        let sx = x + nw + 10;
        let sr = R::new(sx, r.y, (r.right() - sx - 10).max(0), r.h);
        if matches!(it.kind, Kind::App(_) | Kind::File(_)) {
            ui.cv.text_in(ui.f, PX, sr, &it.sub, sub_fg);
        } else {
            ui.text_in(PX, sr, &it.sub, sub_fg);
        }
    }
}

fn draw_empty(ui: &mut Ui, list: R, l: &LState) {
    ui.text_center(PX, R::new(list.x, list.y + 16, list.w, 20), empty_msg(l), ui.t.text_faint);
}

/// Programas: seis estilos de diseño real (clásico, tarjetas, panel y lista, dos columnas, mosaicos y panel centrado).
fn draw_apps(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let l = &st.launcher;
    match st.set.launcher_style.as_str() {
        "card" => draw_cards(ui, l, w, h),
        "style5" => draw_style5(ui, l, w, h),
        "power3" => draw_power3(ui, l, w, h),
        "power5" => draw_power5(ui, l, w, h),
        "bottom" => draw_bottom(ui, l, w, h),
        _ => draw_classic(ui, l, w, h),
    }
}

/// Clásico de Aspire: ventana estrecha con lupa lateral y seis filas nítidas.
fn draw_classic(ui: &mut Ui, l: &LState, w: i32, h: i32) {
    let t = ui.t;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.frame(fr, true);
    let pad = 16;
    let fy = fr.y + pad;
    ui.cv.icon("search", fr.x + pad + 2, fy + 7, 2, t.text_dim);
    let field = R::new(fr.x + pad + 24, fy, fr.w - pad * 2 - 24, 30);
    ui.field_plain_surface(field, &l.field, "Search...", true, false, Act::Block);
    let list = R::new(fr.x + pad, field.bottom() + 12, fr.w - pad * 2, fr.bottom() - pad - (field.bottom() + 12));
    let rows = (list.h / ROW_A).max(1) as usize;
    let scroll = l.scroll.min(l.items.len().saturating_sub(rows));
    let selected_fill = t.selected_fill_on(t.surface);
    let selected_text = t.selected_foreground(selected_fill);
    ui.cv.push_clip(list);
    for (vi, it) in l.items.iter().enumerate().skip(scroll).take(rows) {
        let r = R::new(list.x, list.y + (vi - scroll) as i32 * ROW_A, list.w, ROW_A);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        if cur {
            ui.cv.fill(r, selected_fill);
        } else if hov {
            ui.cv.fill(r, t.surface_hi);
        }
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        let fg = if cur { selected_text } else { t.text };
        row_content(ui, it, r, fg, if cur { selected_text } else { t.text_faint }, if cur { selected_text } else { t.red }, 20, 2, true);
    }
    ui.cv.pop_clip();
    if l.items.is_empty() {
        draw_empty(ui, list, l);
    }
}

/// Tarjetas: la misma lista clásica pero con tarjetas más altas y elevadas, borde de acento al seleccionar.
fn draw_cards(ui: &mut Ui, l: &LState, w: i32, h: i32) {
    let t = ui.t;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.cv.pxbox(fr, &BoxStyle::new(t.bg.lerp(t.panel, 0.45).alpha(t.glass), t.red).shadow(6));
    ui.zone(fr, Act::Block, Cur::Default);
    let pad = 16;
    let fy = fr.y + pad;
    ui.cv.icon("search", fr.x + pad + 2, fy + 7, 2, t.text_dim);
    let field = R::new(fr.x + pad + 24, fy, fr.w - pad * 2 - 24, 30);
    ui.field_plain_surface(field, &l.field, "Search...", true, false, Act::Block);
    let list = R::new(fr.x + pad, field.bottom() + 12, fr.w - pad * 2, fr.bottom() - pad - (field.bottom() + 12));
    let step = ROW_CARD + 6;
    let rows = (list.h / step).max(1) as usize;
    let scroll = l.scroll.min(l.items.len().saturating_sub(rows));
    let selected_fill = t.selected_fill_on(t.surface);
    let selected_text = t.selected_foreground(selected_fill);
    ui.cv.push_clip(list);
    for (vi, it) in l.items.iter().enumerate().skip(scroll).take(rows) {
        let r = R::new(list.x, list.y + (vi - scroll) as i32 * step, list.w, ROW_CARD);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        let fill = if cur { selected_fill } else if hov { t.surface_hi } else { t.surface };
        let edge = if cur { t.red } else if hov { t.border.lerp(t.red, 0.4) } else { t.border };
        ui.cv.pxbox(r, &BoxStyle::new(fill, edge));
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        let fg = if cur { selected_text } else { t.text };
        row_content(ui, it, r, fg, if cur { selected_text } else { t.text_faint }, if cur { selected_text } else { t.red }, 20, 2, true);
    }
    ui.cv.pop_clip();
    if l.items.is_empty() {
        draw_empty(ui, list, l);
    }
}

/// Panel y lista: panel de imagen (carpeta configurable) a la izquierda con búsqueda encima y
/// nueve filas compactas de aplicaciones a la derecha.
fn draw_style5(ui: &mut Ui, l: &LState, w: i32, h: i32) {
    let t = ui.t;
    let fr = R::new(0, 0, w - 8, h - 8);
    let lw = STYLE5_IMG_W.min(fr.w - 240).max(160);
    let img_r = R::new(fr.x, fr.y, lw, fr.h);
    ui.cv.pxbox(fr, &BoxStyle::new(t.bg.lerp(t.panel, 0.35).alpha(t.glass), t.red).shadow(6));
    if let Some(img) = &l.banner {
        ui.cv.push_clip(img_r);
        if img.w == img_r.w && img.h == img_r.h {
            ui.cv.blit(img, img_r.x, img_r.y);
        } else {
            ui.cv.image_scaled(img, img_r, 1.0);
        }
        ui.cv.pop_clip();
    } else {
        // sin carpeta: icono retro de la shell sobre el acento, como en la vista previa
        let bands = 12;
        for j in 0..bands {
            let k = j as f32 / (bands - 1) as f32;
            let y0 = img_r.y + j * img_r.h / bands;
            let y1 = img_r.y + (j + 1) * img_r.h / bands;
            ui.cv.fill(R::new(img_r.x, y0, img_r.w, y1 - y0), t.bg.lerp(t.red, 0.18 + 0.48 * k));
        }
        let cell = 5;
        let s = 7 * cell;
        ui.cv.icon("aspire", img_r.x + (img_r.w - s) / 2, img_r.y + (img_r.h - s) / 2, cell, t.text_hi.fade(0.88));
    }
    // búsqueda flotante sobre la imagen, sin pie
    let ib = R::new(img_r.x + 16, img_r.y + 16, lw - 32, 40);
    ui.field_plain_surface(R::new(ib.x + 1, ib.y + 1, ib.w - 2, ib.h - 2), &l.field, "Search...", true, false, Act::Block);

    let rx = fr.x + lw;
    ui.cv.fill(R::new(rx, fr.y, 1, fr.h), t.border);
    let pad = 8;
    let list = R::new(rx + pad, fr.y + pad, fr.w - lw - pad * 2, fr.h - pad * 2);
    let rows = ROWS_STYLE5.min((list.h.max(1) / STYLE5_STEP).max(1) as usize);
    let scroll = l.scroll.min(l.items.len().saturating_sub(rows));
    let selected_fill = t.selected_fill_on(t.bg.lerp(t.panel, 0.35));
    let selected_text = t.selected_foreground(selected_fill);
    let list_h = rows as i32 * STYLE5_STEP;
    let list_r = R::new(list.x, list.y, list.w, list_h);
    ui.cv.push_clip(list_r);
    for (vi, it) in l.items.iter().enumerate().skip(scroll).take(rows) {
        let r = R::new(list.x, list.y + (vi - scroll) as i32 * STYLE5_STEP, list.w, STYLE5_ROW);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        if cur {
            ui.cv.pxbox(r, &BoxStyle::new(selected_fill, t.red));
        } else if hov {
            ui.cv.pxbox(r, &BoxStyle::new(t.surface_hi, t.border));
        }
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        let fg = if cur { selected_text } else { t.text };
        row_content(ui, it, r, fg, if cur { selected_text } else { t.text_faint }, if cur { selected_text } else { t.red }, 28, 3, true);
    }
    ui.cv.pop_clip();
    if l.items.is_empty() {
        draw_empty(ui, R::new(list.x, list.y, list.w, list_h), l);
    }
    ui.cv.outline(fr, t.red, 1);
}

/// Cuadrícula centrada de aplicaciones: búsqueda arriba y diez filas en dos columnas.
fn draw_power3(ui: &mut Ui, l: &LState, w: i32, h: i32) {
    let t = ui.t;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.cv.fill(fr, t.glass_bg());
    ui.cv.outline(fr, t.red, 1);
    ui.zone(fr, Act::Block, Cur::Default);
    let pad = 12;
    let search = R::new(fr.x + pad, fr.y + pad, fr.w - pad * 2, 42);
    ui.cv.fill(search, t.surface);
    ui.cv.icon("search", search.x + 10, search.y + 13, 2, t.text_dim);
    let field = R::new(search.x + 32, search.y + 4, search.w - 40, search.h - 8);
    ui.field_plain_surface(field, &l.field, "Search...", true, false, Act::Block);
    let list = R::new(fr.x + pad, search.bottom() + 10, fr.w - pad * 2, fr.bottom() - pad - (search.bottom() + 10));
    let cols = COLS_POWER3;
    let gap = 4;
    let row_h = 42;
    let rows = ROWS_POWER3.min(((list.h + gap) / (row_h + gap)).max(1) as usize);
    let total = cols * rows;
    let max_start = if l.items.len() > total { (l.items.len().div_ceil(cols) - rows) * cols } else { 0 };
    let start = (l.scroll / cols * cols).min(max_start);
    let end = (start + total).min(l.items.len());
    let tile_w = (list.w - gap * (cols as i32 - 1)) / cols as i32;
    let selected_fill = t.selected_fill_on(t.bg);
    let selected_text = t.selected_foreground(selected_fill);
    ui.cv.push_clip(list);
    for vi in start..end {
        let it = &l.items[vi];
        let offset = vi - start;
        let col = (offset % cols) as i32;
        let row = (offset / cols) as i32;
        let r = R::new(list.x + col * (tile_w + gap), list.y + row * (row_h + gap), tile_w, row_h);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        if cur {
            ui.cv.fill(r, selected_fill);
        } else if hov {
            ui.cv.fill(r, t.surface_hi);
        }
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        let fg = if cur { selected_text } else { t.text };
        row_content(ui, it, r, fg, if cur { selected_text } else { t.text_faint }, if cur { selected_text } else { t.red }, 32, 4, false);
    }
    ui.cv.pop_clip();
    if l.items.is_empty() {
        draw_empty(ui, R::new(list.x, list.y, list.w, list.h), l);
    }
}

/// Powermenu style5: ventana redondeada con prompt y cuadrícula de 5 columnas de mosaicos
/// (tres filas visibles); el mosaico seleccionado usa el acento con texto oscuro.
fn draw_power5(ui: &mut Ui, l: &LState, w: i32, h: i32) {
    let t = ui.t;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.cv.pxbox(fr, &BoxStyle::new(t.bg.lerp(t.panel, 0.32).alpha(t.glass), t.red).shadow(6));
    ui.zone(fr, Act::Block, Cur::Default);
    let pad = 20;
    let p = R::new(fr.x + pad, fr.y + pad, 36, 36);
    ui.cv.fill(p, t.red);
    let fg_red = t.selected_foreground(t.red);
    let cell = 3;
    let s = 7 * cell;
    ui.cv.icon("search", p.x + (p.w - s) / 2, p.y + (p.h - s) / 2, cell, fg_red);
    let field = R::new(p.right() + 8, p.y + 2, fr.right() - pad - (p.right() + 8), 32);
    ui.field_plain_surface(field, &l.field, "Search...", true, false, Act::Block);
    let cols = POWER5_COLS;
    let gap = 10;
    let inner_w = fr.w - pad * 2;
    let tile_w = (inner_w - gap * (cols as i32 - 1)) / cols as i32;
    let tile_h = 92;
    let row_gap = 10;
    let step = tile_h + row_gap;
    let x0 = fr.x + pad + (inner_w - (tile_w * cols as i32 + gap * (cols as i32 - 1))) / 2;
    let y0 = p.bottom() + 10;
    let list = R::new(fr.x + pad, y0, inner_w, fr.bottom() - pad - y0);
    let rows = POWER5_ROWS.min(((list.h + row_gap) / step).max(1) as usize);
    let total = cols * rows;
    let max_start = if l.items.len() > total { (l.items.len().div_ceil(cols) - rows) * cols } else { 0 };
    let start = (l.scroll / cols * cols).min(max_start);
    let end = (start + total).min(l.items.len());
    ui.cv.push_clip(list);
    for vi in start..end {
        let it = &l.items[vi];
        let k = vi - start;
        let col = (k % cols) as i32;
        let row = (k / cols) as i32;
        let r = R::new(x0 + col * (tile_w + gap), y0 + row * step, tile_w, tile_h);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        let fill = if cur { t.red } else if hov { t.surface_hi } else { t.surface };
        let edge = if cur { t.red } else if hov { t.border.lerp(t.red, 0.5) } else { t.border.fade(0.55) };
        ui.cv.pxbox(r, &BoxStyle::new(fill, edge));
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        let fg = if cur { fg_red } else { t.text };
        match &it.kind {
            Kind::App(_) | Kind::Win(_) => ui.app_icon(&it.icon, r.x + (r.w - 32) / 2, r.y + 14, 32, 1.0),
            _ => {
                let cell = 4;
                let s = 7 * cell;
                ui.cv.icon(&it.icon, r.x + (r.w - s) / 2, r.y + 14 + (32 - s) / 2, cell, if cur { fg } else { t.red });
            }
        }
        let raw = !matches!(it.kind, Kind::Sys(_));
        let nr = R::new(r.x + 6, r.y + tile_h - 34, r.w - 12, 26);
        if raw {
            ui.cv.text_center(ui.f, PX, nr, &it.name, fg);
        } else {
            ui.text_center(PX, nr, &it.name, fg);
        }
    }
    ui.cv.pop_clip();
    if l.items.is_empty() {
        draw_empty(ui, list, l);
    }
}

/// Panel de mosaicos centrado, con búsqueda arriba y una cuadrícula de dos columnas.
fn draw_bottom(ui: &mut Ui, l: &LState, w: i32, h: i32) {
    let t = ui.t;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.cv.pxbox(fr, &BoxStyle::new(t.bg.lerp(t.panel, 0.42).alpha(t.glass), t.red).shadow(6));
    ui.zone(fr, Act::Block, Cur::Default);
    let pad = 20;
    let p = R::new(fr.x + pad, fr.y + pad, 36, 36);
    ui.cv.fill(p, t.red);
    let fg_red = t.selected_foreground(t.red);
    let cell = 3;
    let s = 7 * cell;
    ui.cv.icon("search", p.x + (p.w - s) / 2, p.y + (p.h - s) / 2, cell, fg_red);
    let field = R::new(p.right() + 8, p.y + 2, fr.right() - pad - (p.right() + 8), 32);
    ui.field_plain_surface(field, &l.field, "Search...", true, false, Act::Block);
    let cols = COLS_BOTTOM;
    let rows = ROWS_BOTTOM.min((l.rows.max(1)).max(1));
    let gap = 8;
    let inner_w = fr.w - pad * 2;
    let tile_w = (inner_w - gap * (cols as i32 - 1)) / cols as i32;
    let y0 = p.bottom() + 12;
    let avail = (fr.bottom() - pad - y0).max(40);
    let tile_h = ((avail - gap * (rows as i32 - 1)) / rows as i32).max(34);
    let list = R::new(fr.x + pad, y0, inner_w, avail);
    let total = cols * rows;
    let max_start = if l.items.len() > total { (l.items.len().div_ceil(cols) - rows) * cols } else { 0 };
    let start = (l.scroll / cols * cols).min(max_start);
    let end = (start + total).min(l.items.len());
    ui.cv.push_clip(list);
    for vi in start..end {
        let it = &l.items[vi];
        let k = vi - start;
        let col = (k % cols) as i32;
        let row = (k / cols) as i32;
        let r = R::new(list.x + col * (tile_w + gap), y0 + row * (tile_h + gap), tile_w, tile_h);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        let fill = if cur { t.red } else if hov { t.surface_hi } else { t.surface };
        let edge = if cur { t.red } else if hov { t.border.lerp(t.red, 0.5) } else { t.border };
        ui.cv.pxbox(r, &BoxStyle::new(fill, edge));
        ui.zone(r, Act::LRun(vi), Cur::Pointer);
        let fg = if cur { fg_red } else { t.text };
        let sub_fg = if cur { fg_red.fade(0.75) } else { t.text_faint };
        let icon = 24;
        let ix = r.x + 10;
        let iy = r.y + (r.h - icon) / 2;
        match &it.kind {
            Kind::App(_) | Kind::Win(_) => ui.app_icon(&it.icon, ix, iy, icon, 1.0),
            _ => {
                let cell = 3;
                let s = 7 * cell;
                ui.cv.icon(&it.icon, ix + (icon - s) / 2, iy + (icon - s) / 2, cell, if cur { fg } else { t.red });
            }
        }
        let tx = ix + icon + 10;
        let tw = r.right() - tx - 8;
        let raw = !matches!(it.kind, Kind::Sys(_));
        if r.h >= 46 && !it.sub.is_empty() {
            if raw {
                ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 7, tw, 20), &it.name, fg);
            } else {
                ui.text_in(PX, R::new(tx, r.y + 7, tw, 20), &it.name, fg);
            }
            let sub = fit_clip_label(ui, &it.sub, tw);
            ui.cv.text_in(ui.f, PX, R::new(tx, r.y + 25, tw, 16), &sub, sub_fg);
        } else if raw {
            ui.cv.text_in(ui.f, PX, R::new(tx, r.y, tw, r.h), &it.name, fg);
        } else {
            ui.text_in(PX, R::new(tx, r.y, tw, r.h), &it.name, fg);
        }
    }
    ui.cv.pop_clip();
    if l.items.is_empty() {
        draw_empty(ui, list, l);
    }
}

/// Буфер обмена в стиле aspire-clip: слева поиск и список записей, справа предпросмотр
/// выбранной целиком — текст абзацем (колесо прокручивает) или картинка по центру.
fn draw_clip(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let l = &st.launcher;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.frame(fr, true);
    let left_w = clip_left_w(fr.w);

    // поиск слева сверху, линия под ним — как у aspire-clip
    let field = R::new(fr.x + 10, fr.y + 8, left_w - 20, 30);
    ui.field_plain(field, &l.field, "Search...", true, false, Act::Block);
    ui.cv.fill(R::new(fr.x + 1, field.bottom() + 7, left_w - 2, 1), t.border);
    // вертикальный разделитель между списком и предпросмотром
    ui.cv.fill(R::new(fr.x + left_w, fr.y + 1, 1, fr.h - 2), t.border);

    // список слева
    let list = R::new(fr.x + 6, field.bottom() + 14, left_w - 12, fr.bottom() - 6 - field.bottom() - 14);
    let rows = (list.h / ROW_C).max(1) as usize;
    let scroll = l.scroll.min(l.items.len().saturating_sub(rows));
    let selected_fill = t.selected_fill_on(t.surface);
    let selected_text = t.selected_foreground(selected_fill);
    ui.cv.push_clip(list);
    for (vi, it) in l.items.iter().enumerate().skip(scroll).take(rows + 1) {
        let r = R::new(list.x, list.y + (vi - scroll) as i32 * ROW_C, list.w, ROW_C);
        let cur = vi == l.cur;
        let hov = ui.hover(r);
        if cur {
            ui.cv.fill(r, selected_fill);
        } else if hov {
            ui.cv.fill(r, t.surface_hi);
        }
        ui.zone(r, Act::LSelect(vi), Cur::Pointer);
        let mut x = r.x + 10;
        let cy = r.y + ROW_C / 2;
        let tc = if cur { selected_text } else { t.text };
        if matches!(it.kind, Kind::Pin(_)) {
            ui.cv.icon("pin", x, cy - 7, 2, tc);
            x += 22;
        }
        // картинка из буфера: миниатюра (пока не готова или не декодируется — значок)
        let thumb = thumb_key(l, &it.kind);
        if let Some(k) = &thumb {
            let b = R::new(x, cy - TH / 2 - 1, TW + 2, TH + 2);
            ui.cv.fill(b, t.border);
            match l.thumbs.get(k) {
                Some(Some(img)) => ui.cv.blit(img, b.x + 1, b.y + 1),
                _ => {
                    ui.cv.fill(R::new(b.x + 1, b.y + 1, TW, TH), t.surface);
                    ui.cv.icon("image", b.x + (b.w - 14) / 2, b.y + (b.h - 14) / 2, 2, t.text_faint);
                }
            }
            x += TW + 10;
        }
        let label = thumb.as_ref().and_then(|_| binary_label(&it.name));
        let name = label.as_deref().unwrap_or(&it.name);
        let buttons_w = if cur || hov { 58 } else { 10 };
        let maxw = (list.w - (x - r.x) - buttons_w).max(30);
        let shown = fit_clip_label(ui, name, maxw);
        ui.cv.text_in(ui.f, PX, R::new(x, r.y, maxw, r.h), shown.as_ref(), tc);
        // закрепить и удалить на выбранной строке
        if cur || hov {
            let pinned = matches!(it.kind, Kind::Pin(_));
            ui.button(R::new(r.right() - 54, r.y + 7, 24, 22), "", "pin", Tone::Ghost, pinned, true, Act::LPin(vi));
            ui.button(R::new(r.right() - 28, r.y + 7, 24, 22), "", "trash", Tone::Ghost, false, true, Act::LDel(vi));
        }
    }
    ui.cv.pop_clip();
    if l.items.is_empty() {
        let msg = if l.field.text.trim().is_empty() { "буфер пуст" } else { "ничего не нашлось" };
        ui.text_in(PX, R::new(list.x + 10, list.y + 10, list.w - 20, 20), msg, t.text_faint);
    }

    // предпросмотр справа: текст целиком абзацем или картинка по центру панели
    let pv = R::new(fr.x + left_w + 1, fr.y + 1, fr.w - left_w - 2, fr.h - 2);
    ui.zone(pv, Act::ClipPrev, Cur::Default);
    let inner = pv.inset(CLIP_PAD);
    match &l.preview {
        Some(Preview::Text(s)) => {
            // debajo del botón «limpiar» de arriba a la derecha, para no tapar la primera línea
            let text_rect = R::new(inner.x, inner.y + 30, inner.w, inner.h - 30);
            let total = ui.f.wrap_height(PX, s, inner.w, usize::MAX);
            let sc = l.preview_scroll.min((total - text_rect.h).max(0));
            ui.cv.push_clip(text_rect);
            ui.wrap(PX, R::new(text_rect.x, text_rect.y - sc, text_rect.w, text_rect.h + sc), s, t.text, usize::MAX);
            ui.cv.pop_clip();
        }
        Some(Preview::Image(img)) => {
            let x = inner.x + (inner.w - img.w) / 2;
            let y = inner.y + (inner.h - img.h) / 2;
            ui.cv.blit(img, x, y);
        }
        None => {
            if !l.items.is_empty() {
                ui.text_in(PX, R::new(inner.x, inner.y, inner.w, 20), "…", t.text_faint);
            }
        }
    }
    // очистить историю: кнопка справа вверху, с подтверждением вторым нажатием
    let wiping = l.confirm_wipe.map(|t| t.elapsed().as_secs() < 3).unwrap_or(false);
    let wl = if wiping { "точно? ещё раз" } else { "очистить" };
    let ww = ui.w(PX, wl) + 30;
    ui.button(R::new(pv.right() - ww - 10, pv.y + 8, ww, 22), wl, "trash", Tone::Danger, false, true, Act::LWipe);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_style_can_be_previewed_then_restored_without_applying() {
        let mut settings = config::Settings::default();
        let committed = settings.launcher_style.clone();
        let mut launcher = LState { style_pick: Some("style5".into()), ..Default::default() };

        launcher.preview_pending_style(&mut settings);
        assert_eq!(settings.launcher_style, "style5");
        launcher.restore_preview_style(&mut settings);
        assert_eq!(settings.launcher_style, committed);

        launcher.set_style("style5");
        assert_eq!(launcher.rows, 9);
    }

    #[test]
    fn app_grid_launcher_uses_nine_rows_and_compact_height_for_short_lists() {
        let mut launcher = LState::default();
        launcher.set_style("power3");

        assert_eq!((launcher.rows, launcher.cols), (9, 2));
        assert_eq!(size_for_items("power3", false, usize::MAX), (760, 494));
        assert_eq!(size_for_items("power3", false, 9), (760, 310));
        assert_eq!(size_for_items("power3", false, 18), (760, 494));
    }

    #[test]
    fn clipboard_image_preview_downscales_with_aspect_ratio() {
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(1600, 800, image::Rgba([20, 40, 60, 255])));
        let preview = fit_clip_image(img);

        assert_eq!((preview.w, preview.h), (PREV_W as i32, (PREV_W / 2) as i32));
    }

    #[test]
    fn clipboard_image_preview_does_not_upscale_small_images() {
        let img = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(200, 100, image::Rgba([20, 40, 60, 255])));
        let preview = fit_clip_image(img);

        assert_eq!((preview.w, preview.h), (200, 100));
    }
}
