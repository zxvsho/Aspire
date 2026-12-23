// Resultado de la recoloración de programas y plantillas propias (#27). `aspire-shell recolor` lo escribe en
// ~/.local/state/aspire-shell/restyle.json: la plantilla está registrada, cambiada a mano (no se sobrescribe), con un error tipográfico en
// {{color}}, sin la línea aspire-output, con una ruta fuera de las carpetas permitidas; fastfetch con su config.jsonc,
// starship con su paleta. La shell lo muestra en configuración → color → programas, aspire templates —
// en el terminal. La carpeta de plantillas la compara la shell cada 5 s: si cambió — recolor --templates.

use crate::app::*;
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Tone, Ui};

#[derive(Clone, Default)]
pub struct Tpl {
    pub file: String,
    pub output: String,
    pub state: String,
    pub keys: Vec<String>,
}

#[derive(Clone, Default)]
pub struct Status {
    /// fastfetch: su config.jsonc no tocado, nuestro aspecto — en este archivo
    pub fetch: Option<String>,
    /// starship: elegida su paleta (no aspire)
    pub starship: Option<String>,
    pub tpls: Vec<Tpl>,
}

pub fn load() -> Status {
    let p = crate::config::state_dir().join("restyle.json");
    let Ok(t) = std::fs::read_to_string(p) else { return Status::default() };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { return Status::default() };
    let s = |v: &serde_json::Value| v.as_str().unwrap_or("").chars().take(200).collect::<String>();
    let keys = |v: &serde_json::Value| v.as_array().map(|k| k.iter().filter_map(|x| x.as_str().map(|x| x.chars().take(40).collect())).take(8).collect()).unwrap_or_default();
    Status {
        fetch: v["apps"]["fastfetch"]["file"].as_str().map(String::from),
        starship: v["apps"]["starship"]["palette"].as_str().map(String::from),
        tpls: v["templates"].as_array().map(|a| a.iter().take(64).map(|r| Tpl { file: s(&r["file"]), output: s(&r["output"]), state: s(&r["state"]), keys: keys(&r["keys"]) }).collect()).unwrap_or_default(),
    }
}

