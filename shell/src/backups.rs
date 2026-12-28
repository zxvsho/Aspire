// Copias de seguridad de Ajustes (pestaña «Copias»): permite guardar manualmente una instantánea completa de Aspire y crear otra
// cada mes. Muestra las copias con fecha y tamaño, permite restaurar cualquiera (guarda primero el estado actual para poder deshacerlo)
// y exportar o importar archivos. Usa el formato completo de `aspire export` (bundle.rs) y almacena las copias en
// ~/.local/share/aspire-shell/backups (permisos 0700). Incluye ajustes de la shell y Files, atajos propios, configuración del compositor,
// scripts de la barra y el fondo de pantalla; no incluye claves del teléfono ni contraseñas.

use crate::app::{App, Msg, SKind, State};
use crate::font::PX;
use crate::gfx::R;
use crate::settings::title;
use crate::ui::{Act, Tone, Ui};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Una copia de la lista.
#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub path: PathBuf,
    /// manual, daily/monthly o import (copia anterior a la importación, creada por el proceso de importación).
    pub kind: &'static str,
    pub label: String,
    pub at: i64,
    pub size: u64,
    pub aspire: String,
}

pub fn dir() -> PathBuf {
    aspire_px::paths::data_dir().join("aspire-shell/backups")
}

/// Resultado de una restauración para la interfaz: si un archivo externo se restauró sin comandos, explica cuáles faltan y cómo importarlos.
fn skipped(msg: String, skip: &[String]) -> String {
    if skip.is_empty() {
        return msg;
    }
    msg + &crate::tf!("; без команд из чужого файла ({}): aspire-shell import ФАЙЛ --yes", "; without the commands of a file from elsewhere ({}): aspire-shell import FILE --yes", "; sem os comandos de um arquivo de fora ({}): aspire-shell import ARQUIVO --yes", skip.join(", "))
}

fn ensure() -> Result<PathBuf, String> {
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
    Ok(d)
}

/// Lee la etiqueta y versión de la cabecera del archivo (los fondos pueden ocupar varios megabytes, por eso se procesa como flujo).
fn head(p: &Path) -> (String, String) {
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct H {
        label: String,
        aspire: String,
        #[allow(dead_code)]
        wallpaper: Option<serde::de::IgnoredAny>,
        #[allow(dead_code)]
        settings: Option<serde::de::IgnoredAny>,
        #[allow(dead_code)]
        files: Option<serde::de::IgnoredAny>,
    }
    let h: H = std::fs::File::open(p).ok().and_then(|f| serde_json::from_reader(std::io::BufReader::new(f)).ok()).unwrap_or_default();
    (h.label, h.aspire)
}

/// Lista las copias más recientes primero: las propias (<hora>-manual|daily|monthly.json) y las creadas antes de importar.
pub fn list() -> Vec<Entry> {
    let mut v = vec![];
    if let Ok(rd) = std::fs::read_dir(dir()) {
        for p in rd.flatten().map(|e| e.path()) {
            let Some(n) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")).map(String::from) else { continue };
            let Some((t, k)) = n.split_once('-') else { continue };
            let kind = match k {
                "manual" => "manual",
                "daily" => "daily",
                "monthly" => "monthly",
                _ => continue,
            };
            let Ok(at) = t.parse::<i64>() else { continue };
            let (label, aspire) = head(&p);
            v.push(Entry { size: p.metadata().map(|m| m.len()).unwrap_or(0), path: p, kind, label, at, aspire });
        }
    }
    for p in crate::bundle::before_imports() {
        let at = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_prefix("before-import-")).and_then(|n| n.split(['-', '.']).next()).and_then(|t| t.parse::<i64>().ok()).unwrap_or(0);
        let (_, aspire) = head(&p);
        v.push(Entry { size: p.metadata().map(|m| m.len()).unwrap_or(0), path: p, kind: "import", label: String::new(), at, aspire });
    }
    v.sort_by_key(|e| std::cmp::Reverse(e.at));
    v
}

/// Crea una copia y, si es automática, elimina las más antiguas para conservar `keep`.
pub fn make(kind: &'static str, label: &str, keep: usize) -> Result<PathBuf, String> {
    let d = ensure()?;
    let now = crate::clock::unix_now() as i64;
    let mut p = d.join(format!("{now}-{kind}.json"));
    let mut n = now;
    while p.exists() {
        n += 1;
        p = d.join(format!("{n}-{kind}.json"));
    }
    crate::bundle::snapshot(&p, label, true)?;
    let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
    if matches!(kind, "daily" | "monthly") {
        let automatic: Vec<Entry> = list().into_iter().filter(|e| matches!(e.kind, "daily" | "monthly")).collect();
        for e in automatic.iter().skip(keep.max(1)) {
            let _ = std::fs::remove_file(&e.path);
        }
    }
    Ok(p)
}

