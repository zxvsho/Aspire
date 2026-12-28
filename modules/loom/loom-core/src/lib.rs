//! `loom-core`: lógica de Loom, el motor de color del rice Aspire.
//!
//! Reglas del crate:
//! - Sin UI y sin async.
//! - Errores tipados con [`thiserror`]; nada de `unwrap()`/`expect()` fuera de tests.
//! - Los procesos externos pasan siempre por [`process::run_command`], con timeout.
//! - Los temas se guardan como YAML local; la activación se delega exclusivamente
//!   en Aspire Shell.
//!
//! Loom es dueño del modelo de esquema, el almacén y la lógica de paletas.

pub mod apply;
pub mod color;
pub mod doctor;
pub mod error;
pub mod extract;
pub mod lookup;
pub mod process;
pub mod scheme;
pub mod status;
pub mod store;
pub mod tinty;
pub mod wallhaven;

pub use error::{LoomError, Result};
