// Configuración del shell: ~/.config/aspire-shell/shell.json (antes de 3.0 — ~/.config/aspire-shell.json, lo traslada
// dirs.rs, y antes de traslado se lee desde él). Cambian en el panel de ajustes (Mod+S),
// arrastrando widgets y a mano — el archivo se vuelve a leer al instante.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub use aspire_px::paths::{config_dir, data_dir, home, state_dir, write_atomic};

pub fn settings_path() -> PathBuf {
    aspire_px::paths::shell_settings()
}

/// animación de un grupo de paneles (ajustes → animaciones): patrón de aparición y cierre ("" — general
/// `reveal`, "none" — de inmediato), multiplicador de duración, movimiento (aparecer, entrada de tarjetas)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Anim {
    pub open: String,
    pub close: String,
    pub speed: f32,
    pub motion: bool,
}

impl Default for Anim {
    fn default() -> Self {
        Anim { open: String::new(), close: String::new(), speed: 1.0, motion: true }
    }
}

/// grupos de animaciones: id (clave en `anims`), nombre, qué contiene, duración de apertura en ms con ×1
pub const ANIM_GROUPS: [(&str, &str, &str, f32); 6] = [
    ("windows", "окна", "запуск, настройки, питание, обои", 180.0),
    ("popups", "всплывашки бара", "звук, сеть, музыка, календарь", 160.0),
    ("menus", "меню", "трей, док, окна, виджеты", 150.0),
    ("notifs", "уведомления", "карточки и громкость (OSD)", 160.0),
    ("widgets", "виджеты", "на столе и их панель", 320.0),
    ("dock", "док", "появление и скрытие", 200.0),
];
/// patrones de revelado: id y nombre ("" — como siempre)
pub const REVEALS: [&str; 7] = ["dither", "scan", "noise", "wipe", "blocks", "fade", "none"];
/// pasos de duración de grupo
pub const ANIM_SPEEDS: [f32; 6] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Widget {
    pub id: u32,
    /// clock | graph | net | media | viz | scene | cal | note
    pub kind: String,
    pub on: bool,
    pub x: i32,
    pub y: i32,
    /// graph: cpu | ram | temp | gpu | swap
    pub source: String,
    /// bars | line | blocks | wave | dots
    pub style: String,
    /// scroll | rise | flicker | none
    pub anim: String,
    /// s | m | l
    pub size: String,
    /// accent | bright | ok | warn | text
    pub color: String,
    /// panel trasera o directamente sobre wallpapers
    pub frame: bool,
    pub label: bool,
    /// reloj: segundos, fecha; nota: texto
    pub seconds: bool,
    pub date: bool,
    /// estilo suave: líneas en vez de píxeles
    pub soft: bool,
    /// patrón de aparición: circle | doors | rain | diamonds | spiral
    pub appear: String,
    pub text: String,
}

impl Default for Widget {
    fn default() -> Self {
        Widget {
            id: 0,
            kind: "clock".into(),
            on: true,
            x: -1,
            y: -1,
            source: "cpu".into(),
            style: "bars".into(),
            anim: "scroll".into(),
            size: "m".into(),
            color: "accent".into(),
            frame: true,
            label: true,
            seconds: true,
            date: true,
            soft: false,
            appear: "none".into(),
            text: String::new(),
        }
    }
}

impl Widget {
    pub fn new(id: u32, kind: &str) -> Widget {
        let mut w = Widget { id, kind: kind.into(), ..Default::default() };
        if kind == "clock" {
            w.frame = false;
        } else if kind == "scene" {
            w.style = "stage".into();
        }
        w
    }
}