const MONTH_SECONDS: i64 = 30 * 24 * 60 * 60;

fn monthly_due_at(now: i64, last: Option<i64>) -> bool {
    last.is_none_or(|at| now.saturating_sub(at) >= MONTH_SECONDS)
}

/// Indica si corresponde crear una copia automática; como máximo una vez cada 30 días.
pub fn monthly_due() -> bool {
    let now = crate::clock::unix_now() as i64;
    let last = list().into_iter().filter(|e| matches!(e.kind, "daily" | "monthly")).map(|e| e.at).max();
    monthly_due_at(now, last)
}

fn when(at: i64) -> String {
    let t = crate::clock::local_tm(at);
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.year, t.mon, t.day, t.hour, t.min)
}

fn human(n: u64) -> String {
    let f = n as f64;
    if f >= 1e6 {
        format!("{:.1} MB", f / 1e6)
    } else {
        format!("{:.0} KB", (f / 1e3).max(1.0))
    }
}

const KEEP: &[u32] = &[3, 7, 14, 30];

pub fn tab(ui: &mut Ui, st: &State, b: R) {
    let t = ui.t;
    let s = &st.set;
    let half = (b.w - 20) / 2;
    let x2 = b.x + half + 20;
    let mut y = title(ui, b.x, b.y, b.w, "сохранить сейчас");
    let lf = st.field_focus == Some("bak_label");
    ui.field(R::new(b.x, y, half, 28), &st.bak.label, "подпись: перед экспериментом", lf, false, Act::SField("bak_label"));
    ui.button(R::new(x2, y, half, 28), "сохранить копию", "save", Tone::Primary, false, !st.bak.busy, Act::BakSave);
    y += 40;
    let monthly = s.backup_schedule == "monthly";
    let (schedule, hint) = if monthly {
        ("автоматически раз в месяц", "раз в 30 дней")
    } else {
        ("только вручную", "без авто-копий")
    };
    ui.toggle(R::new(b.x, y, half, 40), schedule, hint, monthly, Act::BakSchedule);
    crate::settings::opt_btn(ui, R::new(x2, y + 7, half, 26), "хранить", &crate::tf!("{} автоматических", "{} automatic backups", "{} cópias automáticas", s.backup_keep), Act::BakKeep);
    y += 48;
    ui.button(R::new(b.x, y, half, 28), "вернуть из файла…", "folder", Tone::Ghost, false, !st.bak.busy && crate::proc::have("aspire-files"), Act::BakImport);
    ui.button(R::new(x2, y, half, 28), "сохранить в файл…", "down", Tone::Ghost, false, !st.bak.busy && crate::proc::have("aspire-files"), Act::BakExport(String::new()));
    y += 40;
    if !st.bak.note.is_empty() {
        ui.cv.text_in(ui.f, PX, R::new(b.x, y, b.w, 20), &st.bak.note, if st.bak.err { t.warn } else { t.ok });
        y += 26;
    }
    y = title(ui, b.x, y, b.w, "копии");
    if st.bak.list.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), "копий пока нет: «сохранить копию» снимет первую", t.text_faint);
        y += 28;
    }
    for e in st.bak.list.iter().take(40) {
        // Dos líneas: fecha y tipo de copia; etiqueta, tamaño y versión de Aspire.
        let r = R::new(b.x, y, b.w, 46);
        ui.cv.fill(r, t.surface);
        let kind = match e.kind {
            "manual" => crate::i18n::tr("вручную"),
            "daily" => crate::i18n::tr("каждый день"),
            "monthly" => crate::i18n::tr("раз в месяц"),
            _ => crate::i18n::tr("перед импортом"),
        };
        let bw = 150;
        let tw = r.w - bw - 84;
        let dw = ui.cv.text_in(ui.f, PX, R::new(r.x + 10, r.y + 3, 150, 20), &when(e.at), t.text_hi);
        ui.text_in(PX, R::new(r.x + 22 + dw, r.y + 3, tw - dw - 12, 20), kind, t.text_dim);
        let mut info = vec![human(e.size)];
        if !e.label.is_empty() {
            info.insert(0, e.label.clone());
        }
        if !e.aspire.is_empty() {
            info.push(format!("aspire {}", e.aspire));
        }
        ui.cv.text_in(ui.f, PX, R::new(r.x + 10, r.y + 23, tw, 20), &info.join(" · "), t.text_faint);
        let p = e.path.display().to_string();
        let by = r.y + (r.h - 28) / 2;
        if st.bak.sure.as_deref() == Some(p.as_str()) {
            ui.button(R::new(r.right() - bw - 60, by, bw, 28), "точно вернуть", "check", Tone::Danger, false, !st.bak.busy, Act::BakRestore(p.clone()));
        } else {
            ui.button(R::new(r.right() - bw - 60, by, bw, 28), "вернуть", "rotl", Tone::Plain, false, !st.bak.busy, Act::BakSure(p.clone()));
        }
        ui.ghost(R::new(r.right() - 56, by + 3, 24, 22), "down", Act::BakExport(p.clone()));
        ui.ghost(R::new(r.right() - 28, by + 3, 24, 22), "trash", Act::BakDelete(p));
        y += 50;
    }
    y += 6;
    let outside_title = crate::tf!("Aspire в чужих конфигах", "Aspire in external configs", "Aspire em configurações externas");
    y = title(ui, b.x, y, b.w, &outside_title);
    if st.bak.outside.is_empty() {
        ui.text_in(PX, R::new(b.x, y, b.w, 20), &crate::tf!("Aspire не управляет внешними настройками", "no managed outside changes", "nenhuma alteração externa gerenciada"), t.text_faint);
        y += 28;
    } else {
        for (what, path, how) in &st.bak.outside {
            ui.text_in(PX, R::new(b.x, y, 108, 20), what, t.text_hi);
            ui.text_in(PX, R::new(b.x + 116, y, b.w - 116, 20), path, t.text_dim);
            ui.text_in(PX, R::new(b.x + 116, y + 18, b.w - 116, 18), how, t.text_faint);
            y += 38;
        }
        y += 4;
        let sure = st.bak.sure.as_deref() == Some("outside");
        let label = if sure { crate::tf!("точно освободить?", "sure: release external config", "confirma liberar a configuração externa?") } else { crate::tf!("отпустить внешние настройки", "let go of their configs", "liberar configurações externas") };
        ui.button(R::new(b.x, y, 260, 28), &label, if sure { "check" } else { "rotl" }, if sure { Tone::Danger } else { Tone::Plain }, false, !st.bak.busy, Act::BakOutside);
        ui.wrap(PX, R::new(b.x + 274, y - 5, b.w - 274, 40), &crate::tf!("сначала сохраняется копия; настройки MangoWM остаются", "a backup is made first; MangoWM is not changed", "uma cópia é salva antes; MangoWM não é alterado"), t.text_faint, 2);
        y += 44;
    }
    ui.wrap(PX, R::new(b.x, y, b.w, 60), &crate::tf!("отключаются темы приложений, возвращается системный курсор; файл порталов удаляется, только если его не меняли", "release disables app theming, returns to the system cursor and removes the portal file only if unchanged", "a liberação desativa os temas de apps, volta ao cursor do sistema e remove o arquivo de portais só se não foi alterado"), t.text_faint, 3);
}

