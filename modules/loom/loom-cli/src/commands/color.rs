//! Comandos de overrides/targets (legado Aspire). En modo independiente Loom
//! aplica por export + hooks + wallpaper backend; estos comandos quedan como no-op.
use crate::cli::{ColorCommand, TargetsCommand};
use crate::output::Out;
use loom_core::error::{LoomError, Result};
use loom_core::store::Store;
use loom_core::tinty::Tinty;

pub(crate) fn color_command(_out: &Out, _store: &Store, _tinty: &Tinty, _action: ColorCommand) -> Result<()> {
    Err(LoomError::Usage("comando no disponible: Loom ahora es independiente. Usa hooks en ~/.config/loom/config.toml y los archivos exportados en ~/.local/share/loom/ (current.yaml/json).".into()))
}

pub(crate) fn targets_command(_out: &Out, _action: TargetsCommand) -> Result<()> {
    Err(LoomError::Usage("comando no disponible: Loom ahora es independiente. Configura hooks/targets en ~/.config/loom/config.toml.".into()))
}
