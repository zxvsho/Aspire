//! CLI de Loom. Toda la lógica vive en `loom-core`; este binario solo parsea
//! argumentos, llama al núcleo y presenta el resultado.

mod cli;
mod commands;
mod output;

use clap::Parser;
use cli::{Cli, Command};
use loom_core::error::{LoomError, Result};
use loom_core::store::Store;
use loom_core::tinty::Tinty;
use output::Out;
use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let code = if error.use_stderr() { 1 } else { 0 };
            let _ = error.print();
            return ExitCode::from(code);
        }
    };

    match run(cli) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("loom: {error}");
            ExitCode::from(exit_code(&error))
        }
    }
}

fn exit_code(error: &LoomError) -> u8 {
    match error {
        LoomError::MissingDependency(_) => 3,
        LoomError::Usage(_)
        | LoomError::Conflict(_)
        | LoomError::Ambiguous { .. }
        | LoomError::InvalidScheme(_)
        | LoomError::InvalidPalette(_)
        | LoomError::InvalidConfig { .. }
        | LoomError::Serialization(_) => 1,
        _ => 2,
    }
}

fn run(cli: Cli) -> Result<u8> {
    let out = Out {
        json: cli.json,
        quiet: cli.quiet,
        verbose: cli.verbose,
    };
    let store = Store::new()?;
    let tinty = Tinty::new();

    match cli.command {
        Command::Theme { action } => commands::theme::theme_command(&out, &store, &tinty, action)?,
        Command::Apply(args) => commands::apply::apply_command(&out, &store, &tinty, args)?,
        Command::Extract(args) => commands::extract::extract_command(&out, &store, args)?,
        Command::Adjust(args) => commands::extract::adjust_command(&out, &store, &tinty, args)?,
        Command::Revert { steps } => commands::apply::revert_command(&out, &store, steps)?,
        Command::History => commands::history::history_command(&out, &store)?,
        Command::Preview { scheme } => {
            commands::preview::preview_command(&out, &store, &tinty, scheme)?
        }
        Command::Status => commands::status::status_command(&out, &store, &tinty)?,
        Command::Config { action } => commands::config::config_command(&out, &store, action)?,
        Command::Color { action } => commands::color::color_command(&out, &store, &tinty, action)?,
        Command::Targets { action } => commands::color::targets_command(&out, action)?,
        Command::Doctor => return commands::doctor::doctor_command(&out, &store, &tinty),
        Command::Completions { shell } => commands::completions::completions(shell)?,
    }

    Ok(0)
}
