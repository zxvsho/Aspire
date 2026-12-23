// Respuesta directa de una notificación (posibilidad «inline-reply» org.freedesktop.Notifications): del
// mensajero que la propone (Telegram Desktop, algunos clientes Matrix y de correo), en la tarjeta el botón «responder»;
// ella abre esta ventana, Enter envía el texto como señal
// NotificationReplied. El texto no se guarda ni en disco ni en el portapapeles.
// i18n: inline pairs

use crate::app::{App, Modal, SKind, State};
use crate::font::PX;
use crate::gfx::R;
use crate::ui::{Act, Field, Tone, Ui};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, Keysym};

pub const SIZE: (i32, i32) = (460, 150);

/// a quién respondemos: notificación, programa y título (sobre el campo)
#[derive(Default)]
pub struct Reply {
    pub id: u32,
    pub app: String,
    pub summary: String,
    pub field: Field,
}

pub fn draw(ui: &mut Ui, st: &State, w: i32, h: i32) {
    let t = ui.t;
    let r = &st.reply;
    let fr = R::new(0, 0, w - 8, h - 8);
    ui.frame(fr, true);
    ui.header(R::new(1, 1, fr.w - 2, 30), "send", &crate::tf!("ответ · {}", "reply · {}", "responder · {}", r.app), "");
    ui.ghost(R::new(fr.right() - 28, 5, 24, 22), "close", Act::CloseModal);
    // sobre el tema de la respuesta: título de la notificación, cómo llegó (no se traduce)
    ui.cv.text_in(ui.f, PX, R::new(14, 40, fr.w - 28, 20), &r.summary, t.text_dim);
    ui.field(R::new(14, 64, fr.w - 28, 30), &r.field, "напиши ответ… Enter — отправить", true, false, Act::Block);
    let bw = 120;
    ui.button(R::new(fr.right() - 14 - bw, 104, bw, 26), "отправить", "send", Tone::Primary, false, !r.field.text.trim().is_empty(), Act::ReplySend);
    ui.button(R::new(fr.right() - 22 - 2 * bw, 104, bw, 26), "отмена", "close", Tone::Plain, false, true, Act::CloseModal);
}

impl App {
    /// «responder» en la tarjeta: ventana de respuesta a esta notificación (si ya está abierta — cambiamos el objetivo)
    pub fn reply_open(&mut self, id: u32) {
        let (app, summary) = self.st.notifs.get(id).map(|n| (n.app.clone(), n.summary.clone())).unwrap_or_default();
        self.st.reply.field.wipe();
        self.st.reply = Reply { id, app, summary, field: Field::default() };
        if self.st.modal == Some(Modal::Reply) {
            self.dirty(&SKind::Modal);
        } else {
            self.toggle_modal(Modal::Reply, false);
        }
    }

    pub fn reply_send(&mut self) {
        let text = self.st.reply.field.text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let id = self.st.reply.id;
        crate::dbus::notif_replied(id, &text);
        self.st.reply.field.wipe();
        self.st.notifs.remove(id, false);
        crate::dbus::notif_closed(id, 2);
        self.sync_notifs();
        self.close_modal();
    }

    pub fn reply_key(&mut self, e: &KeyEvent) {
        match e.keysym {
            Keysym::Escape => self.close_modal(),
            Keysym::Return | Keysym::KP_Enter => self.reply_send(),
            _ => {
                let mods = self.mods;
                App::edit_text(&mut self.st.reply.field, e, &mods);
            }
        }
        self.dirty(&SKind::Modal);
    }
}
