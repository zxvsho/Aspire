// Cortina de privacidad para compartir pantalla (Mod+Shift+H, `aspire-shell msg curtain`): quienes ven una transmisión, demostración
// de Discord o grabación de OBS solo ven una imagen fija desenfocada, pixelada o el fondo, sin texto, mientras la persona sigue trabajando.
// La cortina es una capa Wayland sobre la pantalla; la persona ve un indicador independiente de contenido oculto y puede pulsarlo para retirarla.

use crate::app::{App, Msg, SKind, State};
use crate::font::PX;
use crate::gfx::{BoxStyle, Img, R};
use crate::ui::{Act, Cur, Ui};
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use std::collections::HashMap;
use std::rc::Rc;

pub const STYLES: &[(&str, &str)] = &[("blur", "размытие"), ("pixels", "пиксели"), ("wall", "обои")];
pub const NS: &str = "aspire-curtain";
pub const BADGE_NS: &str = "aspire-curtain-badge";
const BADGE_TEXT: [&str; 2] = ["экран скрыт в трансляции", "показать экран"];

/// Indica que la cortina está activa y contiene imágenes por monitor; vacío significa estilo «fondo» o falta de captura.
#[derive(Default)]
pub struct Curtain {
    pub imgs: HashMap<String, Rc<Img>>,
    /// Superficies anteriores de la cortina; se eliminan cuando se dibuja la nueva por encima del panel recién creado.
    old: Vec<u32>,
}

pub fn style_name(id: &str) -> &'static str {
    STYLES.iter().find(|s| s.0 == id).map(|s| s.1).unwrap_or(STYLES[0].1)
}

pub fn next_style(id: &str) -> &'static str {
    let i = STYLES.iter().position(|s| s.0 == id).unwrap_or(0);
    STYLES[(i + 1) % STYLES.len()].0
}

/// Convierte una captura fija del monitor en la imagen que verán los espectadores; solo imagen, sin texto.
pub fn cover_of(src: &Img, style: &str, cell: i32) -> Option<Img> {
    let raw: Vec<u8> = src.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
    let img = image::RgbaImage::from_raw(src.w as u32, src.h as u32, raw)?;
    let (w, h) = (src.w as u32, src.h as u32);
    let out = if style == "pixels" {
        let c = cell.clamp(4, 96) as u32;
        image::imageops::resize(&img, (w / c).max(1), (h / c).max(1), image::imageops::FilterType::Triangle)
    } else {
        // Desenfoque: reduce mucho la imagen y la amplía suavemente a un cuarto de tamaño (se mostrará ×4).
        let small = image::imageops::resize(&img, (w / 32).max(1), (h / 32).max(1), image::imageops::FilterType::Triangle);
        image::imageops::resize(&small, (w / 4).max(1), (h / 4).max(1), image::imageops::FilterType::CatmullRom)
    };
    drop(img);
    Some(crate::icons::from_rgba(&out))
}

/// Dibuja la cortina de un monitor (solo visible para espectadores): muestra la captura o, si falta, el fondo.
pub fn draw(ui: &mut Ui, st: &State, out: &str, w: i32, h: i32) {
    ui.cv.clear(ui.t.bg);
    if let Some(img) = st.curtain.as_ref().and_then(|c| c.imgs.get(out)).or(st.wall.as_ref()) {
        crate::wall::cover(ui, img, w, h);
    }
}

/// Calcula el ancho del indicador según el texto, ya que el idioma y la fuente de la shell pueden variar: punto, texto, márgenes y sombra.
pub fn badge_w(f: &mut crate::font::Fonts) -> i32 {
    BADGE_TEXT.iter().map(|s| f.width(PX, crate::i18n::tr(s))).max().unwrap_or(180) + 28 + 10 + 4
}

/// Dibuja el indicador propio de cortina activa; al pulsarlo, la retira.
pub fn draw_badge(ui: &mut Ui, w: i32, h: i32) {
    let t = ui.t;
    let r = R::new(0, 0, w - 4, h - 4);
    let hov = ui.hover(r);
    ui.cv.pxbox(r, &BoxStyle::new(t.glass_panel(), if hov { t.ember } else { t.red }).shadow(4));
    ui.cv.fill(R::new(r.x + 12, r.y + (r.h - 8) / 2, 8, 8), t.red);
    ui.text_in(PX, R::new(r.x + 28, r.y, r.w - 38, r.h), BADGE_TEXT[hov as usize], if hov { t.text } else { t.text_dim });
    ui.zone(r, Act::Curtain, Cur::Pointer);
}

