// Выбор обоев (Modal::Walls, #11): сетка миниатюр папки обоев (wallDir; пусто — ~/Pictures/Wallpapers,
// папка текущих обоев или ~/Pictures), первая клетка — пиксельные из палитры. Папку читает одна
// нить, миниатюры — другая, через общий с aspire-files кеш (aspire-px icons::thumb): сперва видимые
// строки, потом по две соседних, в памяти — не больше нескольких десятков. Щелчок ставит обои и
// возвращает в настройки, если выбор открыли оттуда; закрылся — миниатюры отпущены.

use crate::app::{App, Modal, Msg, SKind, State};
use crate::config;
use crate::font::PX;
use crate::gfx::{BoxStyle, C, Img, R};
use crate::ui::{Act, Cur, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};
use smithay_client_toolkit::shell::WaylandSurface;
use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};

pub const SIZE: (i32, i32) = (780, 560);
const CAROUSEL_PREVIEW: (i32, i32) = (960, 540);
const COLS: usize = 4;
const ROWS: usize = 4;
/// клетка 16:9 и зазор между клетками
const TW: i32 = 172;
const TH: i32 = 97;
const GAP: i32 = 12;
/// откуда начинается сетка
const GX: i32 = 25;
const GY: i32 = 76;
/// больше картинок из одной папки не показываем
const MAX: usize = 500;
/// строк про запас сверху и снизу видимых
const SPARE: usize = 2;
const GENERATED_SELECTION: &str = "@generated";

/// очередь нити миниатюр: первая видимая строка, что уже сделано, пора ли выйти
struct Q {
    top: usize,
    cur: usize,
    carousel: bool,
    have: Vec<bool>,
    stop: bool,
}

struct Worker(Arc<(Mutex<Q>, Condvar)>);

impl Drop for Worker {
    fn drop(&mut self) {
        if let Ok(mut q) = self.0 .0.lock() {
            q.stop = true;
        }
        self.0 .1.notify_all();
    }
}

#[derive(Default)]
pub struct Walls {
    /// номер открытия: ответы прошлого открытия выбрасываются
    pub gen: u64,
    pub dir: PathBuf,
    /// клетки: 0 — пиксельные из палитры (state/aspire-shell/wallpaper.png), дальше картинки папки; пусто,
    /// пока нить читает папку. Тот же список у нити миниатюр
    pub tiles: Arc<[PathBuf]>,
    pub thumbs: HashMap<usize, Option<Rc<Img>>>,
    /// клетка под клавиатурой
    pub cur: usize,
    /// временный режим: Ctrl+S переключает между сеткой и широким карусельным просмотром
    pub carousel: bool,
    /// первая видимая строка
    pub top: usize,
    /// открыт из настроек: туда и вернуться
    pub back: bool,
    /// сколько картинок не поместилось в MAX
    pub more: usize,
    /// есть встроенный или системный выбор файлов
    pub pick: bool,
    worker: Option<Worker>,
}

/// папка обоев: своя из настроек (wallDir), иначе Wallpapers в «Изображениях», папка текущих
/// обоев, сами «Изображения», дом. Трогает диск (сетевая папка может думать): только в нити
pub(crate) fn dir(wall_dir: &str, cur: Option<&Path>) -> PathBuf {
    let own = aspire_px::paths::expand(wall_dir);
    if !wall_dir.trim().is_empty() && own.is_dir() {
        return own;
    }
    let pics = Some(aspire_px::paths::pictures()).filter(|d| d.is_dir()).unwrap_or_else(|| config::home().join("Pictures"));
    if let Some(d) = ["Wallpapers", "wallpapers", "Wallpaper", "wallpaper"].iter().map(|n| pics.join(n)).find(|d| d.is_dir()) {
        return d;
    }
    if let Some(d) = cur.and_then(Path::parent).map(Path::to_path_buf).filter(|d| d.is_dir()) {
        return d;
    }
    if pics.is_dir() {
        pics
    } else {
        config::home()
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
}

/// картинки папки, которые шелл декодирует сам (без скрытых), по имени «естественно»; сколько
/// отброшено сверх MAX
fn list(dir: &Path) -> (Vec<PathBuf>, usize) {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| !file_name(p).starts_with('.') && crate::wall::decodable(p) && p.is_file()).collect())
        .unwrap_or_default();
    v.sort_by(|a, b| aspire_px::paths::natural(&file_name(a), &file_name(b)));
    let more = v.len().saturating_sub(MAX);
    v.truncate(MAX);
    (v, more)
}

/// клетки строк top.. (видимых) и по spare строк сверху и снизу
fn window(top: usize, n: usize, spare: usize) -> std::ops::Range<usize> {
    (top.saturating_sub(spare) * COLS).min(n)..((top + ROWS + spare) * COLS).min(n)
}

fn needed(top: usize, n: usize, carousel: bool, cur: usize) -> Vec<usize> {
    if carousel {
        [-2, -1, 0, 1, 2].into_iter().filter_map(|step| carousel_index(cur, n, step)).collect()
    } else {
        window(top, n, 0).chain(window(top, n, SPARE)).collect()
    }
}

fn carousel_index(cur: usize, len: usize, step: i32) -> Option<usize> {
    (len > 0).then(|| (cur as i64 + i64::from(step)).rem_euclid(len as i64) as usize)
}

