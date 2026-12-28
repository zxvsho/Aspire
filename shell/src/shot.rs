// Снимки панелей без Wayland: рисует в память и пишет PNG. Чтобы проверить вид и перевод,
// не трогая экран пользователя (и не открывая ничего поверх его игры).
//
//   aspire-shell shot [ЦЕЛЬ…] [--lang ru|en] [--theme dark|light] [--defaults] [--transparent] [-o ПАПКА]
//
// Без цели — все панели. При --lang en печатает надписи, оставшиеся русскими, и выходит с 1.
// Окна, программы и уведомление — мок-овые (снимок не зависит от машины), датчики — настоящие.

use crate::app::{Modal, Popup, Res, State};
use crate::config::{Settings, Widget};
use crate::font::Fonts;
use crate::gfx::Canvas;
use crate::icons::Icons;
use crate::wm::{Wm, Win, Ws};
use crate::gfx::C;
use crate::ui::Ui;
use std::path::{Path, PathBuf};
use std::time::Instant;

const TARGETS: &[&str] = &[
    "bar",
    "bar:pill",
    "bar:float",
    "bar:compact",
    "bar:sys",
    "bar:sys-graph",
    "bar:sys-number",
    "bar:tasks-left",
    "bar:tasks-mid",
    "bar:tasks-right",
    "bar:tasks-crowd",
    "bar:privacy",
    "bar:left",
    "bar:right",
    "bar:left-float",
    "bar:right-full",
    "settings:color",
    "settings:bar",
    "settings:bar-look",
    "settings:bar-look-end",
    "settings:music",
    "settings:music-end",
    "settings:bar-ws",
    "settings:bar-ws-fixed",
    "settings:color-themes",
    "settings:color-apps",
    "settings:color-apps-scroll",
    "settings:color-catalog",
    "settings:wall-skwd",
    "settings:widgets",
    "settings:look",
    "settings:anim",
    "settings:look-sets",
    "settings:wall",
    "settings:system",
    "settings:sysinfo",
    "settings:sound",
    "settings:net",
    "settings:bt",
    "settings:mango",
    "settings:mango-input",
    "settings:mango-end",
    "settings:about",
    "launcher",
    "launcher:style5",
    "launcher:power3",
    "launcher:calc",
    "launcher:find",
    "launcher:win",
    "launcher:cmd",
    "launcher:all",
    "walls:carousel",
    "reply",
    "clipboard",
    "power",
    "popup:cal",
    "popup:sound",
    "popup:media",
    "popup:media-flat",
    "popup:media-both",
    "popup:media-lyrics",
    "popup:media-plain",
    "popup:media-minimal",
    "popup:media-none",
    "popup:net",
    "popup:wifi",
    "popup:bt",
    "popup:privacy",
    "popup:control",
    "popup:control-media",
    "popup:control-net",
    "popup:bright",
    "popup:bright-none",
    "popup:sys",
    "popup:profile",
    "popup:tray",
    "walls",
    "walls-carousel",
    "menu:widget",
    "widget:clock",
    "widget:graph",
    "widget:net",
    "widget:media",
    "widget:poster",
    "widget:poster-vinyl",
    "widget:poster-disc",
    "widget:poster-cubes",
    "widget:strip",
    "widget:viz-bars",
    "widget:viz-blocks",
    "widget:viz-wave",
    "widget:viz-line",
    "widget:viz-dots",
    "widget:viz-scope",
    "widget:viz-flame",
    "widget:viz-fall",
    "widget:viz-ring",
    "widget:viz-stars",
    "widget:viz-city",
    "widget:viz-rain",
    "widget:scene",
    "widget:scene-turntable",
    "widget:scene-karaoke",
    "widget:scene-city",
    "widget:cal",
    "widget:weather",
    "widget:weather-s",
    "widget:weather-l",
    "widget:weather-none",
    "widget:bt",
    "widget:bt-l",
    "widget:script",
    "widget:script-none",
    "popup:weather",
    "popup:weather-none",
    "notif",
    "notif:shot",
    "grid",
    "osd",
    "lock",
    "osd:bright",
    "settings:shots",
    "settings:windows",
    "settings:dock",
    "settings:screens",
    "settings:bar-drag",
    "settings:keys",
    "settings:games",
    "settings:fonts",
    "settings:terminal",
    "settings:agents",
    "settings:backups",
    "settings:login",
    "settings:login-fail",
    "settings:login-none",
    "settings:notif",
    "settings:system-scroll",
    "settings:updates",
    "settings:updates-new",
    "settings:updates-busy",
    "settings:updates-pick",
    "settings:updates-need",
    "welcome:hello",
    "welcome:hello-leave",
    "welcome:style",
    "welcome:color",
    "welcome:color-more",
    "welcome:wall",
    "welcome:look",
    "welcome:anim",
    "welcome:bar",
    "welcome:dock",
    "welcome:windows",
    "welcome:widgets",
    "welcome:wm",
    "welcome:modules",
    "welcome:modules-pass",
    "welcome:modules-busy",
    "welcome:modules-failed",
    "welcome:keys",
    "welcome:services",
    "welcome:done",
    "dock",
    "icons",
];

/// снимки тесноты: обрезка многоточием там задумана (--fit её не считает)
const CROWD: &[&str] = &["bar:pill", "bar:tasks-crowd"];

/// надписи, которые и в английском интерфейсе пишутся по-русски
const NATIVE: &[&str] = &["Русский"]; // i18n-ok

