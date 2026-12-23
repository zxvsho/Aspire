//! `loom-core`: lógica de Loom, el motor de color del rice Aspire.
//!
//! Reglas del crate:
//! - Sin UI y sin async.
//! - Errores tipados con [`thiserror`]; nada de `unwrap()`/`expect()` fuera de tests.
//! - Los procesos externos pasan siempre por [`process::run_command`], con timeout.
//! - La publicación del tema (plantillas, MangoWM, recargas, fondo) se delega en
//!   `aspire-core`, que es el único motor que consumen las apps del rice.
//!
//! Loom es dueño del modelo de esquema, de la lectura de tinty, del almacén
//! propio y de la aplicación transaccional; `aspire-core` publica el resultado.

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
pub mod targets;
pub mod tinty;
pub mod wallhaven;

pub use error::{LoomError, Result};