fn selection_index(tiles: &[PathBuf], remembered: &str, current: Option<&Path>) -> usize {
    if remembered == GENERATED_SELECTION {
        return 0;
    }
    let find = |path: &Path| tiles.iter().skip(1).position(|tile| tile == path).map(|i| i + 1);
    (!remembered.is_empty())
        .then(|| find(Path::new(remembered)))
        .flatten()
        .or_else(|| current.and_then(find))
        .unwrap_or(0)
}

/// миниатюра под клетку: обрезка по центру до 16:9 и уменьшение ровно до размера окна клетки
fn make(p: &Path, carousel: bool) -> Option<Img> {
    let mtime = std::fs::metadata(p).ok()?.mtime();
    let (w, h) = if carousel { CAROUSEL_PREVIEW } else { (TW - 6, TH - 6) };
    let size = if carousel { CAROUSEL_PREVIEW.0 * 2 } else { 192 };
    let t = crate::icons::thumb(p, mtime, size)?;
    // наибольший кусок с пропорциями клетки, как обои «заполнить»
    let (x, y, cw, ch) = crate::wall::cover_rect(t.width(), t.height(), w as u32, h as u32);
    let crop = image::imageops::crop_imm(&t, x, y, cw, ch).to_image();
    let r = image::imageops::resize(&crop, w as u32, h as u32, image::imageops::FilterType::Lanczos3);
    Some(crate::icons::from_rgba(&r))
}

/// нить миниатюр: берёт несделанную клетку (видимые строки, потом запасные), ждёт, когда окно
/// сдвинут; send — отдать готовую (false — получателя нет, выйти)
fn spawn(tiles: Arc<[PathBuf]>, q: Arc<(Mutex<Q>, Condvar)>, send: impl Fn(usize, bool, Option<Img>) -> bool + Send + 'static) {
    let _ = std::thread::Builder::new().name("walls".into()).spawn(move || {
        let mut made = 0;
        loop {
            let i = {
                let (m, cv) = &*q;
                let Ok(mut g) = m.lock() else { return };
                loop {
                    if g.stop {
                        aspire_px::trim_heap();
                        return;
                    }
                    let (top, cur, carousel, n) = (g.top, g.cur, g.carousel, tiles.len());
                    if let Some(i) = needed(top, n, carousel, cur).into_iter().find(|&i| !g.have[i]) {
                        g.have[i] = true;
                        break (i, carousel);
                    }
                    // делать нечего: память больших декодов — системе, пока ждём
                    if made > 0 {
                        made = 0;
                        aspire_px::trim_heap();
                    }
                    let Ok(n) = cv.wait(g) else { return };
                    g = n;
                }
            };
            let (i, carousel) = i;
            if !send(i, carousel, make(&tiles[i], carousel)) {
                return;
            }
            made += 1;
            if made % 8 == 0 {
                aspire_px::trim_heap();
            }
        }
    });
}

fn tile_rect(i: usize, top: usize) -> Option<R> {
    let row = i / COLS;
    if row < top || row >= top + ROWS {
        return None;
    }
    let (c, r) = ((i % COLS) as i32, (row - top) as i32);
    Some(R::new(GX + c * (TW + GAP), GY + r * (TH + GAP), TW, TH))
}

fn selection_accent(t: &aspire_px::theme::Theme) -> C {
    aspire_px::theme::scale_v(t.red, if t.light { 0.82 } else { 1.3 })
}

pub fn size(carousel: bool, output: (i32, i32)) -> (i32, i32) {
    if !carousel {
        return SIZE;
    }
    let (ow, oh) = output;
    (ow.max(1), (oh - 72).max(480).min(oh.max(1)))
}

fn draw_carousel_card(ui: &mut Ui, st: &State, r: R, index: Option<usize>, action: Act, selected: bool) {
    let t = ui.t;
    let wl = &st.walls;
    let Some(i) = index.filter(|i| *i < wl.tiles.len()) else { return };
    let hovered = ui.hover(r);
    let edge = if selected { selection_accent(&t) } else if hovered { t.text_dim } else { t.border };
    ui.cv.pxbox(r, &BoxStyle::new(t.code_bg, edge).shadow(if selected { 12 } else { 3 }));
    let inner = r.inset(3);
    match wl.thumbs.get(&i) {
        Some(Some(img)) => {
            ui.cv.push_clip(inner);
            ui.cv.image_scaled(img, inner, 1.0);
            ui.cv.pop_clip();
        }
        Some(None) => ui.cv.icon_in("image", inner, 3, t.text_faint),
        None => ui.cv.icon_in("image", inner, 3, t.border),
    }
    if !selected {
        ui.cv.fill(inner, t.bg.alpha(0.24));
    }
    ui.zone(r, action, Cur::Pointer);
}