/// Estado de la pestaña.
#[derive(Default)]
pub struct Bak {
    pub list: Vec<Entry>,
    pub label: crate::ui::Field,
    pub busy: bool,
    pub note: String,
    pub err: bool,
    /// Se pulsó «Restaurar» una vez; ruta que espera confirmación.
    pub sure: Option<String>,
    /// archivos externos administrados (outside.rs): nombre, ruta y tipo de cambio.
    pub outside: Vec<(String, String, String)>,
}

/// Datos de ejemplo para `shot settings:backups`.
pub fn mock(st: &mut State) {
    let now = 1_794_600_000;
    let e = |at: i64, kind: &'static str, label: &str, size: u64| Entry { path: PathBuf::from(format!("/tmp/{at}-{kind}.json")), kind, label: label.into(), at, size, aspire: "3.1.0".into() };
    st.bak.list = vec![e(now, "manual", "before the new bar", 1_840_000), e(now - 3600 * 5, "monthly", "", 1_830_000), e(now - 86_400 * 2, "import", "", 24_000), e(now - 86_400 * 3, "daily", "", 1_790_000)];
    st.bak.sure = Some(format!("/tmp/{}-monthly.json", now - 3600 * 5));
    st.bak.outside = vec![("kitty".into(), "~/.config/kitty".into(), "include Aspire".into())];
}