fn old_theme_apps_version() -> u8 {
    0
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// idioma de la interfaz: "" — por idioma del sistema, o código de aspire_px::i18n::LANGS ("ru", "en", "pt-BR", "de"…)
    pub lang: String,
    /// última pestaña abierta en Ajustes; se conserva entre sesiones.
    pub last_settings_tab: String,
    /// subpestaña de color para volver a Ajustes donde se dejó.
    pub last_settings_color_page: u8,
    /// último desplazamiento (scroll) dentro de la pestaña de Ajustes; se conserva entre sesiones.
    pub last_settings_scroll: i32,
    // color: preset o acento propio (#rrggbb, vacío — preset)
    pub palette: String,
    pub accent: String,
    pub tint: f32,
    /// tema claro (papel en lugar de grafito) para el shell y todo lo que colorea recolor
    pub light: bool,
    /// Aspecto compartido de los módulos (style.json): aspire es pixelado y plain es neutro.
    pub preset: String,
    /// notch | round | square; vacío significa usar el valor del estilo.
    pub corners: String,
    /// Radio de las esquinas; -1 significa usar el valor del estilo.
    pub radius: i32,
    /// hard | soft | none; vacío — como el preset
    pub shadow: String,
    /// sus propios colores sobre los derivados del acento (claves como en palette.json)
    pub colors: std::collections::BTreeMap<String, String>,
    /// colores del último tema .yaml importado (base16/base24), guardados para reactivarlos
    pub yaml_colors: std::collections::BTreeMap<String, String>,
    /// activo: la paleta viene del tema .yaml; desactivado: sistema de color del shell (preset + acento)
    pub use_yaml: bool,

    // vista
    pub glass: f32,
    /// brillo de paneles: 0 — grafito casi negro, 1 — notablemente más claro
    pub lift: f32,
    /// densidad de tarjetas, gráficos y campos dentro de paneles
    pub inner: f32,
    /// oscurecimiento del escritorio bajo menús y ajustes
    pub dim: f32,
    pub blur_shell: bool,
    pub blur_term: bool,
    pub animations: bool,
    /// conservar el fotograma anterior y erosionarlo al cambiar la paleta o el fondo
    pub theme_wave: bool,
    /// trazar los bordes del fondo nuevo antes de revelarlo
    pub wall_outline: bool,
    /// multiplicador de duración de animaciones: 0.5 — más rápido, 2 — más lento
    pub anim_speed: f32,
    /// patrón de revelado: dither | scan | noise | wipe | blocks (aspire-px gfx::Reveal)
    pub reveal: String,
    /// grosor de celdas de revelado, 1–4
    pub reveal_grain: i32,
    /// cerrar paneles con animación (si no — de inmediato)
    pub anim_close: bool,
    /// sus propias animaciones de grupos de paneles (ANIM_GROUPS); sin clave — como siempre
    pub anims: std::collections::BTreeMap<String, Anim>,
    /// líneas de barrido sobre paneles del shell
    pub scanlines: bool,
    /// modo ligero para máquinas débiles y virtuales (lite.rs): sin desenfoque, sin animaciones de shell
    /// y MangoWM, ventanas inactivas opacas; sus propios ajustes de efectos no cambian
    pub lite: bool,
    /// foco bajo el ratón
    pub focus_follows_mouse: bool,
    /// touchpad: toque = clic, «desplazamiento natural»
    pub touchpad_tap: bool,
    pub touchpad_natural: bool,
    pub icon_theme: String,
    /// Iconos personalizados por ID del archivo .desktop.
    pub app_icons: std::collections::BTreeMap<String, String>,
    /// íconos de programas pixelados: rejilla limpia 16–30 celdas (aspire-px pixelate)
    pub icon_pixel: bool,
    /// íconos pixelados — en 4 tonos de paleta, no en sus propios colores
    pub icon_tint: bool,
    /// coloración de los iconos pixelados: vacío/acento, duo, mono o #rrggbb
    pub icon_tone: String,
    /// intensidad de la coloración de paleta (0…1)
    pub icon_mix: f32,
    /// saturación del color propio de los iconos (0…2)
    pub icon_vivid: f32,
    /// contorno de iconos pixelados: soft | dark | none
    pub icon_edge: String,
    /// tamaño de celda de iconos pixelados: 0 — automático, 1…6 — fijo
    pub icon_cell: i32,
    /// iluminar la parte superior y sombrear la inferior de los iconos
    pub icon_shade: bool,
    /// sus propios wallpapers (ruta); vacío — wallpapers pixelados de paleta
    pub wallpaper: String,
    /// Overrides de fondo por nombre de salida; valor vacío usa los píxeles de la paleta.
    pub wallpapers_by_output: std::collections::BTreeMap<String, String>,
    /// dibujar fondo yo mismo; desactivar deja capa de fondo a app de wallpaper animado externo
    pub wall_engine: bool,
    /// carpeta de selección de wallpapers (walls.rs); vacío — ~/Pictures/Wallpapers, carpeta de wallpapers actuales o ~/Pictures
    pub wall_dir: String,
    /// estado del selector de fondos entre aperturas (modo, selección y desplazamiento).
    pub wall_picker_carousel: bool,
    pub wall_picker_selection: String,
    pub wall_picker_grid_top: usize,
    /// pixelización de sus propios wallpapers: 1 — tal cual, después celdas más grandes (wall::cell)
    pub wall_pixel: i32,
    /// "fill" — llenar pantalla (recortar sobrante), "fit" — ajustar completo, campos de color de fondo
    pub wall_fit: String,
    /// colorear sus propios wallpapers: "" — tal cual, "tint" — tono de acento, "palette" — tonos de paleta con dithering
    pub wall_tone: String,
    /// oscurecimiento de wallpapers hacia fondo de tema: 0 — nada, 0.8 — casi fondo
    pub wall_dim: f32,
    /// acento (y con él toda paleta) se toma de sus propios wallpapers
    pub wall_accent: bool,
    /// esquema de paleta de wallpapers (wall.rs SCHEMES)
    pub wall_scheme: String,
    /// sus propias plantillas desactivadas (nombres de archivos en ~/.config/aspire-shell/templates)
    pub templates_off: Vec<String>,
    /// GTK 4 / libadwaita también en colores de paleta (cuando gtk activado en themeApps)
    pub theme_gtk4: bool,
    /// wallpapers los elige skwd-wall (skwd.rs): dibuja skwd-paper — los suyos se ocultan, no — dibuja la imagen el shell
    pub wall_skwd: bool,
    /// acento y tema claro/oscuro — de paleta skwd-wall
    pub wall_skwd_colors: bool,

    // barra: módulos por lados y su orden
    pub bar_left: Vec<String>,
    pub bar_center: Vec<String>,
    pub bar_right: Vec<String>,
    /// gauge | graph | number
    pub cpu_style: String,
    /// módulo temp: "full" — como CPU y memoria (etiqueta, escala o gráfico), "compact" — barra y número
    pub temp_style: String,
    /// bandeja: "icons" — iconos en barra, "arrow" — una flecha, iconos en ventana emergente
    pub tray_mode: String,
    /// iconos de bandeja en celdas en tonos de paleta, como iconos pixelados de dock y lanzador (#19)
    pub tray_pixel: bool,
    /// icono del módulo launcher: dots — cuatro cuadros (como antes), distro — logo de la distribución, aspire — la A de Aspire
    pub menu_icon: String,
    /// módulo bat se oculta de red sin carga: completa o mantiene umbral de carga (#21)
    pub bat_hide_full: bool,
    /// módulo privacidad (privacy.rs): qué de tres muestra
    pub privacy_mic: bool,
    pub privacy_cam: bool,
    pub privacy_screen: bool,
    /// programas ajenos que recolor colorea por paleta (THEME_APPS; ajustes → color → programas,
    /// instalador); aspire desactivado no se toca. Hasta 2.7 — appThemes: foot, cava, starship además de los demás
    pub theme_apps: Vec<String>,
    /// Versión de migración de las integraciones de aplicaciones.
    #[serde(default = "old_theme_apps_version")]
    pub(crate) theme_apps_version: u8,
    /// terminal para lo que abre la shell: vacío — $TERMINAL o la primera instalada
    pub default_terminal: String,
    /// navegador predeterminado (.desktop): vacío — el del sistema
    pub default_browser: String,
    /// editor predeterminado (.desktop): vacío — el del sistema
    pub default_editor: String,
    /// gestor de archivos para carpetas: aspire-files | system
    pub default_files: String,
    /// Wi-Fi backend preference: auto | iwd | networkmanager
    pub network_backend: String,
    pub clock_seconds: bool,
    pub clock_date: bool,
    pub task_width: i32,
    /// separador-módulo "sep": dots | line | blocks | gap
    pub bar_sep: String,
    /// ancho de lugar bajo separador, px
    pub bar_sep_w: i32,
    /// border | accent | dim
    pub bar_sep_color: String,
    /// espacio entre módulos, px
    pub bar_gap: i32,
    /// del borde izquierdo y derecho de barra hasta módulos extremos, px
    pub bar_pad_l: i32,
    pub bar_pad_r: i32,
    /// de módulos por lados hasta lista de ventanas (y módulos centro), px
    pub bar_mid: i32,
    /// entre botones de ventanas, px
    pub bar_task_gap: i32,
    /// versión de distribución de barra: 0 — separadores aún se ponían por grupos (se está moviendo)
    #[serde(default)]
    pub bar_v: u32,
    /// barra como placa aparte: margen desde bordes de pantalla, marco por todos lados
    pub bar_float: bool,
    /// Borde de la barra con el color de acento del tema.
    pub bar_border: bool,
    /// modo «pila»: tres placas separadas (izquierda, centro y derecha) en lugar de una barra continua
    #[serde(alias = "barIsland")]
    pub bar_pila: bool,
    /// estilo del lanzador: classic | card | style5 | power3 | power5 | bottom
    pub launcher_style: String,
    /// carpeta de imágenes para el estilo 5 del lanzador (vacío = carpeta de fondos)
    pub launcher_img_dir: String,
    /// Longitud de la barra como porcentaje de cada pantalla (altura para las barras laterales).
    pub bar_width_pc: i32,
    /// margen de barra flotante desde bordes de pantalla, px
    pub bar_margin: i32,
    /// grosor de barra, px
    pub bar_height: i32,
    /// pantallas con barra (nombres de salidas: DP-2, eDP-1); vacío — todas. Ninguna — también todas (#8)
    pub bar_outputs: Vec<String>,
    /// módulos centro: "center" — al centro de barra, "after-left" — inmediatamente después de los izquierdos
    pub bar_center_align: String,
    /// borde de pantalla con barra: "top" o "bottom"
    pub bar_pos: String,

    // pantalla de entrada (aspire-greet: login.rs las escribe en look.json)
    /// "list" — usuarios en lista, "name" — nombre lo escriben ellos (lista no se muestra)
    pub greet_users: String,
    /// wallpaper de pantalla de entrada: "desktop" — como en escritorio, "pixel" — pixelados de paleta, "plain" — color de tema
    pub greet_wall: String,
    /// densidad de velo sobre wallpaper de pantalla de entrada (0.2–0.9)
    pub greet_dim: f32,
    pub greet_clock: bool,
    pub greet_host: bool,
    /// botones de sueño, reinicio y apagado (donde logind los permite)
    pub greet_power: bool,
    /// apagar monitores de pantalla de entrada tras tantos minutos de inactividad (0 — nunca)
    pub greet_off: u32,
    pub greet_numlock: bool,

    // sistema
    pub lock_after: u32,
    /// bloquear pantalla antes de cualquier sueño: tapa, systemctl suspend, temporizador del sistema (sleep.rs)
    pub lock_sleep: bool,
    /// OSD al cambiar brillo de retroiluminación (portátil; bright.rs)
    pub osd_bright: bool,
    /// baldosas de panel de control (control.rs TILES), por orden
    pub control_tiles: Vec<String>,
    /// MangoWM tag cubes in the bar (workspaces.rs)
    pub workspaces: std::collections::BTreeMap<String, crate::workspaces::WsCfg>,
    pub screen_off_after: u32,
    pub dnd: bool,
    pub notif_timeout: u32,
    /// dónde están tarjetas de notificaciones: top-right | top-left | top | bottom-right | bottom-left | bottom
    pub notif_pos: String,
    /// dónde OSD de volumen y brillo: bottom | top | center
    pub osd_pos: String,
    /// margen de tarjetas de notificaciones desde borde de pantalla (desde barra si está en ese borde), px (#8)
    pub notif_offset: i32,
    /// margen OSD desde borde de pantalla (arriba — desde bajo de barra), px; por centro no se necesita (#8)
    pub osd_offset: i32,


    // ventanas flotantes
    pub float_media: bool,
    pub float_pip: bool,
    /// sus propios app-id separados por comas
    pub float_apps: String,
    /// programas que no ven espectadores de transmisiones (app-id separados por comas): negros en muestra de pantalla
    pub cast_hide: String,
    pub float_w: f32,
    pub float_h: f32,
    /// márgenes de ventanas: entre ventanas y desde bordes de pantalla (arriba — desde barra), px
    pub win_gap: i32,
    pub win_left: i32,
    pub win_right: i32,
    pub win_top: i32,
    pub win_bottom: i32,
    /// redondeo de esquinas de ventanas, px (0 — rectas); juegos y ventanas a pantalla completa — siempre rectas
    pub win_radius: i32,
    /// marco de ventana, px (0 — sin marco)
    pub win_border: i32,
    /// pestaña «compositor» (mangotab.rs): animaciones de ventanas MangoWM — activado, tipo (slide | fade | zoom | none), velocidad
    pub mango_anim: bool,
    pub mango_anim_kind: String,
    pub mango_anim_speed: f32,
    /// Ajustes extra de MangoWM (pestaña «compositor»): efectos, foco, layouts y entrada.
    pub mango_blur: bool,
    pub mango_blur_layer: bool,
    pub mango_shadows: bool,
    pub mango_shadow_only_floating: bool,
    pub mango_shadow_size: i32,
    pub mango_shadow_blur: i32,
    pub mango_shadow_color: String,
    pub mango_shadow_alpha: i32,
    pub mango_no_border_single: bool,
    pub mango_no_radius_single: bool,
    pub mango_smart_gaps: bool,
    pub mango_warp_cursor: bool,
    pub mango_focus_cross_monitor: bool,
    pub mango_focus_cross_tag: bool,
    pub mango_focus_on_activate: bool,
    pub mango_floating_snap: bool,
    pub mango_drag_tile: bool,
    pub mango_new_is_master: bool,
    pub mango_single_scratchpad: bool,
    pub mango_scroller_center: bool,
    pub mango_numlock: bool,
    pub mango_trackpad_dwt: bool,
    pub mango_mouse_natural: bool,
    /// MangoWM input: mouse pointer speed (-1.0 to 1.0).
    pub mango_mouse_speed: f32,
    /// MangoWM input: trackpad pointer speed (-1.0 to 1.0).
    pub mango_trackpad_speed: f32,
    /// MangoWM input: mouse and trackpad scroll displacement factor (0.1 to 10.0).
    pub mango_axis_scroll_factor: f32,
    /// Vista general y hotarea (MangoWM 0.19+).
    pub mango_hotarea: bool,
    pub mango_hotarea_size: i32,
    pub mango_hotarea_corner: i32,
    pub mango_hotarea_no_fs: bool,
    pub mango_ov_gappi: i32,
    pub mango_ov_gappo: i32,
    /// Asigna programas a espacios: «app_id=tag» separado por comas (se escribe como tags en aspire-rule.toml).
    pub app_tags: String,

    // dock
    pub dock: bool,
    /// bottom | top | left | right
    pub dock_side: String,
    /// never | smart | always
    pub dock_hide: String,
    /// pixel keeps Aspire's original dock; floating uses the rounded surface style
    pub dock_style: String,
    pub dock_size: i32,
    /// animación de iconos al pasar el ratón: grow | wave | lift | none
    pub dock_anim: String,
    /// salto de icono al iniciar
    pub dock_bounce: bool,
    pub dock_labels: bool,
    pub dock_running: bool,
    pub dock_launcher: bool,
    pub dock_trash: bool,
    pub dock_pins: Vec<String>,
    /// onda bajo el puntero: los iconos vecinos crecen al pasar el ratón
    pub dock_wave: bool,
    /// intensidad de la onda (0.0 a 1.0)
    pub dock_wave_intensity: f32,
    /// cuentas no leídas: badge sobre iconos con notificaciones pendientes
    pub dock_badge: bool,
    /// barra de progreso sobre el icono (descargas, copias…)
    pub dock_progress: bool,
    /// acciones secundarias al mantener pulsado / clic derecho
    pub dock_actions: bool,

    // cursor: aspire (pixelado en paleta) | system
    pub cursor: String,
    pub cursor_size: i32,
    /// fuente UI de programas (GTK, Qt, kitty, navegador), px en rejilla Tiny5: 0 — por pantalla, 16 | 24 | 32
    pub font_size: i32,
    // fuentes (pestaña «fuentes»): familias fontconfig, "" — por defecto
    /// shell: "" — Tiny5 (pixelado)
    pub font_shell: String,
    /// pantalla de bloqueo: "" — la fuente del shell
    pub font_lock: String,
    /// aspire-files y aspire-view: "" — como shell
    pub font_files: String,
    pub font_view: String,
    /// programas (GTK, Qt): "" — Tiny5, "sans" — sistema, de lo contrario familia
    pub font_ui: String,
    /// terminal: "" — Monocraft / Terminess, de lo contrario familia
    pub font_mono: String,
    /// tamaño de la fuente monoespaciada en pt: 0 — automático
    pub font_mono_pt: i32,
    /// tamaño para fuentes no pixeladas de programas, pt: 0 — 11
    pub font_pt: i32,
    /// navegadores de familia Firefox: menús clic derecho, listas y sugerencias en paleta
    pub browser_menus: bool,
    /// y fuente pixelada en interfaz de navegador (no en páginas)
    pub browser_font: bool,

    // widgets de escritorio
    pub widgets: Vec<Widget>,
    /// widgets sin fondo — en tono de wallpaper debajo: en lugar claro texto oscuro, en oscuro
    /// claro, y sombra dura en letras (widgets.rs)
    pub widget_contrast: bool,

    /// teclas: id de keys::BINDS → combinación ("" — desactivado); lo que no hay — por defecto
    pub binds: std::collections::BTreeMap<String, String>,
    /// propios comandos en combinaciones (spawn-sh)
    pub custom_binds: Vec<crate::keys::Custom>,
    /// distribuciones xkb separadas por comas («us,ru»); vacío — por idiomas del sistema (keys::auto_layout)
    pub kb_layout: String,
    /// cambio de distribución: opción xkb (grp:alt_shift_toggle) o vacío — sin combinación
    pub kb_switch: String,

    // juegos (games.rs): reglas de ventanas de juego y modo de juego
    pub game_fullscreen: bool,
    pub game_vrr: bool,
    /// roturas por latencia: solo en MangoWM
    pub game_tearing: bool,
    pub game_cache: bool,
    pub game_dnd: bool,
    pub game_profile: bool,
    /// PROTON_USE_NTSYNC=1, si en el kernel hay /dev/ntsync
    pub game_ntsync: bool,
    /// registrar juego en foco en gamemoded
    pub game_gamemode: bool,
    /// abrir al iniciar programas que estaban abiertos (session.rs)
    pub session_restore: bool,
    /// luz nocturna activada manualmente (wlsunset)
    pub night: bool,
    pub night_temp: i32,
    /// clima (#6): ciudad o «latitud, longitud» para Open-Meteo; vacío — no hay clima
    pub weather_city: String,
    /// "c" — °C y km/h, "f" — °F y mph
    pub weather_units: String,
    /// sus propios app-id de juegos: separados por comas, `name*` — por inicio
    pub game_apps: String,

    // servicios (agents.rs): qué de D-Bus hace el shell mismo; lo desactivado se entrega a otros programas
    /// servidor de notificaciones org.freedesktop.Notifications
    pub agent_notif: bool,
    /// bandeja (StatusNotifierWatcher)
    pub agent_tray: bool,
    /// tarjetas en pantalla de una vez y cuánto guarda el historial
    pub notif_max: u32,
    pub notif_history: u32,
    /// imágenes en notificaciones (iconos, previas de programas)
    pub notif_images: bool,
    /// notificaciones visibles en grabación y transmisiones (si no, espectadores no las ven)
    pub notif_cast: bool,
    /// portadas de música por enlaces de red (si no — solo archivos locales)
    pub media_art_net: bool,
    /// letras de lrclib.net (si no — solo del reproductor y archivos .lrc junto al track)
    pub lyrics_net: bool,
    /// cuando bluetooth se activa, reconectar dispositivos emparejados confiables (auriculares, ratones…; #36)
    pub bt_reconnect: bool,
    /// copias de seguridad automáticas de configuración: mensuales o solo manual (backups.rs)
    pub backup_schedule: String,
    pub backup_keep: u32,
    /// ecualizador de ventana emergente de música y módulo `media`: estilo de widget (bars, line…) o "off" (#13)
    pub media_viz: String,
    /// paleta del ecualizador: theme | cover | hue | mono
    pub media_viz_color: String,
    /// tamaño de celda de los visualizadores de música, px (1–4)
    pub media_viz_cell: i32,
    /// ganancia previa al dibujo del espectro (0.2–3)
    pub media_viz_sensitivity: f32,
    /// persistencia al bajar el nivel, 0 — inmediata; 0.95 — suave
    pub media_viz_smooth: f32,
    /// mantener un indicador de pico por banda
    pub media_viz_peaks: bool,
    /// reflejar los estilos de suelo bajo su línea base
    pub media_viz_reflect: bool,
    /// destellos aleatorios ligados al nivel del espectro
    pub media_viz_sparks: bool,
    /// apariencia de las portadas: sharp | cubes | circle
    pub media_cover: String,
    /// qué muestra ventana emergente de música: cover | lyrics | both | minimal (#13)
    pub media_view: String,
    /// temporizador rápido desde el lanzador ("10m tea"…)
    pub media_timer: bool,
    /// selector de color para ecualizador y popups de música
    pub media_pick_color: bool,
    /// búsqueda de portadas: off | local | youtube
    pub media_cover_search: String,
    /// sus propios nombres de dispositivos de audio: nombre PipeWire (`pactl list sinks`) → cómo mostrar
    pub audio_names: std::collections::BTreeMap<String, String>,
    /// portal: diálogo de archivos aspire-files (si no — GTK)
    pub portal_files: bool,
    /// Aspire administra mango-portals.conf en xdg-desktop-portal.
    pub manage_portals: bool,

    // actualizaciones (update.rs)
    /// comprobar sola cada update_every horas (0 — solo por botón)
    pub update_check: bool,
    pub update_every: u32,
    /// «release» usa publicaciones (etiquetas vX.Y.Z); «main» sigue cada commit de la rama.
    pub update_channel: String,
    /// Verificación de firmas: «auto» verifica si la versión instalada contiene claves;
    /// «require» rechaza versiones sin firma; «off» no verifica.
    pub update_verify: String,
    /// URL de repositorio personalizado (vacío usa el origen de instalación; funciona igual para repositorios públicos y privados).
    pub update_repo: String,
}