fn draw_carousel(ui: &mut Ui, st: &State, fr: R) {
    let wl = &st.walls;
    let len = wl.tiles.len();
    if len == 0 {
        return;
    }

    let center_w = (fr.w / 2).clamp(220, 960).min(fr.w.max(1));
    let center_h = center_w * 9 / 16;
    let center = R::new((fr.w - center_w) / 2, (fr.h - center_h) / 2, center_w, center_h);
    let side_w = center_w * 3 / 4;
    let side_h = side_w * 9 / 16;
    let side_peek = side_w * 2 / 5;
    let side_y = (fr.h - side_h) / 2;
    let left_side = R::new(center.x - side_peek, side_y, side_w, side_h);
    let right_side = R::new(center.right() - side_w + side_peek, side_y, side_w, side_h);
    let far_w = side_w * 3 / 4;
    let far_h = far_w * 9 / 16;
    let far_peek = far_w * 2 / 5;
    let far_y = (fr.h - far_h) / 2;
    let left_far = R::new(left_side.x - far_peek, far_y, far_w, far_h);
    let right_far = R::new(right_side.right() - far_w + far_peek, far_y, far_w, far_h);

    draw_carousel_card(ui, st, left_far, carousel_index(wl.cur, len, -2).filter(|_| len > 2), Act::WallsStep(-2), false);
    draw_carousel_card(ui, st, right_far, carousel_index(wl.cur, len, 2).filter(|_| len > 2), Act::WallsStep(2), false);
    draw_carousel_card(ui, st, left_side, carousel_index(wl.cur, len, -1).filter(|_| len > 1), Act::WallsStep(-1), false);
    draw_carousel_card(ui, st, right_side, carousel_index(wl.cur, len, 1).filter(|_| len > 1), Act::WallsStep(1), false);
    draw_carousel_card(ui, st, center, Some(wl.cur), Act::WallPick(wl.cur), true);
}

fn draw_footer(ui: &mut Ui, st: &State, fr: R, hovered: Option<usize>, skwd: bool) {
    let t = ui.t;
    let wl = &st.walls;
    let fy = fr.bottom() - 34;
    ui.cv.fill(R::new(1, fy - 8, fr.w - 2, 1), t.border);
    let name = match hovered.unwrap_or(wl.cur) {
        _ if wl.tiles.is_empty() => String::new(),
        0 => crate::i18n::tr("пиксельные из палитры").to_string(),
        i => wl.tiles.get(i).map(|p| file_name(p)).unwrap_or_default(),
    };
    ui.cv.text_in(ui.f, PX, R::new(GX, fy, fr.w / 2, 24), &name, t.text);
    let cell = crate::wall::cell(st.set.wall_pixel);
    if !skwd && cell > 1 && wl.more == 0 {
        let label = crate::tf!("фото — клетками {} px · как есть", "photos in {} px cells · as is", "fotos em células de {} px · como está", cell);
        let bw = ui.f.width(PX, &label) + 44;
        ui.button(R::new(fr.right() - GX - bw, fy - 2, bw, 26), &label, "image", Tone::Ghost, false, true, Act::SWall("cells_off"));
        return;
    }
    let hint = if skwd {
        crate::i18n::tr("обои ведёт skwd-wall: выбор здесь выключит его").to_string()
    } else if wl.more > 0 {
        crate::tf!("показаны первые {}, ещё {}", "the first {} shown, {} more", "primeiros {} exibidos, mais {}", MAX, wl.more)
    } else {
        crate::tf!("←/→ — листать · Enter — выбрать · Ctrl+S — карусель", "←/→ browse · Enter apply · Ctrl+S carousel", "←/→ navegar · Enter aplicar · Ctrl+S carrossel")
    };
    ui.cv.text_right(ui.f, PX, R::new(fr.w / 2, fy, fr.w / 2 - GX, 24), &hint, if skwd { t.warn } else { t.text_faint });
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let wl = &st.walls;
    let fr = R::new(0, 0, w - 6, h - 6);
    if wl.carousel {
        draw_carousel(ui, st, fr);
        return;
    }
    let loading = wl.tiles.is_empty();
    ui.frame(fr, false);
    ui.header(R::new(1, 1, fr.w - 2, 30), "image", "обои", "");
    ui.ghost(R::new(fr.right() - 28, 5, 24, 22), "close", Act::WallsBack);
    // carpeta — ruta sin traducir; acciones a la derecha
    let (b1, b2) = (126, 156);
    let controls_w = if st.walls.pick { b1 + b2 + 8 } else { 0 };
    let bx = fr.right() - GX - controls_w;
    ui.cv.icon("folder", GX, 44, 2, t.text_faint);
    ui.cv.text_in(ui.f, PX, R::new(GX + 22, 38, bx - GX - 30, 26), &aspire_px::paths::pretty(&wl.dir), t.text_dim);
    // выбор папки и файла — Aspire Files или системный диалог
    if st.walls.pick {
        ui.button(R::new(bx, 39, b1, 24), "папка…", "folder", Tone::Plain, false, true, Act::WallsDir);
        ui.button(R::new(bx + b1 + 8, 39, b2, 24), "другой файл…", "image", Tone::Plain, false, true, Act::WallsFile);
    }
    let skwd = st.skwd_drives();
    // сетка: под клетками — зона для колеса
    let grid = R::new(GX, GY, COLS as i32 * (TW + GAP) - GAP, ROWS as i32 * (TH + GAP) - GAP);
    ui.zone(grid, Act::WallsScroll, Cur::Default);
    let own = crate::wall::own(&st.set);
    let mut hovered = None;
    for i in window(wl.top, wl.tiles.len(), 0) {
        let Some(r) = tile_rect(i, wl.top) else { continue };
        let on = !skwd && if i == 0 { own.is_none() } else { own.as_deref() == Some(wl.tiles[i].as_path()) };
        let hov = ui.hover(r);
        if hov {
            hovered = Some(i);
        }
        ui.cv.pxbox(r, &BoxStyle::new(t.code_bg, if on { t.selected_fill_on(t.code_bg) } else if hov { t.text_dim } else { t.border }).shadow(if hov { 2 } else { 0 }));
        let inner = r.inset(3);
        match wl.thumbs.get(&i) {
            Some(Some(img)) => ui.cv.image(img, inner.x, inner.y, 1.0),
            // не вышло (битая или огромная): значок, щёлкнуть всё равно можно
            Some(None) => ui.cv.icon_in("image", inner, 2, t.text_faint),
            None => ui.cv.icon_in("image", inner, 2, t.border),
        }
        if i == 0 {
            // пиксельные: подпись на полосе внизу
            let band = R::new(inner.x, inner.bottom() - 18, inner.w, 18);
            ui.cv.fill(band, t.bg.alpha(0.78));
            ui.text_in(PX, R::new(band.x + 6, band.y, band.w - 8, band.h), "из палитры", t.text);
        }
        if on {
            let fill = t.selected_fill_on(t.code_bg);
            ui.cv.fill(R::new(inner.right() - 17, inner.y + 2, 15, 15), fill);
            ui.cv.icon("check", inner.right() - 13, inner.y + 6, 1, t.selected_foreground(fill));
        }
        if wl.cur == i {
            ui.cv.outline(R::new(r.x - 3, r.y - 3, r.w + 6, r.h + 6), selection_accent(&t), 1);
        }
        ui.zone(r, Act::WallPick(i), Cur::Pointer);
    }
    if loading {
        ui.text_center(PX, R::new(grid.x, GY + TH + GAP, grid.w, 24), "читаю папку…", t.text_faint);
    } else if wl.tiles.len() == 1 {
        ui.text_center(PX, R::new(grid.x, GY + TH + GAP, grid.w, 24), "в папке нет картинок (png, jpg, webp)", t.text_faint);
        ui.text_center(PX, R::new(grid.x, GY + TH + GAP + 24, grid.w, 24), "выбери другую папку", t.text_faint);
    }
    // полоса прокрутки, если строк больше, чем видно
    let rows = wl.tiles.len().div_ceil(COLS);
    if rows > ROWS {
        let tr = R::new(grid.right() + 9, GY, 4, grid.h);
        ui.cv.fill(tr, t.border.fade(0.5));
        let th = (tr.h * ROWS as i32 / rows as i32).max(12);
        let ty = tr.y + (tr.h - th) * wl.top as i32 / (rows - ROWS) as i32;
        ui.cv.fill(R::new(tr.x, ty, 4, th), t.red);
    }
    draw_footer(ui, st, fr, hovered, skwd);
}

