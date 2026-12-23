//! `loom completions`: autocompletado para bash, zsh y fish.

use crate::cli::{Cli, CompletionShell};
use clap::CommandFactory;
use clap_complete::Shell;
use loom_core::error::Result;
use std::io::Write;

pub(crate) fn completions(shell: CompletionShell) -> Result<()> {
    let mut command = Cli::command();
    let generator: Shell = shell.into();
    // Se genera en memoria: así un `| head` que cierra la tubería no hace
    // panic dentro de `clap_complete` al fallar la escritura.
    let mut buffer = Vec::new();
    clap_complete::generate(generator, &mut command, "loom", &mut buffer);
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(&buffer);
    let _ = stdout.flush();
    Ok(())
}
