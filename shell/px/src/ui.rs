// Interfaz inmediata: vuelve a dibujar cada fotograma y registra zonas (rectángulo → acción).
// El clic busca la zona superior bajo el cursor y ejecuta su acción; el hover solo comprueba
// si el cursor está dentro del rectángulo al dibujar, sin animaciones ni parpadeos.

use crate::font::{self, Face, Fonts};
use crate::gfx::{BoxStyle, Canvas, C, R};
use crate::icons::Icons;
use crate::theme::{Theme, CLEAR};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cur {
    Default,
    Pointer,
    Grab,
    Text,
    /// Esquina de ventana; al arrastrarla, cambia el tamaño.
    Resize,
}

#[derive(Clone, Debug)]
pub struct Zone<A> {
    pub r: R,
    pub act: A,
    pub cur: Cur,
}

/// Campo de texto de una línea. La selección va desde `anchor` hasta el cursor (Shift con flechas, Home, End, Ctrl+A o ratón):
/// al escribir reemplaza la selección, al borrar la elimina y Ctrl+C/X la copia o corta (`selected`, `cut`).
#[derive(Default, Clone)]
pub struct Field {
    pub text: String,
    pub cur: usize,
    /// Segundo extremo de la selección, medido en caracteres; None significa que no hay selección.
    anchor: Option<usize>,
}

impl Drop for Field {
    fn drop(&mut self) {
        self.wipe();
    }
}

