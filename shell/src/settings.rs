// Настройки: группы вкладок слева, содержимое справа. Всё применяется сразу и пишется в
// ~/.config/aspire-shell/shell.json (его можно править и руками — шелл подхватит).
//
// Вкладка — строка в GROUPS: ключ, имя, значок, слова для поиска и функция рисования (каждая в
// своём модуле). Содержимое листается колесом: сколько его, узнаём по зонам и строкам текста, что вкладка
// нарисовала (Canvas::reach), так что новая строка настроек сама удлиняет прокрутку.

use crate::app::{App, Modal, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, R};
use crate::ui::{Act, Cur, Tone, Ui};
pub use crate::bartab::{BDrag, BarEd};
use crate::settabs::{tab_about, tab_color, tab_dock, tab_look, tab_notif, tab_shots, tab_sysinfo, tab_system, tab_widgets, tab_windows};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const SIZE: (i32, i32) = (800, 600);
const SIDE_W: i32 = 168;
const ROW_H: i32 = 26;
const HEAD_H: i32 = 22;
const SEARCH_H: i32 = 36;
/// шаг колеса, пикселей
const WHEEL: i32 = 48;

pub struct Tab {
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    /// слова для поиска из лаунчера («?vrr» → экраны), по-русски и по-английски
    pub find: &'static str,
    pub draw: fn(&mut Ui, &State, R),
    /// у вкладки свой список с прокруткой (клавиши): общую не включать
    pub own_scroll: bool,
}

const fn tab(id: &'static str, name: &'static str, icon: &'static str, find: &'static str, draw: fn(&mut Ui, &State, R)) -> Tab {
    Tab { id, name, icon, find, draw, own_scroll: false }
}