/// --transparent: без подложки, с честной альфой (картинки для README кладутся на обои)
static CLEAR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn run(args: &[String]) -> i32 {
    let mut lang = String::new();
    let mut out = PathBuf::from("shots");
    let mut defaults = false;
    let mut fit = false;
    let mut mode: Option<bool> = None;
    let mut targets: Vec<String> = vec![];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--lang" => lang = it.next().cloned().unwrap_or_default(),
            "-o" | "--out" => out = it.next().map(PathBuf::from).unwrap_or(out),
            "--defaults" => defaults = true,
            "--fit" => fit = true,
            "--theme" => mode = it.next().map(|m| m == "light"),
            "--transparent" => CLEAR.store(true, std::sync::atomic::Ordering::Relaxed),
            "-h" | "--help" | "list" => {
                println!("aspire-shell shot [TARGET…] [--lang CODE] [--defaults] [--fit] [--transparent] [-o DIR]\ntargets: {} (and settings:TAB-end: a tab scrolled to its bottom)", TARGETS.join(" "));
                return 0;
            }
            t if TARGETS.contains(&t) => targets.push(t.to_string()),
            // любая вкладка, прокрученная до низа: settings:ВКЛАДКА-end
            t if t.strip_suffix("-end").and_then(|x| x.strip_prefix("settings:")).is_some_and(|x| crate::settings::find(x).is_some()) => targets.push(t.to_string()),
            t => {
                eprintln!("shot: unknown target {t}; `aspire-shell shot list`");
                return 2;
            }
        }
    }
    if targets.is_empty() {
        targets = TARGETS.iter().map(|s| s.to_string()).collect();
        // и каждая вкладка, прокрученная до низа: то, что ниже первого экрана, тоже должно влезать
        targets.extend(crate::settings::tabs().filter(|t| !t.own_scroll).map(|t| format!("settings:{}-end", t.id)));
    }
    let mut set = if defaults { Settings::default() } else { Settings::load() };
    if !lang.is_empty() {
        set.lang = lang;
    }
    if let Some(l) = mode {
        set.light = l;
    }
    crate::i18n::set(&set.lang);
    let set_font = set.font_family();
    let lock_font = set.lock_font_family();
    let mut res = Res { icons: Icons::new(&set.icon_theme), fonts: Fonts::with(&set_font), lock_fonts: Fonts::with(&lock_font), font: set_font, lock_font, iset: crate::app::icon_set(&set.icon_theme) };
    let look = aspire_px::look::Look::from_json(&set.style_value(), Some(set.light));
    res.icons.set_style(look.icon_style, set.icon_pixel);
    let mut st = State::new(set, mock_wm());
    st.apps = mock_apps();
    mock_tray(&mut st);
    st.sys.sample();
    mock_sys(&mut st.sys);
    if std::fs::create_dir_all(&out).is_err() {
        eprintln!("shot: cannot create {}", out.display());
        return 2;
    }
    crate::i18n::audit(crate::i18n::translated());
    aspire_px::gfx::watch_text(fit);
    let (mut bad, mut loose) = (0, 0);
    for t in &targets {
        let path = out.join(format!("{}.png", t.replace(':', "-")));
        shoot(&mut st, &mut res, t, &path);
        if fit {
            // эти снимки и проверяют тесноту: там многоточие — задуманное
            let p: Vec<String> = aspire_px::gfx::fit_report().into_iter().filter(|p| !(CROWD.contains(&t.as_str()) && p.starts_with("cut "))).collect();
            loose += p.len();
            for s in p {
                println!("{}  layout: {s}", path.display());
            }
        }
        let missed: Vec<String> = crate::i18n::take_missed().into_iter().filter(|s| !NATIVE.contains(&s.as_str())).collect();
        if missed.is_empty() {
            println!("{}", path.display());
        } else {
            bad += missed.len();
            println!("{}  untranslated: {}", path.display(), missed.iter().map(|s| format!("«{s}»")).collect::<Vec<_>>().join(" "));
        }
    }
    if bad > 0 {
        eprintln!("shot: {bad} untranslated string(s): add them to PAIRS in i18n.rs or use tf!/tr()");
        return 1;
    }
    if loose > 0 {
        eprintln!("shot: {loose} text(s) do not fit: cut, past the edge or over another text");
        return 1;
    }
    0
}