impl Field {
    pub fn set(&mut self, s: &str) {
        wipe(&mut self.text);
        self.text.push_str(s);
        self.cur = self.len();
        self.anchor = None;
    }
    fn len(&self) -> usize {
        self.text.chars().count()
    }
    /// Selecciona todo el texto; no hace nada si el campo está vacío.
    pub fn select_all(&mut self) {
        self.cur = self.len();
        self.anchor = (!self.text.is_empty()).then_some(0);
    }
    /// Devuelve los límites de la selección en caracteres, o None si está vacía.
    pub fn sel(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        (a != self.cur).then(|| (a.min(self.cur), a.max(self.cur)))
    }
    /// Devuelve el texto seleccionado (para copiarlo).
    pub fn selected(&self) -> Option<&str> {
        let (a, b) = self.sel()?;
        Some(&self.text[self.byte(a)..self.byte(b)])
    }
    /// Corta el texto seleccionado (Ctrl+X): lo quita del campo y lo devuelve.
    pub fn cut(&mut self) -> Option<String> {
        let s = self.selected()?.to_string();
        self.take_sel();
        Some(s)
    }
    /// Elimina el texto seleccionado; devuelve true si había algo que eliminar.
    fn take_sel(&mut self) -> bool {
        let Some((a, b)) = self.sel() else {
            self.anchor = None;
            return false;
        };
        let (ba, bb) = (self.byte(a), self.byte(b));
        self.text.replace_range(ba..bb, "");
        self.cur = a;
        self.anchor = None;
        true
    }
    fn byte(&self, ci: usize) -> usize {
        self.text
            .char_indices()
            .nth(ci)
            .map(|(b, _)| b)
            .unwrap_or(self.text.len())
    }
    pub fn insert(&mut self, s: &str) {
        self.take_sel();
        let b = self.byte(self.cur);
        let add_bytes: usize = s
            .chars()
            .filter(|c| !c.is_control())
            .map(char::len_utf8)
            .sum();
        if add_bytes == 0 {
            return;
        }
        // Al ampliar el búfer, borra la asignación anterior para que no queden prefijos de contraseña en el heap.
        if self.text.len() + add_bytes > self.text.capacity() {
            let new_cap = (self.text.len() + add_bytes)
                .max(self.text.capacity().saturating_mul(2))
                .max(64);
            let mut next = String::with_capacity(new_cap);
            next.push_str(&self.text[..b]);
            for c in s.chars().filter(|c| !c.is_control()) {
                next.push(c);
            }
            next.push_str(&self.text[b..]);
            wipe(&mut self.text);
            self.text = next;
        } else {
            let mut pos = b;
            for c in s.chars().filter(|c| !c.is_control()) {
                let mut buf = [0u8; 4];
                let enc = c.encode_utf8(&mut buf);
                self.text.insert_str(pos, enc);
                pos += enc.len();
            }
        }
        self.cur += s.chars().filter(|c| !c.is_control()).count();
    }
    pub fn backspace(&mut self, word: bool) {
        if self.take_sel() || self.cur == 0 {
            return;
        }
        let total = self.len();
        let cur = self.cur.min(total);
        if cur == 0 {
            self.cur = 0;
            return;
        }
        let mut from = cur - 1;
        if word {
            let b_cur = self.byte(cur);
            let before = &self.text[..b_cur];
            let mut it = before.chars().rev();
            let mut skipped = 0usize;
            while let Some(c) = it.next() {
                if c == ' ' {
                    skipped += 1;
                } else {
                    skipped += 1;
                    for c2 in it {
                        if c2 == ' ' {
                            break;
                        }
                        skipped += 1;
                    }
                    break;
                }
            }
            from = cur.saturating_sub(skipped);
        }
        let (a, b) = (self.byte(from), self.byte(cur));
        self.text.replace_range(a..b, "");
        self.cur = from;
    }
    pub fn delete(&mut self) {
        if self.take_sel() {
            return;
        }
        if self.cur < self.len() {
            let (a, b) = (self.byte(self.cur), self.byte(self.cur + 1));
            self.text.replace_range(a..b, "");
        }
    }
    /// Mueve el cursor a la posición `ci`; con `extend`, extiende la selección desde su ancla (Shift o arrastre del ratón).
    pub fn place(&mut self, ci: usize, extend: bool) {
        let ci = ci.min(self.len());
        if extend {
            self.anchor.get_or_insert(self.cur);
        } else {
            self.anchor = None;
        }
        self.cur = ci;
    }
    pub fn left(&mut self) {
        // Como en otros campos de texto, la flecha cancela la selección y coloca el cursor en su borde izquierdo.
        if let Some((a, _)) = self.sel() {
            self.place(a, false);
            return;
        }
        self.place(self.cur.saturating_sub(1), false);
    }
    pub fn right(&mut self) {
        if let Some((_, b)) = self.sel() {
            self.place(b, false);
            return;
        }
        self.place(self.cur + 1, false);
    }
    pub fn home(&mut self) {
        self.place(0, false);
    }
    pub fn end(&mut self) {
        self.place(self.len(), false);
    }
    /// Shift+flecha, Shift+Home y Shift+End extienden la selección desde el punto donde comenzó.
    pub fn select_left(&mut self) {
        self.place(self.cur.saturating_sub(1), true);
    }
    pub fn select_right(&mut self) {
        self.place(self.cur + 1, true);
    }
    pub fn select_home(&mut self) {
        self.place(0, true);
    }
    pub fn select_end(&mut self) {
        self.place(self.len(), true);
    }
    /// Selecciona la palabra bajo el carácter `ci` (doble clic): letras, números y cualquier carácter que no sea espacio o separador de ruta.
    pub fn select_word(&mut self, ci: usize) {
        let stop = |c: char| c.is_whitespace() || "/\\.,;:=".contains(c);
        let total = self.len();
        let ci = ci.min(total);
        let b_ci = self.byte(ci);
        let mut a = ci;
        for c in self.text[..b_ci].chars().rev() {
            if stop(c) {
                break;
            }
            a -= 1;
        }
        let mut b = ci;
        for c in self.text[b_ci..].chars() {
            if stop(c) {
                break;
            }
            b += 1;
        }
        if a == b {
            return;
        }
        self.anchor = Some(a);
        self.cur = b;
    }
    pub fn clear(&mut self) {
        self.text.clear();
        self.cur = 0;
        self.anchor = None;
    }

    /// Borra el campo (por ejemplo, una contraseña): sobrescribe los bytes con ceros en vez de solo liberarlos.
    pub fn wipe(&mut self) {
        wipe(&mut self.text);
        self.cur = 0;
        self.anchor = None;
    }

    /// Calcula el desplazamiento del texto para un ancho interior `w`; el desplazamiento mantiene visible el cursor, igual que field.
    pub fn shift(&self, fonts: &mut font::Fonts, face: font::Face, w: i32) -> i32 {
        let before: String = self.text.chars().take(self.cur).collect();
        (fonts.width(face, &before) - (w - 10)).max(0)
    }