impl App {
    /// открыть выбор (или закрыть, если открыт): back — из настроек, вернуться туда
    pub fn walls_open(&mut self, back: bool) {
        if self.st.modal == Some(Modal::Walls) {
            self.walls_back();
            return;
        }
        self.walls_start(back);
    }

    /// открыть (уже открытый — заново, на новой папке): папку читает нить, клетки придут в
    /// walls_listed. Wayland-нить диск не ждёт: в ~/Pictures бывают тысячи фото, папка — сетевой
    fn walls_start(&mut self, back: bool) {
        if self.st.modal != Some(Modal::Walls) {
            self.toggle_modal(Modal::Walls, false);
            if self.st.modal != Some(Modal::Walls) {
                return;
            }
        }
        let gen = self.st.walls.gen + 1;
        self.st.walls = Walls {
            gen,
            back,
            pick: crate::proc::files_pick_available(),
            carousel: self.st.set.wall_picker_carousel,
            top: self.st.set.wall_picker_grid_top,
            ..Default::default()
        };
        // La superficie ya se creó con el modo anterior (cerrar el modal anterior reinicia Walls):
        // tras fijar el modo recordado hay que redimensionarla, o el carrusel abre en tamaño de cuadrícula.
        self.walls_resize();
        let current = self
            .st
            .wall_pick_output
            .as_deref()
            .map(|output| crate::wall::source_for_output(&self.st, output))
            .unwrap_or_else(|| crate::wall::source(&self.st));
        let (wd, cur, tx) = (self.st.set.wall_dir.clone(), current, self.tx.clone());
        let _ = std::thread::Builder::new().name("walls-list".into()).spawn(move || {
            let d = dir(&wd, cur.as_deref());
            let (files, more) = list(&d);
            let _ = tx.send(Msg::WallsListed(gen, d, files, more));
            // кеш миниатюр общий с aspire-files: убрать старое (раз в сутки), уже после списка
            crate::icons::thumbs_tidy();
        });
        self.dirty(&SKind::Modal);
    }

