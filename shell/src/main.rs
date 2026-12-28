// ASPIRE // shell para MangoWM escrita en Rust: barra, lanzador, portapapeles, energía, ajustes y notificaciones,
// bandeja, ventanas emergentes (calendario, sonido, red, Bluetooth y sistema), widgets de escritorio,
// títulos de ventana y bloqueo. Dibuja sus propios píxeles en shm, sin toolkits.
//
//   aspire-shell                lanzar (así lo llama MangoWM)
//   aspire <comando>            lo mismo que aspire-shell <comando>: ayuda — `aspire-shell help` (cmd.rs)

pub use aspire_px::time as clock;
pub use aspire_px::{font, gfx, icons, theme};

mod agents;
mod animtab;
mod app;
mod appicons;
mod profile;
mod iconsets;
mod restyle;
mod displays;
mod audio;
mod backups;
mod bar;
mod bartab;
mod bright;
mod bttab;
mod caffeine;
mod sleep;
mod camera;
mod camera_block;
mod privacy;
mod catalog;
mod bundle;
mod calc;
mod cli;
mod clean;
mod click;
mod cmd;
mod dbus;
mod ddc;
mod dirs;
mod dropper;
mod doctor;
mod dock;
mod fonttab;
mod fontfiles;
mod gameboost;
mod games;
mod i18n;
mod config;
mod control;
mod ipc;
mod keys;
mod launcher;
mod lite;
mod lyrics;
mod lock;
mod login;
mod media;
mod menu;
mod mango;
mod mangotab;
mod msgs;
mod net;
mod nettab;
mod wm;
mod notif;
mod need;
mod night;
mod outside;
mod pam;
mod panels;
mod input;
mod prefs;
mod base16;
mod proc;
mod render;
mod wayland;
mod plugins;
mod recolor;
mod recolor_apps;
mod recolor_art;
mod recolor_data;
mod recolor_math;
mod recolor_tpl;
mod reply;
mod report;
mod popups;
mod power;
mod session;
mod setclick;
mod settabs;
mod skwd;
mod screenmap;
mod settings;
mod shot;
mod shotcfg;
mod soundtab;
mod sys;
mod tick;
mod ui;
mod update;
mod updtab;
mod upinstall;
mod wall;
mod wall_outline;
mod walls;
mod workspaces;
mod themetab;
mod theme_wave;
mod weather;
mod welcome;
mod widgets;
mod wizinst;
mod wizpages;

fn main() {
    // sudo solicita la contraseña para instalar módulos desde el asistente inicial (wizinst.rs).
    if wizinst::askpass() {
        return;
    }
    // grandes búferes (papeles, capturas, portadas) — directo mediante mmap y de vuelta al sistema al
    // liberarlos: si no, glibc sube el umbral y los retiene en el heap de hilos tras cada decodado
    // (musl no hace esto, y no tiene ajustes de este tipo)
    #[cfg(target_env = "gnu")]
    unsafe {
        libc::mallopt(libc::M_MMAP_THRESHOLD, 256 << 10);
        libc::mallopt(libc::M_ARENA_MAX, 2);
        // y el heap devuelve al sistema en cuanto libera el tope, para que un pico
        // transitorio (decodificar un fondo o una portada grande) no se quede residente
        libc::mallopt(libc::M_TRIM_THRESHOLD, 32 << 10);
    }
    let args: Vec<String> = std::env::args().collect();
    // `aspire` (enlace a este binario) sin comando — ayuda; `aspire-shell` sin comando — shell
    let me = args.first().map(|a| a.rsplit('/').next().unwrap_or(a).to_string()).unwrap_or_default();
    if args.len() == 1 && me != "aspire" {
        app::run();
        return;
    }
    std::process::exit(cmd::run(&args[1..], &me))
}