/// copia de la carpeta de plantillas: nombres, tamaños, tiempo de edición — cambia con cualquier edición, nueva o
/// de un archivo eliminado
pub fn stamp() -> u64 {
    use std::hash::{Hash, Hasher};
    let mut v: Vec<(String, u64, u128)> = std::fs::read_dir(crate::config::config_dir().join("aspire-shell/templates"))
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
                    Some((e.file_name().to_string_lossy().into_owned(), m.len(), t))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

/// qué contiene el plantilla, palabra por palabra
pub fn note(t: &Tpl) -> String {
    match t.state.as_str() {
        "ok" => crate::tf!("записан: {}", "written: {}", "gravado: {}", t.output),
        "off" => crate::tf!("выключен — {} не пишется", "off: {} is not written", "desligado: {} não é gravado", t.output),
        "hand" => crate::tf!("изменён руками — не перезаписан", "changed by hand: not overwritten", "alterado à mão: não sobrescrito"),
        "unknown" => crate::tf!("нет таких цветов: {} — файл не записан", "no such colours: {}; the file is not written", "cores inexistentes: {}; o arquivo não foi gravado", t.keys.join(", ")),
        "nooutput" => crate::tf!("нет строки «aspire-output: ~/путь» — некуда писать", "no “aspire-output: ~/path” line: nowhere to write", "sem a linha “aspire-output: ~/caminho”: não há onde gravar"),
        "outside" => crate::tf!("{} вне ~/.config, ~/.local/share и ~/.cache — не пишется", "{} is outside ~/.config, ~/.local/share and ~/.cache: not written", "{} fica fora de ~/.config, ~/.local/share e ~/.cache: não gravado", t.output),
        _ => crate::tf!("не читается (не текст?)", "unreadable (not text?)", "ilegível (não é texto?)"),
    }
}

/// notas a programas: su config de fastfetch, su paleta starship
pub fn app_notes(s: &Status) -> Vec<String> {
    let mut v = Vec::new();
    if let Some(f) = &s.fetch {
        v.push(crate::tf!("fastfetch: твой config.jsonc не тронут, вид aspire — в {} (fastfetch -c {})", "fastfetch: your config.jsonc is kept, aspire's look is in {} (fastfetch -c {})", "fastfetch: seu config.jsonc foi mantido, o visual do aspire está em {} (fastfetch -c {})", f, f));
    }
    if let Some(p) = &s.starship {
        v.push(crate::tf!("starship: выбрана твоя палитра «{}»; цвета aspire рядом — palette = \"aspire\"", "starship: your palette “{}” stays chosen; aspire's colours are next to it: palette = \"aspire\"", "starship: sua paleta “{}” continua escolhida; as cores do aspire estão ao lado: palette = \"aspire\"", p));
    }
    v
}

/// líneas de plantillas bajo los botones de la pestaña (#31): nombre y conmutador, abajo el total completo (la ruta
/// no se recorta: pasa a la segunda línea), «sobrescribir» en el que se modificó a mano
pub fn draw(ui: &mut Ui, st: &State, b: R, mut y: i32) -> i32 {
    let t = ui.t;
    for (i, tp) in st.restyle.tpls.iter().enumerate() {
        let on = !st.set.templates_off.contains(&tp.file);
        let dot = match tp.state.as_str() {
            "ok" => t.ok,
            "off" => t.text_faint,
            _ => t.warn,
        };
        ui.cv.fill(R::new(b.x, y + 8, 4, 4), dot);
        let bw = if tp.state == "hand" { 150 } else { 0 };
        let tw = 90;
        ui.text_in(PX, R::new(b.x + 12, y, b.w - 12 - tw - bw - 16, 20), &tp.file, if on { t.text } else { t.text_dim });
        ui.toggle(R::new(b.right() - bw - tw - (if bw > 0 { 8 } else { 0 }), y - 2, tw, 24), "вкл", "", on, Act::STplToggle(i));
        if bw > 0 {
            ui.button(R::new(b.right() - bw, y - 2, bw, 24), "перезаписать", "reboot", Tone::Plain, false, true, Act::STplForce(i));
        }
        y += 22;
        y += ui.wrap(PX, R::new(b.x + 12, y, b.w - 12, 36), &note(tp), if tp.state == "ok" || tp.state == "off" { t.text_faint } else { t.text_dim }, 2);
        y += 10;
    }
    y
}

impl App {
     /// propias plantillas de nuevo (force — el nombre del que se modificó a mano: sobrescribir, el anterior — *.bak-aspire)
    pub fn templates_run(&mut self, force: Option<String>) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let mut c = crate::proc::recolor();
            c.arg("--templates");
            if let Some(f) = force {
                c.arg("--force").arg(f);
            }
            let _q = crate::proc::RECOLOR.lock();
            let _ = c.status();
            let _ = tx.send(Msg::Restyled);
        });
    }

     /// cada 5 s: la carpeta de plantillas cambió (nuevo archivo, edición) — dibujarlas de nuevo, sin esperar el cambio de la paleta
    pub fn templates_tick(&mut self) {
        let s = stamp();
        match self.st.tpl_stamp {
            Some(old) if old != s => {
                self.st.tpl_stamp = Some(s);
                self.templates_run(None);
            }
            None => self.st.tpl_stamp = Some(s),
            _ => {}
        }
    }
}

/// aspire templates [force NOMBRE]: dibujar las plantillas propias y decir qué salió
pub fn cli(y: &crate::cmd::Sty, args: &[&str]) -> i32 {
    let mut c = crate::proc::recolor();
    c.arg("--templates");
    match args {
        [] => {}
        ["force", name] => {
            c.arg("--force").arg(name);
        }
        _ => {
            eprintln!(" {} aspire templates [force {}]", y.bad("✕"), crate::tf!("ИМЯ", "NAME", "NOME"));
            return 2;
        }
    }
    let _ = c.status();
    let s = load();
    y.section(&crate::tf!("свои шаблоны", "your templates", "seus modelos"));
    if s.tpls.is_empty() {
        println!("   {}", y.dim(&crate::tf!("нет: файлы кладутся в ~/.config/aspire-shell/templates (пример — example.md)", "none: files go into ~/.config/aspire-shell/templates (see example.md)", "nenhum: os arquivos ficam em ~/.config/aspire-shell/templates (veja example.md)")));
    }
    let mut bad = 0;
    for t in &s.tpls {
        let mark = if t.state == "ok" { y.ok("✓") } else { bad += 1; y.warn("!") };
        println!(" {mark} {}  {}", t.file, y.dim(&note(t)));
    }
    for n in app_notes(&s) {
        println!("   {}", y.dim(&n));
    }
    println!();
    i32::from(bad > 0)
}
