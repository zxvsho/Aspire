use crate::app::{App, Msg};
use crate::dbus::Incoming;
use crate::gfx::Img;
use std::process::Command;

fn pick() -> Result<Option<[u8; 3]>, String> {
    if crate::proc::have("slurp") && crate::proc::have("grim") {
        let selection = Command::new("slurp").arg("-p").output().map_err(|error| error.to_string())?;
        let geometry = String::from_utf8_lossy(&selection.stdout).trim().to_string();
        if !selection.status.success() || geometry.is_empty() {
            return Ok(None);
        }
        let image = Command::new("grim").args(["-g", &geometry, "-t", "ppm", "-"]).output().map_err(|error| error.to_string())?;
        if !image.status.success() {
            return Err(String::from_utf8_lossy(&image.stderr).trim().to_string());
        }
        return Ok(image.stdout.last_chunk::<3>().copied());
    }
    Err(crate::tf!("нужны grim и slurp", "grim and slurp are required", "são necessários grim e slurp"))
}

impl App {
    pub fn dropper(&mut self) {
        self.close_popup();
        let tx = self.tx.clone();
        let _ = std::thread::Builder::new().name("dropper".into()).spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            let result = pick();
            if let Ok(Some([r, g, b])) = &result {
                crate::launcher::wl_copy(format!("#{:02x}{:02x}{:02x}", r, g, b).into_bytes(), "text/plain;charset=utf-8");
            }
            let _ = tx.send(Msg::Picked(result));
        });
    }

    pub fn dropped(&mut self, result: Result<Option<[u8; 3]>, String>) {
        match result {
            Ok(None) => {}
            Ok(Some([r, g, b])) => {
                let color = u32::from_be_bytes([255, r, g, b]);
                let image = Some(Img { w: 32, h: 32, px: vec![color; 32 * 32] });
                self.on_notif(Incoming {
                    id: 9_390_000,
                    app: "Aspire".into(),
                    icon: String::new(),
                    summary: format!("#{r:02x}{g:02x}{b:02x}"),
                    body: crate::tf!("цвет скопирован", "colour copied", "cor copiada"),
                    actions: vec![],
                    urgency: 0,
                    image,
                    timeout: 4000,
                });
            }
            Err(error) => self.toast_note(&crate::tf!("пипетка не открылась", "the colour picker did not open", "o conta-gotas não abriu"), &error),
        }
    }
}