/// группы по смыслу: как выглядит, рабочий стол, что делают руки, система
pub const GROUPS: &[(&str, &[Tab])] = &[
    (
        "внешний вид",
        &[
            tab("color", "цвет", "drop", "палитра акцент цвет тема темы шаблон светлая тёмная стекло прозрачность плотность palette accent colour color theme themes template light dark glass opacity paleta destaque cor cores tema temas modelo claro escuro vidro transparência", tab_color), // i18n-ok
            tab("wall", "обои", "image", "обои картинка фон папка миниатюры skwd skwd-wall видео wallpaper background image folder thumbnails picker video papel parede imagem fundo pasta miniaturas seletor vídeo", crate::wall::tab), // i18n-ok
            tab("look", "вид", "eye", "пиксельность пиксели лёгкий режим слабый тормозит виртуалка эффекты развёртка размытие значки иконки курсор pixel pixelation lite slow lag vm animation effects reveal scanlines blur icons cursor visual aparência pixels pixelização leve lento animação efeitos desfoque ícones cursor", tab_look), // i18n-ok
            tab("anim", "анимации", "slides", "анимации появление закрытие скорость длительность узор дизеринг развёртка шум диагональ блоки плавно сразу движение animations reveal open close speed duration pattern dither fade motion animações abrir fechar velocidade duração padrão movimento", crate::animtab::tab), // i18n-ok
            tab("fonts", "шрифты", "text", "шрифт размер браузер fonts size browser fonte fontes tamanho navegador", crate::fonttab::tab), // i18n-ok
            tab("terminal", "терминал", "term", "терминал kitty terminal pixel шрифт размер моно font mono size", crate::fonttab::terminal_tab), // i18n-ok
        ],
    ),
    (
        "рабочий стол",
        &[
            tab("bar", "бар", "menu", "бар модули часы разделитель плавающий плашка ширина центр трей стрелка температура bar modules clock separator floating pill width center tray arrow temperature barra módulos relógio separador flutuante largura centro bandeja temperatura", crate::bartab::tab_bar), // i18n-ok
            tab("music", "музыка", "music", "музыка обложка винил диск винил аудио эквалайзер lyrics cover vinyl disc audio equalizer visualizer mini-player música capa vinil disco áudio equalizador", crate::bartab::tab_music), // i18n-ok
            tab("launcher", "lanzador", "search", "лаунчер запуск поиск стили карточки выделение образы launcher search styles cards highlight images lanzador estilos destacado imagens", crate::launcher::tab), // i18n-ok
            tab("widgets", "виджеты", "grid", "виджеты график часы заметка widgets graph clock note widgets gráfico relógio nota", tab_widgets), // i18n-ok
            tab("dock", "док", "tile", "док закреплённые dock pinned dock fixados", tab_dock), // i18n-ok
            tab("windows", "окна", "float", "окна отступы плавающие углы скругление рамка gaps floating windows corners rounded radius border janelas espaço flutuantes cantos arredondados borda mosaico", tab_windows), // i18n-ok
            tab("screens", "экраны", "screen", "экраны монитор разрешение частота масштаб vrr hz герц поворот display monitor resolution refresh scale rotation telas tela monitor resolução frequência escala rotação", crate::displays::tab), // i18n-ok
            tab("mango", "композитор", "window", "композитор mango анимации окно дизайн раскладка пространства приложения tags layout animation compositor animação disposição espaços aplicativos janela compositor", crate::mangotab::tab), // i18n-ok
        ],
    ),
    (
        "действия",
        &[
            tab("keys", "клавиши", "keys", "клавиши сочетания хоткеи раскладка keys shortcuts hotkeys layout keyboard teclas atalhos teclado layout disposição", crate::keys::tab), // i18n-ok
            tab("shots", "скриншоты", "camera", "скриншоты снимок лупа screenshot loupe captura capturas tela imagem lupa", tab_shots), // i18n-ok
            tab("games", "игры", "play", "игры steam proton разрывы gamemode ntsync tearing games shader jogos jogo cortes shader", crate::games::tab), // i18n-ok
        ],
    ),
    (
        "система",
        &[
            tab("system", "система", "gear", "система язык сон блокировка ожидание ночной свет system language idle sleep lock night light sistema idioma língua português brasileiro brasil suspender bloqueio inatividade luz noturna", tab_system), // i18n-ok
            tab("login", "экран входа", "lock", "экран входа вход логин greetd пользователи пароль numlock вуаль менеджер входа login screen greeter display manager users password numlock veil tela de login entrada greetd usuários senha numlock véu gerenciador de login", crate::login::tab), // i18n-ok
            tab("sound", "звук", "speaker", "звук громкость микрофон наушники колонки микшер программы выход вход разъём sound audio volume microphone headphones speaker mixer apps output input port som áudio volume microfone fones caixa misturador", crate::soundtab::tab), // i18n-ok
            tab("net", "сеть", "net", "сеть wi-fi wifi интернет vpn кабель подключения пароль забыть network internet ethernet connections password forget rede internet cabo conexões senha esquecer", crate::nettab::tab), // i18n-ok
            tab("bt", "bluetooth", "bt", "bluetooth блютуз наушники колонки мышь клавиатура сопряжение подключить забыть заряд bluetooth headphones speaker mouse keyboard pair connect forget battery fones caixa de som mouse teclado parear conectar esquecer bateria", crate::bttab::tab), // i18n-ok
            tab("notif", "уведомления", "bell", "уведомления не беспокоить место история osd громкость яркость notifications do not disturb position history osd volume brightness notificações notificação perturbe posição histórico volume brilho", tab_notif), // i18n-ok
            tab("agents", "службы", "bolt", "службы трей polkit порталы флешки телефоны автоподключение обложки тексты погода services tray portals automount drives phones covers lyrics weather serviços serviço bandeja portais discos telefones montagem capas letras clima", crate::agents::tab), // i18n-ok
            tab("backups", "копии", "save", "копии резервные бэкап сохранить вернуть восстановить экспорт импорт файл настройки backups backup save restore export import file settings cópias backup salvar restaurar exportar importar arquivo configurações", crate::backups::tab), // i18n-ok
            tab("updates", "обновления", "down", "обновления версия откат updates version rollback atualizações atualizar versão reverter", crate::update::tab), // i18n-ok
            tab("sysinfo", "характеристики", "cpu", "характеристики оборудование железо процессор cpu память ram диск система ядро hostname gpu видеокарта uptime specs hardware device processor memory kernel equipo procesador memoria características", tab_sysinfo), // i18n-ok
            tab("about", "о шелле", "about", "о шелле версия память about version memory sobre versão memória", tab_about), // i18n-ok
        ],
    ),
];

/// все вкладки подряд
pub fn tabs() -> impl Iterator<Item = &'static Tab> {
    GROUPS.iter().flat_map(|g| g.1.iter())
}