/// --fit: надписи, которым не хватило места (длинные языки): обрезаны многоточием или по
/// строкам, вылезли за свою обрезку, легли на другую надпись того же холста
fn shoot(st: &mut State, res: &mut Res, target: &str, path: &Path) {
    let (kind, arg) = if target == "walls-carousel" { ("walls", "carousel") } else { target.split_once(':').unwrap_or((target, "")) };
    // образцы формы бара: свои настройки — только на этот снимок
    if kind == "bar" && !arg.is_empty() {
        let (set, media, wins) = (st.set.clone(), st.media.title.clone(), st.wm.wins.clone());
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        st.set.bar_float = true;
        st.set.bar_center_align = "center".into();
        if arg == "pill" {
            // как в issue: плашка 60 %, столы и длинный трек слева, часы ровно по центру
            st.set.bar_width_pc = 60;
            st.set.bar_left = v(&["workspaces", "sep", "media"]);
            st.set.bar_center = v(&["clock"]);
            st.set.bar_right = v(&["settings", "net", "vol", "temp"]);
            st.media.title = "a very long track title that pushes the clock".into();
        } else if arg == "compact" {
            // #11: трей стрелкой и короткая температура
            st.set.bar_width_pc = 100;
            st.set.tray_mode = "arrow".into();
            st.set.temp_style = "compact".into();
            st.set.bar_right = v(&["tray", "sep", "net", "cpu", "temp", "sep", "vol", "sep", "clock", "sep", "settings", "power"]);
        } else if arg.starts_with("tasks") {
            // #28: окна стола в любой группе, своей ширины; в тесноте сжимаются только они
            st.set.bar_width_pc = 100;
            st.media.title = "Midnight City".into();
            let (l, c, r): (&[&str], &[&str], &[&str]) = match arg {
                "tasks-left" => (&["launcher", "sep", "workspaces", "sep", "tasks"], &["clock"], &["tray", "net", "vol", "sep", "settings", "power"]),
                "tasks-right" => (&["launcher", "sep", "workspaces"], &["clock"], &["tasks", "sep", "net", "vol", "sep", "settings", "power"]),
                _ => (&["launcher", "sep", "workspaces"], &["tasks", "sep", "clock", "media"], &["tray", "net", "vol", "sep", "settings", "power"]),
            };
            (st.set.bar_left, st.set.bar_center, st.set.bar_right) = (v(l), v(c), v(r));
            if arg == "tasks-crowd" {
                for i in 3..=14u64 {
                    st.wm.wins.push(Win { id: i, app_id: "kitty".into(), title: format!("~/src/project-{i}"), ws: Some(1), ..Default::default() });
                }
            }
        } else if arg.starts_with("left") || arg.starts_with("right") {
            // боковой бар: столбец модулей; -float — плашка 70 % высоты, -full — все узкие виды разом
            st.set.bar_pos = if arg.starts_with("left") { "left" } else { "right" }.into();
            st.set.bar_float = arg.ends_with("float");
            st.set.bar_width_pc = if arg.ends_with("float") { 70 } else { 100 };
            st.media.title = "Midnight City".into();
            if arg.ends_with("full") {
                st.set.clock_seconds = true;
                st.set.cpu_style = "graph".into();
                st.set.bar_left = v(&["launcher", "sep", "workspaces", "sep", "tasks"]);
                st.set.bar_center = v(&["clock", "sep", "media"]);
                st.set.bar_right = v(&["privacy", "tray", "sep", "kb", "cpu", "ram", "temp", "netspeed", "sep", "weather", "night", "notif", "vol", "net", "sep", "settings", "power"]);
                mock_privacy(st);
                mock_weather(st, true);
            } else if arg.ends_with("float") {
                st.set.bar_left = v(&["launcher", "sep", "workspaces"]);
                st.set.bar_center = v(&["tasks"]);
                st.set.bar_right = v(&["tray", "sep", "cpu", "vol", "net", "sep", "clock", "sep", "power"]);
            }
        } else if arg == "privacy" {
            // индикатор приватности: микрофон, камера и показ экрана заняты разом
            st.set.bar_width_pc = 100;
            st.set.bar_right = v(&["privacy", "sep", "net", "vol", "sep", "clock", "sep", "settings", "power"]);
            mock_privacy(st);
        } else if arg.starts_with("sys") {
            // #8: видеокарта и диск рядом с цп, озу и температурой; sys-graph — стилем «график»
            st.set.bar_width_pc = 100;
            st.set.cpu_style = if arg == "sys-graph" { "graph" } else if arg == "sys-number" { "number" } else { "gauge" }.into();
            st.set.bar_right = v(&["cpu", "ram", "gpu", "temp", "disk", "sep", "weather", "sep", "clock"]);
            mock_weather(st, true);
            let sy = &mut st.sys;
            (sy.has_gpu, sy.gpu_sleep, sy.gpu_load_available, sy.gpu_load, sy.gpu_temp, sy.disk) = (true, false, true, 0.42, 61.0, 0.73);
            for i in 0..40 {
                sy.h_gpu_load.push(((i * 5 % 13) as f32 / 13.0) * 0.9);
            }
        } else {
            st.set.bar_width_pc = 100;
        }
        shoot(st, res, "bar", path);
        st.set = set;
        st.media.title = media;
        st.wm.wins = wins;
        (st.mic, st.camera, st.wm.casts) = (vec![], vec![], vec![]);
        return;
    }
    st.modal = None;
    st.welcome = None;
    st.mods_here = crate::welcome::Here::all();
    st.popup = None;
    st.menu = None;
    st.osd = None;
    st.locked = false;
    if st.wall.is_none() && (matches!(kind, "bar" | "lock") || target == "settings:wall") {
        // обои — как у шелла, только без нити
        st.wall = crate::wall::prepare(&crate::wall::Job::new(&st.set, &st.t, 1920, 1080, crate::wall::source(st))).ok().and_then(|p| p.first()).map(std::rc::Rc::new);
    }
    let (w, h) = match kind {
        // бар как на мониторе 1920: с отступом и без тени, если он плашкой
        "bar" if crate::bar::vert(&st.set) => {
            // боковой — столбец монитора 1080 в высоту и полоска стола рядом
            let (m, _, th) = crate::bar::geo(&st.set, 1080);
            (m + th + 6, 1080)
        }
        "bar" => {
            let (top, _, sh) = crate::bar::geo(&st.set, 1920);
            (1920, (top + sh + 6).max(st.set.num("bar_height")))
        }
        "settings" => {
            st.modal = Some(Modal::Settings);
            // ВКЛАДКА-end — та же вкладка, прокрученная до самого низа (проверка, что низ виден)
            let tab = arg.strip_suffix("-end").or_else(|| arg.strip_suffix("-input")).unwrap_or(arg);
            st.stab = if matches!(tab, "bar-look" | "bar-ws" | "bar-ws-fixed") { "bar" } else { crate::settings::find(tab).map(|t| t.id).unwrap_or("color") };
            if arg == "backups" {
                crate::backups::mock(st);
            }
            if arg == "sound" {
                mock_audio(st);
            }
            if arg == "net" {
                mock_net(st, false);
            }
            if arg == "bt" {
                // образец, а не адаптер этой машины: подключённые с зарядом, сопряжённое, новое рядом
                mock_bt(st);
                st.bt.discovering = true;
            }
            if st.sel_widget == 0 {
                st.sel_widget = st.set.widgets.first().map(|w| w.id).unwrap_or(0);
            }
            // вкладка «бар», раздел «вид»: форма бара, отступы
            st.bar_ed.page = match tab {
                "bar-look" => 1,
                "bar-ws" | "bar-ws-fixed" => 2,
                _ => 0,
            };
            // вкладка «цвет», раздел «темы» (#8): свои темы карточками
            st.color_page = match arg {
                "color-themes" => 1,
                "color-apps" | "color-apps-scroll" | "color-catalog" => 2,
                _ => 0,
            };
            // #27: итог перекраски — своя палитра starship, шаблоны с разным итогом
            if st.color_page == 2 {
                let tpl = |file: &str, output: &str, state: &str, keys: &[&str]| crate::restyle::Tpl { file: file.into(), output: output.into(), state: state.into(), keys: keys.iter().map(|k| k.to_string()).collect() };
                st.set.templates_off = vec!["dunst".into()];
                st.restyle = crate::restyle::Status {
                    starship: Some("catppuccin_mocha".into()),
                    tpls: vec![
                        tpl("equibop.css", "~/.config/equibop/themes/aspire.css", "ok", &[]),
                        tpl("waybar.css", "~/.config/waybar/colors.css", "hand", &[]),
                        tpl("rofi.rasi", "~/.config/rofi/aspire.rasi", "unknown", &["acccent"]),
                        tpl("vesktop-a-very-long-template-name.css", "~/.config/vesktop/themes/a/very/deep/folder/with/a/long/name/aspire.theme.css", "ok", &[]),
                        tpl("dunst", "~/.config/dunst/dunstrc.d/aspire.conf", "off", &[]),
                        tpl("helix", "~/.config/helix/themes/aspire.toml", "ok", &[]),
                    ],
                };
            }
            if st.color_page == 1 {
                let card = |name: &str, accent: u32, light: bool, wall: bool| crate::bundle::Card { name: name.into(), accent, light, wall, active: false };
                st.themes = vec![card("ash-dark", 0xa8a29c, false, false), card("sakura", 0xd9577c, false, true), card("paper", 0x3a9fd0, true, false), card("amber-light", 0xd98e1f, true, true), card("venom", 0x5fae34, false, false)];
                st.theme_note = crate::tf!("сохранена: {}", "saved: {}", "salvo: {}", "ash-dark");
            }
            // обои с skwd-wall: он стоит и включён, выбрано видео (здесь — его кадр)
            st.skwd_here = arg == "wall-skwd";
            if arg == "wall-skwd" {
                st.stab = "wall";
                st.set.wall_skwd = true;
                st.skwd.pick = Some(("/home/you/Videos/wallpapers/neon-rain.jpg".into(), "video".into()));
            } else if st.set.wall_skwd && st.skwd.pick.as_ref().is_some_and(|p| p.0.starts_with("/home/you")) {
                st.set.wall_skwd = false;
                st.skwd.pick = None;
            }
            if matches!(tab, "bar-look" | "bar-ws" | "bar-ws-fixed") {
                st.stab = "bar";
            }
            // «всегда пять», римские, значки окон, плоские: то, что в баре даёт настройка столов
            if arg == "bar-ws-fixed" {
                st.set.workspaces.insert(crate::workspaces::KEY.into(), crate::workspaces::WsCfg { show: "fixed".into(), label: "roman".into(), icons: true, style: "flat".into(), click_active: "back".into(), ..Default::default() });
            }
            if arg == "bar-drag" {
                // фишка «часы» в руке над правым рядом, щель раскрыта
                st.stab = "bar";
                st.bar_ed.drag = Some(crate::settings::BDrag { from: None, name: "clock".into(), x: 430, y: 196, off: (20, 12), target: Some((2, 3)), at: Instant::now() - std::time::Duration::from_secs(1) });
            }
            if arg == "screens" {
                st.disp.outs = crate::displays::mock();
            }
            if arg == "widgets" {
                // все виды и источники в списке, чтобы --lang en видел каждую подпись
                let mut ws = vec![];
                for (i, (k, _)) in crate::widgets::KINDS.iter().enumerate() {
                    ws.push(crate::config::Widget::new(i as u32 + 1, k));
                }
                for (i, (src, _)) in crate::widgets::SOURCES.iter().enumerate() {
                    ws.push(crate::config::Widget { source: src.to_string(), ..crate::config::Widget::new(20 + i as u32, "graph") });
                }
                st.set.widgets = ws;
                st.sel_widget = 1;
            }
            if arg == "color-apps-scroll" {
                // низ страницы «программы»: итог своих шаблонов (#27)
                st.stab = "color";
                st.sscroll = (400, "color");
                st.sscroll_h.set(1200);
            }
            if arg == "color-catalog" {
                // самый низ: готовые шаблоны (#31), helix уже добавлен
                st.stab = "color";
                st.sscroll = (960, "color");
                st.sscroll_h.set(1800);
            }
            if arg.starts_with("look") {
                // наборы значков и курсоров этой машины (как их соберёт нить), на образце — с прокруткой к ним
                let style = aspire_px::icons::PixelStyle::from_json(&st.set.style_value(), &st.t);
                st.sets = Some(crate::iconsets::build(style, st.set.icon_pixel));
                st.sets_note = crate::tf!("поставлено: {}", "installed: {}", "instalado: {}", "Bibata-Modern-Ice");
            }
            if arg == "look-sets" {
                st.stab = "look";
                st.sscroll = (330, "look");
                st.sscroll_h.set(1400);
            }
            if arg == "system-scroll" {
                // вкладка пролистана: шапка и полоса прокрутки на месте, зоны под шапкой обрезаны
                st.stab = "system";
                st.sscroll = (90, "system");
                st.sscroll_h.set(900);
            }
            if let Some(k) = arg.strip_prefix("login") {
                // образец: стоит и вошли / не поднялся / не установлен
                st.stab = "login";
                st.login_probe = crate::login::Probe {
                    installed: k != "-none",
                    look: k != "-none",
                    dm: Some(k != "-none"),
                    last: match k {
                        "-fail" => "2026-11-07 10:58:27 text it did not come up 2 times in a row".into(),
                        "-none" => String::new(),
                        _ => "2026-11-07 10:59:43 ok 412".into(),
                    },
                };
            }
            if arg.starts_with("updates") {
                // образец, а не то, что стоит на этой машине
                st.stab = "updates";
                st.upd = crate::update::Upd::mock(arg);
            }
            crate::settings::SIZE
        }
        "welcome" => {
            st.modal = Some(Modal::Settings);
            crate::welcome::mock(st, arg);
            crate::settings::SIZE
        }
        "launcher" | "clipboard" => {
            st.modal = Some(Modal::Launcher);
            st.launcher.open(kind == "clipboard", &st.apps, &st.wm.wins);
            let style = if kind == "launcher" && matches!(arg, "style5" | "power3") { arg.to_string() } else { st.set.launcher_style.clone() };
            st.set.launcher_style = style.clone();
            st.launcher.set_style(&style);
            if kind == "clipboard" {
                // свой буфер, не владельца: текст, картинка с миниатюрой и картинка, что ещё декодируется
                st.launcher.pins = vec![];
                st.launcher.clip_lines = ["12\thttps://github.com/zxvsho/Aspire", "11\t[[ binary data 812 KiB png 1920x1080 ]]", "10\tcargo build --release", "9\t[[ binary data 40 KiB jpeg 640x480 ]]", "8\tmmsg get focusing-client"].map(String::from).to_vec();
                let px = (0..48 * 24).map(|i| { let (x, y) = (i % 48, i / 48); 0xff000000 | ((x * 5) as u32) << 16 | ((y * 8) as u32) << 8 | 0x60 }).collect();
                st.launcher.thumbs.insert("11".into(), Some(crate::gfx::Img { w: 48, h: 24, px }));
                st.launcher.refresh(&st.apps, &st.wm.wins);
            }
            // launcher:calc, :find (окна и настройки), :cmd, :all (Ctrl+A)
            let q = match arg {
                "calc" => "2+2*3",
                "find" => "vrr",
                "win" => "wiki",
                "cmd" => "> btop",
                "all" => "firefox",
                _ => "",
            };
            if !q.is_empty() {
                st.launcher.field.set(q);
                if arg == "all" {
                    st.launcher.field.select_all();
                }
                st.launcher.refresh(&st.apps, &st.wm.wins);
            }
            crate::launcher::size_for_items(&style, kind == "clipboard", st.launcher.items.len())
        }
        "reply" => {
            st.modal = Some(Modal::Reply);
            st.reply = crate::reply::Reply { id: 1, app: "Telegram".into(), summary: "Ann: are we still on for tonight?".into(), field: Default::default() };
            st.reply.field.set("yes, at 8");
            crate::reply::SIZE
        }
        "power" => {
            st.modal = Some(Modal::Power);
            crate::power::SIZE
        }
        "walls" => {
            st.modal = Some(Modal::Walls);
            crate::walls::mock(st, arg == "carousel");
            crate::walls::size(st.walls.carousel, (1920, 1080))
        }
        "popup" => {
            if arg == "profile" {
                st.prof = crate::profile::Prof { present: true, active: "performance".into(), list: vec!["power-saver".into(), "balanced".into(), "performance".into()], degraded: String::new() };
            }
            if arg == "net" || arg == "wifi" {
                mock_net(st, arg == "wifi");
            }
            if arg == "bt" {
                mock_bt(st);
            }
            if arg == "privacy" {
                mock_privacy(st);
            }
            if arg.starts_with("control") {
                mock_net(st, true);
                mock_bt(st);
                st.audio.volume = 0.62;
                st.audio.ready = true;
                st.bright = Some(0.4);
                st.set.dnd = true;
            }
            // яркость (#38): подсветка ноутбука и два монитора по DDC/CI; -none — ddcutil нет, подсветки нет
            if arg == "bright" || arg == "control-net" {
                st.bright = Some(0.7);
                st.ddc.why = crate::ddc::Why::Ok;
                st.ddc.mons = vec![
                    crate::ddc::Mon { bus: 4, out: "DP-2".into(), name: "KG241Y P3".into(), val: 0.55 },
                    crate::ddc::Mon { bus: 7, out: "HDMI-A-1".into(), name: "DELL U2415".into(), val: 0.8 },
                ];
            }
            if arg == "bright-none" {
                st.ddc.why = crate::ddc::Why::NoTool;
            }
            if arg == "sound" {
                mock_audio(st);
            }
            if arg.starts_with("media") || arg == "sound" || arg == "control-media" {
                // играет: эквалайзер виден; за миг снимка позиция не сдвинется (во всплывашке звука
                // плеер виден, только когда модуля media в баре нет: --defaults)
                let at = std::time::Instant::now();
                st.media = crate::media::MediaState { inst: "mpv".into(), player: "mpv".into(), status: "Playing".into(), artist: "Ash Field".into(), title: "Pixel Rain".into(), art: String::new(), length: 245.0, pos: 83.0, at, played: Some(at) };
                mock_art(st);
                // второй плеер на паузе: в шапке всплывашки — переключатель «mpv 1/2» (#24)
                let other = crate::media::MediaState { inst: "spotify".into(), player: "spotify".into(), status: "Paused".into(), title: "Dust".into(), ..Default::default() };
                st.players = vec![st.media.clone(), other];
                st.viz = (0..32).map(|i| ((i * 7 % 11) as f32 / 11.0) * 0.8 + 0.1).collect();
                st.viz_peaks = st.viz.clone();
                st.viz_beat = 0.8;
            }
            // виды всплывашки музыки (#13): без эквалайзера, с текстом (с метками, простым), коротко, текста нет
            if arg.starts_with("weather") {
                mock_weather(st, arg != "weather-none");
            }
            let arg = if arg.starts_with("weather") { "weather" } else { arg };
            if let Some(v) = arg.strip_prefix("media-") {
                st.set.media_viz = if v == "flat" { "off" } else { "bars" }.into();
                st.set.media_view = match v {
                    "plain" => "lyrics",
                    "none" => "both",
                    "flat" => "cover",
                    v => v,
                }
                .into();
                let text = if v == "plain" { MOCK_LYRICS.lines().map(|l| l.get(10..).unwrap_or("")).collect::<Vec<_>>().join("\n") } else { MOCK_LYRICS.to_string() };
                let (lines, synced) = crate::lyrics::parse(if v == "none" { "" } else { &text });
                st.lyrics = crate::lyrics::Lyrics { key: crate::lyrics::key(&st.media), lines, synced, done: true, shown: None };
            }
            // страница панели управления (#39): Wi-Fi со стрелкой назад
            let page = arg == "control-net";
            let arg = if page { "net" } else if arg.starts_with("media") { "media" } else if arg.starts_with("control") { "control" } else if arg.starts_with("bright") { "bright" } else { arg };
            let k = crate::popups::KINDS.iter().copied().find(|k| *k == arg).unwrap_or(if arg == "wifi" { "net" } else { "cal" });
            st.popup = Some(Popup { kind: k, at: (String::new(), 0, 0), back: page.then_some("control") });
            crate::popups::size(k, st)
        }
        "menu" => {
            let w = Widget::new(900, "graph");
            st.menu = Some(crate::menu::MenuState::new("", 0, 0, &crate::tf!("виджет: {}", "widget: {}", "widget: {}", crate::i18n::tr("график")), crate::widgets::widget_menu(&w)));
            crate::menu::size(st.menu.as_ref().unwrap(), &mut res.fonts)
        }
        "widget" => {
            st.set.widgets.retain(|w| w.id != 900);
            // погода и скрипт (#6): размер и «нет данных» — суффиксом (weather-s, script-none)
            let (k, var) = arg.split_once('-').unwrap_or((arg, ""));
            if matches!(k, "scene" | "viz" | "media" | "poster" | "strip") {
                let at = std::time::Instant::now();
                let pos = if var == "karaoke" { 4.0 } else { 83.0 };
                st.media = crate::media::MediaState { inst: "mpv".into(), player: "mpv".into(), status: "Playing".into(), artist: "Ash Field".into(), title: "Pixel Rain".into(), art: String::new(), length: 245.0, pos, at, played: Some(at) };
                mock_art(st);
                st.viz = (0..32).map(|i| ((i * 7 % 11) as f32 / 11.0) * 0.8 + 0.1).collect();
                st.viz_peaks = st.viz.clone();
                st.viz_beat = 0.8;
                if k == "scene" {
                    let (lines, synced) = crate::lyrics::parse("[00:00.00]First light\n[00:03.00]Follow the signal\n[00:06.00]Pixel rain");
                    st.lyrics = crate::lyrics::Lyrics { lines, synced, done: true, shown: None, key: String::new() };
                }
            }
            mock_weather(st, var != "none");
            if k == "bt" {
                mock_bt(st);
            }
            let mut w = Widget { on: true, ..Widget::new(900, k) };
            if matches!(k, "poster" | "strip" | "scene") && crate::widgets::MEDIA_COVERS.iter().any(|(id, _)| *id == var) {
                st.set.media_cover = var.into();
            }
            if k == "scene" && crate::widgets::SCENES.iter().any(|(id, _)| *id == var) {
                w.style = var.into();
            } else if matches!(k, "viz" | "media") && crate::widgets::VIZ_STYLES.iter().any(|(id, _)| *id == var) {
                w.style = var.into();
            }
            if matches!(var, "s" | "l") {
                w.size = var.into();
            }
            if k == "script" {
                w.source = if var == "none" { String::new() } else { "btc".into() };
                st.plugins.shown.insert("x:btc".into(), crate::plugins::Plug { text: "BTC 68 420 $\n+2.4 % today\nhigh 69 010 $".into(), icon: "chart".into(), color: "ok".into(), click: String::new() });
            }
            let s = crate::widgets::size_of(&w);
            st.set.widgets.push(w);
            s
        }
        "notif" if arg != "shot" => {
            if st.notifs.history.is_empty() {
                st.notifs.history.push(mock_note());
                st.notifs.popups.push(1);
            }
            crate::notif::size(st, &mut res.fonts)
        }
        "notif" => {
            // превью скриншота: широкая, высокая и крошечная области
            st.notifs.history.clear();
            st.notifs.popups.clear();
            for (i, (w, h)) in [(1600u32, 300u32), (300, 1000), (40, 30)].into_iter().enumerate() {
                let img = image::RgbaImage::from_fn(w, h, |x, y| image::Rgba([(x * 255 / w) as u8, 40, (y * 255 / h) as u8, 255]));
                let mut n = mock_note();
                n.id = i as u32 + 1;
                n.app = "aspire-shot".into();
                n.summary = "скриншот сохранён и скопирован".into();
                n.body = "~/Pictures/Screenshots/shot-1200.png".into();
                n.actions = vec![("default".into(), "открыть".into()), ("folder".into(), "в папке".into())];
                n.image = Some(std::rc::Rc::new(crate::icons::fit_in(img, crate::notif::IMG_W, crate::notif::IMG_H)));
                st.notifs.history.push(n);
                st.notifs.popups.push(i as u32 + 1);
            }
            crate::notif::size(st, &mut res.fonts)
        }
        "grid" => {
            // расстановка виджетов: сетка, горит вертикаль креста, панель сверху
            st.editing = true;
            st.snap_cross = (true, false);
            (1280, 720)
        }
        "osd" => {
            st.osd = Some((if arg == "bright" { "bright" } else { "volume" }, Instant::now()));
            st.bright = Some(0.65);
            (308, 64)
        }
        "lock" => {
            st.locked = true;
            (1280, 720)
        }
        // значки программ во всех видах и размерах: как есть, пиксельные, в тонах палитры
        "icons" => (16 + 96 + ICON_APPS.len() as i32 * 56, 16 + 9 * 56),
        "dock" => {
            st.set.dock_pins = vec!["org.kde.dolphin".into(), "kitty".into(), "firefox".into(), "steam".into()];
            crate::dock::size(st)
        }
        _ => (300, 200),
    };
    // -end: первый проход узнаёт высоту содержимого, второй рисует прокрученное до низа
    if kind == "settings" && (arg.ends_with("-end") || arg.ends_with("-input")) {
        let mut tmp = vec![0u32; (w * h) as usize];
        let mut ui = Ui { cv: Canvas::new(&mut tmp, w, h), f: &mut res.fonts, ic: &mut res.icons, t: st.t, zones: vec![], ptr: None, down: false, anim: false, blink: true, tr: crate::i18n::tr };
        crate::settings::draw(&mut ui, st, w, h);
        let max_scroll = (st.sscroll_h.get() - crate::settings::view_h()).max(0);
        let scroll = if arg.ends_with("-end") { max_scroll } else { max_scroll * 3 / 5 };
        st.sscroll = (scroll, st.stab);
        // надписи первого прохода — не в проверку вёрстки
        let _ = aspire_px::gfx::take_text();
    }
    let mut buf = vec![0u32; (w * h) as usize];
    {
        let fonts = if kind == "lock" { &mut res.lock_fonts } else { &mut res.fonts };
        let mut ui = Ui {
            cv: Canvas::new(&mut buf, w, h),
            f: fonts,
            ic: &mut res.icons,
            t: st.t,
            zones: vec![],
            ptr: None,
            down: false,
            anim: false,
            blink: true,
            tr: crate::i18n::tr,
        };
        // подложка — «рабочий стол»: стекло панелей видно, но снимок непрозрачный
        if !CLEAR.load(std::sync::atomic::Ordering::Relaxed) {
            ui.cv.clear(if st.t.light { C::hex(0xc4bdb8) } else { C::hex(0x2a2626) });
        }
        let st = &*st;
        match kind {
            "bar" => {
                // боковой — столбец уже обоев: под ним просто стол, без кандзи обоев
                if !crate::bar::vert(&st.set) {
                    crate::wall::draw(&mut ui, st, w, h, None, 1.0);
                }
                aspire_px::gfx::text_layer();
                if crate::bar::vert(&st.set) {
                    let (m, side, th) = crate::bar::geo(&st.set, h);
                    ui.cv.ox = if st.set.bar_pos == "right" { w - m - th } else { m };
                    ui.cv.oy = side;
                    crate::bar::draw(&mut ui, st, "", th, h - 2 * side);
                } else {
                    let (top, side, sh) = crate::bar::geo(&st.set, w);
                    ui.cv.ox = side;
                    ui.cv.oy = top;
                    crate::bar::draw(&mut ui, st, "", w - 2 * side, sh);
                }
                ui.cv.ox = 0;
                ui.cv.oy = 0;
            }
            "settings" | "welcome" => crate::settings::draw(&mut ui, st, w, h),
            "launcher" | "clipboard" => crate::launcher::draw(&mut ui, st, w, h),
            "reply" => crate::reply::draw(&mut ui, st, w, h),
            "power" => crate::power::draw(&mut ui, st, w, h),
            "walls" => crate::walls::draw(&mut ui, st, w, h),
            "popup" => crate::popups::draw(&mut ui, st, w, h),
            "menu" => crate::menu::draw(&mut ui, st, w, h),
            "widget" => crate::widgets::draw(&mut ui, st, 900, w, h),
            "grid" => {
                crate::wall::draw(&mut ui, st, w, h, None, 1.0);
                aspire_px::gfx::text_layer();
                crate::widgets::draw_grid(&mut ui, st, w, h);
                ui.cv.ox = (w - crate::widgets::EDITBAR_W) / 2;
                ui.cv.oy = 40;
                crate::widgets::draw_editbar(&mut ui, st, crate::widgets::EDITBAR_W, 52);
                ui.cv.ox = 0;
                ui.cv.oy = 0;
            }
            "notif" => crate::notif::draw(&mut ui, st, w, h),
            "osd" => crate::notif::draw_osd(&mut ui, st, w, h),
            "lock" => crate::lock::draw(&mut ui, st, w, h, true),
            "dock" => crate::dock::draw(&mut ui, st, w, h),
            "icons" => icons_grid(&mut ui, st),
            _ => {}
        }
    }
    save_png(&buf, w, h, path);
}