/// grupo de módulo — solo para traslado de ajustes antiguos (migrate_seps)
fn group(m: &str) -> i32 {
    match m {
        "launcher" => 0,
        "workspaces" | "layout" => 1,
        "tray" => 3,
        "net" | "netspeed" | "bt" | "kb" | "cpu" | "ram" | "temp" | "bat" | "profile" | "night" | "privacy" => 4,
        "vol" | "media" => 5,
        "clock" | "notif" | "settings" | "power" => 6,
        _ => 7,
    }
}

pub const ALL_MODULES: &[(&str, &str)] = &[
    ("launcher", "меню программ"),
    ("workspaces", "столы"),
    ("layout", "layout"),
    ("tasks", "окна"),
    ("media", "музыка"),
    ("tray", "трей"),
    ("net", "сеть"),
    ("netspeed", "скорость сети"),
    ("bt", "bluetooth"),
    ("kb", "раскладка"),
    ("cpu", "процессор"),
    ("ram", "память"),
    ("temp", "температура"),
    ("gpu", "видеокарта"),
    ("disk", "диск"),
    ("weather", "погода"),
    ("vol", "звук"),
    ("bright", "яркость"),
    ("bat", "батарея"),
    ("profile", "профиль питания"),
    ("night", "ночной свет"),
    ("privacy", "приватность"),
    ("clock", "часы"),
    ("notif", "уведомления"),
    ("control", "панель управления"),
    ("settings", "настройки"),
    ("power", "питание"),
    ("sep", "разделитель"),
];

/// Integraciones compatibles con el interruptor de paleta de terminales.
pub const THEME_TERMINALS: &[&str] = &["kitty", "foot", "alacritty", "ghostty", "starship", "omp"];

/// Aplicaciones externas que usan la paleta (themeApps): id, nombre y configuración que se escribe. La shell, la pantalla de inicio,
/// los bordes del compositor y las plantillas propias siempre se incluyen; el cursor usa una clave independiente.
pub const THEME_APPS: &[(&str, &str, &str)] = &[
    ("gtk", "GTK", "тема, шрифт, тёмная или светлая"),
    ("qt", "Qt и KDE", "qt6ct, kdeglobals"),
    ("kitty", "kitty", "строка include в kitty.conf"),
    ("vscode", "VS Code", "theme extension for Code, VSCodium, Cursor and Windsurf"),
    ("zed", "Zed", "generated theme selected automatically"),
    ("btop", "btop", "тема aspire"),
    ("firefox", "Firefox", "меню: userChrome.css"),
    ("mangohud", "MangoHud", "только наш конфиг"),
    ("foot", "foot", "include в foot.ini"),
    ("alacritty", "Alacritty", "aspire-shell.toml"),
    ("ghostty", "Ghostty", "themes/aspire-shell"),
    ("cava", "cava", "градиент полос"),
    ("starship", "starship", "палитра приглашения"),
    ("omp", "Oh My Posh", "динамическая палитра приглашения"),
    ("yazi", "Yazi", "tema theme.toml"),
    ("htop", "htop", "esquema ANSI Aspire"),
];
/// claves de versiones anteriores: las lee la migración (load), `config check` no las llama desconocidas
const RETIRED: &[&str] = &["appThemes", "shotDir", "shotCopy", "shotSave", "shotLoupe", "shotNotify", "shotDelay", "shotConfirm", "agentPolkit", "automount", "automountOpen", "portalCast", "stacking", "titlebars", "phoneButtons", "phoneWidget", "phoneCustom", "backupDaily", "nightForce", "nightGeo", "nightOnH", "nightOffH", "curtainStyle", "curtainCell", "automationRules"];

/// Tipos de popup de música (#13): portada con ecualizador, portada y letra, letra o modo compacto.
pub const MEDIA_VIEWS: &[(&str, &str)] = &[("cover", "обложка"), ("both", "обложка и текст"), ("lyrics", "текст"), ("minimal", "коротко")];

/// Valores en píxeles ajustables con las flechas de Ajustes: clave, mínimo, máximo e incremento.
pub const NUMS: &[(&str, i32, i32, i32)] = &[
    ("win_gap", 0, 64, 2),
    ("mango_shadow_size", 2, 48, 2),
    ("mango_shadow_blur", 0, 64, 2),
    ("mango_shadow_alpha", 10, 100, 5),
    ("mango_hotarea_size", 4, 64, 2),
    ("mango_ov_gappi", 0, 64, 2),
    ("mango_ov_gappo", 0, 128, 4),
    ("win_left", 0, 128, 2),
    ("win_right", 0, 128, 2),
    ("win_top", 0, 128, 2),
    ("win_bottom", 0, 128, 2),
    ("bar_pad_l", 0, 64, 2),
    ("bar_pad_r", 0, 64, 2),
    ("bar_gap", 0, 32, 2),
    ("bar_sep_w", 2, 32, 2),
    ("bar_mid", 0, 64, 2),
    ("bar_task_gap", 0, 16, 2),
    ("task_width", 60, 400, 10),
    ("bar_width_pc", 30, 100, 5),
    ("bar_margin", 0, 32, 2),
    ("bar_height", 24, 48, 2),
    ("win_radius", 0, 24, 2),
    ("win_border", 0, 8, 1),
    ("reveal_grain", 1, 4, 1),
    ("night_temp", 2500, 6000, 250),
    ("notif_offset", 0, 400, 2),
    ("osd_offset", 0, 400, 4),
];

