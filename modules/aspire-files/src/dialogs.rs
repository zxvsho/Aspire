// Dibujo de ventanas-pregunta de archivos (Dlg): marco con realce, botones y contenido de cada ventana
// (nueva carpeta, renombrar, conflictos, «abrir con ayuda», servidor, propiedades, ajustes).

use crate::draw::*;
use crate::act::{Act, Ui};
use crate::fm::{Dlg, Fm, Mode, NameKind};
use crate::font::PX;
use crate::fsx::{self, Sort};
use crate::gfx::{BoxStyle, C, R};
use crate::mime::{self};
use crate::picons::{self, Special};
use crate::places::DevKind;
use crate::ui::{Cur, Tone};
use std::path::{Path, PathBuf};
use std::time::Instant;

    // ── ventanas-pregunta ────────────────────────────────────────────────────────────
pub(crate) fn dlg_frame(ui: &mut Ui, fm: &Fm, born: Instant, w: i32, h: i32, dw: i32, dh: i32, icon: &str, title: &str) -> R {
    let t = ui.t;
    let k = ease(born, 220.0, fm);
    ui.cv.fill(R::new(0, 0, w, h), t.bg.alpha(0.55 * k));
    ui.zone(R::new(0, 0, w, h), Act::Dim, Cur::Default);
    let rise = ((1.0 - k) * 12.0) as i32;
    let r = R::new((w - dw) / 2, (h - dh) / 2 + rise, dw, dh);
    ui.cv.pxbox(r, &BoxStyle::new(t.panel.alpha(0.99), t.border.lerp(t.red, 0.5)).shadow(6));
    ui.zone(r, Act::Block, Cur::Default);
    let hr = R::new(r.x + 1, r.y + 1, r.w - 2, 34);
    ui.cv.fill(hr, t.surface);
    ui.cv.fill(R::new(hr.x, hr.bottom(), hr.w, 1), t.border);
    ui.cv.icon(icon, hr.x + 12, hr.cy() - 7, 2, t.red);
    ui.text_in(PX, R::new(hr.x + 34, hr.y, hr.w - 80, hr.h), title, t.text);
    ui.button(R::new(hr.right() - 30, hr.y + 5, 24, 24), "", "close", Tone::Ghost, false, true, Act::Dlg("cancel"));
    if k < 1.0 {
        ui.anim = true;
    }
    r
}

pub(crate) fn dissolve_dlg(ui: &mut Ui, fm: &Fm, born: Instant, r: R) {
    let k = ease(born, 220.0, fm);
    if k < 1.0 {
        ui.cv.dissolve_rect(R::new(r.x, r.y, r.w + 6, r.h + 6), k, 2);
    }
}

struct MoveLocation {
    name: String,
    path: PathBuf,
    special: Special,
}

fn move_locations(fm: &Fm) -> (Vec<MoveLocation>, Vec<MoveLocation>) {
    move_locations_for(&fm.side, &fm.side_hidden, &fm.devs)
}

fn move_locations_for(
    side: &[crate::places::Place],
    side_hidden: &[crate::places::Place],
    devs: &[crate::places::Dev],
) -> (Vec<MoveLocation>, Vec<MoveLocation>) {
    let mut seen = Vec::new();
    let mut places = Vec::new();
    for place in side.iter().chain(side_hidden) {
        if place.trash() || seen.contains(&place.path) {
            continue;
        }
        seen.push(place.path.clone());
        places.push(MoveLocation {
            name: if place.user { place.name.clone() } else { crate::i18n::tr(&place.name).to_string() },
            path: place.path.clone(),
            special: place.sp,
        });
    }

    let mut devices = Vec::new();
    for device in devs {
        let Some(path) = device.mount.as_ref() else { continue };
        if seen.contains(path) {
            continue;
        }
        seen.push(path.clone());
        let special = match device.kind {
            DevKind::Disk if path == Path::new("/") => Special::Root,
            DevKind::Disk if device.removable => Special::Usb,
            DevKind::Disk => Special::Drive,
            DevKind::Phone => Special::Phone,
            DevKind::Camera => Special::Camera,
            DevKind::Net => Special::Net,
        };
        devices.push(MoveLocation { name: device.title(), path: path.clone(), special });
    }
    (places, devices)
}

