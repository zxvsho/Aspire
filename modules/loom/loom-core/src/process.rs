//! Ejecución de procesos externos con timeout y salida acotada.
//!
//! Toda llamada a un binario externo del crate pasa por [`run_command`]. Al
//! vencer el timeout se mata el proceso y se devuelve [`LoomError::Timeout`].

use crate::error::{LoomError, Result};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Timeout por defecto para comandos locales.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
/// Timeout para tinty y operaciones de red.
pub const EXTERNAL_TIMEOUT: Duration = Duration::from_secs(15);
/// Máximo de bytes que se conservan por flujo (stdout/stderr).
pub const OUTPUT_LIMIT: usize = 1024 * 1024;

const POLL_INTERVAL: Duration = Duration::from_millis(5);
const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

/// Resultado de un proceso externo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandOutput {
    pub status: i32,
    pub stdout: String,
    pub stderr: String,
    pub truncated: bool,
}

impl CommandOutput {
    pub fn success(&self) -> bool {
        self.status == 0
    }

    /// Últimas `max` líneas de stderr, para mensajes de error.
    pub fn stderr_tail(&self, max: usize) -> String {
        let text = self.stderr.trim();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(max)..].join("\n")
    }
}

enum Stream {
    Stdout,
    Stderr,
}

fn read_limited(mut reader: impl Read + Send + 'static, limit: usize) -> (Vec<u8>, bool) {
    let mut kept = Vec::new();
    let mut truncated = false;
    let mut buffer = [0u8; 8192];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                if kept.len() < limit {
                    let room = limit - kept.len();
                    let take = read.min(room);
                    kept.extend_from_slice(&buffer[..take]);
                    truncated |= take < read;
                } else {
                    truncated = true;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        }
    }
    (kept, truncated)
}

fn drain(
    receiver: &mpsc::Receiver<(Stream, Vec<u8>, bool)>,
    stdout: &mut Vec<u8>,
    stderr: &mut Vec<u8>,
    truncated: &mut bool,
    pending: usize,
) {
    for _ in 0..pending {
        let Ok((stream, bytes, was_truncated)) = receiver.recv_timeout(DRAIN_TIMEOUT) else {
            break;
        };
        *truncated |= was_truncated;
        match stream {
            Stream::Stdout => *stdout = bytes,
            Stream::Stderr => *stderr = bytes,
        }
    }
}

/// Arranca el proceso. Reintenta brevemente `ETXTBSY` (26): en Linux `exec`
/// falla si el binario o script se está escribiendo en ese instante, algo
/// habitual con scripts generados por el propio escritorio.
fn spawn_with_retry(program: &str, args: &[&str]) -> Result<std::process::Child> {
    const ETXTBSY: i32 = 26;
    const MAX_ATTEMPTS: u32 = 50;
    let mut attempt = 0;
    loop {
        let result = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        match result {
            Ok(child) => return Ok(child),
            Err(error) if error.raw_os_error() == Some(ETXTBSY) && attempt < MAX_ATTEMPTS => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(error) => {
                return Err(match error.kind() {
                    std::io::ErrorKind::NotFound => {
                        LoomError::MissingDependency(program.to_string())
                    }
                    _ => LoomError::IoPlain(error),
                });
            }
        }
    }
}

/// Devuelve true si `program` está en PATH.
pub fn command_exists(program: &str) -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
        .unwrap_or(false)
}

/// Ejecuta `programa` con `argumentos` y mata el proceso al vencer `timeout`.
pub fn run_command(program: &str, args: &[&str], timeout: Duration) -> Result<CommandOutput> {
    run_command_with_limit(program, args, timeout, OUTPUT_LIMIT)
}