    /// папка прочитана: клетки, текущие обои под клавиатурой и видны, нить миниатюр — с их строк
    pub fn walls_listed(&mut self, gen: u64, dir: PathBuf, files: Vec<PathBuf>, more: usize) {
        if gen != self.st.walls.gen || self.st.modal != Some(Modal::Walls) {
            return;
        }
        let tiles: Arc<[PathBuf]> = std::iter::once(crate::wall::generated()).chain(files).collect();
        let own = self
            .st
            .wall_pick_output
            .as_deref()
            .map(|output| crate::wall::source_for_output(&self.st, output))
            .unwrap_or_else(|| crate::wall::source(&self.st));
        let remembered = if self.st.wall_pick_output.is_some() { "" } else { &self.st.set.wall_picker_selection };
        let cur = selection_index(&tiles, remembered, own.as_deref());
        let max_top = tiles.len().div_ceil(COLS).saturating_sub(ROWS);
        let requested_top = self.st.walls.top.min(max_top);
        let row = cur / COLS;
        let top = if row < requested_top {
            row
        } else if row >= requested_top + ROWS {
            row + 1 - ROWS
        } else {
            requested_top
        };
        let carousel = self.st.walls.carousel;
        let q = Arc::new((Mutex::new(Q { top, cur, carousel, have: vec![false; tiles.len()], stop: false }), Condvar::new()));
        let tx = self.tx.clone();
        spawn(tiles.clone(), q.clone(), move |i, carousel, img| tx.send(Msg::WallThumb(gen, i, carousel, img)).is_ok());
        let (back, pick) = (self.st.walls.back, self.st.walls.pick);
        self.st.walls = Walls { gen, dir, tiles, cur, top, back, pick, more, carousel, worker: Some(Worker(q)), ..Default::default() };
        self.dirty(&SKind::Modal);
    }

    /// закрыть; открыт из настроек — вернуться на вкладку «обои»
    pub fn walls_back(&mut self) {
        let back = self.st.walls.back;
        self.close_modal();
        self.st.wall_pick_output = None;
        if back {
            self.open_settings_tab("wall");
        }
    }

    /// отпустить миниатюры и нить (close_modal)
    pub fn walls_free(&mut self) {
        self.walls_remember();
        let gen = self.st.walls.gen;
        self.st.walls = Walls { gen, ..Default::default() };
        aspire_px::trim_heap();
    }

    fn walls_remember(&mut self) {
        let wl = &self.st.walls;
        let selection = wl.tiles.get(wl.cur).map(|path| {
            if wl.cur == 0 { GENERATED_SELECTION.to_string() } else { path.to_string_lossy().into_owned() }
        });
        let set = &mut self.st.set;
        let changed = set.wall_picker_carousel != wl.carousel
            || set.wall_picker_grid_top != wl.top
            || selection.as_ref().is_some_and(|value| set.wall_picker_selection != *value);
        set.wall_picker_carousel = wl.carousel;
        set.wall_picker_grid_top = wl.top;
        if let Some(selection) = selection {
            set.wall_picker_selection = selection;
        }
        if changed {
            self.save_now();
        }
    }

    pub fn walls_thumb(&mut self, gen: u64, i: usize, carousel: bool, img: Option<Img>) {
        let wl = &mut self.st.walls;
        if gen != wl.gen || self.st.modal != Some(Modal::Walls) || carousel != wl.carousel {
            return;
        }
        if needed(wl.top, wl.tiles.len(), wl.carousel, wl.cur).contains(&i) {
            wl.thumbs.insert(i, img.map(Rc::new));
            if wl.carousel || tile_rect(i, wl.top).is_some() {
                self.dirty(&SKind::Modal);
            }
        } else if let Some(w) = &wl.worker {
            // пока делалась, её прокрутили из виду: понадобится — сделается снова
            if let Ok(mut q) = w.0 .0.lock() {
                q.have[i] = false;
            }
        }
    }

    /// прокрутить так, чтобы клетка i была видна
    fn walls_show(&mut self, i: usize) {
        let wl = &mut self.st.walls;
        let row = i / COLS;
        if row < wl.top {
            wl.top = row;
        } else if row >= wl.top + ROWS {
            wl.top = row + 1 - ROWS;
        }
        self.walls_sync();
    }

    /// окно сдвинулось: лишние миниатюры — отпустить, нити — новое окно
    fn walls_sync(&mut self) {
        let wl = &mut self.st.walls;
        let win = needed(wl.top, wl.tiles.len(), wl.carousel, wl.cur);
        let gone: Vec<usize> = wl.thumbs.keys().copied().filter(|i| !win.contains(i)).collect();
        for i in &gone {
            wl.thumbs.remove(i);
        }
        if let Some(w) = &wl.worker {
            if let Ok(mut q) = w.0 .0.lock() {
                q.top = wl.top;
                q.cur = wl.cur;
                q.carousel = wl.carousel;
                for i in gone {
                    q.have[i] = false;
                }
            }
            w.0 .1.notify_all();
        }
        self.dirty(&SKind::Modal);
    }

    pub fn walls_scroll(&mut self, d: i32) {
        if self.st.walls.carousel {
            self.walls_step(d);
            return;
        }
        let wl = &mut self.st.walls;
        let max = wl.tiles.len().div_ceil(COLS).saturating_sub(ROWS);
        let top = (wl.top as i32 + d).clamp(0, max as i32) as usize;
        if top != wl.top {
            wl.top = top;
            self.walls_sync();
        }
    }

    pub fn walls_step(&mut self, step: i32) {
        let next = carousel_index(self.st.walls.cur, self.st.walls.tiles.len(), step);
        if let Some(next) = next.filter(|i| *i != self.st.walls.cur) {
            self.st.walls.cur = next;
            self.walls_show(next);
        }
    }

