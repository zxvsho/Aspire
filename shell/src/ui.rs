// Acciones de las paneles de la shell. La UI misma (botones, campos, zonas) — común, en aspire-px:
// también la dibujan el gestor de archivos y los diálogos.

pub use aspire_px::ui::{Cur, Field, Tone};

pub type Ui<'a, 'b> = aspire_px::ui::Ui<'a, 'b, Act>;
pub type Zone = aspire_px::ui::Zone<Act>;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// silencia los clics (fondo de la panel)
    Block,
    CloseModal,
    // barra
    Launcher,
    Power,
    Settings,
    Ws(u64),
    /// lugar vacío bajo la tarjeta con este número (cuadraditos «siempre N», workspaces.rs)
    WsAt(u32),
    Task(u64),
    Tray(String),
    Kb,
    Popup(&'static str),
    // lanzador
    LRun(usize),
    /// clic en una línea del búfer: solo seleccionar (la vista previa está a la derecha), Enter — copiar
    LSelect(usize),
    /// rueda sobre la vista previa del búfer: desplazar el texto
    ClipPrev,
    LPin(usize),
    LDel(usize),
    LWipe,
    // alimentación
    PowerDo(usize),
    // configuración
    STab(&'static str),
    /// primera configuración (welcome.rs): paso, atrás/delante, idioma, estilo, módulo, instalación
    WStep(usize),
    WBack,
    WNext,
    WLang(&'static str),
    WPlain(bool),
    WMod(usize),
    WInstall,
    /// «todas las configuraciones» del paso: número de pestaña, u8::MAX — volver al paso
    WMore(u8),
    /// selección en la página del asistente: qué exactamente, ver wizpages::set
    WSet(&'static str),
    /// pregunta al cerrar el asistente: 0 — continuar, 1 — cerrar y volver más tarde, 2 — no mostrar más
    WLeave(u8),
    /// configuración → aspecto: conjunto de iconos / cursores por número de tarjeta (iconsets.rs)
    SIconSet(usize),
    SCursorSet(usize),
    /// rueda sobre el contenido de la pestaña y sobre la lista de pestañas
    SScroll,
    SSideScroll,
    SPreset(usize),
    SBool(&'static str),
    /// Ajustes → Fuentes: abrir el buscador para un destino o elegir una familia.
    FontPick(&'static str),
    FontSet(String),
    /// configuración → color → programas: ¿colorear esta programa? (config::THEME_APPS)
    SThemeApp(&'static str),
    /// plantilla propia, modificada a mano, — sobrescribir (#27)
    STplForce(usize),
    /// plantilla propia: activar o desactivar (#31, templatesOff)
    STplToggle(usize),
    /// catálogo de apps: encender/apagar la plantilla i (la añade si falta, si no alterna templatesOff)
    STplPick(usize),
    SSlider(&'static str, f32, f32, i32),
    SCycle(&'static str),
    /// lugar en el esquema de pantalla: barra (bar_pos), tarjetas de notificaciones (notif_pos), OSD (osd_pos) — el valor de inmediato
    SPlace(&'static str, &'static str),
    /// configuración → animaciones: grupo (config::ANIM_GROUPS) y qué cambiar en él (animtab.rs)
    SAnim(u8, u8),
    /// número en píxeles (config::NUMS): paso hacia abajo (-1) o hacia arriba (+1); la rueda también
    SNum(&'static str, i32),
    /// pestaña «actualizaciones»: elegir, a dónde volver («prev» — la última compilación, y no la versión)
    UpdSel(String),
    /// pestaña «fondos» (wall.rs)
    SWall(&'static str),
    /// pestaña «compilador» (mangotab.rs): animaciones, diseños de espacios, reglas de apps
    Comp(&'static str),
    CompDel(usize),
    /// selección de fondos (walls.rs): celda, rueda sobre la cuadrícula, otra carpeta, otro archivo, atrás
    WallPick(usize),
    WallsScroll,
    WallsStep(i32),
    WallsDir,
    WallsFile,
    WallsBack,
    /// módulo de la barra en la pestaña «barra»: arrastrar (lado, índice), nuevo, quitar
    SModDrag(usize, usize),
    SModNew(String),
    /// clic en un módulo-escritorio: su comando
    Plug(String),
    NightToggle,
    ReplySend,
    CameraBlock(bool),
    SModDel(usize, usize),
    /// propias temáticas: aplicar, eliminar (themetab.rs)
    STheme(usize),
    SThemeDel(usize),
    SWidgetAdd(&'static str),
    SWidgetDel(u32),
    SWidgetOpt(u32, &'static str),
    SWidgetSel(u32),
    SEdit,
    SResetPos,
    SField(&'static str),
    /// Settings → keys: record or restore a MangoWM binding.
    KeyCapture(&'static str),
    /// Ajustes → teclas: capturar la tecla de un atajo propio (`usize::MAX` — uno nuevo).
    KeyCaptureCustom(usize),
    /// Ajustes → teclas: guardar el atajo propio (comando + tecla) o borrar el de índice.
    CustomAdd,
    CustomDel(usize),
    /// Settings → keys: show shortcuts in a category.
    KeyCategory(&'static str),
    KeyReset(&'static str),
    /// configuración → barra → escritorios: campo y paso (±1), ¿qué conjunto ajustamos (workspaces.rs)?
    SWs(&'static str, i32),
    // menú
    Menu(usize),
    MenuBack,
    // burbujas
    CalMonth(i32),
    /// control deslizante de brillo en la burbuja: -1 — iluminación del portátil, N — monitor N según DDC/CI (ddc.rs)
    Bright(i32),
    /// panel de control: abrir su página (net bt sound bright) o volver (#39)
    CtlPage(&'static str),
    CtlBack,
    VolSlider,
    /// panel de control (control.rs): cursores verticales de brillo y de volumen
    CtlVol,
    CtlBright,
    /// lugar vacío de la barra: PDR (clic derecho) — panel de control
    BarBg,
    /// bloquear la pantalla ahora (cuadrado de la barra)
    LockNow,
    /// configuración → barra: cuadrado del panel de control en activar/desactivar
    SCtlTile(&'static str),
    VolMute,
    Sink(String),
    /// conector de salida (salida, conector): columnas o audífonos de una tarjeta
    SinkPort(String, String),
    /// micrófono por defecto (burbuja de sonido, #10)
    Source(String),
    MicSlider,
    MicMute,
    AppVol(u32),
    AppMute(u32),
    /// reasignar el flujo de una programa al siguiente salida de sonido (soundtab.rs)
    StreamSink(u32),
    MediaPlay,
    MediaNext,
    MediaPrev,
    /// avanzar por la línea de posición (arrastrar; la propia avanzación — al soltar)
    MediaSeek,
    /// vista de la burbuja de música — siguiente (#13)
    MediaView,
    /// cabecera de la burbuja de música: otro reproductor (#24)
    MediaPlayer,
    Wifi(bool),
    WifiNet(String),
    WifiShare,
    WifiQrHide,
    WifiRescan,
    WifiQr,
    BtPower(bool),
    BtDev(String),
    BtScan,
    /// olvidar el dispositivo asociado (#36)
    BtForget(String),
    /// configuración → bluetooth: todos los dispositivos (#36)
    BtSettings,
    /// copias de seguridad (backups.rs): guardar ahora, elegir la programación y la retención
    BakSave,
    BakOutside,
    BakSchedule,
    BakKeep,
    BakSure(String),
    BakRestore(String),
    BakExport(String),
    BakDelete(String),
    BakImport,
    /// cerrar la burbuja y abrir la pestaña de configuración (panel de control → «configurar barra»)
    OpenTab(&'static str),
    /// detener la transmisión de PipeWire
    CastStop(u64),
    /// clic en una ventana para ocultar su programa de las transmisiones (o volverlo)
    CastPick,
    Dnd,
    NotifClear,
    NotifDel(u32),
    #[allow(clippy::enum_variant_names)]
    NotifAct(u32, String),
    NotifClick(u32),
    SysMon,
    /// cabecera de la ventana de configuración: arrastrar — la ventana se mueve
    MDrag,
    // widgets
    WDrag(u32),
    WMenu(u32),
    EditDone,
    /// clic o arrastre de un elemento del dock; las posiciones fijadas se pueden reordenar.
    DockDrag(usize),
    DockLauncher,
    DockTrash,
    DockPin(String, i32),
    LockField,
    Prof(String),
    Disp(&'static str),
    DispSel(usize),
    DispDrag(usize),
}

impl Act {
    pub fn is_drag(&self) -> bool {
        matches!(self, Act::SSlider(..) | Act::VolSlider | Act::CtlVol | Act::CtlBright | Act::Bright(_) | Act::MicSlider | Act::AppVol(_) | Act::MediaSeek | Act::MDrag | Act::WDrag(_) | Act::DispDrag(_) | Act::SModDrag(..) | Act::SModNew(_) | Act::DockDrag(_))
    }
}

impl aspire_px::ui::Action for Act {
    fn block() -> Self {
        Act::Block
    }
}