fn move_locations_content_height(fm: &Fm) -> i32 {
    let (places, devices) = move_locations(fm);
    52 + places.len() as i32 * 28 + devices.len() as i32 * 28
}

pub(crate) fn move_locations_max(fm: &Fm, dialog_h: i32) -> i32 {
    (move_locations_content_height(fm) - (dialog_h - 150).max(0)).max(0)
}

fn move_location_row(ui: &mut Ui, location: &MoveLocation, current: &Path, row: R) {
    let t = ui.t;
    let active = location.path == current;
    let hovered = ui.hover(row);
    if active {
        ui.cv.pxbox(row, &BoxStyle::new(t.blood, C(0)));
    } else if hovered {
        ui.cv.pxbox(row, &BoxStyle::new(t.surface_hi, C(0)));
    }
    picons::draw(
        &mut ui.cv,
        &t,
        mime::Kind::Dir,
        location.special,
        row.x + 6,
        row.y + 5,
        1,
        picons::Look { dim: false, link: false, selected: active },
    );
    raw(
        ui,
        PX,
        R::new(row.x + 28, row.y, row.w - 34, row.h),
        &location.name,
        if active { t.text_hi } else { t.text },
    );
    ui.zone(row, Act::MoveDir(location.path.clone()), Cur::Pointer);
}