    /// redimensiona la superficie del selector al modo actual (cuadrícula o carrusel)
    fn walls_resize(&mut self) {
        let modal = self.find(&SKind::Modal).first().and_then(|id| self.surfs.get(id).map(|s| (*id, s.output.clone())));
        if let Some((id, output)) = modal {
            let size = crate::walls::size(self.st.walls.carousel, self.output_size(&output));
            if let Some(s) = self.surfs.get_mut(&id) {
                if s.w != size.0 || s.h != size.1 + 12 {
                    s.layer.set_size(size.0 as u32, (size.1 + 12) as u32);
                    s.layer.commit();
                    s.w = size.0;
                    s.h = size.1 + 12;
                }
                s.dirty = true;
            }
        }
    }

    pub fn walls_mode(&mut self) {
        let wl = &mut self.st.walls;
        wl.carousel = !wl.carousel;
        wl.thumbs.clear();
        if let Some(w) = &wl.worker {
            if let Ok(mut q) = w.0 .0.lock() {
                q.top = wl.top;
                q.cur = wl.cur;
                q.carousel = wl.carousel;
                q.have.fill(false);
            }
            w.0 .1.notify_all();
        }
        self.walls_resize();
        self.dirty(&SKind::Modal);
    }

    /// поставить обои отсюда (пусто — пиксельные): выбор здесь главнее skwd-wall
    fn walls_set(&mut self, p: &str) {
        if self.st.skwd_drives() {
            self.st.set.wall_skwd = false;
        }
        if let Some(output) = self.st.wall_pick_output.take() {
            self.set_wall_for_output(&output, p);
        } else {
            self.set_wall(p);
        }
    }

    /// клетка выбрана: пиксельные (0) или картинка
    pub fn walls_pick(&mut self, i: usize) {
        let Some(p) = self.st.walls.tiles.get(i).cloned() else { return };
        self.walls_set(&if i == 0 { String::new() } else { p.to_string_lossy().to_string() });
        self.walls_back();
    }

    /// другая папка или файл — через Aspire Files или системное окно выбора. Экран на это время закрыт
    /// (он слой поверх окон, окно выбора открылось бы под ним), потом открывается снова
    pub fn walls_ask(&mut self, folder: bool) {
        let back = self.st.walls.back;
        let from = self.st.walls.dir.clone();
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::i18n::tr(if folder { "папка обоев" } else { "обои" }).to_string();
        std::thread::spawn(move || {
            let got = if folder {
                crate::proc::files_pick("dir", &from, &["--title", &title])
            } else {
                let pats: Vec<String> = crate::wall::IMAGES.iter().map(|e| format!("*.{e}")).collect();
                let filter = format!("Images|{}|image/png;image/jpeg;image/webp;image/avif;image/gif;image/bmp;image/tiff", pats.join(";"));
                crate::proc::files_pick("open", &from, &["--title", &title, "--filter", &filter])
            };
            let _ = tx.send(Msg::WallsAsked(folder, got, back));
        });
    }

    /// папка обоев из настроек: Aspire Files или системное окно выбора (настройки на это время закрыты: они слой
    /// поверх окон), потом выбор обоев на новой папке и назад в настройки; отмена — сразу назад
    pub fn wall_dir_ask(&mut self) {
        let s = &self.st.set;
        let from = if s.wall_dir.trim().is_empty() { aspire_px::paths::pictures() } else { aspire_px::paths::expand(&s.wall_dir) };
        self.close_modal();
        let tx = self.tx.clone();
        let title = crate::i18n::tr("папка обоев").to_string();
        std::thread::spawn(move || {
            let got = crate::proc::files_pick("dir", &from, &["--title", &title]);
            let _ = tx.send(Msg::WallDir(got));
        });
    }

    pub fn wall_dir_picked(&mut self, got: Option<String>) {
        match got {
            Some(d) => {
                self.st.set.wall_dir = d;
                self.walls_start(true);
            }
            None => {
                self.st.wall_pick_output = None;
                self.open_settings_tab("wall");
            }
        }
    }

    /// в поле пути вписали папку: она — папка обоев, и выбор открывается на ней
    pub fn wall_dir_typed(&mut self, p: &str) -> bool {
        let p = p.trim();
        if p.is_empty() || !aspire_px::paths::expand(p).is_dir() {
            return false;
        }
        self.st.set.wall_dir = p.to_string();
        let output = self.st.wall_output.clone();
        self.st.wall_pick_output = (!output.is_empty()).then_some(output.clone());
        let current = if output.is_empty() {
            self.st.set.wallpaper.clone()
        } else {
            self.st
                .set
                .wallpapers_by_output
                .get(&output)
                .unwrap_or(&self.st.set.wallpaper)
                .clone()
        };
        self.st.wall_field.set(&current);
        self.st.field_focus = None;
        self.walls_open(true);
        true
    }

    /// ответ окна выбора: папка — открыть выбор на ней, файл — поставить обои, отмена — назад в выбор
    pub fn walls_asked(&mut self, folder: bool, got: Option<String>, back: bool) {
        match (folder, got) {
            (true, Some(d)) => {
                // сохранится само (flush); пересобирать тему и обои ради папки незачем
                self.st.set.wall_dir = d;
                self.walls_start(back);
            }
            (false, Some(p)) => {
                self.walls_set(&p);
                if back {
                    self.open_settings_tab("wall");
                }
            }
            (_, None) => self.walls_start(back),
        }
    }