/// вкладка по ключу (из IPC, лаунчера, `shot settings:<id>`)
pub fn find(id: &str) -> Option<&'static Tab> {
    tabs().find(|t| t.id == id)
}

fn search_text_matches(text: &str, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    !query.is_empty()
        && (text.to_lowercase().contains(&query)
            || crate::i18n::tr(text).to_lowercase().contains(&query)
            || text.split_whitespace().any(|word| crate::i18n::tr(word).to_lowercase().contains(&query)))
}

fn tab_matches_query(tab: &Tab, query: &str) -> bool {
    query.trim().is_empty()
        || [tab.id, tab.name, tab.find].into_iter().any(|text| search_text_matches(text, query))
}

fn first_matching_tab(st: &State, query: &str) -> Option<&'static Tab> {
    tabs().find(|tab| st.mods_here.shows(tab.id) && tab_matches_query(tab, query))
}

/// где рисовать содержимое (видимая часть) — общее для рисования и колеса
fn body_rect(w: i32, h: i32, sw: i32) -> R {
    let fr = R::new(0, 0, w - 6, h - 6);
    R::new(1 + sw + 20, 48, fr.right() - sw - 1 - 48, fr.h - 64)
}

/// высота видимой части вкладки (для `shot settings:ВКЛАДКА-end`: прокрутить до низа)
pub fn view_h() -> i32 {
    body_rect(SIZE.0, SIZE.1, SIDE_W).h
}

fn side_rect(h: i32, sw: i32) -> R {
    R::new(1, 31, sw, h - 6 - 32)
}

/// ширина колонки вкладок: по самой длинной вкладке на языке интерфейса (немецкие длиннее
/// русских), не уже SIDE_W и не шире SIDE_W + 36; высоты от неё не зависят
fn side_w(ui: &mut Ui, st: &State) -> i32 {
    let longest = GROUPS.iter().flat_map(|g| g.1.iter()).filter(|tb| st.mods_here.shows(tb.id)).map(|tb| ui.w(PX, tb.name)).max().unwrap_or(0);
    // поля колонки 2×8, значок 14 + 7, по 8 у краёв кнопки
    (longest + 16 + 21 + 16).clamp(SIDE_W, SIDE_W + 36)
}

/// прокрутка открытой вкладки (сдвиг запомнен для неё; другая вкладка начинается сверху)
pub fn scroll_of(st: &State) -> i32 {
    if st.sscroll.1 == st.stab {
        st.sscroll.0
    } else {
        0
    }
}