impl Default for Settings {
    fn default() -> Self {
        let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        Settings {
            lang: String::new(),
            last_settings_tab: "color".into(),
            last_settings_color_page: 0,
            last_settings_scroll: 0,
            palette: "blood".into(),
            accent: String::new(),
            tint: 1.0,
            light: false,
            glass: 0.78,
            lift: 0.0,
            inner: 1.0,
            dim: 0.5,
            blur_shell: true,
            blur_term: true,
            animations: true,
            theme_wave: false,
            wall_outline: false,
            anim_speed: 1.0,
            reveal: "fade".into(),
            reveal_grain: 1,
            preset: "aspire".into(),
            corners: "square".into(),
            radius: -1,
            shadow: String::new(),
            colors: Default::default(),
            yaml_colors: Default::default(),
            use_yaml: false,
            anim_close: true,
            anims: Default::default(),
            scanlines: true,
            lite: false,
            focus_follows_mouse: true,
            touchpad_tap: true,
            touchpad_natural: true,
            icon_theme: String::new(),
            app_icons: Default::default(),
            icon_pixel: true,
            icon_tint: false,
            icon_tone: String::new(),
            icon_mix: 1.0,
            icon_vivid: 1.1,
            icon_edge: "soft".into(),
            icon_cell: 0,
            icon_shade: true,
            wallpaper: crate::wall::default_wallpaper_path().to_string_lossy().into_owned(),
            wallpapers_by_output: Default::default(),
            wall_engine: true,
            wall_dir: String::new(),
            wall_picker_carousel: false,
            wall_picker_selection: String::new(),
            wall_picker_grid_top: 0,
            wall_pixel: 1,
            wall_fit: "fill".into(),
            wall_tone: String::new(),
            wall_dim: 0.0,
            wall_accent: false,
            wall_scheme: "tonal".into(),
            templates_off: vec![],
            theme_gtk4: true,
            wall_skwd: false,
            wall_skwd_colors: true,
            bar_left: v(&["launcher", "sep", "workspaces"]),
            bar_center: v(&["tasks", "media", "sep"]),
            bar_right: v(&["tray", "sep", "net", "sep", "bt", "sep", "cpu", "ram", "bat", "profile", "sep", "vol", "bright", "sep", "clock", "sep", "control", "settings", "power"]),
            cpu_style: "gauge".into(),
            temp_style: "full".into(),
            tray_mode: "icons".into(),
            tray_pixel: false,
            menu_icon: "dots".into(),
            bat_hide_full: false,
            privacy_mic: true,
            privacy_cam: true,
            privacy_screen: true,
            theme_apps: THEME_APPS.iter().map(|a| a.0.to_string()).collect(),
            theme_apps_version: 1,
            default_terminal: String::new(),
            default_browser: String::new(),
            default_editor: String::new(),
            default_files: "aspire-files".into(),
            network_backend: "iwd".into(),
            clock_seconds: false,
            clock_date: true,
            task_width: 190,
            bar_sep: "dots".into(),
            bar_sep_w: 10,
            bar_sep_color: "border".into(),
            bar_gap: 8,
            bar_pad_l: 6,
            bar_pad_r: 6,
            bar_mid: 12,
            bar_task_gap: 4,
            bar_v: 1,
            bar_float: false,
            bar_border: true,
            bar_pila: false,
            launcher_style: "classic".into(),
            launcher_img_dir: String::new(),
            bar_width_pc: 100,
            bar_outputs: vec![],
            bar_margin: 6,
            bar_height: 32,
            bar_center_align: "center".into(),
            bar_pos: "top".into(),
            greet_users: "list".into(),
            greet_wall: "desktop".into(),
            greet_dim: 0.55,
            greet_clock: true,
            greet_host: true,
            greet_power: true,
            greet_off: 2,
            greet_numlock: true,
            lock_after: 10,
            lock_sleep: true,
            osd_bright: true,
            control_tiles: ["wifi", "bt", "dnd", "night", "mic", "theme"].map(String::from).to_vec(),
            workspaces: Default::default(),
            screen_off_after: 15,
            dnd: false,
            notif_timeout: 7,
            notif_pos: "top-right".into(),
            osd_pos: "bottom".into(),
            notif_offset: 10,
            osd_offset: 64,
            float_media: true,
            float_pip: true,
            float_apps: String::new(),
            cast_hide: String::new(),
            float_w: 0.62,
            float_h: 0.78,
            // diseño por defecto alineado con Aspire-dots: huecos interiores 4, exteriores 2, radio 0 y borde 2
            win_gap: 4,
            win_left: 2,
            win_right: 2,
            win_top: 2,
            win_bottom: 2,
            win_radius: 0,
            win_border: 2,
            mango_anim: true,
            mango_anim_kind: "slide".into(),
            mango_anim_speed: 1.0,
            mango_blur: true,
            mango_blur_layer: true,
            mango_shadows: false,
            mango_shadow_only_floating: false,
            mango_shadow_size: 10,
            mango_shadow_blur: 15,
            mango_shadow_color: "black".into(),
            mango_shadow_alpha: 60,
            mango_no_border_single: false,
            mango_no_radius_single: false,
            mango_smart_gaps: false,
            mango_warp_cursor: true,
            mango_focus_cross_monitor: false,
            mango_focus_cross_tag: false,
            mango_focus_on_activate: true,
            mango_floating_snap: true,
            mango_drag_tile: true,
            mango_new_is_master: true,
            mango_single_scratchpad: true,
            mango_scroller_center: false,
            mango_numlock: true,
            mango_trackpad_dwt: true,
            mango_mouse_natural: false,
            mango_mouse_speed: 0.0,
            mango_trackpad_speed: 0.5,
            mango_axis_scroll_factor: 1.0,
            mango_hotarea: true,
            mango_hotarea_size: 10,
            mango_hotarea_corner: 2,
            mango_hotarea_no_fs: true,
            mango_ov_gappi: 5,
            mango_ov_gappo: 30,
            app_tags: String::new(),
            dock: true,
            dock_side: "bottom".into(),
            dock_hide: "smart".into(),
            dock_style: "pixel".into(),
            dock_size: 40,
            dock_anim: "grow".into(),
            dock_bounce: true,
            dock_labels: true,
            dock_running: true,
            dock_launcher: true,
            dock_trash: true,
            dock_wave: true,
            dock_wave_intensity: 0.6,
            dock_badge: true,
            dock_progress: true,
            dock_actions: true,
            cursor: "aspire".into(),
            cursor_size: 24,
            font_size: 0,
            font_shell: String::new(),
            font_lock: String::new(),
            font_files: String::new(),
            font_view: String::new(),
            font_ui: String::new(),
            font_mono: String::new(),
            font_mono_pt: 0,
            font_pt: 0,
            browser_menus: true,
            browser_font: false,
            dock_pins: ["aspire-files", "kitty", "librewolf", "firefox", "chromium", "org.telegram.desktop", "steam", "aspire-view"].iter().map(|s| s.to_string()).collect(),
            widgets: Vec::new(),
            widget_contrast: true,
            binds: Default::default(),
            custom_binds: vec![],
            kb_layout: String::new(),
            kb_switch: "grp:alt_shift_toggle".into(),
            game_fullscreen: true,
            game_vrr: true,
            game_tearing: false,
            game_cache: true,
            game_dnd: true,
            game_profile: true,
            game_ntsync: true,
            game_gamemode: true,
            session_restore: false,
            night: false,
            night_temp: 4000,
            weather_city: String::new(),
            weather_units: "c".into(),
            game_apps: String::new(),
            agent_notif: true,
            agent_tray: true,
            notif_max: 4,
            notif_history: 50,
            notif_images: true,
            notif_cast: false,
            media_art_net: true,
            lyrics_net: true,
            bt_reconnect: true,
            backup_schedule: "monthly".into(),
            backup_keep: 7,
            media_viz: "bars".into(),
            media_viz_color: "cover".into(),
            media_viz_cell: 1,
            media_viz_sensitivity: 1.0,
            media_viz_smooth: 0.6,
            media_viz_peaks: true,
            media_viz_reflect: true,
            media_viz_sparks: true,
            media_cover: "sharp".into(),
            media_view: "cover".into(),
            media_timer: true,
            media_pick_color: true,
            media_cover_search: "local".into(),
            audio_names: Default::default(),
            portal_files: true,
            manage_portals: true,
            update_check: true,
            update_every: 6,
            update_channel: "release".into(),
            update_verify: "auto".into(),
            update_repo: String::new(),
        }
    }
}

impl Settings {
    pub fn theme_enabled(&self, app: &str) -> bool {
        self.theme_apps.iter().any(|a| a == app)
    }

    pub fn all_terminal_themes_enabled(&self) -> bool {
        THEME_TERMINALS.iter().all(|id| self.theme_enabled(id))
    }

    pub fn set_theme_app(&mut self, app: &str, enabled: bool) {
        if enabled && !self.theme_enabled(app) {
            self.theme_apps.push(app.to_owned());
        } else if !enabled {
            self.theme_apps.retain(|a| a != app);
        }
    }

    /// Lee los ajustes del disco. None indica que el archivo falta, no se puede leer o contiene JSON inválido
    /// (para recarga en caliente: un error de sintaxis en el editor no restablece los ajustes predeterminados).
    pub fn try_load() -> Option<Settings> {
        let p = settings_path();
        let t = std::fs::read_to_string(&p).ok()?;
        serde_json::from_str::<serde_json::Value>(&t).ok().filter(|v| v.is_object())?;
        Some(Self::from_text(&t))
    }