const ICON_APPS: &[&str] = &["librewolf", "firefox", "kitty", "org.telegram.desktop", "steam", "discord", "chromium", "spotify", "obs", "code", "gimp", "vlc", "aspire-files", "aspire-view", "aspire-play", "no-such-app"];

/// сетка `shot icons`: ряды — вид (как есть / пиксельные / в тонах палитры) × размер (48, 40, 24)
fn icons_grid(ui: &mut Ui, st: &State) {
    let t = ui.t;
    let mut y = 16;
    for (style, pixel, tint) in [("smooth", false, false), ("pixel", true, false), ("tint", true, true)] {
        let mut ic = crate::icons::Icons::new(&st.set.icon_theme);
        let mut icon_style = aspire_px::icons::PixelStyle::from_json(&st.set.style_value(), &t);
        icon_style.tint = tint;
        ic.set_style(icon_style, pixel);
        for size in [48, 40, 24] {
            ui.cv.text(ui.f, crate::font::PX, 16, y + 20, &format!("{style} {size}"), t.text_dim);
            for (i, a) in ICON_APPS.iter().enumerate() {
                if let Some(img) = ic.app(a, size) {
                    ui.cv.image(&img, 112 + i as i32 * 56 + (48 - size) / 2, y + (48 - size) / 2, 1.0);
                }
            }
            y += 56;
        }
    }
}