/// полоса прокрутки: клетки дорожки и бегунок
pub(crate) fn scrollbar(ui: &mut Ui, r: R, view: i32, full: i32, at: i32) {
    let t = ui.t;
    if full <= view {
        return;
    }
    ui.cv.fill(R::new(r.x + 1, r.y, 2, r.h), t.border.alpha(0.5));
    let th = (r.h * view / full).max(18);
    let ty = r.y + (r.h - th) * at / (full - view).max(1);
    ui.cv.fill(R::new(r.x, ty, 4, th), t.red);
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    if st.welcome.is_some() {
        return crate::welcome::draw(ui, st, w, h);
    }
    let t = ui.t;
    let fr = R::new(0, 0, w - 6, h - 6);
    ui.frame(fr, false);
    let sub = crate::tf!("Aspire Shell {} · RAM {:.1} MB", "Aspire Shell {} · RAM {:.1} MB", "Aspire Shell {} · RAM {:.1} MB", env!("CARGO_PKG_VERSION"), st.rss);
    ui.header(R::new(1, 1, fr.w - 2, 30), "gear", "настройки", &sub);
    // за заголовок окно двигается (крестик зарегистрирован позже — он сверху)
    ui.zone(R::new(1, 1, fr.w - 2, 30), Act::MDrag, Cur::Default);
    ui.ghost(R::new(fr.right() - 28, 5, 24, 22), "close", Act::CloseModal);
    // Barra de búsqueda, igual que en Yami 4; los resultados conservan los grupos existentes.
    let sw = side_w(ui, st);
    let side = side_rect(h, sw);
    ui.cv.notched(side, 2, t.panel.alpha(0.5));
    ui.cv.fill(R::new(side.right(), side.y, 1, side.h), t.border);
    ui.zone(side, Act::SSideScroll, Cur::Default);
    let search_hint = "Search...";
    ui.field(R::new(side.x + 8, side.y + 5, side.w - 16, 26), &st.settings_query, &search_hint, st.field_focus == Some("settings_search"), false, Act::SField("settings_search"));
    let list = R::new(side.x, side.y + SEARCH_H, side.w, side.h - SEARCH_H);
    ui.cv.push_clip(list);
    let query = st.settings_query.text.trim();
    let mut y = list.y + 6 - st.stab_scroll;
    for (gname, tabs) in GROUPS {
        let visible: Vec<_> = tabs.iter().filter(|tb| st.mods_here.shows(tb.id) && tab_matches_query(tb, query)).collect();
        if visible.is_empty() {
            continue;
        }
        ui.cv.fill(R::new(side.x + 12, y + 8, 4, 4), t.red.alpha(0.7));
        ui.text_in(PX, R::new(side.x + 22, y, side.w - 30, HEAD_H - 4), gname, t.text_faint);
        y += HEAD_H;
        // вкладки модулей, которых нет (скриншоты без aspire-shot, экран входа без aspire-greet), прячутся
        for tb in visible {
            let r = R::new(side.x + 8, y, side.w - 16, ROW_H - 2);
            ui.button(r, tb.name, tb.icon, Tone::Ghost, st.stab == tb.id, true, Act::STab(tb.id));
            if st.stab == tb.id {
                ui.cv.fill(R::new(r.x - 8, r.y, 3, r.h), t.red);
            }
            y += ROW_H;
        }
        y += 6;
    }
    if query.is_empty() || first_matching_tab(st, query).is_some() {
        let side_full = y + st.stab_scroll - list.y;
        st.stab_h.set(side_full);
    } else {
        let note = crate::tf!("ничего не найдено", "No settings found", "No se encontraron ajustes");
        ui.text_in(PX, R::new(list.x + 8, list.y + 8, list.w - 16, 24), &note, t.text_faint);
        st.stab_h.set(list.h);
    }
    ui.cv.pop_clip();
    scrollbar(ui, R::new(side.right() - 5, list.y + 2, 4, list.h - 4), list.h, st.stab_h.get(), st.stab_scroll);
    // содержимое: фон-зона для колеса, вкладка со сдвигом, полоса прокрутки справа
    let body = body_rect(w, h, sw);
    let Some(tb) = find(st.stab).filter(|tb| tab_matches_query(tb, query)) else {
        let note = crate::tf!("ничего не найдено", "No settings found", "No se encontraron ajustes");
        ui.text_in(PX, R::new(body.x, body.cy() - 10, body.w, 20), &note, t.text_faint);
        st.sscroll_h.set(body.h);
        return;
    };
    let off = if tb.own_scroll { 0 } else { scroll_of(st) };
    ui.zone(R::new(side.right() + 1, 31, fr.right() - side.right() - 2, fr.h - 32), Act::SScroll, Cur::Default);
    ui.cv.push_clip(R::new(body.x - 4, body.y - 4, body.w + 8, body.h + 8));
    ui.cv.reach = i32::MIN;
    (tb.draw)(ui, st, R::new(body.x, body.y - off, body.w, body.h));
    let full = if tb.own_scroll { body.h } else { ui.cv.reach.saturating_add(off + 12 - body.y).max(body.h) };
    st.sscroll_h.set(full);
    ui.cv.pop_clip();
    scrollbar(ui, R::new(body.right() + 18, body.y, 4, body.h), body.h, full, off);
}

impl App {
    pub fn settings_remember(&mut self) {
        let tab = self.st.stab;
        let color_page = self.st.color_page;
        if self.st.set.last_settings_tab != tab || self.st.set.last_settings_color_page != color_page || self.st.set.last_settings_scroll != self.st.stab_scroll {
            self.st.set.last_settings_tab = tab.into();
            self.st.set.last_settings_color_page = color_page;
            self.st.set.last_settings_scroll = self.st.stab_scroll;
            self.save_now();
        }
    }