    fn from_text(t: &str) -> Settings {
        let mut s = Settings::lenient(t);
        s.migrate(t);
        s.migrate_backup_schedule(t);
        s.migrate_night_light(t);
        s.migrate_theme_apps(t);
        s.migrate_seps();
        if s.wallpaper.is_empty() {
            s.wallpaper = crate::wall::default_wallpaper_path().to_string_lossy().into_owned();
        }
        let has_wall_engine = serde_json::from_str::<serde_json::Value>(t).ok().is_some_and(|v| v.get("wallEngine").is_some());
        if !has_wall_engine && !s.wallpaper.is_empty() {
            s.wall_engine = true;
        }
        // Migra el preset Yami antiguo y su dithering predeterminado al efecto de aparición suave de Aspire.
        if s.preset == "yami" {
            s.preset = "aspire".into();
            if s.reveal == "dither" {
                s.reveal = "fade".into();
            }
        }
        // Yami/Bibata cursor names migrate to the generated Aspire cursor.
        let legacy_yami_cursor = s.cursor.strip_prefix("yami-").map(|rest| rest.strip_suffix("-l").unwrap_or(rest)).is_some_and(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
        if s.cursor == "bibata" || s.cursor == "yami" || legacy_yami_cursor {
            s.cursor = "aspire".into();
        }
        // El widget de agentes ya no existe.
        s.widgets.retain(|w| w.kind != "agent");
        s.sanitize();
        s
    }

    pub fn load() -> Settings {
        let p = settings_path();
        match std::fs::read_to_string(&p) {
            Ok(t) => Self::from_text(&t),
            Err(_) => Settings::default(),
        }
    }

    /// Las cadenas del archivo (edición manual, `aspire-shell import` o tema externo) pueden terminar en la configuración del compositor,
    /// Kitty, GTK o Qt. Los nombres se filtran para eliminar controles, comillas y separadores (un salto de línea en el nombre de una fuente
    /// podría inyectar una orden en kitty.conf); el acento solo acepta el formato #rrggbb.
    pub fn sanitize(&mut self) {
        let name = |s: &mut String| {
            s.retain(|c| !c.is_control() && !"\"\\'`$;,{}<>|&#=".contains(c));
            if s.chars().count() > 64 {
                *s = s.chars().take(64).collect();
            }
        };
        let font_name = |s: &mut String| {
            let raw = s.trim();
            let (family, style) = raw.split_once(":style=").unwrap_or((raw, ""));
            let clean = |part: &str| part.chars().filter(|c| !c.is_control() && "\"\\'`$;,{}<>|&#=:".find(*c).is_none()).collect::<String>().trim().to_string();
            let family = clean(family);
            let style = clean(style);
            *s = if style.is_empty() { family } else { format!("{family}:style={style}") };
            if s.chars().count() > 64 {
                *s = s.chars().take(64).collect();
            }
        };
        for f in [&mut self.font_shell, &mut self.font_lock, &mut self.font_files, &mut self.font_view, &mut self.font_ui, &mut self.font_mono] {
            font_name(f);
        }
        for f in [&mut self.icon_theme, &mut self.cursor] {
            name(f);
        }
        self.lang = aspire_px::i18n::normalize(&self.lang).into();
        if crate::settings::find(&self.last_settings_tab).is_none() {
            self.last_settings_tab = "color".into();
        }
        self.last_settings_color_page = self.last_settings_color_page.min(2);
        self.wall_picker_grid_top = self.wall_picker_grid_top.min(100_000);
        if self.wall_picker_selection.len() > 4096 || self.wall_picker_selection.chars().any(char::is_control) {
            self.wall_picker_selection.clear();
        }
        self.app_icons.retain(|id, icon| {
            !id.is_empty()
                && id.len() <= 256
                && !id.chars().any(char::is_control)
                && !icon.is_empty()
                && icon.len() <= 4096
                && !icon.chars().any(char::is_control)
                && !icon.contains("..")
                && (!icon.contains('/') || icon.starts_with('/'))
        });
        // Baldosas del centro de control: solo conocidas, sin duplicados y limitadas a una fila.
        let mut seen = std::collections::HashSet::new();
        self.control_tiles.retain(|k| crate::control::TILES.iter().any(|t| t.0 == k) && seen.insert(k.clone()));
        self.control_tiles.truncate(crate::control::MAX);
        // MangoWM is the only supported compositor; discard obsolete adapter settings.
        self.workspaces.retain(|k, _| k == "mango");
        for c in self.workspaces.values_mut() {
            c.sanitize();
        }
        if !self.accent.is_empty() && crate::theme::parse_hex(&self.accent).is_none() {
            self.accent.clear();
        }
        // app-id: permite caracteres válidos y separadores de listas.
        let ids = |s: &mut String| s.retain(|c| c.is_alphanumeric() || "._-*!+, ".contains(c));
        ids(&mut self.float_apps);
        ids(&mut self.cast_hide);
        ids(&mut self.game_apps);
        self.kb_switch.retain(|c| c.is_ascii_alphanumeric() || "_:,()-".contains(c));
        for o in self.bar_outputs.iter_mut() {
            o.retain(|c| c.is_ascii_alphanumeric() || "_.-".contains(c));
            o.truncate(32);
        }
        self.bar_outputs.retain(|o| !o.is_empty());
        self.weather_city.retain(|c| !c.is_control());
        self.weather_city = self.weather_city.chars().take(64).collect::<String>().trim().to_string();
        if self.weather_units != "f" {
            self.weather_units = "c".into();
        }
        // Widgets de script: solo nombres de archivo del directorio de módulos, como los módulos de barra `x:`; elimina ID duplicados.
        let mut wids = std::collections::HashSet::new();
        self.widgets.retain(|w| w.id > 0 && wids.insert(w.id) && w.kind != "phone");
        self.widgets.truncate(32);
        for w in self.widgets.iter_mut().filter(|w| w.kind == "script") {
            if !crate::plugins::name_ok(&w.source) {
                w.source.clear();
            }
        }
        self.bar_outputs.dedup();
        self.bar_outputs.truncate(16);
        self.cursor_size = self.cursor_size.clamp(16, 96);
        if !matches!(self.icon_tone.as_str(), "" | "duo" | "mono") && crate::theme::parse_hex(&self.icon_tone).is_none() {
            self.icon_tone.clear();
        }
        if !matches!(self.icon_edge.as_str(), "soft" | "dark" | "none") {
            self.icon_edge = "soft".into();
        }
        self.icon_cell = self.icon_cell.clamp(0, 6);
        self.icon_mix = if self.icon_mix.is_finite() { self.icon_mix.clamp(0.0, 1.0) } else { 1.0 };
        self.icon_vivid = if self.icon_vivid.is_finite() { self.icon_vivid.clamp(0.0, 2.0) } else { 1.1 };
        self.dock_size = self.dock_size.clamp(24, 96);
        self.dock_wave_intensity = if self.dock_wave_intensity.is_finite() { self.dock_wave_intensity.clamp(0.0, 1.0) } else { 0.6 };
        if !matches!(self.dock_style.as_str(), "pixel" | "floating") {
            self.dock_style = "pixel".into();
        }
        self.bar_height = self.bar_height.clamp(24, 48);
        self.lock_after = self.lock_after.min(1440);
        self.screen_off_after = self.screen_off_after.min(1440);
        self.notif_timeout = self.notif_timeout.clamp(2, 600);
        self.notif_max = self.notif_max.clamp(1, 20);
        self.notif_history = self.notif_history.clamp(10, 500);
        self.backup_keep = self.backup_keep.clamp(1, 100);
        if !matches!(self.backup_schedule.as_str(), "monthly" | "manual") {
            self.backup_schedule = "monthly".into();
        }
        self.update_every = self.update_every.clamp(1, 168);
        self.wall_pixel = self.wall_pixel.clamp(1, 64);
        let fin = |v: f32, d: f32, lo: f32, hi: f32| if v.is_finite() { v.clamp(lo, hi) } else { d };
        // Igual que el control deslizante: por debajo de 0.15 los paneles casi no se ven y sus sombras y desenfoque parecen bordes rotos (#8).
        self.glass = fin(self.glass, 0.78, 0.15, 1.0);
        self.tint = fin(self.tint, 1.0, 0.0, 1.5);
        self.lift = fin(self.lift, 0.0, 0.0, 1.0);
        self.inner = fin(self.inner, 0.0, 0.0, 1.0);
        self.dim = fin(self.dim, 0.55, 0.0, 1.0);
        self.anim_speed = fin(self.anim_speed, 1.0, 0.25, 3.0);
        self.float_w = fin(self.float_w, 0.65, 0.2, 0.98);
        self.float_h = fin(self.float_h, 0.75, 0.2, 0.98);
        self.wall_dim = fin(self.wall_dim, 0.0, 0.0, 0.9);
        self.font_mono_pt = self.font_mono_pt.clamp(0, 48);
        self.font_pt = self.font_pt.clamp(0, 48);
        self.binds.retain(|id, k| id != "stacking" && (k.is_empty() || crate::keys::key_ok(k)));
        self.custom_binds.retain(|c| c.key.is_empty() || crate::keys::key_ok(&c.key));
        // Módulos de script: solo nombres de archivo de ~/.config/aspire-shell/scripts; se eliminó «rec» (repetición).
        for l in [&mut self.bar_left, &mut self.bar_center, &mut self.bar_right] {
            l.retain(|m| m != "phone" && m != "rec" && m != "mode" && m.strip_prefix("x:").is_none_or(crate::plugins::name_ok));
        }
        if self.bar_center_align != "after-left" {
            self.bar_center_align = "center".into();
        }
        if !crate::bar::EDGES.iter().any(|(k, _)| *k == self.bar_pos) {
            self.bar_pos = "top".into();
        }
        if self.temp_style != "compact" {
            self.temp_style = "full".into();
        }
        self.theme_apps.retain(|a| THEME_APPS.iter().any(|t| t.0 == a));
        self.theme_apps.sort_by_key(|a| THEME_APPS.iter().position(|t| t.0 == a));
        self.theme_apps.dedup();
        // programas predeterminados: solo valores conocidos o nombres seguros
        if !matches!(self.default_files.as_str(), "aspire-files" | "system") {
            self.default_files = "aspire-files".into();
        }
        self.default_terminal.retain(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
        self.default_browser.retain(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        self.default_editor.retain(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
        if !matches!(self.network_backend.as_str(), "auto" | "iwd" | "networkmanager") {
            self.network_backend = "auto".into();
        }
        if !matches!(self.launcher_style.as_str(), "classic" | "card" | "style5" | "power3" | "power5" | "bottom") {
            self.launcher_style = "classic".into();
        }
        self.mango_mouse_speed = if self.mango_mouse_speed.is_finite() { self.mango_mouse_speed.clamp(-1.0, 1.0) } else { 0.0 };
        self.mango_trackpad_speed = if self.mango_trackpad_speed.is_finite() { self.mango_trackpad_speed.clamp(-1.0, 1.0) } else { 0.5 };
        self.mango_axis_scroll_factor = if self.mango_axis_scroll_factor.is_finite() { self.mango_axis_scroll_factor.clamp(0.1, 10.0) } else { 1.0 };
        if self.tray_mode != "arrow" {
            self.tray_mode = "icons".into();
        }
        if !matches!(self.menu_icon.as_str(), "dots" | "distro" | "aspire") {
            self.menu_icon = "dots".into();
        }
        if self.media_viz != "off" && !crate::widgets::VIZ_STYLES.iter().any(|(k, _)| *k == self.media_viz) {
            self.media_viz = "bars".into();
        }
        if !crate::widgets::VIZ_COLORS.iter().any(|(k, _)| *k == self.media_viz_color) {
            self.media_viz_color = "theme".into();
        }
        self.media_viz_cell = self.media_viz_cell.clamp(1, 4);
        self.media_viz_sensitivity = if self.media_viz_sensitivity.is_finite() { self.media_viz_sensitivity.clamp(0.2, 3.0) } else { 1.0 };
        self.media_viz_smooth = if self.media_viz_smooth.is_finite() { self.media_viz_smooth.clamp(0.0, 0.95) } else { 0.6 };
        if !crate::widgets::MEDIA_COVERS.iter().any(|(id, _)| *id == self.media_cover) {
            self.media_cover = "sharp".into();
        }
        if !MEDIA_VIEWS.iter().any(|(k, _)| *k == self.media_view) {
            self.media_view = "cover".into();
        }
        if !matches!(self.media_cover_search.as_str(), "off" | "local" | "youtube") {
            self.media_cover_search = "local".into();
        }
        if !crate::notif::POS.iter().any(|(k, _)| *k == self.notif_pos) {
            self.notif_pos = "top-right".into();
        }
        if !crate::notif::OSD_POS.iter().any(|(k, _)| *k == self.osd_pos) {
            self.osd_pos = "bottom".into();
        }
        if !crate::wall::SCHEMES.iter().any(|x| x.0 == self.wall_scheme) {
            self.wall_scheme = "tonal".into();
        }
        if self.use_yaml {
            self.wall_accent = false;
        }
        self.sync_yaml_colors();
        // Animaciones: solo grupos y patrones conocidos, con una duración dentro de límites razonables.
        self.anims.retain(|k, _| ANIM_GROUPS.iter().any(|g| g.0 == k));
        for a in self.anims.values_mut() {
            for v in [&mut a.open, &mut a.close] {
                if !REVEALS.contains(&v.as_str()) {
                    v.clear();
                }
            }
            a.speed = if a.speed.is_finite() { a.speed.clamp(0.25, 3.0) } else { 1.0 };
        }
    }

    /// La paleta pasa al sistema del shell: fuera los colores del tema .yaml
    /// (con clear_all también cualquier override de colores guardados: manda el control pulsado,
    /// si no, preset/acento/fondo no se ven porque la paleta anterior los tapa)
    pub fn leave_yaml(&mut self, clear_all: bool) {
        if self.use_yaml {
            self.use_yaml = false;
            let keys: Vec<String> = self.yaml_colors.keys().cloned().collect();
            for k in keys {
                self.colors.remove(&k);
            }
        } else {
            self.sync_yaml_colors();
        }
        if clear_all {
            self.colors.clear();
        }
    }

    /// Keep active YAML colors authoritative; remove their stale copies when the system palette is selected.
    pub fn sync_yaml_colors(&mut self) {
        if self.use_yaml {
            for (key, value) in &self.yaml_colors {
                if self.colors.get(key).is_none_or(|current| !current.eq_ignore_ascii_case(value)) {
                    self.colors.insert(key.clone(), value.clone());
                }
            }
            return;
        }
        let yaml = &self.yaml_colors;
        self.colors.retain(|key, color| yaml.get(key).is_none_or(|value| !color.eq_ignore_ascii_case(value)));
    }

    /// Aplica un tema YAML y quita los colores que solo existían en el YAML anterior.
    pub fn apply_yaml_colors(&mut self, colors: &std::collections::BTreeMap<String, String>) {
        for (key, previous) in &self.yaml_colors {
            if !colors.contains_key(key)
                && self.colors.get(key).is_some_and(|current| current.eq_ignore_ascii_case(previous))
            {
                self.colors.remove(key);
            }
        }
        self.colors.extend(colors.iter().map(|(key, value)| (key.clone(), value.clone())));
        self.yaml_colors = colors.clone();
        self.use_yaml = true;
        self.wall_accent = false;
        if let Some(accent) = colors.get("accent") {
            self.accent = accent.clone();
        }
    }

    /// Devuelve la animación del grupo, propia o la predeterminada.
    pub fn anim_of(&self, g: &str) -> Anim {
        self.anims.get(g).cloned().unwrap_or_default()
    }

    /// Devuelve el patrón de apertura o cierre del grupo: el suyo o el general `reveal`.
    pub fn reveal_for(&self, g: &str, closing: bool) -> &str {
        let a = self.anims.get(g);
        let own = a.map(|a| if closing { &a.close } else { &a.open }).filter(|v| !v.is_empty());
        own.map(|v| v.as_str()).unwrap_or(&self.reveal)
    }

    /// Duración de apertura del grupo en milisegundos: velocidad general × velocidad propia.
    pub fn anim_ms(&self, g: &str) -> f32 {
        let base = ANIM_GROUPS.iter().find(|x| x.0 == g).map_or(230.0, |x| x.3);
        base * self.anim_speed.max(0.1) * self.anims.get(g).map_or(1.0, |a| a.speed)
    }

    /// Analiza los ajustes de forma tolerante: un valor inválido usa el valor predeterminado de esa clave, sin descartar el archivo
    /// completo (al editar a mano, un error en una clave no debe restablecer todo).
    pub fn lenient(text: &str) -> Settings {
        // Usa siempre Value: analizar Settings directamente desde texto añadiría ~100 KB al binario (un segundo visitor de serde
        // para ~200 campos) a cambio de ahorrar microsegundos al leer un archivo de pocos KB.
        let Some(user) = serde_json::from_str::<serde_json::Value>(text).ok().and_then(|v| if let serde_json::Value::Object(m) = v { Some(m) } else { None }) else {
            eprintln!("aspire-shell: {} is not JSON, defaults used", settings_path().display());
            return Settings::default();
        };
        if let Ok(s) = serde_json::from_value::<Settings>(serde_json::Value::Object(user.clone())) {
            return s;
        }
        let (bad, _) = Settings::problems(&user);
        let mut v = serde_json::Map::new();
        for (k, x) in user {
            if !bad.contains(&k) {
                v.insert(k, x);
            }
        }
        for k in &bad {
            eprintln!("aspire-shell: bad value for {k} in the settings, default used");
        }
        serde_json::from_value(serde_json::Value::Object(v)).unwrap_or_default()
    }

    /// Devuelve las claves con valores inválidos y las claves desconocidas del archivo.
    pub fn problems(user: &serde_json::Map<String, serde_json::Value>) -> (Vec<String>, Vec<String>) {
        let base = serde_json::to_value(Settings::default()).unwrap_or_default();
        let known = base.as_object().cloned().unwrap_or_default();
        let (mut bad, mut unknown) = (vec![], vec![]);
        for (k, x) in user {
            // barIsland fue el nombre anterior del modo pila: se acepta al leer, se guarda como barPila
            let name = if k == "barIsland" { "barPila" } else { k.as_str() };
            if !known.contains_key(name) {
                if !RETIRED.contains(&k.as_str()) && k != "barIsland" {
                    unknown.push(k.clone());
                }
                continue;
            }
            let mut one = base.clone();
            one[name] = x.clone();
            if serde_json::from_value::<Settings>(one).is_err() {
                bad.push(k.clone());
            }
        }
        (bad, unknown)
    }

    /// Devuelve un valor numérico dentro de los límites de NUMS; el JSON se puede editar manualmente con cualquier valor.
    pub fn num(&self, k: &str) -> i32 {
        let v = match k {
            "bar_pad_l" => self.bar_pad_l,
            "bar_pad_r" => self.bar_pad_r,
            "bar_gap" => self.bar_gap,
            "bar_sep_w" => self.bar_sep_w,
            "bar_mid" => self.bar_mid,
            "bar_task_gap" => self.bar_task_gap,
            "task_width" => self.task_width,
            "reveal_grain" => self.reveal_grain,
            "night_temp" => self.night_temp,
            "win_gap" => self.win_gap,
            "mango_shadow_size" => self.mango_shadow_size,
            "mango_shadow_blur" => self.mango_shadow_blur,
            "mango_shadow_alpha" => self.mango_shadow_alpha,
            "mango_hotarea_size" => self.mango_hotarea_size,
            "mango_ov_gappi" => self.mango_ov_gappi,
            "mango_ov_gappo" => self.mango_ov_gappo,
            "win_left" => self.win_left,
            "win_right" => self.win_right,
            "win_top" => self.win_top,
            "win_bottom" => self.win_bottom,
            "bar_width_pc" => self.bar_width_pc,
            "bar_margin" => self.bar_margin,
            "bar_height" => self.bar_height,
            "win_radius" => self.win_radius,
            "win_border" => self.win_border,
            "notif_offset" => self.notif_offset,
            "osd_offset" => self.osd_offset,
            _ => 0,
        };
        NUMS.iter().find(|n| n.0 == k).map(|n| v.clamp(n.1, n.2)).unwrap_or(v)
    }

    /// Ajusta el valor con una flecha o la rueda; `d` es un incremento de ±1.
    pub fn step_num(&mut self, k: &str, d: i32) {
        let Some(&(_, lo, hi, step)) = NUMS.iter().find(|n| n.0 == k) else { return };
        let v = (self.num(k) + d * step).clamp(lo, hi);
        match k {
            "bar_pad_l" => self.bar_pad_l = v,
            "bar_pad_r" => self.bar_pad_r = v,
            "bar_gap" => self.bar_gap = v,
            "bar_sep_w" => self.bar_sep_w = v,
            "bar_mid" => self.bar_mid = v,
            "bar_task_gap" => self.bar_task_gap = v,
            "task_width" => self.task_width = v,
            "reveal_grain" => self.reveal_grain = v,
            "night_temp" => self.night_temp = v,
            "win_gap" => self.win_gap = v,
            "mango_shadow_size" => self.mango_shadow_size = v,
            "mango_shadow_blur" => self.mango_shadow_blur = v,
            "mango_shadow_alpha" => self.mango_shadow_alpha = v,
            "mango_hotarea_size" => self.mango_hotarea_size = v,
            "mango_ov_gappi" => self.mango_ov_gappi = v,
            "mango_ov_gappo" => self.mango_ov_gappo = v,
            "win_left" => self.win_left = v,
            "win_right" => self.win_right = v,
            "win_top" => self.win_top = v,
            "win_bottom" => self.win_bottom = v,
            "bar_width_pc" => self.bar_width_pc = v,
            "bar_margin" => self.bar_margin = v,
            "bar_height" => self.bar_height = v,
            "win_radius" => self.win_radius = v,
            "win_border" => self.win_border = v,
            "notif_offset" => self.notif_offset = v,
            "osd_offset" => self.osd_offset = v,
            _ => {}
        }
    }

    /// Indica si el módulo `m` está en la barra, en cualquiera de sus lados.
    pub fn on_bar(&self, m: &str) -> bool {
        self.bar_left.iter().chain(&self.bar_center).chain(&self.bar_right).any(|x| x == m)
    }

    /// Indica si el reproductor está visible sin el popup de sonido: módulo `media` en la barra o widget de música.
    pub fn media_placed(&self) -> bool {
        self.on_bar("media") || self.widgets.iter().any(|w| w.on && matches!(w.kind.as_str(), "media" | "poster" | "strip" | "scene"))
    }

    /// Indica si el ecualizador se dibuja fuera de los popups: en la barra, el widget de música o el espectro independiente.
    pub fn viz_placed(&self) -> bool {
        (self.on_bar("media") && self.media_viz != "off") || self.widgets.iter().any(|w| w.on && matches!(w.kind.as_str(), "media" | "viz" | "poster" | "strip" | "scene"))
    }

    /// Devuelve los módulos de una zona de la barra: 0 izquierda, 1 centro y 2 derecha.
    pub fn side_mut(&mut self, i: usize) -> &mut Vec<String> {
        match i {
            0 => &mut self.bar_left,
            1 => &mut self.bar_center,
            _ => &mut self.bar_right,
        }
    }

    /// Antes la barra añadía separadores entre grupos automáticamente; ahora se representan con el módulo «sep».
    fn migrate_seps(&mut self) {
        if self.bar_v >= 1 {
            return;
        }
        self.bar_v = 1;
        if self.bar_left.iter().chain(&self.bar_right).any(|m| m == "sep") {
            return;
        }
        for l in [&mut self.bar_left, &mut self.bar_right] {
            let mut out: Vec<String> = vec![];
            for m in l.drain(..) {
                if out.last().map(|p| group(p) != group(&m)).unwrap_or(false) {
                    out.push("sep".into());
                }
                out.push(m);
            }
            *l = out;
        }
    }

    /// Migra el formato antiguo: clockOn/clockX… a la lista de widgets, solo cuando existen claves antiguas.
    /// Los archivos del instalador (paleta e idioma) y los editados a mano también pueden carecer de `widgets`; sin comprobar las claves,
    /// barRight se reemplazaría por la lista antigua, que no incluye batería, perfil ni separadores.
    /// Migra appThemes (hasta 2.6 añadía foot, cava y starship a los permanentes) a themeApps, que enumera todas las aplicaciones a recolorear.
    fn migrate_theme_apps(&mut self, raw: &str) {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        if let Some(old) = v.get("themeApps").and_then(|x| x.as_array()) {
            if self.theme_apps_version == 0 {
                let had_all_previous = THEME_APPS.iter().filter(|(id, _, _)| !matches!(*id, "vscode" | "zed" | "yazi" | "htop" | "omp")).all(|(id, _, _)| old.iter().any(|x| x.as_str() == Some(id)));
                if had_all_previous {
                    for app in ["vscode", "zed", "yazi", "htop", "omp"] {
                        if !self.theme_apps.iter().any(|enabled| enabled == app) {
                            self.theme_apps.push(app.into());
                        }
                    }
                }
                self.theme_apps_version = 1;
            }
            self.theme_apps.retain(|app| app != "rio");
            self.theme_apps.retain(|app| app != "nvim");
            return;
        }
        if v.get("themeApps").is_some() {
            return;
        }
        let Some(old) = v.get("appThemes").and_then(|x| x.as_array()) else { return };
        let had = |id: &str| old.iter().any(|x| x.as_str() == Some(id));
        self.theme_apps = THEME_APPS.iter().map(|a| a.0).filter(|id| !matches!(*id, "foot" | "cava" | "starship") || had(id)).map(String::from).collect();
        self.theme_apps_version = 1;
    }

    fn migrate(&mut self, raw: &str) {
        const MODS: &[(&str, &str)] = &[("tray", "barTray"), ("net", "barNet"), ("kb", "barKb"), ("cpu", "barCpu"), ("ram", "barRam"), ("vol", "barVol"), ("clock", "barClock")];
        let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        let old = ["clockOn", "clockX", "clockY", "barTasks"].iter().chain(MODS.iter().map(|(_, k)| k)).any(|k| v.get(*k).is_some());
        if v.get("widgets").is_some() || !old {
            return;
        }
        let num = |k: &str| v.get(k).and_then(|x| x.as_f64()).map(|x| x as i32);
        let flag = |k: &str| v.get(k).and_then(|x| x.as_bool());
        let mut ws = vec![];
        let mut c = Widget::new(1, "clock");
        c.on = flag("clockOn").unwrap_or(true);
        c.x = num("clockX").unwrap_or(48);
        c.y = num("clockY").unwrap_or(72);
        ws.push(c);
        self.widgets = ws;
        let mut right = vec![];
        for &(m, k) in MODS {
            if flag(k).unwrap_or(true) {
                right.push(m.to_string());
            }
        }
        right.push("settings".into());
        right.push("power".into());
        self.bar_right = right;
        if flag("barTasks") == Some(false) {
            self.bar_center.clear();
        }
    }

    fn migrate_backup_schedule(&mut self, raw: &str) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        if value.get("backupSchedule").is_some() {
            return;
        }
        if let Some(daily) = value.get("backupDaily").and_then(serde_json::Value::as_bool) {
            self.backup_schedule = if daily { "monthly" } else { "manual" }.into();
        }
    }

    fn migrate_night_light(&mut self, raw: &str) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(raw) else { return };
        let has_schedule = ["nightGeo", "nightOnH", "nightOffH", "nightForce"].iter().any(|key| value.get(key).is_some());
        if has_schedule {
            self.night = value.get("night").and_then(serde_json::Value::as_bool).unwrap_or(false)
                && value.get("nightForce").and_then(serde_json::Value::as_bool).unwrap_or(false);
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default() + "\n"
    }

    pub fn save_preserving_unknown(&self) -> std::io::Result<()> {
        let current = serde_json::to_value(self).map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))?;
        let old = std::fs::read_to_string(settings_path()).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let merged = preserve_unknown(current, old);
        let text = serde_json::to_string_pretty(&merged).map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))? + "\n";
        write_atomic(&settings_path(), &text)
    }

    /// Genera los ajustes de apariencia compartidos por todos los módulos (~/.config/aspire-shell/style.json); aspire_px::look lee las mismas claves.
    /// Solo incluye las opciones definidas; si se omiten, prevalece el preset.
    pub fn style_value(&self) -> serde_json::Value {
        const KEYS: [&str; 28] = [
            "preset", "palette", "accent", "tint", "glass", "lift", "inner", "light", "lang", "reveal", "revealGrain", "animations", "animSpeed", "lite", "iconTheme", "blurShell", "iconPixel", "iconTint",
            "iconTone", "iconMix", "iconVivid", "iconEdge", "iconCell", "iconShade", "fontShell", "fontLock", "fontFiles", "fontView",
        ];
        let all = serde_json::to_value(self).unwrap_or_default();
        let mut o = serde_json::Map::new();
        for k in KEYS {
            if let Some(v) = all.get(k) {
                o.insert(k.to_string(), v.clone());
            }
        }
        if !self.corners.is_empty() {
            o.insert("corners".into(), self.corners.clone().into());
        }
        if !self.shadow.is_empty() {
            o.insert("shadow".into(), self.shadow.clone().into());
        }
        if self.radius >= 0 {
            o.insert("radius".into(), self.radius.into());
        }
        if !self.colors.is_empty() {
            o.insert("colors".into(), serde_json::to_value(&self.colors).unwrap_or_default());
        }
        serde_json::Value::Object(o)
    }

    /// El preset también determina las esquinas: el neutro usa paneles y ventanas MangoWM redondeados;
    /// Aspire usa las esquinas propias de su estilo. De lo contrario, un valor guardado de «cuadradas» prevalecería sobre el preset neutro.
    pub fn apply_preset(&mut self, plain: bool) {
        self.preset = if plain { "plain" } else { "aspire" }.into();
        self.corners = if plain { "round".into() } else { String::new() };
        if plain {
            // El estilo neutro redondea la shell, las ventanas de MangoWM y la barra: un 0 guardado
            // (cuadrado) no debe tapar el redondeo del estilo; un valor puesto a mano se respeta.
            if self.radius == 0 {
                self.radius = -1;
            }
            if self.win_radius == 0 {
                self.win_radius = 8;
            }
        }
        self.icon_pixel = !plain;
        self.glass = if plain { 1.0 } else { 0.55 };
    }

    /// Devuelve la fuente de la shell; en el preset neutro, una selección vacía usa la fuente del sistema en vez de Tiny5.
    pub fn font_family(&self) -> String {
        if self.font_shell.is_empty() && self.preset == "plain" {
            "sans".into()
        } else {
            self.font_shell.clone()
        }
    }

    pub fn lock_font_family(&self) -> String {
        if self.font_lock.is_empty() { self.font_family() } else { self.font_lock.clone() }
    }

    pub fn accent_rgb(&self) -> u32 {
        if let Some(h) = crate::theme::parse_hex(&self.accent) {
            return h;
        }
        crate::theme::PRESETS.iter().find(|p| p.id == self.palette).unwrap_or(&crate::theme::PRESETS[0]).accent
    }

    pub fn next_widget_id(&self) -> u32 {
        self.widgets.iter().map(|w| w.id).max().unwrap_or(0) + 1
    }

    pub fn widget_mut(&mut self, id: u32) -> Option<&mut Widget> {
        self.widgets.iter_mut().find(|w| w.id == id)
    }

    /// Indica si las animaciones están activas de verdad; el modo ligero también las desactiva.
    pub fn anim(&self) -> bool {
        self.animations && !self.lite
    }
    /// Indica si el desenfoque está activo bajo los paneles y terminales; el modo ligero lo desactiva.
    pub fn blur_on(&self) -> bool {
        self.blur_shell && !self.lite
    }
}