fn save_png(buf: &[u32], w: i32, h: i32, path: &Path) {
    let mut rgba = Vec::with_capacity(buf.len() * 4);
    for &p in buf {
        // холст — premultiplied ARGB; в PNG альфа прямая
        let a = p >> 24;
        let un = |c: u32| (c * 255).checked_div(a).unwrap_or(0).min(255) as u8;
        if CLEAR.load(std::sync::atomic::Ordering::Relaxed) {
            rgba.extend_from_slice(&[un((p >> 16) & 255), un((p >> 8) & 255), un(p & 255), a as u8]);
        } else {
            rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
        }
    }
    if let Err(e) = image::save_buffer(path, &rgba, w as u32, h as u32, image::ColorType::Rgba8) {
        eprintln!("shot: {}: {e}", path.display());
    }
}

fn mock_wm() -> Wm {
    let mut n = Wm::default();
    for i in 1..=3u64 {
        n.ws.push(Ws { id: i, idx: i as u32, output: String::new(), active: i == 1, focused: i == 1, ..Default::default() });
    }
    for (id, app, title) in [(1u64, "kitty", "~/projects/aspire"), (2, "firefox", "MangoWM — Firefox")] {
        n.wins.push(Win { id, app_id: app.into(), title: title.into(), ws: Some(1), focused: id == 1, ..Default::default() });
    }
    n.kb_names = vec!["English (US)".into()];
    n
}