    pub fn walls_key(&mut self, e: &KeyEvent) {
        if self.mods.ctrl && crate::keys::latin_letter(e) == Some('S') {
            self.walls_mode();
            return;
        }
        let n = self.st.walls.tiles.len();
        let cur = self.st.walls.cur;
        let to = match e.keysym {
            Keysym::Escape => return self.walls_back(),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => return self.walls_pick(cur),
            Keysym::Right | Keysym::Tab => if self.st.walls.carousel { carousel_index(cur, n, 1).unwrap_or(cur) } else { cur + 1 },
            Keysym::Left | Keysym::ISO_Left_Tab => if self.st.walls.carousel { carousel_index(cur, n, -1).unwrap_or(cur) } else { cur.saturating_sub(1) },
            Keysym::Down => if self.st.walls.carousel { carousel_index(cur, n, 1).unwrap_or(cur) } else { cur + COLS },
            Keysym::Up => if self.st.walls.carousel { carousel_index(cur, n, -1).unwrap_or(cur) } else { cur.saturating_sub(COLS) },
            Keysym::Page_Down => if self.st.walls.carousel { carousel_index(cur, n, 5).unwrap_or(cur) } else { cur + COLS * ROWS },
            Keysym::Page_Up => if self.st.walls.carousel { carousel_index(cur, n, -5).unwrap_or(cur) } else { cur.saturating_sub(COLS * ROWS) },
            Keysym::Home => 0,
            Keysym::End => n,
            _ => return,
        };
        self.st.walls.cur = to.min(n.saturating_sub(1));
        let c = self.st.walls.cur;
        self.walls_show(c);
    }
}