impl App {
    pub fn bak_open(&mut self) {
        self.st.bak.outside = crate::outside::traces(&self.st.set).into_iter().map(|trace| (trace.what, trace.path, trace.how)).collect();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Msg::Backups(list(), Ok(String::new())));
        });
    }

    pub fn bak_got(&mut self, l: Vec<Entry>, r: Result<String, String>) {
        self.st.bak.outside = crate::outside::traces(&crate::config::Settings::load()).into_iter().map(|trace| (trace.what, trace.path, trace.how)).collect();
        let b = &mut self.st.bak;
        b.list = l;
        b.busy = false;
        match r {
            Ok(n) if n.is_empty() => {}
            Ok(n) => {
                b.note = n;
                b.err = false;
            }
            Err(e) => {
                b.note = e;
                b.err = true;
            }
        }
        self.dirty(&SKind::Modal);
    }

    /// Ejecuta la operación en un hilo y, al terminar, devuelve la lista actualizada y un resultado legible.
    fn bak_job(&mut self, job: impl FnOnce() -> Result<String, String> + Send + 'static) {
        self.st.bak.busy = true;
        self.st.bak.sure = None;
        self.save_now();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = job();
            let _ = tx.send(Msg::Backups(list(), r));
            aspire_px::trim_heap();
        });
        self.dirty(&SKind::Modal);
    }

    pub fn bak_click(&mut self, a: Act) {
        match a {
            Act::BakSave => {
                let label = self.st.bak.label.text.trim().to_string();
                self.st.bak.label.clear();
                self.st.field_focus = None;
                let keep = self.st.set.backup_keep as usize;
                self.bak_job(move || make("manual", &label, keep).map(|_| crate::tf!("копия сохранена", "backup saved", "cópia salva")));
            }
            Act::BakOutside if self.st.bak.sure.as_deref() != Some("outside") => {
                self.st.bak.sure = Some("outside".into());
                self.dirty(&SKind::Modal);
            }
            Act::BakOutside => self.bak_job(crate::outside::off),
            Act::BakSchedule => {
                self.st.set.backup_schedule = if self.st.set.backup_schedule == "monthly" { "manual" } else { "monthly" }.into();
                self.settings_changed();
            }
            Act::BakKeep => {
                let i = KEEP.iter().position(|k| *k == self.st.set.backup_keep).map(|i| (i + 1) % KEEP.len()).unwrap_or(1);
                self.st.set.backup_keep = KEEP[i];
                self.settings_changed();
            }
            Act::BakSure(p) => {
                self.st.bak.sure = Some(p);
                self.dirty(&SKind::Modal);
            }
            Act::BakRestore(p) => {
                // La restauración modifica los ajustes en disco; la shell volverá a leerlos al detectar el cambio.
                self.bak_job(move || crate::bundle::restore(Path::new(&p)).map(|(_, skip)| skipped(crate::tf!("копия возвращена: прежнее — в «перед импортом»", "backup restored: what was there is under «before import»", "cópia restaurada: o anterior está em «antes da importação»"), &skip)));
            }
            Act::BakDelete(p) => {
                let p = PathBuf::from(p);
                // Solo permite eliminar copias propias y copias anteriores a una importación.
                let ok = p.starts_with(dir()) || p.starts_with(crate::config::state_dir());
                if ok {
                    let _ = std::fs::remove_file(&p);
                }
                self.st.bak.sure = None;
                self.bak_open();
            }
            Act::BakExport(src) => {
                // aspire-files abre el selector de destino; si src está vacío, crea una copia directamente allí.
                self.bak_job(move || {
                    let name = format!("aspire-{}.json", when(crate::clock::unix_now() as i64).replace([' ', ':'], "-"));
                    let o = std::process::Command::new("aspire-files").args(["--pick", "save", "--name", &name, "--filter", "aspire|*.json"]).output().map_err(|e| e.to_string())?;
                    let to = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !o.status.success() || to.is_empty() {
                        return Ok(String::new());
                    }
                    let to = crate::icons::uri_path(&to).unwrap_or_else(|| PathBuf::from(&to));
                    if src.is_empty() {
                        crate::bundle::snapshot(&to, "", true)?;
                    } else {
                        std::fs::copy(&src, &to).map_err(|e| e.to_string())?;
                    }
                    Ok(crate::tf!("сохранено: {}", "saved: {}", "salvo: {}", aspire_px::paths::pretty(&to)))
                });
            }
            Act::BakImport => {
                self.bak_job(move || {
                    let o = std::process::Command::new("aspire-files").args(["--pick", "open", "--filter", "aspire|*.json"]).output().map_err(|e| e.to_string())?;
                    let from = String::from_utf8_lossy(&o.stdout).trim().to_string();
                    if !o.status.success() || from.is_empty() {
                        return Ok(String::new());
                    }
                    let from = crate::icons::uri_path(&from).unwrap_or_else(|| PathBuf::from(&from));
                    crate::bundle::restore(&from).map(|(_, skip)| skipped(crate::tf!("вернул из {}: прежнее — в «перед импортом»", "restored from {}: what was there is under «before import»", "restaurado de {}: o anterior está em «antes da importação»", aspire_px::paths::pretty(&from)), &skip))
                });
            }
            _ => {}
        }
    }

    /// Se ejecuta cada hora; crea una copia mensual si ese modo está activo y han pasado 30 días desde la última.
    pub fn bak_tick(&mut self) {
        if self.st.set.backup_schedule != "monthly" || self.st.bak.busy {
            return;
        }
        let keep = self.st.set.backup_keep as usize;
        std::thread::spawn(move || {
            if monthly_due() {
                let _ = make("monthly", "", keep);
            }
            aspire_px::trim_heap();
        });
    }
}