pub(crate) fn buttons(ui: &mut Ui, r: R, list: &[(&str, &'static str, Tone)]) {
    let mut x = r.right() - 14;
    for (label, act, tone) in list.iter().rev() {
        let bw = ui.w(PX, label) + 32;
        x -= bw;
        ui.button(R::new(x, r.bottom() - 46, bw, 32), label, "", *tone, false, true, Act::Dlg(act));
        x -= 8;
    }
}

pub(crate) fn dialog(ui: &mut Ui, fm: &Fm, d: &Dlg, born: Instant, w: i32, h: i32) {
    let t = ui.t;
    match d {
        Dlg::Name { kind, f, err } => {
            let title = match kind {
                NameKind::NewFolder => "новая папка",
                NameKind::NewFile => "новый файл",
                NameKind::Compress => "сжать в архив",
                NameKind::Bookmark(_) => "имя в местах",
            };
            let r = dlg_frame(ui, fm, born, w, h, 440, 170, if matches!(kind, NameKind::Compress) { "copy" } else { "plus" }, title);
            let fr = R::new(r.x + 16, r.y + 52, r.w - 32, 34);
            ui.field(fr, f, "имя", true, false, Act::DlgField);
            if !err.is_empty() {
                ui.text_in(PX, R::new(r.x + 16, r.y + 92, r.w - 32, 20), err, t.warn);
            }
            buttons(ui, r, &[("отмена", "cancel", Tone::Plain), ("создать", "ok", Tone::Primary)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::Server { addr, user, pass, field, err, question, busy } => {
            let dh = if question.is_some() { 330 } else { 280 };
            let r = dlg_frame(ui, fm, born, w, h, 480, dh, "net", "подключиться к серверу");
            let lx = r.x + 16;
            let rows: [(&str, &str, &aspire_px::ui::Field, bool); 3] = [("адрес", "smb://nas/share", addr, false), ("логин", "необязательно", user, false), ("пароль", "", pass, true)];
            // etiquetas tan anchas como la más larga en el idioma de la interfaz («mot de passe» es más larga que «contraseña»)
            let lw = rows.iter().map(|x| ui.w(PX, x.0)).max().unwrap_or(0).clamp(60, 150);
            let fx = lx + lw + 14;
            let fw = r.right() - 16 - fx;
            let mut y = r.y + 50;
            for (n, (label, ph, f, pw)) in rows.into_iter().enumerate() {
                ui.text_in(PX, R::new(lx, y, lw + 4, 32), label, t.text_dim);
                let fr = R::new(fx, y, fw, 32);
                ui.field(fr, f, ph, *field as usize == n && !busy, pw, Act::DlgFocus(n as u8));
                y += 40;
            }
            ui.text_in(PX, R::new(lx, y, r.w - 32, 18), "smb · sftp · ftp · davs · nfs · ДОМЕН\\логин", t.text_faint);
            y += 24;
            if let Some(q) = question {
                ui.cv.fill(R::new(lx, y + 6, 6, 6), t.warn);
                raw(ui, PX, R::new(lx + 14, y, r.w - 46, 18), q, t.warn);
                ui.text_in(PX, R::new(lx + 14, y + 20, r.w - 46, 18), "сервер просит подтверждения: подключиться всё равно?", t.text_dim);
            }
            if *busy {
                let dots = ".".repeat(1 + (born.elapsed().as_millis() / 300 % 3) as usize);
                raw(ui, PX, R::new(lx, r.bottom() - 40, r.w / 2, 20), &format!("{}{dots}", crate::i18n::tr("подключаю")), t.text_dim);
                ui.anim = true;
            } else if !err.is_empty() {
                raw(ui, PX, R::new(lx, r.bottom() - 70, r.w - 32, 20), err, t.warn);
            }
            buttons(ui, r, &[("отмена", "cancel", Tone::Plain), (if question.is_some() { "подключиться всё равно" } else { "подключить" }, "ok", Tone::Primary)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::Unlock { name, pass, err, busy, .. } => {
            let r = dlg_frame(ui, fm, born, w, h, 460, 210, "lock", "зашифрованный диск");
            raw(ui, PX, R::new(r.x + 16, r.y + 48, r.w - 32, 20), name, t.text);
            ui.field(R::new(r.x + 16, r.y + 76, r.w - 32, 32), pass, "пароль диска", !busy, true, Act::DlgField);
            if *busy {
                let dots = ".".repeat(1 + (born.elapsed().as_millis() / 300 % 3) as usize);
                raw(ui, PX, R::new(r.x + 16, r.y + 116, r.w - 32, 20), &format!("{}{dots}", crate::i18n::tr("открываю")), t.text_dim);
                ui.anim = true;
            } else if !err.is_empty() {
                raw(ui, PX, R::new(r.x + 16, r.y + 116, r.w - 32, 20), err, t.warn);
            } else {
                ui.text_in(PX, R::new(r.x + 16, r.y + 116, r.w - 32, 20), "пароль не сохраняется", t.text_faint);
            }
            buttons(ui, r, &[("отмена", "cancel", Tone::Plain), ("открыть", "ok", Tone::Primary)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::Confirm { title, text, ok, .. } => {
            let r = dlg_frame(ui, fm, born, w, h, 460, 160, "trash", title);
            let lines = label_lines(ui.f, PX, crate::i18n::tr(text), r.w - 32, 3);
            for (i, l) in lines.iter().enumerate() {
                raw(ui, PX, R::new(r.x + 16, r.y + 50 + i as i32 * 20, r.w - 32, 20), l, t.text);
            }
            buttons(ui, r, &[("отмена", "cancel", Tone::Plain), (ok.as_str(), "ok", Tone::Danger)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::Conflict { src, dst, all, .. } => {
            let r = dlg_frame(ui, fm, born, w, h, 540, 250, "copy", "такой файл уже есть");
            let name = dst.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            raw(ui, PX, R::new(r.x + 16, r.y + 48, r.w - 32, 20), &name, t.text);
            let (a, b) = (fsx::Entry::from_path(src), fsx::Entry::from_path(dst));
            let mut y = r.y + 76;
            for (label, e) in [("новый", a), ("уже есть", b)] {
                ui.text_in(PX, R::new(r.x + 16, y, 100, 20), label, t.text_faint);
                if let Some(e) = e {
                    let s = format!("{} · {}", if e.dir { crate::i18n::tr("папка").to_string() } else { fsx::human(e.size) }, fsx::when(e.mtime));
                    raw(ui, PX, R::new(r.x + 120, y, r.w - 136, 20), &s, t.text_dim);
                }
                y += 22;
            }
            ui.toggle(R::new(r.x + 16, r.y + 130, 300, 24), "для всех остальных", "", *all, Act::Dlg("all"));
            buttons(ui, r, &[("отмена", "cancel", Tone::Plain), ("пропустить", "skip", Tone::Plain), ("оставить оба", "rename", Tone::Plain), ("заменить", "replace", Tone::Danger)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::Errors(errs) => {
            let r = dlg_frame(ui, fm, born, w, h, 520, 120 + 20 * errs.len().min(8) as i32, "close", "не всё получилось");
            for (i, e) in errs.iter().take(8).enumerate() {
                raw(ui, PX, R::new(r.x + 16, r.y + 48 + i as i32 * 20, r.w - 32, 20), e, t.text_dim);
            }
            if errs.len() > 8 {
                ui.text_in(PX, R::new(r.x + 16, r.y + 48 + 8 * 20, r.w - 32, 20), &crate::tf!("и ещё {}", "and {} more", "e mais {}", errs.len() - 8), t.text_faint);
            }
            buttons(ui, r, &[("понятно", "cancel", Tone::Primary)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::Props { paths, du, free, .. } => props(ui, fm, born, w, h, paths, du, *free),
        Dlg::OpenWith { mime: m, f, sel, remember, scroll, files } => {
            let r = dlg_frame(ui, fm, born, w, h, 480, (h - 80).min(520), "dots", "открыть с помощью");
            let what = if files.len() == 1 { files[0].file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() } else { crate::tf!("файлов: {}", "{} files", "{} arquivos", files.len()) };
            raw(ui, PX, R::new(r.x + 16, r.y + 44, r.w - 32, 20), &format!("{what} · {}", mime::label(m, "")), t.text_dim);
            ui.field(R::new(r.x + 16, r.y + 70, r.w - 32, 32), f, "найти программу", true, false, Act::DlgField);
            let lr = R::new(r.x + 12, r.y + 110, r.w - 24, r.h - 110 - 92);
            ui.cv.push_clip(lr);
            let list = crate::dialogs::open_list_cache(fm);
            let rh = 30;
            let mut y = lr.y - *scroll;
            let mut sep_drawn = false;
            for (n, (idx, fits)) in list.iter().enumerate() {
                if !fits && !sep_drawn && n > 0 {
                    ui.text_in(PX, R::new(lr.x + 6, y + 6, lr.w, 18), "остальные программы", t.text_faint);
                    y += 26;
                    sep_drawn = true;
                }
                if y + rh >= lr.y && y <= lr.bottom() {
                    if let Some(a) = fm.apps_ref().and_then(|ap| ap.all.get(*idx)) {
                        let row = R::new(lr.x, y, lr.w, rh - 2);
                        let hov = ui.hover(row);
                        if n == *sel {
                            ui.cv.pxbox(row, &BoxStyle::new(t.blood, C(0)));
                        } else if hov {
                            ui.cv.pxbox(row, &BoxStyle::new(t.surface_hi, C(0)));
                        }
                        ui.app_icon(&a.icon, row.x + 6, row.y + 3, 22, 1.0);
                        raw(ui, PX, R::new(row.x + 36, row.y, row.w / 2, row.h), &a.name, if n == *sel { t.text_hi } else { t.text });
                        let gw = ui.f.width(PX, &a.name);
                        raw(ui, PX, R::new(row.x + 46 + gw, row.y, row.w - gw - 56, row.h), &a.generic, if n == *sel { t.text_dim.lerp(t.text_hi, 0.4) } else { t.text_faint });
                        ui.zone(row.inter(&lr), Act::DlgApp(n), Cur::Pointer);
                    }
                }
                y += rh;
            }
            ui.cv.pop_clip();
            ui.toggle(R::new(r.x + 16, r.bottom() - 82, 320, 24), "всегда открывать этот тип так", "", *remember, Act::Dlg("remember"));
            buttons(ui, r, &[("отмена", "cancel", Tone::Plain), ("открыть", "ok", Tone::Primary)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::MoveTo { srcs, dir, rows, scroll, locations_scroll, err } => {
            let r = dlg_frame(ui, fm, born, w, h, (w - 32).min(820), (h - 32).min(560), "folder", "переместить в…");
            let what = if srcs.len() == 1 { srcs[0].file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default() } else { crate::tf!("файлов: {}", "{} files", "{} arquivos", srcs.len()) };
            raw(ui, PX, R::new(r.x + 16, r.y + 44, r.w - 32, 20), &what, t.text_dim);
            let dest = fsx::pretty(dir);
            ui.text_in(PX, R::new(r.x + 16, r.y + 66, r.w - 32, 20), &dest, t.red);

            let sidebar = R::new(r.x + 12, r.y + 94, 198, r.h - 150);
            let main = R::new(sidebar.right() + 10, sidebar.y, r.right() - sidebar.right() - 22, sidebar.h);
            ui.cv.pxbox(sidebar, &BoxStyle::new(t.bg.alpha(0.45), t.border));
            ui.cv.pxbox(main, &BoxStyle::new(t.bg.alpha(0.45), t.border));

            let (places, devices) = move_locations(fm);
            ui.cv.push_clip(sidebar);
            let mut sy = sidebar.y - *locations_scroll;
            ui.text_in(PX, R::new(sidebar.x + 8, sy, sidebar.w - 16, 22), crate::i18n::tr("места"), t.text_faint);
            sy += 22;
            for location in &places {
                let row = R::new(sidebar.x + 3, sy, sidebar.w - 6, 26);
                if row.bottom() >= sidebar.y && row.y <= sidebar.bottom() {
                    move_location_row(ui, location, dir, row.inter(&sidebar));
                }
                sy += 28;
            }
            sy += 8;
            ui.text_in(PX, R::new(sidebar.x + 8, sy, sidebar.w - 16, 22), crate::i18n::tr("устройства"), t.text_faint);
            sy += 22;
            for location in &devices {
                let row = R::new(sidebar.x + 3, sy, sidebar.w - 6, 26);
                if row.bottom() >= sidebar.y && row.y <= sidebar.bottom() {
                    move_location_row(ui, location, dir, row.inter(&sidebar));
                }
                sy += 28;
            }
            ui.cv.pop_clip();

            let lr = R::new(main.x + 6, main.y + 6, main.w - 12, main.h - 12);
            ui.cv.push_clip(lr);
            let parent = dir.parent().map(|p| p.to_path_buf());
            let mut entries: Vec<(String, PathBuf, bool, bool)> = Vec::new();
            if let Some(p) = &parent {
                entries.push((format!(".. {}", fsx::pretty(p)), p.clone(), true, true));
            }
            for row in rows {
                let name = row.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                entries.push((name, row.clone(), false, row.is_dir()));
            }
            let rh = 28;
            let mut y = lr.y - *scroll;
            for (label, path, is_parent, is_dir) in &entries {
                if y + rh >= lr.y && y <= lr.bottom() {
                    let rowrect = R::new(lr.x, y, lr.w, rh - 2);
                    if ui.hover(rowrect) {
                        ui.cv.pxbox(rowrect, &BoxStyle::new(t.surface_hi, C(0)));
                    }
                    ui.cv.icon(if *is_parent { "up" } else if *is_dir { "folder" } else { "file" }, rowrect.x + 8, rowrect.y + 6, 2, t.red);
                    raw(ui, PX, R::new(rowrect.x + 32, rowrect.y, rowrect.w - 40, rowrect.h), label, t.text);
                    if *is_dir {
                        ui.zone(rowrect.inter(&lr), Act::MoveDir(path.clone()), Cur::Pointer);
                    }
                }
                y += rh;
            }
            ui.cv.pop_clip();
            if !err.is_empty() {
                ui.text_in(PX, R::new(r.x + 16, r.bottom() - 70, r.w - 32, 20), err, t.warn);
            }
            buttons(ui, r, &[("отмена", "cancel", Tone::Plain), ("переместить сюда", "ok", Tone::Primary)]);
            dissolve_dlg(ui, fm, born, r);
        }
        Dlg::Settings => settings(ui, fm, born, w, h),
    }
}

/// lista de programas para «abrir con ayuda» considera Fm (necesita modificabilidad); el marco toma el listo
pub fn open_list_cache(fm: &Fm) -> Vec<(usize, bool)> {
    fm.open_list.borrow().clone()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn props(ui: &mut Ui, fm: &Fm, born: Instant, w: i32, h: i32, paths: &[std::path::PathBuf], du: &Option<((u64, u64, u64), bool)>, free: Option<(u64, u64)>) {
    let t = ui.t;
    let r = dlg_frame(ui, fm, born, w, h, 480, 400, "about", "свойства");
    let one = paths.len() == 1;
    let e = if one { fsx::Entry::from_path(&paths[0]) } else { None };
    let mut y = r.y + 50;
    let x = r.x + 18;
    if let Some(e) = &e {
        let sp = if e.dir { crate::places::special_of(&e.path) } else { Special::None };
        picons::draw(&mut ui.cv, &t, mime::kind(e.mime), sp, x, y, 3, picons::Look { dim: false, link: e.link, selected: false });
        let nr = R::new(x + 62, y + 4, r.w - 100, 20);
        raw(ui, PX, nr, &e.name, if ui.hover(nr) { t.text_hi } else { t.text });
        ui.zone(nr, Act::DlgCopy(e.name.clone()), Cur::Pointer);
        ui.cv.text_in(ui.f, PX, R::new(x + 62, y + 26, r.w - 100, 18), &mime::label(e.mime, &e.name), t.text_dim);
        y += 64;
    } else {
        ui.text_in(PX, R::new(x, y, r.w - 36, 20), &crate::tf!("выбрано объектов: {}", "{} items selected", "{} itens selecionados", paths.len()), t.text);
        y += 30;
    }
    ui.cv.fill(R::new(x, y, r.w - 36, 1), t.border);
    y += 10;
    // el valor — al hacer clic en el búfer de transferencia: ruta, tamaño, propietario (no hay nada que seleccionar con el ratón aquí)
    let mut kv = |ui: &mut Ui, k: &str, v: &str| {
        ui.text_in(PX, R::new(x, y, 110, 20), k, t.text_faint);
        let vr = R::new(x + 112, y, r.w - 150, 20);
        raw(ui, PX, vr, v, if ui.hover(vr) { t.text_hi } else { t.text_dim });
        // «~/…» va en una copia completa
        let full = if v.starts_with('~') { crate::paths::expand(v).to_string_lossy().to_string() } else { v.to_string() };
        ui.zone(vr, Act::DlgCopy(full), Cur::Pointer);
        y += 22;
    };
    let size = match du {
        Some(((b, f, d), done)) => {
            let s = if *d > 0 { crate::tf!("{} · файлов {} · папок {}", "{} · {} files · {} folders", "{} · {} arquivos · {} pastas", fsx::human(*b), f, d) } else { fsx::human(*b) };
            if *done {
                s
            } else {
                s + " …"
            }
        }
        None => crate::i18n::tr("считаю…").to_string(),
    };
    if du.map(|d| !d.1).unwrap_or(true) {
        ui.anim = true;
    }
    kv(ui, "размер", &size);
    if let Some(e) = &e {
        kv(ui, "где", &e.path.parent().map(fsx::pretty).unwrap_or_default());
        kv(ui, "изменён", &fsx::full_time(e.mtime));
        kv(ui, "владелец", &format!("{} : {}", fsx::id_name("/etc/passwd", e.uid), fsx::id_name("/etc/group", e.gid)));
        if e.link {
            if let Ok(tg) = std::fs::read_link(&e.path) {
                kv(ui, "ссылка на", &tg.display().to_string());
            }
        }
        if let Some((free, total)) = free {
            kv(ui, "на диске", &crate::tf!("свободно {} из {}", "{} free of {}", "{} livres de {}", fsx::human(free), fsx::human(total)));
        }
    // permisos: tres filas por tres casillas
        y += 6;
        ui.text_in(PX, R::new(x, y, 110, 20), "права", t.text_faint);
        let cols = ["чтение", "запись", "запуск"];
        for (ci, c) in cols.iter().enumerate() {
            ui.text_in(PX, R::new(x + 112 + ci as i32 * 92, y, 90, 20), c, t.text_faint);
        }
        y += 22;
        for (ri, who) in ["владелец", "группа", "остальные"].iter().enumerate() {
            ui.text_in(PX, R::new(x, y, 110, 22), who, t.text_dim);
            for ci in 0..3 {
                let bit = 1u32 << ((2 - ri) * 3 + (2 - ci));
                let on = e.mode & bit != 0;
                let b = R::new(x + 112 + ci as i32 * 92, y + 3, 16, 16);
                let hov = ui.hover(b.inset(-3));
                ui.cv.pxbox(b, &BoxStyle::new(t.code_bg, if hov { t.red } else { t.border }));
                if on {
                    ui.cv.fill(R::new(b.x + 4, b.y + 4, 8, 8), t.ember);
                }
                ui.zone(R::new(b.x - 3, b.y - 3, 22, 22), Act::DlgBit(bit), Cur::Pointer);
            }
            y += 24;
        }
    }
    buttons(ui, r, &[("закрыть", "cancel", Tone::Primary)]);
    dissolve_dlg(ui, fm, born, r);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::{Dev, Place};

    #[test]
    fn move_destinations_include_hidden_places_and_mounted_devices_once() {
        let place = Place {
            id: "backup".into(),
            name: "Backup".into(),
            path: PathBuf::from("/media/backup"),
            sp: Special::Star,
            user: true,
        };
        let usb = Dev {
            label: "Backup".into(),
            mount: Some(PathBuf::from("/media/backup")),
            removable: true,
            ..Dev::default()
        };
        let root = Dev { mount: Some(PathBuf::from("/")), ..Dev::default() };
        let removable = Dev { mount: Some(PathBuf::from("/mnt/removable")), removable: true, ..Dev::default() };
        let unmounted = Dev::default();

        let (places, devices) = move_locations_for(&[], &[place], &[usb, root, removable, unmounted]);

        assert_eq!(places.len(), 1);
        assert_eq!(places[0].path, PathBuf::from("/media/backup"));
        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].path, PathBuf::from("/"));
        assert_eq!(devices[0].special, Special::Root);
        assert_eq!(devices[1].special, Special::Usb);
    }
}

pub(crate) fn settings(ui: &mut Ui, fm: &Fm, born: Instant, w: i32, h: i32) {
    let t = ui.t;
    let r = dlg_frame(ui, fm, born, w, h, 560, 520, "gear", "настройки файлов");
    let x = r.x + 18;
    let cw = (r.w - 52) / 2;
    let mut y = r.y + 50;
    let c = &fm.cfg;
    let col2 = x + cw + 16;
    heading(ui, x, y, cw, "вид");
    heading(ui, col2, y, cw, "поведение");
    y += 24;
    let rows_l: [(&str, &str, bool, &str); 5] = [
        ("скрытые файлы", "ctrl+h", c.hidden, "hidden"),
        ("папки сверху", "", c.folders_first, "foldersFirst"),
        ("миниатюры", "картинки и видео", c.thumbs, "thumbs"),
        ("места слева", "", c.sidebar, "sidebar"),
        ("сведения справа", "f11", c.info, "info"),
    ];
    let rows_r: [(&str, &str, bool, &str); 6] = [
        ("открывать одним щелчком", "", c.single_click, "singleClick"),
        ("спрашивать перед корзиной", "", c.confirm_trash, "confirmTrash"),
        ("новое окно — две панели", "f3", c.split, "split"),
        ("по убыванию", "", c.desc, "desc"),
        ("устройства слева", "диски, телефоны", c.devices, "devices"),
        ("сеть слева", "smb, sftp, ftp", c.network, "network"),
    ];
    let mut yl = y;
    for (label, hint, on, key) in rows_l {
        ui.toggle(R::new(x, yl, cw, 40), label, hint, on, Act::SBool(key));
        yl += 44;
    }
    let mut yr = y;
    for (label, hint, on, key) in rows_r {
        ui.toggle(R::new(col2, yr, cw, 40), label, hint, on, Act::SBool(key));
        yr += 44;
    }
    // tipo y orden — interruptores en un círculo
    let cyc = |ui: &mut Ui, r2: R, label: &str, val: &str, key: &'static str| {
        ui.text_in(PX, R::new(r2.x, r2.y, 120, r2.h), label, t.text);
        let br = R::new(r2.x + 130, r2.y, r2.w - 130, r2.h);
        ui.button(br, val, "", Tone::Plain, false, true, Act::SCycle(key));
    };
    let mode = if fm.mode() == Mode::List { "список" } else { "значки" };
    let sort = match Sort::from_id(&c.sort) {
        Sort::Name => "по имени",
        Sort::Size => "по размеру",
        Sort::Time => "по дате",
        Sort::Kind => "по типу",
    };
    yr += 4;
    cyc(ui, R::new(col2, yr, cw, 28), "вид", mode, "view");
    yr += 34;
    cyc(ui, R::new(col2, yr, cw, 28), "порядок", sort, "sort");
    let yb = yl.max(y) + 6;
    ui.slider(R::new(x, yb, cw, 40), "размер значков", (c.zoom + 1) as f32 / 5.0, &format!("{}px", 16 * c.icon_u()), 5, Act::SZoom);
    ui.text_in(PX, R::new(x, r.bottom() - 70, r.w - 36, 18), "вид и язык: ~/.config/aspire-shell/style.json", t.text_faint);
    raw(ui, PX, R::new(x, r.bottom() - 50, r.w / 2, 18), &format!("{}: {}", crate::i18n::tr("терминал"), c.terminal), t.text_faint);
    buttons(ui, r, &[("готово", "cancel", Tone::Primary)]);
    dissolve_dlg(ui, fm, born, r);
}