impl App {
    pub fn curtain_on(&self) -> bool {
        self.st.curtain.is_some()
    }

    /// `curtain`, `curtain on|off`
    pub fn curtain_cmd(&mut self, arg: &str) {
        let on = match arg.trim() {
            "on" => true,
            "off" => false,
            _ => !self.curtain_on(),
        };
        if on == self.curtain_on() {
            return;
        }
        if !on {
            // La cortina no se dibuja sobre el monitor; no hay nada que cerrar con animación, así que se elimina inmediatamente.
            let old = self.st.curtain.take().map(|c| c.old).unwrap_or_default();
            // Mantiene un contador monotónico de generaciones: descarta capturas tardías de activaciones anteriores.
            self.curtain_wanted = self.curtain_wanted.wrapping_add(1);
            for id in self.find(&SKind::Curtain).into_iter().chain(old) {
                self.destroy(id);
            }
            self.close_kind(&SKind::CurtainBadge);
            self.write_fx();
            self.show_osd("curtain");
            return;
        }
        self.st.curtain = Some(Curtain::default());
        self.curtain_wanted = self.curtain_wanted.wrapping_add(1);
        self.write_fx();
        self.show_osd("curtain");
        let out = self.focus_out();
        let (bw, bh) = (badge_w(&mut self.res.fonts), 34);
        let top = self.bar_bottom(&out) + 8;
        self.mk(SKind::CurtainBadge, &out, Layer::Overlay, BADGE_NS, Anchor::TOP, (bw, bh), (top, 0, 0, 0), -1, KeyboardInteractivity::None);
        let style = self.st.set.curtain_style.clone();
        if style == "wall" {
            self.curtain_show();
            return;
        }
        // Captura el fotograma antes de que cambie el contenido; procesa la imagen en otro hilo.
        let (n, tx, cell, outs) = (self.curtain_wanted, self.tx.clone(), self.st.set.curtain_cell, self.output_names());
        std::thread::spawn(move || {
            let imgs: HashMap<String, Img> = outs.into_iter().filter_map(|o| crate::gfx::grab_output(&o).and_then(|f| cover_of(&f, &style, cell)).map(|i| (o, i))).collect();
            let _ = tx.send(Msg::Curtain(n, imgs));
        });
    }

    pub fn curtain_ready(&mut self, n: u64, imgs: HashMap<String, Img>) {
        if n != self.curtain_wanted {
            return;
        }
        if let Some(c) = self.st.curtain.as_mut() {
            c.imgs = imgs.into_iter().map(|(k, v)| (k, Rc::new(v))).collect();
            self.curtain_show();
            // Si ya existen superficies de la cortina, vuelve a dibujarlas con la nueva captura.
            self.dirty(&SKind::Curtain);
        }
    }

    /// Crea superficies de cortina en monitores que aún no tienen una, incluidos los nuevos; deja pasar la entrada.
    pub fn curtain_show(&mut self) {
        if !self.curtain_on() {
            return;
        }
        for o in self.output_names() {
            if self.find_on(&SKind::Curtain, &o).is_none() {
                self.curtain_mk(&o);
            }
        }
    }

    fn curtain_mk(&mut self, out: &str) {
        let id = self.mk(SKind::Curtain, out, Layer::Overlay, NS, Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
        if let Some(s) = self.surfs.get_mut(&id) {
            s.input = Some(vec![]);
        }
    }

    /// Si se abre un panel de la shell en la capa overlay, queda por encima de la cortina según el orden de creación y los espectadores lo verían.
    /// Crea una nueva cortina por encima y elimina la anterior después de dibujar el primer fotograma.
    pub fn curtain_raise(&mut self) {
        let cur = self.find(&SKind::Curtain);
        if cur.is_empty() {
            return;
        }
        if let Some(c) = self.st.curtain.as_mut() {
            c.old.extend(cur);
        }
        for o in self.output_names() {
            self.curtain_mk(&o);
        }
    }

    /// Se dibujó la cortina: las superficies anteriores de este monitor ya no son necesarias.
    pub fn curtain_drawn(&mut self, id: u32, out: &str) {
        let Some(c) = self.st.curtain.as_mut() else { return };
        let surfs = &self.surfs;
        let (gone, keep): (Vec<u32>, Vec<u32>) = c.old.iter().partition(|o| **o != id && surfs.get(o).map(|s| s.output == out).unwrap_or(true));
        c.old = keep;
        for o in gone {
            self.destroy(o);
        }
    }
}