/// для `shot walls`: гладкие пейзажные изображения, без нити и диска
pub fn mock(st: &mut State, carousel: bool) {
    let t = st.t;
    let names = ["dusk-field.png", "pixel-rain.jpg", "ash-city.png", "night-train.webp", "tokyo-2.jpg", "tokyo-10.jpg", "lantern.png", "snow-dither.png", "neon-alley.jpg", "moon-sea.png"];
    let dir = config::home().join("Pictures/Wallpapers");
    let tiles: Arc<[PathBuf]> = std::iter::once(PathBuf::from("/shot/wallpaper.png")).chain(names.iter().map(|n| dir.join(n))).collect();
    let cur = 2;
    let mut thumbs = HashMap::new();
    for i in 0..tiles.len() {
        let high = carousel && (-2..=2).any(|step| carousel_index(cur, tiles.len(), step) == Some(i));
        let (w, h) = if high { CAROUSEL_PREVIEW } else { (TW - 6, TH - 6) };
        let mut px = vec![0u32; (w * h) as usize];
        let (sun_x, sun_y) = (0.22 + (i * 17 % 55) as f32 / 100.0, 0.26 + (i % 3) as f32 * 0.06);
        for y in 0..h {
            let v = y as f32 / h as f32;
            let far = (0.59 + (i as f32 * 0.19).sin() * 0.06 + (i as f32 * 0.41).cos() * 0.025) * h as f32;
            let near = (0.73 + (i as f32 * 0.27).cos() * 0.05) * h as f32;
            for x in 0..w {
                let u = x as f32 / w as f32;
                let mut c = t.bg.lerp(t.surface_hi, ((1.0 - v) * 0.34).clamp(0.0, 0.34));
                let dx = (u - sun_x) * w as f32;
                let dy = (v - sun_y) * h as f32;
                let d = (dx * dx + dy * dy).sqrt();
                let glow = (1.0 - d / (h as f32 * 0.33)).clamp(0.0, 1.0);
                c = c.lerp(t.ember, glow * 0.24);
                if d < h as f32 * 0.055 {
                    c = t.ember.lerp(t.text, (1.0 - d / (h as f32 * 0.055)).clamp(0.0, 1.0) * 0.62);
                }
                let far_edge = far + (u * 20.0 + i as f32).sin() * h as f32 * 0.035;
                let near_edge = near + (u * 13.0 + i as f32 * 0.7).cos() * h as f32 * 0.045;
                if y as f32 > far_edge {
                    c = t.dim.lerp(t.red, (0.16 + i as f32 * 0.013).min(0.34));
                }
                if y as f32 > near_edge {
                    c = t.bg.lerp(t.panel, 0.68).lerp(t.red, (0.08 + i as f32 * 0.009).min(0.22));
                }
                px[(y * w + x) as usize] = 0xff000000 | (c.0 & 0xffffff);
            }
        }
        thumbs.insert(i, if i == 7 { None } else { Some(Rc::new(Img { w, h, px })) });
    }
    st.walls = Walls { gen: 1, dir, tiles, thumbs, cur, back: true, pick: true, carousel, ..Default::default() };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aspire-walls-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn window_bounds() {
        assert_eq!(window(0, 100, SPARE), 0..24);
        assert_eq!(window(5, 100, SPARE), 12..44);
        assert_eq!(window(5, 30, SPARE), 12..30);
        assert_eq!(window(9, 3, SPARE), 3..3);
        assert_eq!(window(5, 100, 0), 20..36);
    }

    #[test]
    fn carousel_selection_wraps_in_both_directions() {
        assert_eq!(carousel_index(0, 8, -1), Some(7));
        assert_eq!(carousel_index(7, 8, 1), Some(0));
        assert_eq!(carousel_index(3, 8, 5), Some(0));
        assert_eq!(carousel_index(0, 0, 1), None);
        assert_eq!(needed(0, 8, true, 0), [6, 7, 0, 1, 2]);
        assert_eq!(needed(0, 8, true, 1), [7, 0, 1, 2, 3]);
    }

    #[test]
    fn carousel_uses_available_screen_area_and_grid_stays_compact() {
        assert_eq!(size(false, (1920, 1080)), SIZE);
        assert_eq!(size(true, (1920, 1080)), (1920, 1008));
        assert_eq!(size(true, (800, 600)), (800, 528));
        assert_eq!(size(true, (640, 400)), (640, 400));
    }

    #[test]
    fn remembered_wallpaper_selection_survives_list_changes() {
        let tiles = [PathBuf::from("/generated"), PathBuf::from("/walls/a.png"), PathBuf::from("/walls/b.png")];
        assert_eq!(selection_index(&tiles, "/walls/b.png", Some(Path::new("/walls/a.png"))), 2);
        assert_eq!(selection_index(&tiles, "/missing.png", Some(Path::new("/walls/a.png"))), 1);
        assert_eq!(selection_index(&tiles, "/missing.png", None), 0);
        assert_eq!(selection_index(&tiles, GENERATED_SELECTION, Some(Path::new("/walls/a.png"))), 0);
    }

    #[test]
    fn wallpaper_focus_outline_uses_the_accent_not_yaml_bright() {
        let mut t = aspire_px::theme::Theme::new(0xc4161c, 1.0, 1.0, 0.0, 1.0, false);
        let colors = serde_json::json!({"accent": "#83a598", "bright": "#fb4934"});
        t.override_colors(colors.as_object().unwrap());

        assert_eq!(selection_accent(&t), aspire_px::theme::scale_v(t.red, 1.3));
        assert_ne!(selection_accent(&t), t.ember);
    }

    #[test]
    fn list_and_thumbs() {
        let d = tmp("list");
        // кеш миниатюр — во временной папке, не в настоящем ~/.cache. Другие тесты кеш не читают;
        // переменная возвращается в конце
        let was = std::env::var_os("XDG_CACHE_HOME");
        std::env::set_var("XDG_CACHE_HOME", d.join("cache"));
        image::RgbaImage::from_pixel(400, 300, image::Rgba([200, 40, 30, 255])).save(d.join("b10.png")).unwrap();
        image::RgbImage::from_pixel(2400, 600, image::Rgb([20, 40, 200])).save(d.join("b2.jpg")).unwrap();
        image::RgbaImage::from_pixel(90, 160, image::Rgba([0, 255, 0, 255])).save(d.join("A1.png")).unwrap();
        std::fs::write(d.join(".hidden.png"), b"x").unwrap();
        std::fs::write(d.join("notes.txt"), b"x").unwrap();
        std::fs::write(d.join("broken.png"), b"not a png").unwrap();
        let (v, more) = list(&d);
        let names: Vec<String> = v.iter().map(|p| file_name(p)).collect();
        assert_eq!(names, ["A1.png", "b2.jpg", "b10.png", "broken.png"]);
        assert_eq!(more, 0);
        // любая картинка — ровно в окно клетки, пропорции любые; битая — None
        for p in &v[..3] {
            let img = make(p, false).unwrap();
            assert_eq!((img.w, img.h), (TW - 6, TH - 6), "{}", p.display());
        }
        let preview = make(&v[1], true).unwrap();
        assert_eq!((preview.w, preview.h), (960, 540));
        assert!(make(&v[3], true).is_none());
        // второй раз — из кеша
        assert!(std::fs::read_dir(d.join("cache/aspire-shell/thumbs")).unwrap().count() >= 3);
        match was {
            Some(v) => std::env::set_var("XDG_CACHE_HOME", v),
            None => std::env::remove_var("XDG_CACHE_HOME"),
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn worker_follows_the_window() {
        let d = tmp("worker");
        let tiles: Arc<[PathBuf]> = (0..60).map(|i| d.join(format!("{i}.png"))).collect();
        let q = Arc::new((Mutex::new(Q { top: 0, cur: 0, carousel: false, have: vec![false; tiles.len()], stop: false }), Condvar::new()));
        let (tx, rx) = std::sync::mpsc::channel();
        spawn(tiles, q.clone(), move |i, _, _| tx.send(i).is_ok());
        let w = Worker(q.clone());
        let got = |n: usize| -> Vec<usize> { (0..n).map(|_| rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap()).collect() };
        // сначала видимые строки 0..4, потом запасные 4..6
        let a = got(24);
        let mut first = a[..16].to_vec();
        first.sort();
        assert_eq!(first, (0..16).collect::<Vec<_>>());
        let mut all = a;
        all.sort();
        assert_eq!(all, (0..24).collect::<Vec<_>>());
        assert!(rx.recv_timeout(std::time::Duration::from_millis(200)).is_err());
        // прокрутили к строке 8: окно 24..56, сделанное заново не делается
        q.0.lock().unwrap().top = 8;
        q.1.notify_all();
        let mut b = got(32);
        b.sort();
        assert_eq!(b, (24..56).collect::<Vec<_>>());
        // закрыли — нить выходит и роняет send
        drop(w);
        assert!(matches!(rx.recv_timeout(std::time::Duration::from_secs(5)), Err(std::sync::mpsc::RecvTimeoutError::Disconnected)));
        let _ = std::fs::remove_dir_all(&d);
    }
}