/// `aspire-shell backup [list | save [ETIQUETA] | restore ARCHIVO]`
pub fn cli(y: &crate::cmd::Sty, args: &[&str]) -> i32 {
    match args {
        [] | ["list"] => {
            y.section(&crate::tf!("резервные копии · {}", "backups · {}", "cópias · {}", aspire_px::paths::pretty(&dir())));
            let l = list();
            if l.is_empty() {
                println!("   {}", y.dim(&crate::tf!("нет: aspire-shell backup save", "none: aspire-shell backup save", "nenhuma: aspire-shell backup save")));
            }
            for e in l {
                let kind = match e.kind {
                    "manual" => crate::i18n::tr("вручную"),
                    "daily" => crate::i18n::tr("каждый день"),
                    "monthly" => crate::i18n::tr("раз в месяц"),
                    _ => crate::i18n::tr("перед импортом"),
                };
                println!("   {}  {:<14} {}  {}", when(e.at), kind, human(e.size), y.dim(&aspire_px::paths::pretty(&e.path)));
            }
            0
        }
        ["save", rest @ ..] => match make("manual", &rest.join(" "), 7) {
            Ok(p) => {
                println!(" {} {}", y.ok("✓"), aspire_px::paths::pretty(&p));
                0
            }
            Err(e) => {
                eprintln!(" {} {e}", y.bad("✕"));
                1
            }
        },
        ["restore", file] => match crate::bundle::restore(Path::new(file)) {
            Ok((before, skip)) => {
                println!(" {} {}", y.ok("✓"), crate::tf!("вернул; прежнее — {}", "restored; what was there: {}", "restaurado; o anterior: {}", aspire_px::paths::pretty(&before)));
                if !skip.is_empty() {
                    println!("   {} {}", y.warn(&crate::tf!("файл не из своих копий — без команд:", "not one of your own backups, so without commands:", "não é uma cópia sua, então sem comandos:")), skip.join(", "));
                    println!("   {}", crate::tf!("прочитай файл и верни их: aspire-shell import {} --yes", "read the file, then bring them back: aspire-shell import {} --yes", "leia o arquivo e traga-os de volta: aspire-shell import {} --yes", file));
                }
                0
            }
            Err(e) => {
                eprintln!(" {} {e}", y.bad("✕"));
                1
            }
        },
        _ => {
            eprintln!(" {} aspire-shell backup [list | save [LABEL] | restore FILE]", y.bad("✕"));
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::monthly_due_at;

    #[test]
    fn monthly_backup_waits_a_full_thirty_days() {
        const DAY: i64 = 24 * 60 * 60;
        let now = 2_000_000_000;

        assert!(monthly_due_at(now, None));
        assert!(!monthly_due_at(now, Some(now - 30 * DAY + 1)));
        assert!(monthly_due_at(now, Some(now - 30 * DAY)));
        assert!(!monthly_due_at(now, Some(now + DAY)));
    }
}