fn preserve_unknown(current: serde_json::Value, old: serde_json::Value) -> serde_json::Value {
    let mut current = match current {
        serde_json::Value::Object(current) => current,
        other => return other,
    };
    let old = match old {
        serde_json::Value::Object(old) => old,
        _ => return serde_json::Value::Object(current),
    };
    for (key, value) in old {
        let name = if key == "barIsland" { "barPila" } else { key.as_str() };
        if !current.contains_key(name) && !RETIRED.contains(&key.as_str()) && key != "barIsland" {
            current.insert(key.clone(), value.clone());
        }
    }
    serde_json::Value::Object(current)
}

#[cfg(test)]
mod tests {
    use super::{Settings, Widget};

    fn load(raw: &str) -> Settings {
        let mut s = Settings::lenient(raw);
        s.migrate(raw);
        s.migrate_seps();
        s
    }

    #[test]
    fn outside_release_preserves_unknown_settings_and_drops_retired_keys() {
        let current = serde_json::to_value(Settings::default()).unwrap();
        let old = serde_json::json!({"userExtension": {"enabled": true}, "backupDaily": true, "barIsland": true});
        let merged = super::preserve_unknown(current, old);
        assert_eq!(merged["userExtension"]["enabled"], true);
        assert!(merged.get("backupDaily").is_none());
        assert!(merged.get("barIsland").is_none());
    }