fn mock_art(st: &mut State) {
    let (w, h) = (72, 72);
    let px = (0..w * h)
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let r = ((x * 4 + y * 2 + 28) % 256) as u32;
            let g = ((y * 4 + 44) % 256) as u32;
            let b = ((x * 3 + 92) % 256) as u32;
            0xff00_0000 | r << 16 | g << 8 | b
        })
        .collect();
    let key = "mock://pixel-rain".to_string();
    st.media.art = key.clone();
    st.art.insert(key, Some(aspire_px::photo::Photo::new(crate::gfx::Img { w, h, px })));
}

/// звук образца: два выхода с разъёмами, два микрофона и два потока программ
fn mock_audio(st: &mut State) {
    use crate::audio::{AudioState, Dev, Port, Stream};
    let dev = |idx: u32, n: &str, d: &str| Dev { idx, name: n.into(), desc: d.into(), vol: 0.6, ..Default::default() };
    let port = |n: &str, d: &str| Port { name: n.into(), desc: d.into() };
    let card = Dev { ports: vec![port("analog-output-lineout", "Line Out"), port("analog-output-headphones", "Headphones")], port: "analog-output-lineout".into(), ..dev(1, "speakers", "Built-in Audio Analog Stereo") };
    st.audio = AudioState {
        ready: true,
        volume: 0.62,
        sink: "speakers".into(),
        sinks: vec![card, dev(2, "hdmi", "HDMI / DisplayPort")],
        source: "usb-mic".into(),
        sources: vec![dev(10, "built-in", "Built-in Audio Analog Stereo"), dev(11, "usb-mic", "USB Microphone")],
        mic: 0.8,
        streams: vec![
            Stream { idx: 1, sink: 1, app: "mpv".into(), title: "Pixel Rain".into(), icon: "mpv".into(), vol: 1.0, muted: false },
            Stream { idx: 2, sink: 2, app: "Firefox".into(), title: "YouTube".into(), icon: "firefox".into(), vol: 0.72, muted: false },
        ],
        ..Default::default()
    };
}