    /// Encuentra el carácter bajo la coordenada `x` del campo, cuyo texto empieza en `x0` y puede estar desplazado;
    /// devuelve el límite entre caracteres más cercano.
    pub fn char_at(&self, fonts: &mut font::Fonts, face: font::Face, x0: i32, x: i32) -> usize {
        let mut prev = 0;
        let mut acc = String::new();
        for (i, c) in self.text.chars().enumerate() {
            acc.push(c);
            let w = fonts.width(face, &acc);
            if x - x0 < (prev + w) / 2 {
                return i;
            }
            prev = w;
        }
        self.len()
    }
}

fn shown_field_text(f: &Field, masked: bool) -> String {
    if masked {
        "•".repeat(f.text.chars().count())
    } else {
        f.text.clone()
    }
}

#[derive(Clone, Copy)]
struct FieldOptions {
    focused: bool,
    masked: bool,
    blink: bool,
    caret: bool,
    caret_width: i32,
    bordered: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Plain,
    Primary,
    Danger,
    Ghost,
}

pub struct Ui<'a, 'b, A> {
    pub cv: Canvas<'b>,
    pub f: &'a mut Fonts,
    pub ic: &'a mut Icons,
    pub t: Theme,
    pub zones: Vec<Zone<A>>,
    pub ptr: Option<(f64, f64)>,
    pub down: bool,
    /// Indica que hace falta otro fotograma (hay una animación en curso).
    pub anim: bool,
    /// Estado del parpadeo del cursor de entrada.
    pub blink: bool,
    /// Traduce las etiquetas de la aplicación mediante su propia tabla.
    pub tr: fn(&str) -> &str,
}

/// Acción de una zona; cada aplicación define su propio conjunto. `block` evita que los clics atraviesen el fondo del marco.
pub trait Action: Clone {
    fn block() -> Self;
}

impl<'a, 'b, A: Action> Ui<'a, 'b, A> {
    pub fn hover(&self, r: R) -> bool {
        let r = R::new(r.x + self.cv.ox, r.y + self.cv.oy, r.w, r.h);
        self.ptr.map(|(x, y)| r.contains(x, y)).unwrap_or(false)
    }
    /// Registra una zona de clic; la parte recortada del lienzo no recibe eventos. Así, una fila desplazada bajo la cabecera
    /// de una lista no intercepta los clics en la propia cabecera.
    pub fn zone(&mut self, r: R, act: A, cur: Cur) {
        self.cv.reach = self.cv.reach.max(r.y + r.h);
        let r = R::new(r.x + self.cv.ox, r.y + self.cv.oy, r.w, r.h).inter(&self.cv.clip_rect());
        if r.w > 0 && r.h > 0 {
            self.zones.push(Zone { r, act, cur });
        }
    }