    /// колесо над вкладкой: листать, если есть куда (true — пролистали)
    pub fn settings_scroll(&mut self, d: i32) -> bool {
        let (w, h) = SIZE;
        let (view, own) = match &self.st.welcome {
            Some(wz) => (crate::welcome::body_rect(wz, w, h).h, wz.own_scroll()),
            None => (body_rect(w, h, SIDE_W).h, find(self.st.stab).is_some_and(|t| t.own_scroll)),
        };
        let max = (self.st.sscroll_h.get() - view).max(0);
        if max == 0 || own {
            return false;
        }
        let at = (scroll_of(&self.st) + d * WHEEL).clamp(0, max);
        self.st.sscroll = (at, self.st.stab);
        self.dirty(&SKind::Modal);
        true
    }

    /// колесо над списком вкладок
    pub fn settings_side_scroll(&mut self, d: i32) {
        let h = SIZE.1;
        let max = (self.st.stab_h.get() - side_rect(h, SIDE_W).h + SEARCH_H).max(0);
        self.st.stab_scroll = (self.st.stab_scroll + d * WHEEL).clamp(0, max);
        self.dirty(&SKind::Modal);
    }

    pub fn settings_search_changed(&mut self) {
        self.st.stab_scroll = 0;
        let query = self.st.settings_query.text.clone();
        if let Some(tab) = first_matching_tab(&self.st, &query) {
            if self.st.stab != tab.id {
                self.st.stab = tab.id;
                self.st.sscroll = (0, tab.id);
                self.tab_probe();
            }
        }
    }
}

pub fn title(ui: &mut Ui, x: i32, y: i32, w: i32, s: &str) -> i32 {
    let t = ui.t;
    ui.cv.fill(R::new(x, y + 7, 6, 6), t.red);
    ui.text_in(PX, R::new(x + 14, y, w - 14, 20), s, t.text);
    ui.cv.fill(R::new(x, y + 24, w, 1), t.border);
    y + 34
}

#[cfg(test)]
mod tests {
    use super::{find, tab_matches_query};

    #[test]
    fn settings_search_finds_music_dock_and_visual_controls() {
        assert!(tab_matches_query(find("music").unwrap(), "lyrics"));
        assert!(tab_matches_query(find("dock").unwrap(), "pinned"));
        assert!(tab_matches_query(find("look").unwrap(), "blur"));
    }
}

/// число в пикселях: ‹ значение › — щелчок по стрелке или колесо меняют на шаг
pub fn num_btn(ui: &mut Ui, r: R, label: &str, v: i32, key: &'static str) {
    num_act(ui, r, label, v, Act::SNum(key, -1), Act::SNum(key, 1));
}

/// то же со своими действиями «меньше» и «больше» (щелчок по полю и колесо — «больше»)
pub fn num_act(ui: &mut Ui, r: R, label: &str, v: i32, minus: Act, plus: Act) {
    let t = ui.t;
    let hov = ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if hov { t.red } else { t.border }).bevel(true));
    ui.text_in(PX, R::new(r.x + 8, r.y, r.w - 84, r.h), label, t.text_dim);
    ui.zone(r, plus.clone(), Cur::Pointer);
    let (l, rr) = (R::new(r.right() - 72, r.y + 2, 16, r.h - 4), R::new(r.right() - 18, r.y + 2, 16, r.h - 4));
    for (b, icon) in [(l, "left"), (rr, "right")] {
        ui.cv.icon(icon, b.x + 1, b.cy() - 7, 2, if ui.hover(b) { t.ember } else { t.red });
    }
    ui.zone(l, minus, Cur::Pointer);
    ui.zone(rr, plus, Cur::Pointer);
    ui.cv.text_center(ui.f, PX, R::new(l.right(), r.y, rr.x - l.right(), r.h), &format!("{v}"), t.text);
}

/// кнопка выбора: подпись слева, значение справа; подписи — всё место, что значение не заняло
pub fn opt_btn(ui: &mut Ui, r: R, label: &str, val: &str, act: Act) {
    let t = ui.t;
    let hov = ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle::new(if hov { t.surface_hi } else { t.surface }, if hov { t.red } else { t.border }).bevel(true));
    // значение не наезжает на подпись: длинное — с многоточием, подписи — не меньше трети
    let lw = ui.f.width(PX, (ui.tr)(label)).min(r.w / 3);
    let room = r.w - 32 - lw - 12;
    let tv = (ui.tr)(val).to_string();
    let v = if ui.f.width(PX, &tv) > room { ui.f.elide(PX, &tv, room) } else { tv };
    let vw = ui.f.width(PX, &v);
    ui.text_in(PX, R::new(r.x + 8, r.y, r.w - 32 - vw - 12, r.h), label, t.text_dim);
    ui.cv.text_right(ui.f, PX, R::new(r.x, r.y, r.w - 24, r.h), &v, t.text);
    ui.cv.icon("right", r.right() - 18, r.cy() - 7, 2, t.red);
    ui.zone(r, act, Cur::Pointer);
}