/// сети образца; ask — сеть попросила пароль (поле под ней, подсказка)
fn mock_net(st: &mut State, ask: bool) {
    use crate::net::WifiNet;
    let net = |ssid: &str, signal: u8, sec: &str, active: bool, known: bool| WifiNet { ssid: ssid.into(), signal, secure: !sec.is_empty(), active, known, sec: sec.into(), path: format!("/net/connman/iwd/0/{ssid}"), device: "/net/connman/iwd/0/1".into(), backend: "iwd".into() };
    st.net = crate::net::NetState { loaded: true, wifi_present: true, wifi_on: true, active: vec![("home".into(), "wi-fi".into(), "wlan0".into())], ..Default::default() };
    st.sys.online = !ask;
    st.sys.ip = if ask { String::new() } else { "192.168.1.42".into() };
    st.net.nets = vec![net("home", 82, "WPA2", !ask, true), net("cafe-guest", 64, "", false, false), net("neighbour 5G", 41, "WPA2 WPA3", false, false), net("office", 27, "WPA2 802.1X", false, false)];
    if ask {
        st.net.active.clear();
        st.net.msg = "нужен пароль".into();
        st.wifi_target = "home".into();
        st.wifi_pass.text = "secret".into();
        st.wifi_pass.cur = 6;
        st.field_focus = Some("wifi");
    }
}

/// три программы в трее: значки — клетки в тонах темы, одна зовёт (NeedsAttention)
fn mock_tray(st: &mut State) {
    let t = st.t;
    for (i, (name, status)) in [("Telegram", "Active"), ("Steam", "NeedsAttention"), ("nm-applet", "Active")].into_iter().enumerate() {
        let c = [t.red, t.ok, t.text_dim][i];
        let px = (0..256).map(|k| { let (x, y) = (k % 16, k / 16); if (2..14).contains(&x) && (2..14).contains(&y) && (x + y + i) % 5 != 0 { c.0 | 0xff000000 } else { 0 } }).collect();
        let pixmap = Some(crate::gfx::Img { w: 16, h: 16, px });
        crate::dbus::apply(&mut st.tray, crate::dbus::TrayEv::Upsert(Box::new(crate::dbus::TrayUpsert { service: format!(":1.{i}"), bus: format!(":1.{i}"), path: "/StatusNotifierItem".into(), id: name.to_lowercase(), title: name.into(), status: status.into(), icon: String::new(), file: None, pixmap, menu: String::new(), is_menu: false })));
    }
}