    pub fn text(&mut self, face: Face, x: i32, y: i32, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text(self.f, face, x, y, s, c)
    }
    pub fn text_in(&mut self, face: Face, r: R, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_in(self.f, face, r, s, c)
    }
    pub fn text_center(&mut self, face: Face, r: R, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_center(self.f, face, r, s, c)
    }
    pub fn text_right(&mut self, face: Face, r: R, s: &str, c: C) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_right(self.f, face, r, s, c)
    }
    pub fn wrap(&mut self, face: Face, r: R, s: &str, c: C, lines: usize) -> i32 {
        let s = (self.tr)(s);
        self.cv.text_wrap(self.f, face, r, s, c, lines)
    }
    pub fn w(&mut self, face: Face, s: &str) -> i32 {
        let s = (self.tr)(s);
        self.f.width(face, s)
    }

    pub fn app_icon(&mut self, name: &str, x: i32, y: i32, size: i32, k: f32) {
        if let Some(img) = self.ic.app(name, size) {
            self.cv.image(&img, x, y, k);
        }
    }

    /// Botón biselado (Button de px.rs): borde claro arriba a la izquierda, oscuro abajo a la derecha y sombra sólida;
    /// al pulsarlo, se desplaza un píxel hacia dentro.
    #[allow(clippy::too_many_arguments)]
    pub fn button(
        &mut self,
        r: R,
        text: &str,
        icon: &str,
        tone: Tone,
        selected: bool,
        enabled: bool,
        act: A,
    ) -> bool {
        let t = self.t;
        let hov = enabled && self.hover(r);
        let down = hov && self.down;
        let h = if hov { 1.0 } else { 0.0 };
        let mut base = match tone {
            Tone::Primary => t.red,
            Tone::Danger => t.blood,
            Tone::Ghost => CLEAR,
            Tone::Plain => t.surface,
        };
        if selected {
            base = t.selected_fill_on(t.surface);
        }
        if !enabled {
            base = base.lerp(t.surface, 0.7);
        }
        let fill = if tone == Tone::Ghost && !selected {
            t.selection.alpha(0.6 * h)
        } else if tone == Tone::Primary && !selected {
            base.lerp(t.ember, h * 0.45)
        } else {
            base.lerp(t.surface_hi, h)
        };
        // Usa texto claro sobre un acento oscuro (opciones seleccionadas o peligrosas) en ambos temas.
        let on_deep = if crate::theme::lightness(fill) > 0.6 {
            crate::gfx::C::hex(0x0b0909)
        } else {
            crate::theme::WHITE
        };
        let fg = if !enabled {
            t.text_faint
        } else if selected {
            t.selected_foreground(fill)
        } else if tone == Tone::Ghost && !selected {
            t.text_dim.lerp(t.text_hi, h)
        } else if tone == Tone::Plain && !selected {
            t.text
        } else if tone == Tone::Primary && !selected {
            t.on_accent
        } else {
            on_deep
        };
        let d = if down { 1 } else { 0 };
        if tone != Tone::Ghost || selected || hov {
            let solid = tone != Tone::Ghost || selected;
            let outline = if tone == Tone::Plain && !selected {
                t.border.lerp(t.red, h)
            } else {
                CLEAR
            };
            let st = BoxStyle::new(fill, outline)
                .shadow(if solid { 2 } else { 0 })
                .bevel(solid)
                .pressed(down);
            self.cv.pxbox(R::new(r.x + d, r.y + d, r.w, r.h), &st);
        }
        // Centra el contenido.
        let face = font::PX;
        let tw = if text.is_empty() {
            0
        } else {
            self.w(face, text)
        };
        // Un texto largo (por ejemplo, en otro idioma) tiene prioridad sobre el icono y puede ocupar su espacio.
        let iw = if icon.is_empty() || (tw > 0 && tw + 21 + 8 > r.w) {
            0
        } else {
            14
        };
        let gap = if tw > 0 && iw > 0 { 7 } else { 0 };
        let total = tw + iw + gap;
        let mut x = (r.x + (r.w - total) / 2).max(r.x + 4) + d;
        if iw > 0 {
            self.cv.icon(icon, x, r.y + (r.h - 14) / 2 + d, 2, fg);
            x += iw + gap;
        }
        if tw > 0 {
            let avail = r.right() - x - 4;
            self.text_in(face, R::new(x, r.y + d, avail.max(0), r.h), text, fg);
        }
        if enabled {
            self.zone(r, act, Cur::Pointer);
        }
        hov
    }

    /// Botón pequeño con icono y sin fondo.
    pub fn ghost(&mut self, r: R, icon: &str, act: A) -> bool {
        self.button(r, "", icon, Tone::Ghost, false, true, act)
    }

    /// Casilla pixelada: cuadrado con un «piloto» y una etiqueta.
    pub fn toggle(&mut self, r: R, text: &str, hint: &str, on: bool, act: A) {
        let t = self.t;
        let hov = self.hover(r);
        let b = R::new(r.x, r.y + 4, 16, 16);
        self.cv.pxbox(
            b,
            &BoxStyle::new(t.code_bg, if hov { t.red } else { t.border }),
        );
        if on {
            self.cv
                .fill(R::new(b.x + 4, b.y + 4, 8, 8), t.active_indicator());
        }
        self.text_in(
            font::PX,
            R::new(r.x + 26, r.y + 2, r.w - 26, 20),
            text,
            if hov { t.text_hi } else { t.text },
        );
        if !hint.is_empty() {
            self.text_in(
                font::PX,
                R::new(r.x + 26, r.y + 22, r.w - 26, 16),
                hint,
                t.text_faint,
            );
        }
        self.zone(r, act, Cur::Pointer);
    }

    /// Control deslizante segmentado: etiqueta, valor a la derecha y escala debajo.
    #[allow(clippy::too_many_arguments)]
    pub fn slider(&mut self, r: R, text: &str, v: f32, vtext: &str, segments: i32, act: A) {
        let t = self.t;
        self.text_in(font::PX, R::new(r.x, r.y, r.w - 80, 20), text, t.text);
        self.text_right(font::PX, R::new(r.x, r.y, r.w, 20), vtext, t.red);
        let g = R::new(r.x, r.y + 24, r.w, 12);
        let hov = self.hover(R::new(r.x, r.y + 18, r.w, 22));
        self.cv.gauge(
            g,
            segments,
            v,
            if hov { t.ember } else { t.red },
            if hov {
                t.surface_hi
            } else {
                t.surface.lerp(t.border, 0.3)
            },
            2,
        );
        self.zone(R::new(r.x, r.y + 18, r.w, 22), act, Cur::Pointer);
    }

    /// Campo de entrada oscuro con borde; al enfocarlo, usa el acento y un cursor vertical fino.
    pub fn field(
        &mut self,
        r: R,
        f: &Field,
        placeholder: &str,
        focused: bool,
        masked: bool,
        act: A,
    ) {
        let bg = self.t.code_bg;
        self.field_inner(
            r,
            f,
            placeholder,
            act,
            bg,
            FieldOptions {
                focused,
                masked,
                blink: true,
                caret: true,
                caret_width: 2,
                bordered: true,
            },
        );
    }

    /// Campo para la pantalla de bloqueo: conserva el parpadeo con un cursor vertical fino.
    pub fn field_thin_caret(
        &mut self,
        r: R,
        f: &Field,
        placeholder: &str,
        focused: bool,
        masked: bool,
        act: A,
    ) {
        let bg = self.t.code_bg;
        self.field_inner(
            r,
            f,
            placeholder,
            act,
            bg,
            FieldOptions {
                focused,
                masked,
                blink: true,
                caret: true,
                caret_width: 2,
                bordered: true,
            },
        );
    }

    /// Campo sin cursor, ni parpadeante ni fijo (búsqueda del lanzador y del portapapeles).
    pub fn field_plain(
        &mut self,
        r: R,
        f: &Field,
        placeholder: &str,
        focused: bool,
        masked: bool,
        act: A,
    ) {
        let bg = self.t.code_bg;
        self.field_inner(
            r,
            f,
            placeholder,
            act,
            bg,
            FieldOptions {
                focused,
                masked,
                blink: false,
                caret: false,
                caret_width: 0,
                bordered: true,
            },
        );
    }

    /// Campo de búsqueda sin cursor, con una superficie más suave que el fondo de código.
    pub fn field_plain_surface(
        &mut self,
        r: R,
        f: &Field,
        placeholder: &str,
        focused: bool,
        masked: bool,
        act: A,
    ) {
        let bg = self.t.surface;
        let t = self.t;
        self.cv.pxbox(
            R::new(r.x - 1, r.y - 1, r.w + 2, r.h + 2),
            &BoxStyle::new(bg, if focused { t.red } else { t.border }),
        );
        self.field_inner(
            r,
            f,
            placeholder,
            act,
            bg,
            FieldOptions {
                focused,
                masked,
                blink: false,
                caret: false,
                caret_width: 0,
                bordered: false,
            },
        );
    }

    fn field_inner(
        &mut self,
        r: R,
        f: &Field,
        placeholder: &str,
        act: A,
        bg: C,
        options: FieldOptions,
    ) {
        let FieldOptions {
            focused,
            masked,
            blink,
            caret,
            caret_width,
            bordered,
        } = options;
        let t = self.t;
        if bordered {
            self.cv.pxbox(
                r,
                &BoxStyle::new(bg, if focused { t.red } else { t.border }),
            );
        } else {
            self.cv.fill(r, bg);
        }
        let inner = R::new(r.x + 10, r.y, r.w - 20, r.h);
        let face = font::PX;
        let shown = shown_field_text(f, masked);
        let before: String = shown.chars().take(f.cur).collect();
        // Muestra el texto escrito tal cual, sin traducir la interfaz (por ejemplo, «son» no se convierte en «sleep»).
        let bw = self.f.width(face, &before);
        // Desplazamiento: el cursor permanece visible.
        let shift = (bw - (inner.w - 10)).max(0);
        self.cv.push_clip(inner);
        if shown.is_empty() {
            // Si el campo está enfocado, desplaza la sugerencia para que el cursor no cubra su primera letra.
            let off = if focused && caret { 12 } else { 0 };
            self.text_in(
                face,
                R::new(inner.x + off, inner.y, inner.w - off, inner.h),
                placeholder,
                t.text_faint,
            );
        } else {
            let y = inner.y + (inner.h - self.f.line(face)) / 2;
            self.cv
                .text(self.f, face, inner.x - shift, y, &shown, t.text);
            if let Some((a, b)) = f.sel() {
                // Dibuja el fondo de selección y texto claro solo en la parte seleccionada.
                let xa = self
                    .f
                    .width(face, &shown.chars().take(a).collect::<String>());
                let mid: String = shown.chars().skip(a).take(b - a).collect();
                let xb = xa + self.f.width(face, &mid);
                self.cv.fill(
                    R::new(
                        inner.x - shift + xa - 1,
                        y - 1,
                        xb - xa + 2,
                        self.f.line(face) + 2,
                    ),
                    t.selection,
                );
                self.cv
                    .text(self.f, face, inner.x - shift + xa, y, &mid, t.text_hi);
            }
        }
        if focused && caret && (!blink || self.blink) {
            let lh = self.f.line(face);
            self.cv.fill(
                R::new(inner.x - shift + bw, r.y + (r.h - lh) / 2, caret_width, lh),
                t.ember,
            );
        }
        self.cv.pop_clip();
        self.zone(r, act, Cur::Text);
    }

    /// Cabecera del panel: marcador cuadrado, título y botones a la derecha.
    pub fn header(&mut self, r: R, icon: &str, title: &str, sub: &str) {
        let t = self.t;
        self.cv.header(&t, r);
        let mut x = r.x + 10;
        if icon.is_empty() {
            self.cv.fill(R::new(x, r.cy() - 3, 6, 6), t.red);
            x += 14;
        } else {
            self.cv.icon(icon, x, r.cy() - 7, 2, t.red);
            x += 22;
        }
        let w = self.text_in(
            font::PX,
            R::new(x, r.y, r.w - x - 40, r.h - 1),
            title,
            t.text,
        );
        if !sub.is_empty() {
            self.text_in(
                font::PX,
                R::new(x + w + 8, r.y, r.w / 2, r.h - 1),
                sub,
                t.text_faint,
            );
        }
    }

    /// Marco de una ventana de la shell: vidrio, contorno y sombra.
    pub fn frame(&mut self, r: R, _accent: bool) {
        let t = self.t;
        self.cv
            .pxbox(r, &BoxStyle::new(t.glass_bg(), t.red).shadow(6));
        self.zone(r, A::block(), Cur::Default);
    }
}