/// Como [`run_command`], con un límite de salida distinto por flujo.
///
/// `tinty list --json` supera 1 MiB con un repositorio grande; los comandos
/// que lo necesiten piden un límite mayor sin desactivar la cota.
pub fn run_command_with_limit(
    program: &str,
    args: &[&str],
    timeout: Duration,
    limit: usize,
) -> Result<CommandOutput> {
    let mut child = spawn_with_retry(program, args)?;

    let (sender, receiver) = mpsc::channel::<(Stream, Vec<u8>, bool)>();
    let mut readers = 0;
    if let Some(stdout) = child.stdout.take() {
        let sender = sender.clone();
        std::thread::spawn(move || {
            let (bytes, truncated) = read_limited(stdout, limit);
            let _ = sender.send((Stream::Stdout, bytes, truncated));
        });
        readers += 1;
    }
    if let Some(stderr) = child.stderr.take() {
        let sender = sender.clone();
        std::thread::spawn(move || {
            let (bytes, truncated) = read_limited(stderr, limit);
            let _ = sender.send((Stream::Stderr, bytes, truncated));
        });
        readers += 1;
    }
    drop(sender);

    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(LoomError::IoPlain(error));
            }
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            // Drenar para que los hilos lectores terminen; el resultado se descarta.
            let (mut stdout, mut stderr, mut truncated) = (Vec::new(), Vec::new(), false);
            drain(&receiver, &mut stdout, &mut stderr, &mut truncated, readers);
            return Err(LoomError::Timeout {
                program: program.to_string(),
                millis: timeout.as_millis().min(u64::MAX as u128) as u64,
            });
        }
        std::thread::sleep(POLL_INTERVAL);
    };

    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let mut truncated = false;
    drain(&receiver, &mut stdout, &mut stderr, &mut truncated, readers);

    Ok(CommandOutput {
        status: status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&stderr).into_owned(),
        truncated,
    })
}

/// Como [`run_command`], pero un estado distinto de cero es un error.
pub fn run_checked(program: &str, args: &[&str], timeout: Duration) -> Result<CommandOutput> {
    run_checked_with_limit(program, args, timeout, OUTPUT_LIMIT)
}

/// Como [`run_checked`], con un límite de salida explícito.
pub fn run_checked_with_limit(
    program: &str,
    args: &[&str],
    timeout: Duration,
    limit: usize,
) -> Result<CommandOutput> {
    let output = run_command_with_limit(program, args, timeout, limit)?;
    if output.success() {
        return Ok(output);
    }
    Err(LoomError::CommandFailed {
        program: program.to_string(),
        status: output.status,
        stderr: output.stderr_tail(20),
    })
}

/// Busca un ejecutable en `PATH` y comprueba que sea ejecutable.
pub fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(program))
        .find(|candidate| is_executable_file(candidate))
}

#[cfg(unix)]
fn is_executable_file(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .map(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &std::path::Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captures_stdout_and_status() {
        let output = run_command("/bin/sh", &["-c", "printf hola"], DEFAULT_TIMEOUT)
            .expect("el comando debe ejecutarse");
        assert_eq!(output.status, 0);
        assert_eq!(output.stdout, "hola");
        assert!(output.success());
    }

    #[test]
    fn checked_reports_stderr_and_exit_code() {
        let error = run_checked(
            "/bin/sh",
            &["-c", "printf boom >&2; exit 7"],
            DEFAULT_TIMEOUT,
        )
        .expect_err("debe fallar");
        match error {
            LoomError::CommandFailed { status, stderr, .. } => {
                assert_eq!(status, 7);
                assert!(stderr.contains("boom"));
            }
            other => panic!("error inesperado: {other:?}"),
        }
    }

    #[test]
    fn kills_process_on_timeout() {
        let error = run_command("/bin/sh", &["-c", "sleep 5"], Duration::from_millis(150))
            .expect_err("debe vencer el timeout");
        assert!(matches!(error, LoomError::Timeout { .. }));
    }

    #[test]
    fn missing_program_is_a_dependency_error() {
        let error =
            run_command("loom-no-existe-xyz", &[], DEFAULT_TIMEOUT).expect_err("no debe existir");
        assert!(
            matches!(error, LoomError::MissingDependency(program) if program == "loom-no-existe-xyz")
        );
    }

    #[test]
    fn truncates_output_above_the_limit() {
        // 2 MiB de 'a'; solo se conserva OUTPUT_LIMIT.
        let output = run_command(
            "/bin/sh",
            &[
                "-c",
                "dd if=/dev/zero bs=1024 count=2048 2>/dev/null | tr '\\000' a",
            ],
            Duration::from_secs(10),
        )
        .expect("el comando debe ejecutarse");
        assert!(output.truncated);
        assert_eq!(output.stdout.len(), OUTPUT_LIMIT);
    }

    #[test]
    fn custom_limit_keeps_more_output() {
        let output = run_command_with_limit(
            "/bin/sh",
            &[
                "-c",
                "dd if=/dev/zero bs=1024 count=2048 2>/dev/null | tr '\\000' a",
            ],
            Duration::from_secs(10),
            4 * 1024 * 1024,
        )
        .expect("el comando debe ejecutarse");
        assert!(!output.truncated);
        assert_eq!(output.stdout.len(), 2 * 1024 * 1024);
    }

    #[test]
    fn finds_sh_in_path() {
        assert!(which("sh").is_some());
        assert!(which("loom-no-existe-xyz").is_none());
    }
}
