// Todo, sobre lo que se puede hacer clic en la ventana de archivos.

use crate::fm::Mode;
use crate::fsx::Sort;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Block,
    Back,
    Fwd,
    Up,
    PathBar,
    Crumb(PathBuf),
    PathField,
    /// lugar de la barra lateral (número en Fm::side)
    Place(usize),
    /// título del sección de la barra lateral: places | devices | network — plegar
    Section(&'static str),
    /// lugar vacío de la barra lateral (rueda, clic derecho)
    Side,
    Dev(usize),
    Eject(usize),
    /// «conectar a un servidor…» en la sección «red»
    Connect,
    /// campo de la ventana de conexión: 0 dirección, 1 login, 2 contraseña
    DlgFocus(u8),
    Item(usize, usize),
    Bg(usize),
    Bar(usize),
    ColSort(Sort),
    Tab(usize),
    TabClose(usize),
    TabNew,
    ModeBtn(Mode),
    SplitBtn,
    InfoBtn,
    MenuBtn,
    SearchBtn,
    FilterField,
    FilterClear,
    MItem(usize),
    MSub(usize),
    MenuBg,
    Dlg(&'static str),
    DlgField,
    DlgApp(usize),
    /// carpeta de destino o lugar de la barra lateral del selector «переместить в…»
    MoveDir(PathBuf),
    DlgBit(u32),
    /// propiedades: hacer clic sobre un valor lo copia (#2)
    DlgCopy(String),
    SBool(&'static str),
    SCycle(&'static str),
    SZoom,
    PickOk,
    PickCancel,
    PickName,
    /// campo de renombrar en el lugar: la rueda pone el cursor y lo selecciona
    RenameField,
    PickFilter,
    JobCancel(u32),
    Toast,
    Drag,
    Dim,
}

impl aspire_px::ui::Action for Act {
    fn block() -> Self {
        Act::Block
    }
}

pub type Ui<'a, 'b> = aspire_px::ui::Ui<'a, 'b, Act>;