/// следующее значение из ряда (после последнего — первое)
pub fn step_in(list: &[i32], cur: i32) -> i32 {
    list.iter().copied().find(|v| *v > cur).unwrap_or(list[0])
}

pub(crate) fn cycle<'a>(list: &[(&'a str, &'a str)], cur: &str) -> &'a str {
    let i = list.iter().position(|x| x.0 == cur).map(|i| (i + 1) % list.len()).unwrap_or(0);
    list[i].0
}

impl App {
    /// что есть в системе для открытой вкладки: игры (gamemode, ntsync…), skwd-wall для обоев.
    /// При открытии вкладки и настроек — не в каждом кадре
    pub fn tab_probe(&mut self) {
        match self.st.stab {
            "screens" => self.disp_open(),
            "mango" => self.comp_open(),
            "games" => self.st.game_probe = crate::gameboost::probe(),
            "wall" => {
                self.st.skwd_here = crate::skwd::installed();
                self.wall_preview_open();
            }
            "login" => self.st.login_probe = crate::login::probe(),
            "look" if self.st.sets.is_none() => self.sets_load(),
            "net" => crate::net::refresh_wifi(self.tx.clone()),
            "bt" => crate::net::refresh_bt(self.tx.clone()),
            "backups" => self.bak_open(),
            "color" if self.st.color_page == 1 => self.theme_do("list", 0),
            _ => {}
        }
    }

