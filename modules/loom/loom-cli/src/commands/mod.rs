//! Implementación de los subcomandos. Cada módulo corresponde a un grupo de
//! la CLI y delega toda la lógica en `loom-core`.

pub(crate) mod apply;
pub(crate) mod color;
pub(crate) mod completions;
pub(crate) mod config;
pub(crate) mod doctor;
pub(crate) mod extract;
pub(crate) mod history;
pub(crate) mod preview;
pub(crate) mod status;
pub(crate) mod theme;
pub(crate) mod util;
