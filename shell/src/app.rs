// Núcleo: Wayland (layer-shell, entrada y fotogramas), superficies de la shell, ciclo de eventos y enrutamiento
// de clics a acciones. State contiene el estado que se dibuja; Res, los recursos (fuentes e iconos).

use crate::config::{self, Settings};
use crate::gfx::R;
use crate::icons::{self, Icons};
use crate::wm::{self, Wm};
use crate::sys::Sys;
use crate::theme::Theme;
use crate::ui::{Act, Field, Zone};
use crate::{audio, dbus, font::Fonts, launcher, media, menu, net, notif};

use calloop::{
    channel::{self, Sender},
    timer::{TimeoutAction, Timer},
    EventLoop, LoopHandle,
};
use calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::{
    compositor::{CompositorState, Region},
    output::OutputState,
    registry::RegistryState,
    seat::{
        keyboard::Modifiers,
        pointer::cursor_shape::CursorShapeManager, SeatState,
    },
    session_lock::{SessionLock, SessionLockState, SessionLockSurface},
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerSurface},
        WaylandSurface,
    },
    shm::{slot::SlotPool, Shm},
};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use wayland_client::{
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_pointer},
    Connection, QueueHandle,
};
use wayland_protocols::ext::background_effect::v1::client::{ext_background_effect_manager_v1, ext_background_effect_surface_v1};
use wayland_protocols::ext::idle_notify::v1::client::{ext_idle_notification_v1, ext_idle_notifier_v1};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{Shape, WpCursorShapeDeviceV1};
use wayland_protocols::wp::fractional_scale::v1::client::{wp_fractional_scale_manager_v1 as frac_mgr, wp_fractional_scale_v1 as frac};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Modal {
    Launcher,
    Power,
    Settings,
    /// Respuesta a una notificación (reply.rs).
    Reply,
    /// Selector de fondos de pantalla (walls.rs).
    Walls,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SKind {
    Wall,
    Bar,
    Dim,
    Catcher,
    Modal,
    Popup,
    Menu,
    Notifs,
    Osd,
    Widget(u32),
    EditBar,
    /// Cuadrícula bajo los widgets mientras se colocan (widgets.rs).
    EditGrid,
    /// Fotograma anterior mientras la nueva paleta se propaga (theme_wave.rs).
    ThemeWave,
    Dock,
    DockEdge,
}

pub struct Surf {
    pub kind: SKind,
    pub layer: LayerSurface,
    pub output: String,
    pub w: i32,
    pub h: i32,
    pub configured: bool,
    pub pool: Option<SlotPool>,
    pub dirty: bool,
    pub frame_pending: bool,
    pub anim: bool,
    pub zones: Vec<Zone>,
    pub closing: bool,
    pub born: Instant,
    pub viewport: Option<wp_viewport::WpViewport>,
    pub margin: (i32, i32),
    /// Posición actual de la superficie confirmada por el compositor (wl_display.sync); los eventos del cursor se reciben
    /// relativos a esta posición, no a la que se acaba de solicitar.
    pub applied: (i32, i32),
    pub input: Option<Vec<R>>,
    pub input_set: Option<Vec<R>>,
    /// Fondo de pantalla: el búfer ya se entregó y puede liberarse.
    pub release_pool: bool,
    /// Aún no se ha dibujado; la animación de aparición empieza con el primer fotograma.
    pub fresh: bool,
    /// Desenfoque del fondo mediante ext-background-effect: objeto y región enviada al compositor.
    pub fx: Option<ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1>,
    pub blur_set: Vec<R>,
    /// Borde donde está situado el dock.
    pub anchor_side: String,
    /// Número de píxeles físicos por píxel lógico (wp_fractional_scale): el búfer se dibuja a esa escala y el lienzo lógico
    /// se amplía con vecino más cercano para mantener nítidos los píxeles en HiDPI.
    pub scale: f64,
    pub frac: Option<frac::WpFractionalScaleV1>,
    /// Huella del último fotograma enviado (0 si aún no hay ninguno); no vuelve a enviar un fotograma idéntico.
    /// La barra se redibuja cada segundo, aunque normalmente solo cambia una vez por minuto.
    pub drawn: u64,
    /// Objeto wl_output actual al que se vinculó la superficie; permite detectar si el compositor recreó la salida.
    pub wl_out: Option<wl_output::WlOutput>,
}

pub struct LockSurf {
    pub s: SessionLockSurface,
    /// Monitor asociado; permite detectar en qué salida todavía falta la superficie de bloqueo.
    pub wl: wl_output::WlOutput,
    pub output: String,
    pub w: i32,
    pub h: i32,
    pub pool: Option<SlotPool>,
    pub zones: Vec<Zone>,
    pub dirty: bool,
    pub scale: f64,
    pub frac: Option<frac::WpFractionalScaleV1>,
    pub vp: Option<wp_viewport::WpViewport>,
}

pub enum Msg {
    Wm(serde_json::Value),
    /// logind indica que el sistema va a suspenderse (sleep.rs).
    PrepareSleep,
    /// logind confirmó el estado del inhibidor de inactividad.
    Caffeine(bool),
    Ipc(String),
    Audio(audio::AudioState),
    Viz(Vec<f32>),
    Media(media::MediaState),
    /// Reproductores MPRIS activos (nombres sin el prefijo «org.mpris.MediaPlayer2.»).
    Players(Vec<String>),
    Notif(notif::Incoming),
    NotifClose(u32),
    Tray(dbus::TrayEv),
    TrayMenu(String, Vec<menu::MItem>),
    Net(net::NetState),
    /// QR temporal con el acceso a la red activa; el passphrase no se conserva como texto.
    WifiQr(Result<crate::gfx::Img, String>),
    Bt(net::BtState),
    /// Indicadores de privacidad: procesos que usan el micrófono o la cámara, o reciben la pantalla compartida.
    Mic(Vec<String>),
    /// Brillo de la retroiluminación entre 0 y 1 (bright.rs); true indica que cambió y debe mostrarse el OSD.
    Bright(f32, bool),
    /// Monitores externos mediante DDC/CI (ddc.rs): detección o lectura actualizada del brillo.
    Ddc(crate::ddc::Ddc),
    DdcVal(u32, f32),
    Camera(Vec<String>),
    CameraBlock(Result<bool, String>),
    CastWho(u64, String),
    Pam(bool),
    Prof(crate::profile::Prof),
    Clip(Vec<String>),
    /// Miniatura de una imagen del portapapeles (launcher.rs, thumbs_start).
    ClipThumb(String, Option<crate::gfx::Img>),
    /// Vista previa del elemento seleccionado del portapapeles: texto completo o imagen (launcher.rs, preview_start).
    ClipPreview(String, Option<crate::launcher::Preview>),
    /// Imagen del panel izquierdo de style5 (launcher.rs, load_banner): generación e imagen.
    LauncherBanner(u64, Option<crate::gfx::Img>),
    /// Estado de un módulo de barra basado en script (plugins.rs).
    Plugin(String, crate::plugins::Plug),
    /// Archivos de la búsqueda «/» del lanzador: consulta y resultados.
    LFiles(String, Vec<std::path::PathBuf>),
    Art(String, Option<crate::gfx::Img>),
    /// Texto de la canción encontrado (o no) para la pista Lyrics.key.
    Lyrics(crate::lyrics::Lyrics),
    /// Color elegido por dropper.rs (None indica cancelación).
    Picked(Result<Option<[u8; 3]>, String>),
    /// Respuesta de Open-Meteo (weather.rs).
    Weather(crate::weather::Weather),
    /// Copias de seguridad: lista y resultado de la última operación.
    Backups(Vec<crate::backups::Entry>, Result<String, String>),
    /// Temas propios (themetab.rs): lista, resultado y si se aplicó un tema (volver a leer los ajustes).
    Themes(Vec<crate::bundle::Card>, String, bool),
    /// Ruta del tema Base16/Base24 seleccionado (None si se canceló el diálogo).
    Base16Picked(Option<String>),
    /// Progreso de instalación de módulos desde el asistente inicial (wizinst.rs).
    Install(crate::wizinst::Ev),
    Theme,
    /// recolor --templates terminó; el resultado está en restyle.json (restyle.rs).
    Restyled,
    /// Vista previa de conjuntos de iconos y cursores (iconsets.rs).
    Sets(Box<crate::iconsets::Sets>),
    /// Resultado de instalar un conjunto propio (nombres); None significa que se canceló la selección.
    SetAdded(Option<Result<Vec<String>, String>>),
    /// Instalación de fuentes propias seleccionadas en Ajustes → Fuentes.
    FontFiles(Result<String, String>),
    /// Fondo global y overrides preparados por salida (wall.rs).
    Wall(u64, Result<crate::wall::Prepared, String>, Vec<(String, Result<crate::wall::Prepared, String>)>),
    /// Fotogramas capturados antes de una recoloración para `themeWave`.
    ThemeWave(u64, HashMap<String, crate::gfx::Img>),
    /// Fotograma siguiente de un fondo animado propio (número de generación, imagen).
    WallFrame(u64, crate::gfx::Img),
    /// Carpeta del selector de fondos leída (walls.rs): número de apertura, carpeta, imágenes y cantidad por encima de MAX.
    WallsListed(u64, std::path::PathBuf, Vec<std::path::PathBuf>, usize),
    /// Miniatura del selector de fondos: apertura, celda, resolución de carrusel e imagen.
    WallThumb(u64, usize, bool, Option<crate::gfx::Img>),
    /// Respuesta del diálogo de aspire-files abierto desde el selector de fondos: si es una carpeta, selección y si vuelve a Ajustes.
    WallsAsked(bool, Option<String>, bool),
    /// Carpeta de fondos elegida en el diálogo abierto desde Ajustes (None si se canceló).
    WallDir(Option<String>),
    /// Carpeta de capturas elegida en el diálogo abierto desde Ajustes (None si se canceló).
    ShotDir(Option<String>),
    /// Carpeta de imágenes elegida para el panel de style5 (None si se canceló).
    LauncherDir(Option<String>),
    /// Icono elegido para una aplicación .desktop (None si se canceló).
    AppIconPicked(Option<String>),
    /// Resultado de la comprobación de actualizaciones (update.rs).
    Update(crate::update::Info),
}

pub struct Res {
    pub fonts: Fonts,
    pub lock_fonts: Fonts,
    pub icons: Icons,
    /// Familia usada para crear fonts (fontShell).
    pub font: String,
    pub lock_font: String,
    /// Tema usado para crear icons (iconTheme; «auto» ya se resolvió al tema del sistema).
    pub iset: String,
}

pub struct Popup {
    pub kind: &'static str,
    /// Origen de apertura: monitor y posición junto al módulo de la barra (panels.rs, `popup_place`).
    pub at: (String, i32, i32),
    /// Página del centro de control (#39); si Wi-Fi, Bluetooth, sonido o brillo se abren desde allí, «Atrás» vuelve a esa página.
    pub back: Option<&'static str>,
}

pub struct State {
    pub set: Settings,
    pub t: Theme,
    pub wm: Wm,
    pub sys: Sys,
    pub apps: Vec<icons::App>,
    pub modal: Option<Modal>,
    pub popup: Option<Popup>,
    pub menu: Option<menu::MenuState>,
    pub bar_hidden: bool,
    pub launcher: launcher::LState,
    pub power_cur: usize,
    pub caffeine: bool,
    pub app_icon_id: String,
    pub app_icon_field: Field,
    pub app_icon_note: String,
    pub stab: &'static str,
    pub settings_query: Field,
    /// Desplazamiento del contenido de Ajustes: cantidad y pestaña correspondiente.
    pub sscroll: (i32, &'static str),
    /// Altura del contenido de la pestaña abierta y de la lista de pestañas desde el fotograma anterior.
    pub sscroll_h: std::cell::Cell<i32>,
    pub stab_scroll: i32,
    pub stab_h: std::cell::Cell<i32>,
    pub hex: Field,
    pub yaml_field: Field,
    pub yaml_name_field: Field,
    pub field_focus: Option<&'static str>,
    /// Familia de fuente que se está buscando desde Ajustes → Fuentes o Terminal.
    pub font_target: Option<&'static str>,
    pub font_query: Field,
    /// Fuentes de muestra visibles, en caché para que repintar no vuelva a consultar Fontconfig.
    pub font_previews: std::cell::RefCell<HashMap<String, crate::font::Fonts>>,
    pub font_files_note: String,
    pub prof: crate::profile::Prof,
    pub disp: crate::displays::Disp,
    /// Pestaña «Compositor» (mangotab.rs): diseños leídos de tag.toml y borrador de regla.
    pub comp: crate::mangotab::Comp,
    pub bar_ed: crate::settings::BarEd,
    pub sel_widget: u32,
    pub editing: bool,
    /// Líneas del eje X/Y a las que se ajustó el widget arrastrado; se resaltan en la cuadrícula.
    pub snap_cross: (bool, bool),
    pub notifs: notif::Notifs,
    /// Vista de ejemplo en la pestaña Animaciones: grupo y hora de inicio (animtab.rs).
    pub anim_demo: Option<(u8, std::time::Instant)>,
    pub osd: Option<(&'static str, Instant)>,
    /// Indicadores de privacidad (privacy.rs): procesos que usan el micrófono o la cámara y flujos de PipeWire consultados
    /// para saber quién recibe la pantalla compartida.
    pub mic: Vec<String>,
    /// Nivel de retroiluminación de la pantalla (portátil); None si no hay retroiluminación o aún no se ha leído.
    pub bright: Option<f32>,
    /// Monitores externos (ddc.rs) y acción de tecla pendiente de su detección.
    pub ddc: crate::ddc::Ddc,
    pub ddc_pending: Option<String>,
    pub camera: Vec<String>,
    pub camera_block_pending: bool,
    pub cast_asked: Vec<(u64, u32)>,
    pub audio: audio::AudioState,
    /// Reproductor mostrado por media_pick_sync, todos los reproductores activos y el seleccionado en la cabecera del popup (#24).
    pub media: media::MediaState,
    pub players: Vec<media::MediaState>,
    pub media_pick: String,
    pub art: HashMap<String, Option<std::rc::Rc<aspire_px::photo::Photo>>>,
    /// Letra de la pista actual (#13); solo se busca cuando el popup la muestra.
    pub lyrics: crate::lyrics::Lyrics,
    /// Clima (weather.rs): última respuesta, estado y hora de la consulta y campo de ciudad.
    pub weather: crate::weather::Weather,
    pub weather_busy: bool,
    pub weather_try: Option<Instant>,
    pub weather_field: Field,
    /// Pestaña Copias de seguridad (backups.rs).
    pub bak: crate::backups::Bak,
    /// Pestaña «Color»: sección de temas, temas propios y última acción realizada con ellos (themetab.rs).
    /// Sección de la pestaña «Color»: 0 paleta, 1 temas propios, 2 aplicaciones (#17).
    pub color_page: u8,
    /// Estado de recoloración de aplicaciones y plantillas propias (restyle.rs) y marca de la carpeta de plantillas.
    pub restyle: crate::restyle::Status,
    pub tpl_stamp: Option<u64>,
    /// Conjuntos de iconos y cursores para Ajustes → Aspecto (None si aún no se han reunido), estado de compilación y resultado de instalación.
    pub sets: Option<crate::iconsets::Sets>,
    pub sets_busy: bool,
    pub sets_note: String,
    pub themes: Vec<crate::bundle::Card>,
    pub theme_note: String,
    pub yaml_theme_note: String,
    pub viz: Vec<f32>,
    pub viz_peaks: Vec<f32>,
    pub viz_bass: f32,
    pub viz_beat: f32,
    /// Posición a la que se arrastra la barra de progreso (fracción de la pista); busca al soltarla.
    pub seek: Option<f32>,
    pub net: net::NetState,
    pub bt: net::BtState,
    pub wifi_pass: Field,
    pub wifi_target: String,
    pub wifi_qr: Option<std::rc::Rc<crate::gfx::Img>>,
    pub wifi_qr_note: String,
    pub wifi_qr_busy: bool,
    /// Avisos de batería baja ya enviados: 1 al 10 %, 2 al 5 %; se reinicia al cargar.
    pub bat_warn: u8,
    pub tray: Vec<dbus::TrayItem>,
    pub locked: bool,
    pub lock_field: Field,
    pub lock_status: String,
    pub lock_fails: u32,
    pub lock_shake: Option<Instant>,
    pub cal_month: i32,
    pub blink: bool,
    pub wall: Option<std::rc::Rc<crate::gfx::Img>>,
    /// Imágenes con override por salida; si falta una, se dibuja `wall` como fondo compartido.
    pub wall_by_output: HashMap<String, std::rc::Rc<crate::gfx::Img>>,
    /// Sujetos transparentes opcionales para dibujarlos sobre el reloj de bloqueo.
    pub wall_subject: Option<std::rc::Rc<crate::gfx::Img>>,
    pub wall_subject_by_output: HashMap<String, std::rc::Rc<crate::gfx::Img>>,
    /// copia a resolución de preview (wall_ready): la copia aparcada de 128 px se ve borrosa al ampliarla
    pub wall_pv: Option<std::rc::Rc<crate::gfx::Img>>,
    /// copias de preview por monitor: `wall_by_output` se reduce al aparcar el fondo.
    pub wall_pv_by_output: HashMap<String, std::rc::Rc<crate::gfx::Img>>,
    /// fondo animado propio (GIF/vídeo): el hilo de animación manda fotogramas por WallFrame
    pub wall_anim: bool,
    /// Error de la última decodificación; conserva el fondo anterior en pantalla.
    pub wall_error: Option<String>,
    /// wall contiene una copia reducida (wall_park); el compositor ya tiene la imagen completa.
    pub wall_parked: bool,
    pub wall_stamp: u64,
    pub started: Instant,
    pub rss: f32,
    pub wall_field: Field,
    /// Monitor elegido en Ajustes → Fondos y destino de la próxima selección del selector.
    pub wall_output: String,
    pub wall_pick_output: Option<String>,
    pub keys: crate::keys::KeysUi,
    pub game: crate::games::GameMode,
    /// Funciones disponibles para juegos (se comprueban al abrir la pestaña «Juegos»).
    pub game_probe: crate::gameboost::Probe,
    /// Estado del asistente inicial (ajustes organizados en pasos) y si debe abrirse en el primer inicio de sesión.
    pub welcome: Option<crate::welcome::Welcome>,
    /// El asistente se cerró sin completarse; la próxima apertura de Ajustes vuelve al mismo paso.
    pub welcome_parked: Option<crate::welcome::Welcome>,
    pub welcome_due: bool,
    /// Módulos instalados; oculta las pestañas cuyo módulo no está instalado.
    pub mods_here: crate::welcome::Here,
    pub night: crate::night::Night,
    /// Módulos de barra basados en scripts (~/.config/aspire-shell/scripts).
    pub plugins: crate::plugins::Plugins,
    pub session: crate::session::Session,
    /// skwd-wall: selección, paleta y monitores donde dibuja (skwd.rs).
    pub skwd: crate::skwd::Skwd,
    /// Indica si skwd-wall está instalado (se comprueba al abrir Ajustes).
    pub skwd_here: bool,
    /// Pantalla de inicio: instalación, estado de greetd y resultado del último intento (pestaña «Pantalla de inicio»).
    pub login_probe: crate::login::Probe,
    /// Indica si un widget sin fondo está sobre una zona clara del fondo (widgets.rs, widget_contrast).
    pub widget_bg: HashMap<u32, bool>,
    pub game_field: Field,
    /// Diálogo de respuesta a una notificación.
    pub reply: crate::reply::Reply,
    /// Ajustes de aspire-shot (pestaña «Capturas de pantalla»).
    pub shot_cfg: crate::shotcfg::ShotCfg,
    pub shot_field: Field,
    pub float_field: Field,
    pub cast_field: Field,
    pub dock_hover: bool,
    pub dock_leave: Option<Instant>,
    pub dock_bounce: Vec<(String, Instant)>,
    /// Hover del dock para animaciones: selección actual, anterior y hora del cambio.
    pub dock_hov: std::cell::Cell<(Option<usize>, Option<usize>, Instant)>,
    pub trash_full: bool,
    pub upd: crate::update::Upd,
    /// Selector de fondos: carpeta, celdas y miniaturas de las filas visibles.
    pub walls: crate::walls::Walls,
}

pub struct Press {
    pub sid: u32,
    pub act: Act,
    pub button: u32,
    pub x: f64,
    pub y: f64,
    pub zone: R,
    /// Posición absoluta en pantalla al presionar (para arrastrar).
    pub ax: f64,
    pub ay: f64,
    pub moved: bool,
    pub start: (i32, i32),
    /// Posición de la superficie al presionar. Mientras el botón está pulsado, el compositor (smithay
    /// ClickGrab) calcula las coordenadas del cursor desde esa posición aunque la superficie se haya movido.
    pub origin: (i32, i32),
}

pub struct App {
    pub conn: Connection,
    pub qh: QueueHandle<App>,
    pub handle: LoopHandle<'static, App>,
    pub tx: Sender<Msg>,
    pub(crate) registry: RegistryState,
    pub(crate) seat: SeatState,
    pub outputs: OutputState,
    pub(crate) compositor: CompositorState,
    pub(crate) layer_shell: LayerShell,
    pub(crate) shm: Shm,
    pub(crate) cursor_mgr: Option<CursorShapeManager>,
    pub(crate) cursor_dev: Option<WpCursorShapeDeviceV1>,
    pub(crate) cursor_now: Option<Shape>,
    pub(crate) viewporter: Option<wp_viewporter::WpViewporter>,
    pub(crate) fx_mgr: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
    pub(crate) frac_mgr: Option<frac_mgr::WpFractionalScaleManagerV1>,
    /// Lienzo lógico antes de ampliarlo (HiDPI); si es grande, se libera inmediatamente.
    pub(crate) scratch: Vec<u32>,
    /// Momento para devolver al kernel el código que ya no se ejecuta (aspire_px::shed_code): 30 s después del inicio
    /// y tras cerrar Ajustes o el selector de fondos, cuyos módulos ocupan espacio y se usan ocasionalmente.
    pub(crate) shed_at: Option<Instant>,
    /// El hilo de suspensión espera aquí la señal de «bloqueado» para permitir suspender el sistema (sleep.rs).
    pub(crate) sleep_ack: Option<std::sync::mpsc::Sender<()>>,
    pub(crate) caffeine_tx: std::sync::mpsc::Sender<bool>,
    pub(crate) lock_state: SessionLockState,
    pub lock: Option<SessionLock>,
    pub lock_surfs: Vec<LockSurf>,
    pub(crate) idle: Option<ext_idle_notifier_v1::ExtIdleNotifierV1>,
    pub(crate) idle_notes: Vec<ext_idle_notification_v1::ExtIdleNotificationV1>,
    pub(crate) idle_cfg: (u32, u32),
    pub(crate) pointer: Option<wl_pointer::WlPointer>,
    pub(crate) keyboard: Option<wl_keyboard::WlKeyboard>,
    pub(crate) enter_serial: u32,
    pub surfs: HashMap<u32, Surf>,
    pub(crate) next_id: u32,
    /// Cursor: (superficie, x, y); en la pantalla de bloqueo, sid = u32::MAX - n.
    pub ptr: Option<(u32, f64, f64)>,
    pub press: Option<Press>,
    pub(crate) last_click: Option<(Act, Instant)>,
    pub kb_surf: Option<u32>,
    pub mods: Modifiers,
    pub res: Res,
    pub st: State,
    pub set_saved: String,
    /// Ajustes de la última sincronización con el archivo; mientras no cambien, no vuelve a crear el JSON
    /// (flush se ejecuta en cada ciclo, hasta 30 veces por segundo con el ecualizador).
    pub(crate) set_seen: Settings,
    pub(crate) set_mtime: Option<std::time::SystemTime>,
    pub(crate) prefs_pending: bool,
    pub(crate) last_sample: Instant,
    pub(crate) tick_5s: Instant,
    pub(crate) tick_15s: Instant,
    pub(crate) tick_60s: Instant,
    pub(crate) tick_bak_due: Instant,
    pub(crate) last_min: u32,
    pub(crate) palette_written: String,
    /// Fondo: clave de los datos de la imagen actual y número de la última tarea.
    pub wall_key: String,
    pub wall_job: u64,
    /// Generación de animación viva: el hilo de streaming sale cuando no coincide.
    pub(crate) wall_anim: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Hora de llegada de la última imagen; se usa para programar una actualización pendiente (wall_need).
    pub wall_at: Instant,
    pub wall_reload: bool,
    /// Fotogramas anteriores retenidos durante la transición de tema.
    pub(crate) theme_wave: Option<crate::theme_wave::Wave>,
    pub(crate) theme_wave_seq: u64,
    /// Imágenes y mapa de bordes retenidos durante la transición del fondo.
    pub(crate) wall_outline: Option<crate::wall_outline::Transition>,
    pub quit: bool,
    /// Salir y reiniciarse desde la misma ruta; después de una actualización se ejecutará el binario nuevo.
    pub restart: bool,
    /// Posición para abrir el menú de una aplicación de bandeja: monitor, x, y.
    pub tray_anchor: Option<(String, i32, i32)>,
    /// Ventana que se arrastra por la cabecera o una esquina y cantidad de desplazamiento (o cambio de tamaño) ya enviada.
    /// Para una ventana de Ajustes arrastrada por la cabecera, guarda su superficie y esquina superior izquierda; mdrag guarda
    /// la posición al inicio del arrastre actual.
    pub modal_at: Option<(u32, (i32, i32))>,
    pub mdrag: Option<(i32, i32)>,
    /// El control de pixelado cambió la fuente de las aplicaciones o el cursor, pero aún no se llamó a recolor.
    pub look_pending: (bool, bool),
}

pub(crate) const LOCK_BASE: u32 = u32::MAX - 64;

impl State {
    pub fn new(set: Settings, wm: Wm) -> State {
        let theme = aspire_px::look::Look::from_json(&set.style_value(), Some(set.light)).theme;
        let last_settings_tab = crate::settings::find(&set.last_settings_tab).map_or("color", |tab| tab.id);
        let settings_color_page = set.last_settings_color_page;
        let apps = crate::appicons::load(&set);
        let app_icon_id = apps.first().map(|app| app.id.clone()).unwrap_or_default();
        let mut app_icon_field = Field::default();
        if let Some(app) = apps.first() {
            app_icon_field.set(&app.icon);
        }
        State {
            t: theme,
            wm,
            sys: Sys::new(),
            apps,
            modal: None,
            popup: None,
            menu: None,
            bar_hidden: false,
            launcher: launcher::LState::default(),
            power_cur: crate::power::DEFAULT_SELECTION,
            caffeine: false,
            app_icon_id,
            app_icon_field,
            app_icon_note: String::new(),
            stab: last_settings_tab,
            settings_query: Field::default(),
            sscroll: (set.last_settings_scroll, last_settings_tab),
            sscroll_h: Default::default(),
            stab_scroll: set.last_settings_scroll,
            stab_h: Default::default(),
            hex: Field::default(),
            yaml_field: Field::default(),
            yaml_name_field: Field::default(),
            field_focus: None,
            font_target: None,
            font_query: Field::default(),
            font_previews: std::cell::RefCell::new(HashMap::new()),
            font_files_note: String::new(),
            prof: Default::default(),
            disp: Default::default(),
            comp: Default::default(),
            bar_ed: Default::default(),
            sel_widget: 0,
            editing: false,
            snap_cross: (false, false),
            notifs: notif::Notifs::default(),
            anim_demo: None,
            osd: None,
            mic: vec![],
            bright: None,
            ddc: Default::default(),
            ddc_pending: None,
            camera: vec![],
            camera_block_pending: false,
            cast_asked: vec![],
            audio: audio::AudioState::default(),
            media: media::MediaState::default(),
            players: Vec::new(),
            media_pick: String::new(),
            art: HashMap::new(),
            lyrics: Default::default(),
            weather: crate::weather::cached(),
            weather_busy: false,
            weather_try: None,
            weather_field: Field::default(),
            bak: Default::default(),
            color_page: settings_color_page,
            restyle: crate::restyle::load(),
            tpl_stamp: None,
            sets: None,
            sets_busy: false,
            sets_note: String::new(),
            themes: vec![],
            theme_note: String::new(),
            yaml_theme_note: String::new(),
            viz: vec![],
            viz_peaks: vec![],
            viz_bass: 0.0,
            viz_beat: 0.0,
            seek: None,
            net: net::NetState::default(),
            bt: net::BtState::default(),
            wifi_pass: Field::default(),
            wifi_target: String::new(),
            wifi_qr: None,
            wifi_qr_note: String::new(),
            wifi_qr_busy: false,
            bat_warn: 0,
            tray: vec![],
            locked: false,
            lock_field: Field::default(),
            lock_status: String::new(),
            lock_fails: 0,
            lock_shake: None,
            cal_month: 0,
            blink: true,
            wall: None,
            wall_by_output: HashMap::new(),
            wall_subject: None,
            wall_subject_by_output: HashMap::new(),
            wall_pv: None,
            wall_pv_by_output: HashMap::new(),
            wall_anim: false,
            wall_error: None,
            wall_parked: false,
            wall_stamp: 0,
            started: Instant::now(),
            rss: 0.0,
            wall_field: Field::default(),
            wall_output: String::new(),
            wall_pick_output: None,
            keys: Default::default(),
            game: Default::default(),
            game_probe: Default::default(),
            welcome: None,
            welcome_parked: None,
            welcome_due: false,
            mods_here: crate::welcome::Here::probe(),
            night: Default::default(),
            plugins: Default::default(),
            session: Default::default(),
            skwd: Default::default(),
            skwd_here: false,
            login_probe: Default::default(),
            widget_bg: HashMap::new(),
            game_field: Field::default(),
            reply: Default::default(),
            shot_cfg: crate::shotcfg::ShotCfg::load(),
            shot_field: Field::default(),
            float_field: Field::default(),
            cast_field: Field::default(),
            dock_hover: false,
            dock_leave: None,
            dock_bounce: vec![],
            dock_hov: std::cell::Cell::new((None, None, Instant::now())),
            trash_full: false,
            upd: crate::update::Upd::load(),
            walls: Default::default(),
            set,
        }
    }
}

/// Determina el tema de iconos de la shell: el seleccionado (iconTheme) o, en modo «auto», el que usa el sistema.
pub fn icon_set(theme: &str) -> String {
    if theme.is_empty() {
        crate::icons::system_theme()
    } else {
        theme.to_string()
    }
}

pub fn run() {
    crate::proc::note_inherited();
    // Migra los archivos de versiones anteriores a ~/.config/aspire-shell (dirs.rs) antes de comprobar first-run, para que quienes actualizan desde 2.x no vuelvan a ver el asistente.
    crate::dirs::migrate();
    // Si aún no hay ningún ajuste (la shell se instaló mediante un paquete y no se ejecutó el instalador), marca el primer inicio
    // para mostrar el asistente inicial, igual que después de install.sh.
    if !aspire_px::paths::shell_settings().exists() && !crate::config::state_dir().join("install.json").exists() {
        let _ = std::fs::create_dir_all(crate::config::state_dir());
        let _ = std::fs::write(crate::config::state_dir().join("first-run"), "");
    }
    // Si se ejecuta desde TTY o SSH, muestra un mensaje claro en vez de entrar en pánico.
    let Ok(conn) = Connection::connect_to_env() else {
        eprintln!("aspire-shell: no Wayland display (start it inside MangoWM or set WAYLAND_DISPLAY)");
        std::process::exit(1);
    };
    let (globals, mut queue) = registry_queue_init::<App>(&conn).expect("wayland registry");
    let qh = queue.handle();
    let mut ev: EventLoop<'static, App> = EventLoop::try_new().expect("event loop");
    let handle = ev.handle();

    let (tx, rx) = channel::channel::<Msg>();
    handle
        .insert_source(rx, |e, _, app: &mut App| {
            if let channel::Event::Msg(m) = e {
                app.on_msg(m);
            }
        })
        .expect("message channel");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let Ok(layer_shell) = LayerShell::bind(&globals, &qh) else {
        eprintln!("aspire-shell: compositor does not support zwlr_layer_shell_v1 (required for panels)");
        std::process::exit(1);
    };
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");
    let cursor_mgr = CursorShapeManager::bind(&globals, &qh).ok();
    let viewporter: Option<wp_viewporter::WpViewporter> = globals.bind(&qh, 1..=1, ()).ok();
    let fx_mgr: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1> = globals.bind(&qh, 1..=1, ()).ok();
    let idle: Option<ext_idle_notifier_v1::ExtIdleNotifierV1> = globals.bind(&qh, 1..=1, ()).ok();
    let frac_mgr: Option<frac_mgr::WpFractionalScaleManagerV1> = globals.bind(&qh, 1..=1, ()).ok();

    let set = Settings::load();
    crate::audio::viz_options(set.media_viz_sensitivity, set.media_viz_smooth);
    crate::i18n::set(&set.lang);
    crate::proc::set_defaults(&set.default_terminal, &set.default_files);
    crate::proc::set_default_editor(&set.default_editor);
    let iset = icon_set(&set.icon_theme);
    let mut icons = Icons::new(&iset);
    let look = aspire_px::look::Look::from_json(&set.style_value(), Some(set.light));
    icons.set_style(look.icon_style, set.icon_pixel);
    let set_saved = set.to_json();
    let set_font = set.font_family();
    let lock_font = set.lock_font_family();

    let wm = Wm::new();

    let mut st = State::new(set, wm);
    st.notifs.leave_s = crate::notif::leave_s(&st.set);

    let mut app = App {
        conn: conn.clone(),
        qh: qh.clone(),
        handle: handle.clone(),
        tx: tx.clone(),
        registry: RegistryState::new(&globals),
        seat: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        layer_shell,
        shm,
        cursor_mgr,
        cursor_dev: None,
        cursor_now: None,
        viewporter,
        fx_mgr,
        frac_mgr,
        scratch: vec![],
        shed_at: Some(Instant::now() + Duration::from_secs(30)),
        sleep_ack: None,
        caffeine_tx: crate::caffeine::spawn(tx.clone()),
        lock_state: SessionLockState::new(&globals, &qh),
        lock: None,
        lock_surfs: vec![],
        idle,
        idle_notes: vec![],
        idle_cfg: (0, 0),
        pointer: None,
        keyboard: None,
        enter_serial: 0,
        surfs: HashMap::new(),
        next_id: 1,
        ptr: None,
        press: None,
        last_click: None,
        kb_surf: None,
        mods: Modifiers::default(),
        res: Res { fonts: Fonts::with(&set_font), lock_fonts: Fonts::with(&lock_font), icons, font: set_font, lock_font, iset },
        st,
        set_saved,
        set_seen: Settings::default(),
        set_mtime: std::fs::metadata(config::settings_path()).and_then(|m| m.modified()).ok(),
        prefs_pending: false,
        last_sample: Instant::now(),
        tick_5s: Instant::now(),
        tick_15s: Instant::now(),
        tick_60s: Instant::now(),
        tick_bak_due: Instant::now() + Duration::from_secs(120),
        last_min: 99,
        palette_written: String::new(),
        wall_key: String::new(),
        wall_job: 0,
        wall_anim: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0)),
        wall_at: Instant::now(),
        wall_reload: false,
        theme_wave: None,
        theme_wave_seq: 0,
        wall_outline: None,
        quit: false,
        restart: false,
        tray_anchor: None,
        look_pending: (false, false),
        modal_at: None,
        mdrag: None,
    };

    // Inicia los hilos del compositor, IPC, D-Bus (notificaciones y bandeja), audio y música.
    {
        let tx = tx.clone();
        wm::spawn_stream(move |v| {
            let _ = tx.send(Msg::Wm(v));
        });
    }
    crate::ipc::serve(tx.clone());
    dbus::spawn(tx.clone(), app.st.set.agent_notif, app.st.set.agent_tray);
    // Primer inicio tras instalar: muestra el asistente inicial en Ajustes. welcome_tick lo abrirá cuando haya una pantalla;
    // al completarlo, se elimina la marca.
    app.st.welcome_due = crate::config::state_dir().join("first-run").exists();
    // Los diálogos de contraseña, la pantalla compartida y el montaje automático los gestiona un servicio separado; la segunda instancia termina sola.
    if crate::proc::have("aspire-agents") {
        App::spawn(&["aspire-agents".to_string()]);
    }
    app.st.mods_here = crate::welcome::Here::probe();
    crate::profile::refresh(None, tx.clone());
    audio::spawn(tx.clone());
    media::spawn(tx.clone());
    net::spawn_bt(tx.clone());
    net::refresh_wifi(tx.clone());
    crate::bright::spawn(tx.clone());
    crate::ddc::init(tx.clone());
    app.sleep_ack = Some(crate::sleep::spawn(tx.clone()));
    app.write_palette();
    crate::prefs::write_style(&app.st.set);
    // El responsable de los portales depende de los módulos instalados.
    crate::agents::write_portals(&app.st.set);
    // Al iniciar, la paleta del fondo normalmente no cambia y recolor no se ejecuta; prepara la imagen aquí.
    app.sync_wall();
    app.write_fx();
    crate::keys::write(&app.st.set);
    app.setup_idle();
    app.side_sync();
    // El primer listado completo de ventanas del compositor llega después de configurar la shell.

    handle
        .insert_source(Timer::from_duration(Duration::from_millis(300)), |_, _, app: &mut App| {
            app.tick();
            TimeoutAction::ToDuration(app.tick_interval())
        })
        .expect("timer");

    // Recibe inmediatamente los primeros eventos de monitores y asiento, antes del ciclo principal.
    let _ = queue.roundtrip(&mut app);
    let _ = queue.roundtrip(&mut app);
    WaylandSource::new(conn.clone(), queue).insert(handle.clone()).expect("wayland source");
    // Si se reinicia o la shell falla estando bloqueada, vuelve a bloquear la sesión antes del primer fotograma.
    if crate::lock::was_locked() {
        app.lock_now();
    } else {
        // Si no hay marca o pertenece a una sesión anterior (la shell falló bloqueada y luego se inició una sesión nueva),
        // informa a aspire-agents de que esta sesión no está bloqueada.
        crate::lock::flag(false);
    }
    // SIGTERM/SIGINT permiten una salida limpia mediante Drop (detiene wlsunset y scripts, y guarda los ajustes), si la pantalla no está bloqueada.
    static STOP_SIG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    extern "C" fn on_stop(_: libc::c_int) {
        STOP_SIG.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    // SAFETY: el manejador solo realiza un atomic store (seguro en contexto de señal asíncrona).
    unsafe {
        libc::signal(libc::SIGTERM, on_stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, on_stop as *const () as libc::sighandler_t);
    }
    app.flush();
    loop {
        if ev.dispatch(Some(Duration::from_secs(1)), &mut app).is_err() {
            break;
        }
        if STOP_SIG.load(std::sync::atomic::Ordering::Relaxed) && !app.st.locked {
            app.quit = true;
        }
        app.flush();
        if app.quit || app.restart {
            break;
        }
    }
    if app.quit {
        app.save_now();
    }
    if app.restart {
        app.save_now();
        // Usa exec en vez de salir: el ciclo de inicio automático del compositor no reinicia la shell tras una salida limpia.
        use std::os::unix::process::CommandExt;
        let args: Vec<String> = std::env::args().skip(1).collect();
        drop(app);
        let e = std::process::Command::new(aspire_px::paths::self_exe()).args(args).exec();
        eprintln!("restart: {e}");
        std::process::exit(1);
    }
}

impl App {
    // ── Superficies ─────────────────────────────────────────────────────────
    pub fn output_obj(&self, name: &str) -> Option<wl_output::WlOutput> {
        self.outputs.outputs().find(|o| self.outputs.info(o).and_then(|i| i.name.clone()).as_deref() == Some(name))
    }
    pub fn output_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        for o in self.outputs.outputs() {
            let Some(i) = self.outputs.info(&o) else { continue };
            let Some(name) = i.name.filter(|n| !n.is_empty()) else { continue };
            // ignorar salidas deshabilitadas con tamaño lógico 0×0 y evitar duplicados
            if i.logical_size.is_some_and(|(w, h)| w <= 0 || h <= 0) {
                continue;
            }
            if !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }
    pub fn output_size(&self, name: &str) -> (i32, i32) {
        self.outputs
            .outputs()
            .filter_map(|o| self.outputs.info(&o))
            .find(|i| i.name.as_deref() == Some(name))
            .and_then(|i| i.logical_size)
            .unwrap_or((1920, 1080))
    }
    /// Monitor con el que está interactuando actualmente la persona usuaria.
    pub fn focus_out(&self) -> String {
        let f = self.st.wm.focused_output();
        if !f.is_empty() && self.output_names().contains(&f) {
            return f;
        }
        self.output_names().into_iter().next().unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn mk(&mut self, kind: SKind, output: &str, layer: Layer, ns: &str, anchor: Anchor, size: (i32, i32), margin: (i32, i32, i32, i32), excl: i32, kb: KeyboardInteractivity) -> u32 {
        let surface = self.compositor.create_surface(&self.qh);
        let out = self.output_obj(output);
        // Si se solicitó una pantalla concreta que ya no existe, no pases None: el compositor podría colocar la superficie
        // en la pantalla activa y duplicar allí la barra o el fondo.
        if !output.is_empty() && out.is_none() {
            return 0;
        }
        let ls = self.layer_shell.create_layer_surface(&self.qh, surface, layer, Some(ns), out.as_ref());
        ls.set_anchor(anchor);
        ls.set_size(size.0.max(0) as u32, size.1.max(0) as u32);
        ls.set_margin(margin.0, margin.1, margin.2, margin.3);
        ls.set_exclusive_zone(excl);
        ls.set_keyboard_interactivity(kb);
        // Todas las superficies usan viewport: Dim/Catcher escalan un búfer 1×1; las demás usan uno en píxeles físicos.
        let viewport = self.viewporter.as_ref().map(|v| v.get_viewport(ls.wl_surface(), &self.qh, ()));
        let id = self.next_id;
        self.next_id += 1;
        let frac = self.frac_mgr.as_ref().map(|m| m.get_fractional_scale(ls.wl_surface(), &self.qh, id));
        ls.commit();
        self.surfs.insert(
            id,
            Surf {
                kind,
                layer: ls,
                output: output.to_string(),
                w: size.0,
                h: size.1,
                configured: false,
                pool: None,
                dirty: true,
                frame_pending: false,
                anim: false,
                zones: vec![],
                closing: false,
                born: Instant::now(),
                viewport,
                margin: (margin.3, margin.0),
                applied: (margin.3, margin.0),
                input: None,
                input_set: None,
                release_pool: false,
                fresh: true,
                fx: None,
                blur_set: vec![],
                anchor_side: String::new(),
                scale: 1.0,
                frac,
                drawn: 0,
                wl_out: out,
            },
        );
        id
    }

    pub fn find(&self, k: &SKind) -> Vec<u32> {
        self.surfs.iter().filter(|(_, s)| &s.kind == k && !s.closing).map(|(i, _)| *i).collect()
    }
    pub fn find_on(&self, k: &SKind, out: &str) -> Option<u32> {
        self.surfs.iter().find(|(_, s)| &s.kind == k && s.output == out && !s.closing).map(|(i, _)| *i)
    }
    pub fn dirty(&mut self, k: &SKind) {
        for s in self.surfs.values_mut() {
            if &s.kind == k {
                s.dirty = true;
            }
        }
    }
    pub fn dirty_where(&mut self, f: impl Fn(&SKind) -> bool) {
        for s in self.surfs.values_mut() {
            if f(&s.kind) {
                s.dirty = true;
            }
        }
    }
    /// Marca para redibujar todo lo que representa el estado, excepto el fondo.
    pub fn dirty_all(&mut self) {
        self.dirty_where(|k| *k != SKind::Wall);
        for l in self.lock_surfs.iter_mut() {
            l.dirty = true;
        }
    }
    pub fn destroy(&mut self, id: u32) {
        if let Some(s) = self.surfs.remove(&id) {
            if let Some(fx) = s.fx {
                fx.destroy();
            }
            if let Some(f) = s.frac {
                f.destroy();
            }
            if let Some(v) = s.viewport {
                v.destroy();
            }
            if self.ptr.map(|p| p.0) == Some(id) {
                self.ptr = None;
            }
            if self.kb_surf == Some(id) {
                self.kb_surf = None;
            }
            let trim = matches!(s.kind, SKind::Modal | SKind::Popup | SKind::Menu);
            self.drop_press(id);
            if trim {
                drop(s.pool);
                aspire_px::trim_heap();
            }
        }
    }

    /// La superficie desapareció; cancela su pulsación para evitar que la búsqueda o el arrastre queden atascados.
    fn drop_press(&mut self, id: u32) {
        if self.press.as_ref().is_some_and(|p| p.sid == id) {
            self.press = None;
            self.mdrag = None;
            self.st.seek = None;
        }
    }
    /// Cierra con animación o inmediatamente si las animaciones están desactivadas.
    pub fn close(&mut self, id: u32) {
        let anim = self.st.set.anim() && self.st.set.anim_close;
        if let Some(s) = self.surfs.get_mut(&id) {
            // Esta categoría está configurada para cerrarse inmediatamente (Ajustes → Animaciones).
            let instant = self.st.set.reveal_for(crate::render::anim_group(&s.kind), true) == "none";
            if !anim || instant || !s.configured {
                self.destroy(id);
                return;
            }
            if !s.closing {
                s.closing = true;
                s.born = Instant::now();
                s.dirty = true;
                s.layer.set_keyboard_interactivity(KeyboardInteractivity::None);
                // Permite que los clics atraviesen la superficie mientras se cierra.
                let r = Region::new(&self.compositor).ok();
                if let Some(r) = r {
                    s.layer.wl_surface().set_input_region(Some(r.wl_region()));
                }
                s.layer.commit();
            }
        }
        // Si se cierra durante una búsqueda (Esc), cancela la posición pendiente; conserva la pulsación hasta soltarla
        // para permitir arrastrar la cabecera incluso si la superficie de la ventana se recrea.
        if self.press.as_ref().is_some_and(|p| p.sid == id) {
            self.st.seek = None;
        }
    }
    pub fn close_kind(&mut self, k: &SKind) {
        for id in self.find(k) {
            self.close(id);
        }
    }

    pub fn destroy_kind(&mut self, k: &SKind) {
        let ids: Vec<u32> = self.surfs.iter().filter(|(_, s)| &s.kind == k).map(|(id, _)| *id).collect();
        for id in ids {
            self.destroy(id);
        }
    }

    pub fn ensure_output_surfaces(&mut self) {
        let names = self.output_names();
        // Elimina las superficies de monitores que ya no existen o cuyo wl_output fue reemplazado por el compositor.
        let gone: Vec<u32> = self
            .surfs
            .iter()
            .filter(|(_, s)| {
                if !names.contains(&s.output) {
                    return true;
                }
                if matches!(s.kind, SKind::Bar | SKind::Wall) && !s.output.is_empty() {
                    if let (Some(bound), Some(cur)) = (&s.wl_out, self.output_obj(&s.output)) {
                        return bound != &cur;
                    }
                }
                false
            })
            .map(|(i, _)| *i)
            .collect();
        for id in gone {
            self.destroy(id);
        }
        // skwd-paper dibuja el fondo de este monitor; elimina la superficie propia.
        let skwd: Vec<u32> = self.surfs.iter().filter(|(_, s)| s.kind == SKind::Wall && self.skwd_draws(&s.output)).map(|(i, _)| *i).collect();
        for id in skwd {
            self.destroy(id);
        }
        if !self.st.set.wall_engine {
            self.destroy_kind(&SKind::Wall);
        }
        // evitar duplicados de fondo en la misma pantalla
        let mut seen_wall = std::collections::HashSet::new();
        let dup_wall: Vec<u32> = self
            .surfs
            .iter()
            .filter(|(_, s)| s.kind == SKind::Wall && !s.closing)
            .filter_map(|(id, s)| if seen_wall.insert(s.output.clone()) { None } else { Some(*id) })
            .collect();
        for id in dup_wall {
            self.destroy(id);
        }
        for n in names {
            if self.st.set.wall_engine && self.find_on(&SKind::Wall, &n).is_none() && !self.skwd_draws(&n) {
                let id = self.mk(SKind::Wall, &n, Layer::Background, "aspire-wall", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
                if id == 0 {
                    continue;
                }
                // Deja que el ratón atraviese el fondo: no hay nada que pulsar y los eventos de entrada/salida del cursor
                // obligarían a redibujar toda la imagen.
                if let Some(s) = self.surfs.get_mut(&id) {
                    s.input = Some(vec![]);
                }
            }
        }
        self.sync_bar_outputs();
        // El monitor cambió de tamaño; recalcula el ancho de la barra porcentual con las nuevas dimensiones.
        self.sync_bar();
        self.sync_widgets();
        self.sync_dock();
        self.sync_lock_surfs();
        self.sync_wall();
    }

    pub fn toggle_bar(&mut self) {
        self.st.bar_hidden = !self.st.bar_hidden;
        if self.st.bar_hidden {
            for id in self.find(&SKind::Bar) {
                self.destroy(id);
            }
        }
        self.ensure_output_surfaces();
    }

    pub fn close_all(&mut self) {
        self.close_modal();
        self.close_popup();
        self.close_menu();
    }

    pub fn close_all_now(&mut self) {
        self.close_modal_now();
        self.close_popup_now();
        self.close_menu_now();
    }
}
