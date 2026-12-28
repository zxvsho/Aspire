// Informa sobre bloqueos de cuenta registrados por pam_faillock. Solo lee el estado del sistema;
// no borra intentos ni modifica la política administrada por PAM.

use std::time::{SystemTime, UNIX_EPOCH};

struct Config {
    dir: String,
    deny: usize,
    unlock: u64,
    interval: u64,
}

fn config(text: &str) -> Config {
    let mut c = Config {
        dir: "/run/faillock".into(),
        deny: 3,
        unlock: 600,
        interval: 900,
    };
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("");
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        match key {
            "dir" if value.starts_with('/') => c.dir = value.into(),
            "deny" => c.deny = value.parse().unwrap_or(c.deny),
            "unlock_time" => {
                c.unlock = if value == "never" {
                    0
                } else {
                    value.parse().unwrap_or(c.unlock)
                }
            }
            "fail_interval" => c.interval = value.parse().unwrap_or(c.interval),
            _ => {}
        }
    }
    c
}

fn failures(data: &[u8]) -> Vec<u64> {
    data.chunks_exact(64)
        .filter(|record| u16::from_ne_bytes([record[54], record[55]]) & 1 != 0)
        .map(|record| {
            u64::from_ne_bytes([
                record[56], record[57], record[58], record[59], record[60], record[61], record[62],
                record[63],
            ])
        })
        .collect()
}

fn remaining(c: &Config, mut times: Vec<u64>, now: u64) -> Option<u64> {
    times.sort_unstable();
    let last = *times.last()?;
    let recent = times
        .iter()
        .filter(|time| last.saturating_sub(**time) < c.interval)
        .count();
    if c.deny == 0 || recent < c.deny {
        return None;
    }
    if c.unlock == 0 {
        return Some(u64::MAX);
    }
    last.checked_add(c.unlock)?
        .checked_sub(now)
        .filter(|seconds| *seconds > 0)
}

/// Devuelve los segundos restantes de un bloqueo activo; `u64::MAX` significa que requiere desbloqueo administrativo.
pub fn locked(user: &str) -> Option<u64> {
    if user.is_empty() || user.contains('/') || user.starts_with('.') {
        return None;
    }
    let c = config(&std::fs::read_to_string("/etc/security/faillock.conf").unwrap_or_default());
    let path = std::path::Path::new(&c.dir).join(user);
    let data = crate::paths::read_capped(&path, 1 << 16)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    remaining(&c, failures(&data), now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(valid: u16, time: u64) -> Vec<u8> {
        let mut bytes = vec![0; 64];
        bytes[54..56].copy_from_slice(&valid.to_ne_bytes());
        bytes[56..64].copy_from_slice(&time.to_ne_bytes());
        bytes
    }

    #[test]
    fn three_recent_failures_apply_the_configured_unlock_time() {
        let c = config("# deny = 9\n deny = 3\nunlock_time = 600 # seconds\n");
        let data = [record(1, 1000), record(1, 1001), record(1, 1003)].concat();
        assert_eq!(remaining(&c, failures(&data), 1100), Some(503));
        assert_eq!(remaining(&c, failures(&data), 1603), None);
        let cleared = [record(1, 1000), record(0, 1001), record(1, 1003)].concat();
        assert_eq!(remaining(&c, failures(&cleared), 1100), None);
    }

    #[test]
    fn administrator_policy_and_invalid_users_are_respected() {
        let c = config("deny = 5\nunlock_time = never\n");
        let two = [record(1, 10), record(1, 11)].concat();
        assert_eq!(remaining(&c, failures(&two), 12), None);
        let five: Vec<u8> = (0..5).flat_map(|i| record(1, 10 + i)).collect();
        assert_eq!(remaining(&c, failures(&five), 1_000_000), Some(u64::MAX));
        assert_eq!(remaining(&config("deny = 0"), failures(&five), 12), None);
        assert_eq!(locked("../root"), None);
        assert_eq!(locked(".hidden"), None);
    }
}