/// Sobrescribe los bytes con ceros sin que el compilador elimine la escritura: después no se vuelve a leer la memoria,
/// por lo que una escritura normal (write_bytes) antes de liberarla se consideraría código muerto.
pub fn wipe_bytes(b: &mut [u8]) {
    for p in b.iter_mut() {
        // SAFETY: `p` apunta a un byte válido del slice.
        unsafe { std::ptr::write_volatile(p, 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Sobrescribe con ceros la cadena completa, incluida la capacidad sobrante después de Backspace/clear, y la vacía.
pub fn wipe(s: &mut String) {
    // SAFETY: pone la longitud del Vec a cero antes de escribir los ceros y mantiene el invariante UTF-8.
    let v = unsafe { s.as_mut_vec() };
    v.clear();
    for b in v.spare_capacity_mut() {
        // SAFETY: `b` apunta a memoria asignada del Vec dentro de su capacidad.
        unsafe { std::ptr::write_volatile(b.as_mut_ptr(), 0) };
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

/// Obtiene texto del portapapeles para un campo de entrada: espera como máximo un segundo y lee hasta 64 KB para que
/// una aplicación propietaria bloqueada del portapapeles no congele la ventana.
pub fn paste() -> Option<String> {
    use std::io::Read;
    let mut ch = std::process::Command::new("wl-paste")
        .args(["-n", "-t", "text"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let mut out = ch.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = (&mut out).take(64 * 1024).read_to_end(&mut b);
        if tx.send(b).is_err() {
            // El receptor ya agotó el tiempo de espera; el búfer se libera aquí.
        }
    });
    let r = rx.recv_timeout(std::time::Duration::from_secs(1)).ok();
    let _ = ch.kill();
    let _ = ch.wait();
    r.map(|mut b| {
        let mut cow = String::from_utf8_lossy(&b);
        let out = cow.replace(['\n', '\r'], " ");
        if let std::borrow::Cow::Owned(ref mut owned) = cow {
            wipe(owned);
        }
        wipe_bytes(&mut b);
        out
    })
}

#[cfg(test)]
mod tests {
    use super::Field;

    fn f(s: &str) -> Field {
        let mut f = Field::default();
        f.set(s);
        f
    }

    #[test]
    fn masked_field_uses_round_dots_without_leaking_input() {
        let secret = f("secret");
        let shown = super::shown_field_text(&secret, true);
        assert_eq!(shown, "••••••");
        assert_ne!(shown, secret.text);
    }

    #[test]
    fn round_dot_mask_has_pixels_in_the_bundled_font() {
        let fonts_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fonts");
        let mut fonts = crate::font::Fonts::bundled(&fonts_dir);
        let glyph = fonts
            .glyph(crate::font::PX, '•')
            .expect("Tiny5 must have the mask glyph");
        assert!(glyph.w > 0 && glyph.h > 0 && glyph.cov.iter().any(|&coverage| coverage > 0));
    }

    /// Comprueba la selección con Shift, Ctrl+A y selección por palabra; escribir y borrar reemplazan la selección, Ctrl+X la corta.
    #[test]
    fn selection() {
        let mut a = f("~/Видео/кот.mp4");
        assert_eq!(a.selected(), None);
        a.select_left();
        a.select_left();
        a.select_left();
        assert_eq!(a.selected(), Some("mp4"));
        a.insert("mkv");
        assert_eq!(a.text, "~/Видео/кот.mkv");
        a.select_all();
        assert_eq!(a.selected(), Some("~/Видео/кот.mkv"));
        a.left();
        assert_eq!((a.cur, a.selected()), (0, None));
        a.select_word(4);
        assert_eq!(a.selected(), Some("Видео"));
        assert_eq!(a.cut().as_deref(), Some("Видео"));
        assert_eq!(a.text, "~//кот.mkv");
        a.select_end();
        a.backspace(false);
        assert_eq!(a.text, "~/");
        // La selección se extiende en ambas direcciones desde el punto donde comenzó.
        let mut b = f("abcdef");
        b.place(3, false);
        b.select_right();
        b.select_home();
        assert_eq!(b.selected(), Some("abc"));
        b.right();
        assert_eq!((b.cur, b.selected()), (3, None));
        b.select_all();
        b.delete();
        assert_eq!(b.text, "");
        b.select_all();
        assert_eq!(b.sel(), None);
    }

    #[test]
    fn wipe_zeros_spare_capacity() {
        let mut s = String::from("super-secret-password");
        let cap = s.capacity();
        s.truncate(5);
        super::wipe(&mut s);
        assert!(s.is_empty());
        // SAFETY: comprueba mediante Vec::spare_capacity_mut, con provenance válido para el rango 0..cap.
        let v = unsafe { s.as_mut_vec() };
        assert_eq!(v.spare_capacity_mut().len(), cap);
        assert!(v
            .spare_capacity_mut()
            .iter()
            .all(|b| unsafe { b.assume_init() } == 0));
    }
}
