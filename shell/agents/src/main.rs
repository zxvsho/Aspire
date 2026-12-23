// Aspire Agents: polkit and encrypted-disk prompts, and automount.
// It runs separately from Aspire Shell; MangoWM uses xdg-desktop-portal-wlr for screen sharing and screenshots.
//
//   aspire-agents                         inicia el servicio (una segunda instancia termina de inmediato)
//   aspire-agents status                  muestra qué está activo y qué tareas se están ejecutando
//   aspire-agents enable|disable PARTE    polkit automount automount-open
//   aspire-agents --reload                vuelve a leer los ajustes y reemplaza el binario
//   aspire-agents shot [-o CARPETA]       guarda el diálogo de contraseña como PNG, sin Wayland

mod setup;
mod app;
mod automount;
mod cfg;
mod i18n;
mod notify;
mod polkit;
mod reload;

use std::path::PathBuf;
use aspire_px::{font, gfx, icons, look};

const HELP: &str = "aspire-agents                       run (a second instance exits)
aspire-agents status                what is on, who does the job now
aspire-agents enable|disable PART   polkit automount automount-open
aspire-agents --reload              reread the settings, move to a new binary
aspire-agents install|uninstall|deps
aspire-agents shot [-o DIR] [--lang en]

settings: ~/.config/aspire-shell/agents.json, look: ~/.config/aspire-shell/style.json and style.agents.json";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(c) = aspire_px::install::dispatch(&setup::SPEC, &args) {
        std::process::exit(c);
    }
    match args.first().map(String::as_str) {
        Some("--version") => return println!("aspire-agents {}", env!("CARGO_PKG_VERSION")),
        Some("-h") | Some("--help") | Some("help") => return println!("{HELP}"),
        Some("--reload") => std::process::exit(reload::signal()),
        Some("status") => std::process::exit(status()),
        Some("shot") => std::process::exit(shot(&args[1..])),
        Some(w @ ("enable" | "disable")) => std::process::exit(switch(w == "enable", args.get(1).map(String::as_str))),
        None => {}
        Some(other) => {
            eprintln!("aspire-agents: unknown command: {other}\n{HELP}");
            std::process::exit(2);
        }
    }
    let Some(lock) = reload::single_instance() else { return };
    // Bloquea SIGHUP antes de crear el primer hilo para evitar que la señal la reciba un hilo cualquiera.
    reload::block_hangup();
    let look = look::Look::load("agents");
    i18n::set(&look.lang);
    std::process::exit(app::run(look, cfg::Cfg::load(), lock));
}

fn switch(on: bool, part: Option<&str>) -> i32 {
    let mut c = cfg::Cfg::load();
    let Some(slot) = part.and_then(|p| c.slot(p)) else {
        eprintln!("aspire-agents: polkit, automount or automount-open");
        return 2;
    };
    *slot = on;
    c.save();
    reload::signal();
    0
}

fn status() -> i32 {
    let c = cfg::Cfg::load();
    let line = |name: &str, on: bool, who: String| println!("{name:<12} {:<4} {who}", if on { "on" } else { "off" });
    let running = reload::running_pid();
    let me = if running.is_some() { "aspire-agents is running" } else { "aspire-agents is not running" };
    line("polkit", c.polkit, me.into());
    line("automount", c.automount, me.into());
    line("open mounted", c.automount_open, String::new());
    0
}

/// Renderiza fuera de pantalla el diálogo de contraseña.
fn shot(args: &[String]) -> i32 {
    let mut out = PathBuf::from("shots");
    let mut lang = String::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" => out = it.next().map(PathBuf::from).unwrap_or(out),
            "--lang" => lang = it.next().cloned().unwrap_or_default(),
            _ => {}
        }
    }
    let mut look = look::Look::load("agents");
    look.animations = false;
    if !lang.is_empty() {
        look.lang = lang.clone();
    }
    i18n::set(&look.lang);
    i18n::audit(!matches!(aspire_px::i18n::normalize(&lang), "" | "ru"));
    let _ = std::fs::create_dir_all(&out);
    let mut fonts = font::Fonts::with(look.font("agents"));
    let mut ic = icons::Icons::new("");
    let mut bad = 0;
    let reqs = polkit::mock();
    let (w, h) = polkit::SIZE;
    {
        let name = "auth";
        let mut buf = vec![0u32; (w * h) as usize];
        let mut ui = aspire_px::ui::Ui { cv: gfx::Canvas::new(&mut buf, w, h), f: &mut fonts, ic: &mut ic, t: look.theme, zones: vec![], ptr: None, down: false, anim: false, blink: false, tr: i18n::tr };
        polkit::draw(&mut ui, &reqs, w, h);
        drop(ui);
        let rgba: Vec<u8> = buf.iter().flat_map(|p| {
            let a = (p >> 24) as u8;
            let un = |v: u8| if a == 0 { 0 } else { (v as u32 * 255 / a as u32).min(255) as u8 };
            [un((p >> 16) as u8), un((p >> 8) as u8), un(*p as u8), a]
        }).collect();
        let f = out.join(format!("{name}.png"));
        if image::save_buffer(&f, &rgba, w as u32, h as u32, image::ExtendedColorType::Rgba8).is_err() {
            bad += 1;
        }
        println!("{}", f.display());
    }
    let missed = i18n::take_missed();
    for m in &missed {
        eprintln!("no translation: {m}");
    }
    i32::from(bad > 0 || !missed.is_empty())
}
