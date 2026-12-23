use crate::app::{App, Msg, SKind};
use std::path::Path;
use std::process::Command;
use std::thread;

const BLOCK_FILE: &str = "/etc/modprobe.d/aspire-camera.conf";

const ROOT_SCRIPT: &str = r#"
set -u
action=${1:-}
blacklist=/etc/modprobe.d/aspire-camera.conf

case "$action" in
    block)
        printf '%s\n' 'blacklist uvcvideo' > "$blacklist" || exit 1
        for entry in /sys/bus/usb/devices/*:*/bInterfaceClass; do
            [[ -r "$entry" && $(<"$entry") == 0e ]] || continue
            iface=${entry%/bInterfaceClass}; iface=${iface##*/}
            [[ -e /sys/bus/usb/drivers/uvcvideo/$iface ]] &&
                printf '%s\n' "$iface" > /sys/bus/usb/drivers/uvcvideo/unbind 2>/dev/null
        done
        /usr/bin/modprobe -r uvcvideo 2>/dev/null
        exit 0
        ;;
    unblock)
        /usr/bin/rm -f "$blacklist" || exit 1
        /usr/bin/modprobe uvcvideo 2>/dev/null
        for entry in /sys/bus/usb/devices/*:*/bInterfaceClass; do
            [[ -r "$entry" && $(<"$entry") == 0e ]] || continue
            iface=${entry%/bInterfaceClass}; iface=${iface##*/}
            [[ -d /sys/bus/usb/drivers/uvcvideo ]] || break
            [[ -e /sys/bus/usb/drivers/uvcvideo/$iface ]] ||
                printf '%s\n' "$iface" > /sys/bus/usb/drivers/uvcvideo/bind 2>/dev/null
        done
        exit 0
        ;;
    *) exit 2 ;;
esac
"#;

pub fn blocked() -> bool {
    Path::new(BLOCK_FILE).is_file()
}

fn set_blocked(block: bool) -> Result<bool, String> {
    let action = if block { "block" } else { "unblock" };
    let status = Command::new("pkexec")
        .args(["/usr/bin/bash", "-c", ROOT_SCRIPT, "aspire-camera", action])
        .status()
        .map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(crate::tf!(
            "запрос авторизации отменен или состояние камеры не подтвердилось",
            "Authorization was cancelled or the camera state could not be verified",
            "A autorização foi cancelada ou o estado da câmera não pôde ser confirmado"
        ));
    }
    if blocked() != block {
        return Err(crate::tf!(
            "состояние камеры не изменилось",
            "The camera state did not change",
            "O estado da câmera não mudou"
        ));
    }
    Ok(block)
}

impl App {
    pub fn camera_block_request(&mut self, block: bool) {
        if self.st.camera_block_pending {
            return;
        }
        self.st.camera_block_pending = true;
        self.dirty(&SKind::Modal);
        let tx = self.tx.clone();
        if let Err(error) = thread::Builder::new()
            .name("camera-block".into())
            .spawn(move || {
                let _ = tx.send(Msg::CameraBlock(set_blocked(block)));
            })
        {
            self.st.camera_block_pending = false;
            self.toast_note(
                &crate::tf!(
                    "приватность камеры",
                    "Camera privacy",
                    "Privacidade da câmera"
                ),
                &format!(
                    "{}: {error}",
                    crate::tf!(
                        "не удалось начать запрос авторизации",
                        "Could not start the authorization request",
                        "Não foi possível iniciar a solicitação de autorização"
                    )
                ),
            );
            self.dirty(&SKind::Modal);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ROOT_SCRIPT;
    use std::process::Command;

    #[test]
    fn privileged_camera_script_has_valid_bash_syntax() {
        let output = Command::new("bash")
            .args(["-n", "-c", ROOT_SCRIPT])
            .output()
            .expect("bash must be available");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