fn mock_bt(st: &mut State) {
    use crate::net::BtDev;
    let dev = |n: &str, icon: &str, c: bool, p: bool, b: Option<u8>| BtDev { path: format!("/org/bluez/hci0/{n}"), name: n.into(), icon: icon.into(), connected: c, paired: p, trusted: p, battery: b };
    st.bt = crate::net::BtState { present: true, powered: true, adapter: "/org/bluez/hci0".into(), devices: vec![dev("headphones", "audio-headset", true, true, Some(80)), dev("keyboard", "input-keyboard", true, true, Some(12)), dev("mouse", "input-mouse", false, true, None), dev("speaker", "audio-card", false, false, None)], msg: "AuthenticationFailed".into(), busy: "/org/bluez/hci0/speaker".into(), ..Default::default() };
}

/// датчики образца, а не этой машины: снимки одинаковы везде и не выдают железо
fn mock_sys(s: &mut crate::sys::Sys) {
    let wave = |i: usize, k: f32, b: f32| (b + 0.18 * ((i as f32 * k).sin() + 0.5 * (i as f32 * k * 2.7).cos())).clamp(0.02, 0.98);
    for i in 0..120 {
        s.h_cpu.push(wave(i, 0.21, 0.32));
        s.h_mem.push(wave(i, 0.05, 0.41));
        s.h_temp.push(wave(i, 0.08, 0.48) * 100.0);
        s.h_gpu.push(wave(i, 0.13, 0.41) * 100.0);
        s.h_gpu_load.push(wave(i, 0.17, 0.36));
        s.h_rx.push(wave(i, 0.37, 0.3) * 2.0e6);
        s.h_tx.push(wave(i, 0.29, 0.15) * 4.0e5);
    }
    (s.cpu, s.mem, s.mem_used, s.mem_total, s.swap, s.temp, s.gpu_temp, s.gpu_load, s.gpu_load_available, s.disk) = (0.32, 0.41, 6.6, 16.0, 0.0, 48.0, 41.0, 0.36, true, 0.37);
    s.iface = "wlan0".into();
    s.bat = Some(crate::sys::Bat { pct: 73, charging: true, plugged: false, mins: Some(48) });
    s.ip = "192.0.2.10".into();
    (s.rx, s.tx) = (6.1e5, 1.2e5);
}

fn mock_apps() -> Vec<crate::icons::App> {
    [
        ("kitty", "kitty", "Terminal emulator", "kitty"),
        ("firefox", "Firefox", "Web browser", "firefox"),
        ("org.kde.dolphin", "Dolphin", "File manager", "system-file-manager"),
        ("steam", "Steam", "Game library", "steam"),
        ("org.gnome.Calculator", "Calculator", "Calculator", "accessories-calculator"),
        ("org.gnome.TextEditor", "Text Editor", "Text editor", "text-editor"),
        ("org.gnome.Settings", "Settings", "System settings", "preferences-system"),
        ("org.gnome.Music", "Music", "Music player", "audio-player"),
        ("org.gnome.Loupe", "Image Viewer", "Image viewer", "image-viewer"),
    ]
        .into_iter()
        .map(|(id, name, generic, icon)| crate::icons::App {
            id: id.into(),
            name: name.into(),
            generic: generic.into(),
            comment: String::new(),
            keywords: String::new(),
            icon: icon.into(),
            exec: id.into(),
            terminal: false,
            wm_class: id.into(),
            ..Default::default()
        })
        .collect()
}

fn mock_note() -> crate::notif::Note {
    crate::notif::Note {
        id: 1,
        app: "Steam".into(),
        icon: String::new(),
        summary: "Download complete".into(),
        body: "Cyberpunk 2077 is ready to play".into(),
        actions: vec![],
        critical: false,
        image: None,
        // уже показано целиком (не в начале появления)
        born: Instant::now() - std::time::Duration::from_secs(2),
        time: "12:00".into(),
        life: 7.0,
        left: 7.0,
    }
}

/// текст песни для снимков всплывашки музыки: метки вокруг позиции макета (83 с)
const MOCK_LYRICS: &str = "[01:02.00]grey morning on the glass
[01:08.00]the street below is quiet
[01:14.00]i count the drops in eights and fours
[01:20.00]and every one lands on a whole pixel, never between two of them
[01:24.00]
[01:27.00]the kettle hums along — it’s “café” time
[01:33.00]a single line of amber
[01:39.00]stays lit across the dark
[01:45.00]rain, rain, pixel rain
[01:51.00]fall in squares again";

/// погода для снимков: Берлин, дождь, пять дней; city = false — город не задан
fn mock_weather(st: &mut State, city: bool) {
    st.set.weather_city = if city { "Berlin".into() } else { String::new() };
    let at = crate::clock::unix_now() - 300;
    let day = |date: &str, code: i32, hi: f32, lo: f32| crate::weather::Day { date: date.into(), code, hi, lo };
    st.weather = crate::weather::Weather {
        key: crate::weather::key(&st.set),
        place: "Berlin".into(),
        temp: 7.4,
        feels: 4.1,
        hum: 81.0,
        wind: 14.0,
        code: 61,
        day: true,
        days: vec![day("2026-11-06", 61, 9.0, 4.0), day("2026-11-07", 3, 8.0, 3.0), day("2026-11-08", 2, 11.0, 2.0), day("2026-11-09", 0, 12.0, -1.0), day("2026-11-10", 73, 2.0, -3.0)],
        at,
        ..Default::default()
    };
}


/// образец индикатора приватности: браузер пишет микрофон, OBS держит камеру и показывает экран,
/// вторая трансляция (окно) на паузе
fn mock_privacy(st: &mut State) {
    use crate::wm::Cast;
    st.mic = vec!["Firefox".into()];
    st.camera = vec!["obs".into()];
    st.audio.ready = true;
    st.wm.wins.push(Win { id: 77, app_id: "kitty".into(), title: "~/src/aspire".into(), ws: Some(1), ..Default::default() });
    st.wm.casts = vec![
        Cast { stream: 1, session: 1, pipewire: true, active: true, output: "DP-2".into(), pw_node: Some(90), who: "OBS Studio".into(), ..Default::default() },
        Cast { stream: 2, session: 2, pipewire: true, active: false, window: Some(77), ..Default::default() },
    ];
}