    #[test]
    fn migrate_only_old_files() {
        // Archivo del instalador: barra predeterminada con todos los módulos y separadores.
        let s = load(r#"{"palette": "ash", "lang": "en", "fontUi": ""}"#);
        assert_eq!(s.bar_right, Settings::default().bar_right);
        // Conserva tal cual un barRight personalizado aunque no haya widgets.
        assert_eq!(load(r#"{"barRight": ["vol", "settings"]}"#).bar_right, ["vol", "settings"]);
        // Formato antiguo real: convierte opciones de módulos y reloj en listas.
        let s = load(r#"{"barKb": false, "barCpu": false, "clockX": 10}"#);
        assert_eq!(s.widgets.len(), 1);
        assert_eq!(s.widgets[0].x, 10);
        assert!(!s.bar_right.iter().any(|m| m == "kb" || m == "cpu"));
    }

    #[test]
    fn every_supported_color_integration_is_enabled_by_default() {
        let defaults = Settings::default();
        let expected = super::THEME_APPS.iter().map(|app| app.0.to_string()).collect::<Vec<_>>();
        assert_eq!(defaults.theme_apps, expected);
        assert!(!defaults.theme_enabled("rio"));
    }

    #[test]
    fn standalone_spectrum_widget_requests_audio_without_placing_the_player() {
        let mut settings = Settings::default();
        settings.bar_left.clear();
        settings.bar_center.clear();
        settings.bar_right.clear();
        settings.media_viz = "off".into();
        settings.widgets.clear();
        assert!(!settings.viz_placed());

        settings.widgets.push(Widget::new(1, "viz"));
        assert!(settings.viz_placed());
        assert!(!settings.media_placed());
    }

    #[test]
    fn terminal_palette_master_is_on_only_when_every_managed_terminal_is_enabled() {
        let mut settings = Settings::default();
        assert!(settings.all_terminal_themes_enabled());

        settings.set_theme_app("foot", false);
        assert!(!settings.all_terminal_themes_enabled());

        settings.theme_apps.clear();
        assert!(!settings.all_terminal_themes_enabled());
    }

    #[test]
    fn terminal_font_size_is_independent_and_bounded() {
        let settings = Settings::from_text(r#"{"fontPt":15,"fontMonoPt":18}"#);
        assert_eq!(settings.font_pt, 15);
        assert_eq!(settings.font_mono_pt, 18);
        assert_eq!(Settings::from_text(&settings.to_json()).font_mono_pt, 18);
        assert_eq!(Settings::from_text(r#"{"fontMonoPt":99}"#).font_mono_pt, 48);
        assert_eq!(Settings::default().font_mono_pt, 0);
    }

    #[test]
    fn lock_font_defaults_to_shell_and_is_serialized() {
        let defaults = Settings::default();
        assert_eq!(defaults.lock_font_family(), defaults.font_family());
        let settings = Settings::from_text(r#"{"fontLock":"Inter:style=Medium"}"#);
        assert_eq!(settings.lock_font_family(), "Inter:style=Medium");
        assert_eq!(Settings::from_text(&settings.to_json()).font_lock, "Inter:style=Medium");
    }

    #[test]
    fn pixel_icon_settings_roundtrip_and_are_bounded() {
        let settings = Settings::from_text(r##"{"iconTone":"#12abef","iconMix":1.4,"iconVivid":-1,"iconEdge":"dark","iconCell":12,"iconShade":false}"##);
        assert_eq!(settings.icon_tone, "#12abef");
        assert_eq!(settings.icon_mix, 1.0);
        assert_eq!(settings.icon_vivid, 0.0);
        assert_eq!(settings.icon_edge, "dark");
        assert_eq!(settings.icon_cell, 6);
        assert!(!settings.icon_shade);
        let reloaded = Settings::from_text(&settings.to_json());
        assert_eq!(reloaded.icon_tone, settings.icon_tone);
        assert_eq!(reloaded.icon_edge, settings.icon_edge);
        assert_eq!(reloaded.icon_cell, settings.icon_cell);
    }

    #[test]
    fn all_twelve_music_visualizers_are_valid_settings() {
        assert_eq!(crate::widgets::VIZ_STYLES.len(), 12);
        assert_eq!(Settings::default().media_viz_color, "cover");
        for (style, _) in crate::widgets::VIZ_STYLES {
            let settings = Settings::from_text(&format!(r#"{{"mediaViz":"{style}"}}"#));
            assert_eq!(settings.media_viz, *style);
        }
        let settings = Settings::from_text(r#"{"mediaVizColor":"hue","mediaVizCell":7}"#);
        assert_eq!(settings.media_viz_color, "hue");
        assert_eq!(settings.media_viz_cell, 4);
        let settings = Settings::from_text(r#"{"mediaVizSensitivity":9,"mediaVizSmooth":-1,"mediaVizPeaks":false,"mediaVizReflect":false,"mediaVizSparks":false}"#);
        assert_eq!(settings.media_viz_sensitivity, 3.0);
        assert_eq!(settings.media_viz_smooth, 0.0);
        assert!(!settings.media_viz_peaks);
        assert!(!settings.media_viz_reflect);
        assert!(!settings.media_viz_sparks);
        for cover in ["sharp", "vinyl", "disc", "cubes"] {
            let settings = Settings::from_text(&format!(r#"{{"mediaCover":"{cover}"}}"#));
            assert_eq!(settings.media_cover, cover);
        }
    }

    #[test]
    fn music_scene_widget_uses_a_scene_layout_and_enables_audio() {
        let scene = Widget::new(42, "scene");
        assert_eq!(scene.style, "stage");
        let mut settings = Settings::default();
        settings.widgets.push(scene);
        assert!(settings.media_placed());
        assert!(settings.viz_placed());
        assert_eq!(crate::widgets::SCENES.len(), 4);
    }

    #[test]
    fn update_signature_checks_are_on_by_default() {
        assert_eq!(Settings::default().update_verify, "auto");
    }

    #[test]
    fn desktop_clock_widget_is_not_enabled_by_default() {
        assert!(!Settings::default().widgets.iter().any(|w| w.kind == "clock" && w.on));
    }

    #[test]
    fn game_fullscreen_and_performance_are_enabled_by_default_but_remain_configurable() {
        assert!(Settings::default().game_fullscreen);
        assert!(Settings::default().game_profile);
        assert!(Settings::from_text(r#"{"gameFullscreen":true}"#).game_fullscreen);
        assert!(!Settings::from_text(r#"{"gameFullscreen":false}"#).game_fullscreen);
    }

    #[test]
    fn menu_icon_accepts_known_values_only() {
        assert_eq!(Settings::default().menu_icon, "dots");
        assert_eq!(Settings::from_text(r#"{"menuIcon":"aspire"}"#).menu_icon, "aspire");
        assert_eq!(Settings::from_text(r#"{"menuIcon":"distro"}"#).menu_icon, "distro");
        assert_eq!(Settings::from_text(r#"{"menuIcon":"bogus"}"#).menu_icon, "dots");
    }

    #[test]
    fn last_settings_tab_is_saved_and_invalid_tabs_fall_back_to_color() {
        assert_eq!(Settings::from_text(r#"{"lastSettingsTab":"mango"}"#).last_settings_tab, "mango");
        assert_eq!(Settings::from_text(r#"{"lastSettingsTab":"not-a-tab"}"#).last_settings_tab, "color");
    }

    #[test]
    fn last_settings_color_page_and_wall_picker_state_round_trip() {
        let settings = Settings::from_text(
            r#"{"lastSettingsColorPage":2,"wallPickerCarousel":true,"wallPickerSelection":"/walls/a.png","wallPickerGridTop":3}"#,
        );
        assert_eq!(settings.last_settings_color_page, 2);
        assert!(settings.wall_picker_carousel);
        assert_eq!(settings.wall_picker_selection, "/walls/a.png");
        assert_eq!(settings.wall_picker_grid_top, 3);

        let invalid = Settings::from_text(r#"{"lastSettingsColorPage":99,"wallPickerGridTop":999999}"#);
        assert_eq!(invalid.last_settings_color_page, 2);
        assert_eq!(invalid.wall_picker_grid_top, 100_000);
    }

    #[test]
    fn app_icon_overrides_are_persisted_and_invalid_paths_are_removed() {
        let settings = Settings::from_text(r#"{"appIcons":{"org.example.editor":"/tmp/editor.png","bad":"../secret.png"}}"#);
        assert_eq!(settings.app_icons.get("org.example.editor").map(String::as_str), Some("/tmp/editor.png"));
        assert!(!settings.app_icons.contains_key("bad"));
        assert_eq!(Settings::from_text(&settings.to_json()).app_icons, settings.app_icons);
    }

    #[test]
    fn legacy_yami_cursor_preference_migrates_to_aspire() {
        assert_eq!(Settings::from_text(r#"{"cursor":"yami"}"#).cursor, "aspire");
    }

    #[test]
    fn backup_schedule_defaults_monthly_and_migrates_legacy_daily_toggle() {
        assert_eq!(Settings::default().backup_schedule, "monthly");
        assert_eq!(Settings::from_text(r#"{"backupDaily":true}"#).backup_schedule, "monthly");
        assert_eq!(Settings::from_text(r#"{"backupDaily":false}"#).backup_schedule, "manual");
        assert_eq!(Settings::from_text(r#"{"backupSchedule":"manual"}"#).backup_schedule, "manual");
        assert_eq!(Settings::from_text(r#"{"backupSchedule":"invalid"}"#).backup_schedule, "monthly");
        assert!(!Settings::from_text(r#"{"backupDaily":true}"#).to_json().contains("backupDaily"));
    }

    #[test]
    fn scheduled_night_light_migrates_to_manual_off_but_keeps_explicit_manual_override() {
        let scheduled = Settings::from_text(r#"{"night":true,"nightForce":false,"nightGeo":"","nightOnH":20,"nightOffH":7}"#);
        assert!(!scheduled.night);
        let manual = Settings::from_text(r#"{"night":true,"nightForce":true,"nightOnH":20,"nightOffH":7}"#);
        assert!(manual.night);
        let saved = scheduled.to_json();
        assert!(!saved.contains("nightGeo") && !saved.contains("nightOnH") && !saved.contains("nightForce"));
    }

    #[test]
    fn empty_wallpaper_migrates_to_bundled_retro_without_reenabling_disabled_engine() {
        let settings = Settings::from_text(r#"{"wallpaper":""}"#);
        assert!(settings.wallpaper.ends_with("/aspire-shell/wallpapers/aspire-retro.png"));
        assert!(settings.wall_engine);
        let external = Settings::from_text(r#"{"wallpaper":"","wallEngine":false}"#);
        assert!(!external.wall_engine);
    }

    #[test]
    fn inactive_yaml_colors_do_not_override_the_selected_system_palette() {
        let s = Settings::from_text(
            r##"{"palette":"blood","accent":"#3788b3","useYaml":false,"colors":{"bg":"#00172e","accent":"#faa968","custom":"#112233"},"yamlColors":{"bg":"#00172e","accent":"#faa968"}}"##,
        );

        assert_eq!(s.colors.get("custom"), Some(&"#112233".to_string()));
        assert!(!s.colors.contains_key("bg"));
        assert!(!s.colors.contains_key("accent"));
        assert_eq!(s.style_value().get("palette").and_then(|v| v.as_str()), Some("blood"));
    }

    #[test]
    fn active_yaml_colors_remain_applied() {
        let s = Settings::from_text(r##"{"useYaml":true,"colors":{"bg":"#00172e"},"yamlColors":{"bg":"#00172e"}}"##);
        assert_eq!(s.colors.get("bg"), Some(&"#00172e".to_string()));
    }

    #[test]
    fn active_yaml_theme_disables_wallpaper_palette() {
        let s = Settings::from_text(r##"{"useYaml":true,"wallAccent":true,"yamlColors":{"bg":"#00172e"}}"##);
        assert!(!s.wall_accent);
    }

    #[test]
    fn active_yaml_colors_replace_stale_system_colors() {
        let s = Settings::from_text(
            r##"{"useYaml":true,"colors":{"bg":"#00172e","accent":"#faa968"},"yamlColors":{"bg":"#282a36","accent":"#bd93f9"}}"##,
        );

        assert_eq!(s.colors.get("bg").map(String::as_str), Some("#282a36"));
        assert_eq!(s.colors.get("accent").map(String::as_str), Some("#bd93f9"));

        let look = aspire_px::look::Look::from_json(&s.style_value(), Some(s.light));
        let palette: serde_json::Value = serde_json::from_str(&look.theme.palette_json()).unwrap();
        assert_eq!(palette["bg"].as_str(), Some("#282a36"));
        assert_eq!(palette["accent"].as_str(), Some("#bd93f9"));
    }

    #[test]
    fn wallpaper_engine_defaults_on_for_existing_settings_and_can_be_disabled() {
        assert!(Settings::from_text("{}").wall_engine);
        assert!(Settings::from_text(r#"{"wallpaper":"/tmp/wall.png"}"#).wall_engine);
        assert!(!Settings::from_text(r#"{"wallEngine":false}"#).wall_engine);
        assert!(Settings::default().wallpaper.ends_with("/aspire-shell/wallpapers/aspire-retro.png"));
    }

    #[test]
    fn obsolete_window_options_are_ignored_and_removed() {
        let mut s = Settings::lenient(r#"{"stacking":true,"titlebars":true,"barLeft":["mode","workspaces"],"binds":{"stacking":"SUPER+SHIFT+space"}}"#);
        s.sanitize();
        assert_eq!(s.bar_left, ["workspaces"]);
        assert!(!s.binds.contains_key("stacking"));
        let saved = s.to_json();
        assert!(!saved.contains("\"stacking\""));
        assert!(!saved.contains("\"titlebars\""));
        assert!(!crate::config::ALL_MODULES.iter().any(|(id, _)| *id == "mode"));
    }

    #[test]
    fn existing_theme_selection_drops_removed_neovim_integration() {
        let old = r#"{"themeApps":["gtk","qt","kitty","nvim","btop","firefox","mangohud","foot","alacritty","ghostty","cava","starship"]}"#;
        let migrated = Settings::from_text(old);
        assert!(!migrated.theme_enabled("nvim"));
        assert!(migrated.theme_enabled("vscode"));
        assert!(migrated.theme_enabled("zed"));
        let opted_out = r#"{"themeApps":["qt","kitty","nvim","btop","firefox","mangohud","foot","alacritty","ghostty","cava","starship"]}"#;
        let opted_out = Settings::from_text(opted_out);
        assert!(!opted_out.theme_enabled("nvim"));
        assert!(!opted_out.theme_enabled("vscode"));
    }

    #[test]
    fn disabled_zed_integration_stays_disabled_after_migration() {
        let old = r#"{"themeAppsVersion":1,"themeApps":["gtk","qt","kitty","vscode","btop","firefox","mangohud","foot","alacritty","ghostty","cava","starship","yazi","htop","omp"]}"#;
        assert!(!Settings::from_text(old).theme_enabled("zed"));
    }


    #[test]
    fn bar_height_is_bounded_and_adjustable() {
        let mut s = Settings::default();
        assert_eq!(s.num("bar_height"), 32);
        s.step_num("bar_height", 1);
        assert_eq!(s.bar_height, 34);
        s.bar_height = 99;
        s.sanitize();
        assert_eq!(s.bar_height, 48);
    }

    #[test]
    fn default_window_design_matches_mango_template() {
        let s = Settings::default();
        assert_eq!((s.win_gap, s.win_left, s.win_top, s.win_radius, s.win_border), (4, 2, 2, 0, 2));
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../config/mango/config.toml")).unwrap();
        assert!(t.contains("border_radius = 0"));
        assert!(t.contains("gap_inner_horizontal = 4"));
        assert!(t.contains("gap_outer_horizontal = 2"));
        assert!(t.contains("border_px = 2"));
    }

    #[test]
    fn new_settings_open_panels_with_smooth_fade() {
        assert_eq!(Settings::default().reveal, "fade");
        // Archivo antiguo: migra el preset Yami y el dithering predeterminado a Aspire y una aparición suave.
        let old = Settings::from_text(r#"{"preset":"yami","reveal":"dither"}"#);
        assert_eq!(old.preset, "aspire");
        assert_eq!(old.reveal, "fade");
        // No modifica una selección explícita de la persona usuaria hecha después de la migración.
        let chosen = Settings::from_text(r#"{"preset":"aspire","reveal":"dither"}"#);
        assert_eq!(chosen.reveal, "dither");
    }

    #[test]
    fn plain_preset_rounds_panels_and_mango_windows() {
        // «cuadrado» guardado no debe tapar el redondeo del estilo neutro: shell, ventanas de Mango y barra
        let mut s = Settings::from_text(r#"{"preset":"aspire","corners":"square","radius":0,"winRadius":0}"#);
        s.apply_preset(true);
        assert_eq!(s.preset, "plain");
        assert_eq!(s.corners, "round");
        assert_eq!(s.radius, -1);
        assert_eq!(s.win_radius, 8);
        // un radio puesto a mano se respeta; volver al píxel deja las esquinas del estilo
        let mut s2 = Settings::from_text(r#"{"preset":"aspire","corners":"notch","winRadius":4}"#);
        s2.apply_preset(true);
        assert_eq!(s2.win_radius, 4);
        s2.apply_preset(false);
        assert_eq!(s2.preset, "aspire");
        assert_eq!(s2.corners, "");
    }

    #[test]
    fn brazilian_portuguese_survives_sanitizing_and_saving() {
        for tag in ["pt-BR", "pt_BR", "pt_BR.UTF-8", "pt"] {
            let mut s = Settings { lang: tag.into(), ..Settings::default() };
            s.sanitize();
            assert_eq!(s.lang, "pt-BR");
            let saved = serde_json::to_string(&s).unwrap();
            let mut restored = Settings::lenient(&saved);
            restored.sanitize();
            assert_eq!(restored.lang, "pt-BR");
        }
    }
}