    pub fn settings_key(&mut self, e: &KeyEvent) {
        if self.keys_key(e) {
            return;
        }
        if let Some(f) = self.st.field_focus {
            let old_search = (f == "settings_search").then(|| self.st.settings_query.text.clone());
            match e.keysym {
                Keysym::Escape => {
                    if f == "settings_search" && !self.st.settings_query.text.is_empty() {
                        self.st.settings_query.set("");
                    } else {
                        self.st.field_focus = None;
                    }
                    if f == "wifi" {
                        self.st.wifi_target.clear();
                    }
                }
                Keysym::Return | Keysym::KP_Enter => {
                    if f == "hex" {
                        self.apply_hex();
                    } else if f == "settings_search" {
                        self.st.field_focus = None;
                    } else if f == "font_query" {
                        self.st.field_focus = None;
                    } else if f == "wifi" {
                        let ssid = self.st.wifi_target.clone();
                        self.wifi_connect(&ssid);
                    } else if f == "float_apps" {
                        self.settings_click(&Act::SCycle("float_apply"));
                    } else if f == "cast_hide" {
                        self.settings_click(&Act::SCycle("cast_apply"));
                    } else if f == "shot_dir" {
                        self.settings_click(&Act::SCycle("shot_dir_apply"));
                    } else if f == "game_apps" {
                        self.settings_click(&Act::SCycle("game_apply"));
                    } else if f == "weather_city" {
                        self.settings_click(&Act::SCycle("weather_apply"));
                    } else if f == "launcher_img_dir" {
                        self.st.set.launcher_img_dir = self.st.launcher.img_dir_field.text.trim().to_string();
                        self.st.field_focus = None;
                        self.settings_changed();
                        self.dirty(&SKind::Modal);
                    } else if f == "app_icon" {
                        self.settings_click(&Act::SCycle("app_icon_apply"));
                    } else if f == "kb_layout" {
                        self.settings_click(&Act::SCycle("kb_apply"));
                    } else if f == "custom_bind" {
                        self.settings_click(&Act::CustomAdd);
                    } else if f == "app_rule" {
                        self.settings_click(&Act::Comp("rule_add"));
                    } else if f == "w_pass" {
                        self.settings_click(&Act::WInstall);
                    } else if f == "bak_label" {
                        self.bak_click(Act::BakSave);
                    } else if f == "ws_labels" {
                        self.ws_set("labels_apply", 1);
                    } else {
                        self.settings_click(&Act::SCycle("wall_apply"));
                    }
                }
                _ => {
                    let mods = self.mods;
                    let field = match f {
                        "hex" => &mut self.st.hex,
                        "yaml_theme" => &mut self.st.yaml_field,
                        "yaml_name_theme" => &mut self.st.yaml_name_field,
                        "settings_search" => &mut self.st.settings_query,
                        "font_query" => &mut self.st.font_query,
                        "shot_dir" => &mut self.st.shot_field,
                        "float_apps" => &mut self.st.float_field,
                        "cast_hide" => &mut self.st.cast_field,
                        "game_apps" => &mut self.st.game_field,
                        "weather_city" => &mut self.st.weather_field,
                        "launcher_img_dir" => &mut self.st.launcher.img_dir_field,
                        "app_icon" => &mut self.st.app_icon_field,
                        "bak_label" => &mut self.st.bak.label,
                        "app_rule" => &mut self.st.comp.app_field,
                        "ws_labels" => &mut self.st.bar_ed.labels,
                        "kb_layout" => &mut self.st.keys.lay,
                        "custom_bind" => &mut self.st.keys.cmd,
                        "wifi" => &mut self.st.wifi_pass,
                        "w_pass" => match self.st.welcome.as_mut() {
                            Some(w) => &mut w.pass,
                            None => &mut self.st.wall_field,
                        },
                        _ => &mut self.st.wall_field,
                    };
                    // пароли (sudo первой настройки, Wi-Fi) — без копирования
                    if f == "w_pass" || f == "wifi" {
                        App::edit_field(field, e, &mods);
                    } else {
                        App::edit_text(field, e, &mods);
                    }
                }
            }
            if old_search.as_ref().is_some_and(|old| old != &self.st.settings_query.text) {
                self.settings_search_changed();
            }
            self.dirty(&SKind::Modal);
            return;
        }
        // первая настройка: Enter и Tab — по шагам, Esc закрывает
        if let Some(at) = self.st.welcome.as_ref().map(|w| w.step) {
            match e.keysym {
                // Esc спрашивает, а вопрос Esc и Enter просто убирают: случайно не закрыть
                Keysym::Escape => {
                    let asking = self.st.welcome.as_ref().is_some_and(|w| w.ask);
                    self.settings_click(&if asking { Act::WLeave(0) } else { Act::CloseModal });
                    return;
                }
                Keysym::Return | Keysym::KP_Enter => {
                    let asking = self.st.welcome.as_ref().is_some_and(|w| w.ask);
                    self.settings_click(&if asking { Act::WLeave(0) } else { Act::WNext });
                    return;
                }
                Keysym::Tab | Keysym::ISO_Left_Tab => {
                    let back = e.keysym == Keysym::ISO_Left_Tab || self.mods.shift;
                    self.settings_click(&if back { Act::WStep(at.saturating_sub(1)) } else { Act::WStep(at + 1) });
                    return;
                }
                _ => {}
            }
        }
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::Tab | Keysym::ISO_Left_Tab | Keysym::Down | Keysym::Up => {
                let back = e.keysym == Keysym::ISO_Left_Tab || e.keysym == Keysym::Up || self.mods.shift;
                let query = self.st.settings_query.text.clone();
                let ids: Vec<&'static str> = tabs()
                    .filter(|t| self.st.mods_here.shows(t.id) && tab_matches_query(t, &query))
                    .map(|t| t.id)
                    .collect();
                let n = ids.len();
                if n == 0 {
                    return;
                }
                let i = ids.iter().position(|x| *x == self.st.stab).unwrap_or(0);
                self.st.stab = ids[if back { (i + n - 1) % n } else { (i + 1) % n }];
                if self.st.set.last_settings_tab != self.st.stab {
                    self.st.set.last_settings_tab = self.st.stab.into();
                    self.save_now();
                }
                self.tab_probe();
            }
            // листать вкладку: страница, начало, конец
            Keysym::Page_Down | Keysym::Page_Up => {
                let page = (body_rect(SIZE.0, SIZE.1, SIDE_W).h - 40) / WHEEL;
                self.settings_scroll(if e.keysym == Keysym::Page_Down { page } else { -page });
            }
            Keysym::Home => {
                self.settings_scroll(-1000);
            }
            Keysym::End => {
                self.settings_scroll(1000);
            }
            _ => {}
        }
        if self.st.modal == Some(Modal::Settings) {
            self.dirty(&SKind::Modal);
        }
    }
}
