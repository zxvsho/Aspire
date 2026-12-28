// Dibujo en un búfer shm. El estilo pixelado usa píxeles enteros sin suavizado; style.rs determina
// qué cambia en otros estilos (esquinas, sombras e iconos).
// El búfer usa ARGB8888 con alfa premultiplicado (como requiere wl_shm); el color C usa 0xAARRGGBB normal.

use crate::font::{Face, Fonts};
use crate::style::{Corners, Shadow, Style};
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct C(pub u32);

impl C {
    pub const fn hex(rgb: u32) -> C {
        C(0xff000000 | rgb)
    }
    pub fn from_f(r: f32, g: f32, b: f32) -> C {
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
        C(0xff000000 | q(r) << 16 | q(g) << 8 | q(b))
    }
    pub fn a(self) -> u32 {
        self.0 >> 24
    }
    pub fn rgbf(self) -> (f32, f32, f32) {
        (
            ((self.0 >> 16) & 255) as f32 / 255.0,
            ((self.0 >> 8) & 255) as f32 / 255.0,
            (self.0 & 255) as f32 / 255.0,
        )
    }
    pub fn alpha(self, a: f32) -> C {
        C(self.0 & 0xffffff | ((a.clamp(0.0, 1.0) * 255.0).round() as u32) << 24)
    }
    /// Multiplica la opacidad.
    pub fn fade(self, k: f32) -> C {
        C(self.0 & 0xffffff | ((self.a() as f32 * k.clamp(0.0, 1.0)).round() as u32) << 24)
    }
    pub fn lerp(self, o: C, t: f32) -> C {
        let t = t.clamp(0.0, 1.0);
        let ch = |s: u32| {
            let a = ((self.0 >> s) & 255) as f32;
            let b = ((o.0 >> s) & 255) as f32;
            ((a + (b - a) * t).round() as u32) << s
        };
        C(ch(24) | ch(16) | ch(8) | ch(0))
    }
    pub fn hex_str(self) -> String {
        format!("#{:06x}", self.0 & 0xffffff)
    }
    /// Devuelve el valor premultiplicado para el búfer.
    pub fn premul(self) -> u32 {
        let a = self.a();
        if a == 255 {
            return self.0;
        }
        let m = |s: u32| (((self.0 >> s) & 255) * a + 127) / 255;
        a << 24 | m(16) << 16 | m(8) << 8 | m(0)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl R {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> R {
        R { x, y, w, h }
    }
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x as f64
            && py >= self.y as f64
            && px < (self.x + self.w) as f64
            && py < (self.y + self.h) as f64
    }
    pub fn inset(&self, d: i32) -> R {
        R::new(
            self.x + d,
            self.y + d,
            (self.w - 2 * d).max(0),
            (self.h - 2 * d).max(0),
        )
    }
    pub fn inter(&self, o: &R) -> R {
        let x0 = self.x.max(o.x);
        let y0 = self.y.max(o.y);
        let x1 = self.x.saturating_add(self.w).min(o.x.saturating_add(o.w));
        let y1 = self.y.saturating_add(self.h).min(o.y.saturating_add(o.h));
        R::new(
            x0,
            y0,
            x1.saturating_sub(x0).max(0),
            y1.saturating_sub(y0).max(0),
        )
    }
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn cy(&self) -> i32 {
        self.y + self.h / 2
    }
    pub fn empty(&self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// Imagen preparada con píxeles ARGB premultiplicados.
#[derive(Clone)]
pub struct Img {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

pub struct Canvas<'a> {
    pub buf: &'a mut [u32],
    pub w: i32,
    pub h: i32,
    pub ox: i32,
    pub oy: i32,
    clip: R,
    clips: Vec<R>,
    /// Opacidad global (aparición progresiva de los paneles).
    pub opacity: f32,
    /// Zonas donde difuminar el fondo detrás de la superficie: solo los paneles de vidrio, sin el margen de la sombra.
    pub blur: Vec<R>,
    /// Imágenes que se vuelven a muestrear a resolución física después de ampliar el lienzo lógico.
    pub photos: Vec<crate::photo::Placed>,
    /// Borde inferior de las zonas de Ui y de las líneas de texto desde el último reinicio (antes del recorte): permite que una
    /// ventana desplazable calcule cuánto contenido dibujó la pestaña. También cuenta el texto; sin esto, la explicación bajo
    /// el último botón quedaría fuera del borde y no se podría desplazar hasta ella.
    pub reach: i32,
    /// Color de la sombra sólida (del tema, mediante set_shade).
    pub shade: C,
    /// Sombra del texto (widgets dibujados directamente sobre el fondo): cada letra se dibuja primero con este color,
    /// desplazada un píxel de fuente hacia abajo y a la derecha.
    pub text_shade: Option<C>,
    /// Esquinas, sombras e iconos (style.rs).
    pub style: Style,
}

/// Información de maquetación para `shot --fit`: posición de cada texto (coordenadas del búfer), recorte aplicado,
/// búfer de dibujo e indicador de si se truncó con puntos suspensivos o por límite de líneas.
#[derive(Clone, Debug)]
pub struct Laid {
    pub r: R,
    pub clip: R,
    pub buf: usize,
    pub s: String,
    pub cut: bool,
    /// Para textos truncados, número de caracteres que caben (sin contar los puntos suspensivos).
    pub fit: usize,
    /// Capa: los diálogos y las piezas flotantes sobre la página inician una nueva; los textos de capas distintas no se solapan.
    pub layer: u32,
}
static LAYER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static WATCH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LAID: std::sync::Mutex<Vec<Laid>> = std::sync::Mutex::new(Vec::new());

/// Inicia o detiene el registro de textos; está desactivado normalmente y solo añade una carga atómica.
pub fn watch_text(on: bool) {
    WATCH.store(on, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut l) = LAID.lock() {
        l.clear();
    }
}
pub fn take_text() -> Vec<Laid> {
    LAID.lock()
        .map(|mut l| std::mem::take(&mut *l))
        .unwrap_or_default()
}
/// Lo siguiente se dibuja sobre el contenido existente (diálogo o elemento arrastrado); para la comprobación de maquetación no cuenta como solapamiento.
pub fn text_layer() {
    LAYER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// `shot --fit`: problemas de los textos dibujados desde la llamada anterior: truncamiento con puntos suspensivos o por límite de líneas,
/// desbordamiento de su recorte o solapamiento con otro texto de la misma capa (la sombra de la misma línea no cuenta).
pub fn fit_report() -> Vec<String> {
    let laid = take_text();
    let vis: Vec<(R, &Laid)> = laid
        .iter()
        .map(|l| (l.r.inter(&l.clip), l))
        .filter(|(r, _)| r.w > 0 && r.h > 0)
        .collect();
    let mut out = vec![];
    for (_, l) in &vis {
        if l.cut && (l.s.contains("~/") || l.s.starts_with('/')) {
            // Las rutas largas deben abreviarse con puntos suspensivos.
        } else if l.cut {
            out.push(format!(
                "cut «{}» (fits {} of {})",
                l.s,
                l.fit,
                l.s.chars().count()
            ));
        } else if l.r.x < l.clip.x || l.r.right() > l.clip.right() {
            out.push(format!("past the edge «{}»", l.s));
        }
    }
    // El solapamiento se comprueba sobre los glifos, no sobre la línea completa: las líneas tienen márgenes arriba y abajo,
    // así que dos líneas contiguas (nombre y subtítulo) solo se tocan por los glifos.
    let ink = |r: &R| R::new(r.x, r.y + r.h / 4, r.w, r.h - r.h / 4 * 2);
    for (i, (ra, a)) in vis.iter().enumerate() {
        for (rb, b) in &vis[i + 1..] {
            if a.buf != b.buf || a.layer != b.layer || a.s == b.s {
                continue;
            }
            let o = ink(ra).inter(&ink(rb));
            if o.w >= 2 && o.h >= 3 {
                out.push(format!("overlap «{}» × «{}»", a.s, b.s));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
/// Registra que el último texto escrito es la parte truncada de la cadena `s`.
fn laid_cut(s: &str) {
    if !WATCH.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    if let Ok(mut l) = LAID.lock() {
        if let Some(x) = l.last_mut() {
            x.cut = true;
            x.fit = x.s.chars().filter(|c| *c != '…').count();
            x.s = s.to_string();
        }
    }
}

/// Color de sombra para todos los lienzos nuevos del proceso; hay un solo tema por proceso, pero muchos lienzos.
static SHADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0xb4000000);

pub fn set_shade(c: C) {
    SHADE.store(c.0, std::sync::atomic::Ordering::Relaxed);
}

/// Patrón de aparición de paneles (Ajustes → Aspecto → Efectos).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reveal {
    /// Matriz Bayer 4×4, patrón predeterminado.
    Dither,
    /// Líneas alternas, como el barrido de una pantalla antigua.
    Scan,
    /// Celdas pseudoaleatorias.
    Noise,
    /// Diagonal desde una esquina con borde escalonado.
    Wipe,
    /// Patrón Bayer con celdas del doble de tamaño.
    Blocks,
    /// Transición suave mediante opacidad (para estilos no pixelados).
    Fade,
    /// Inmediato, sin efecto de aparición.
    Off,
}

impl Reveal {
    pub const ALL: [(&'static str, Reveal); 5] = [
        ("dither", Reveal::Dither),
        ("scan", Reveal::Scan),
        ("noise", Reveal::Noise),
        ("wipe", Reveal::Wipe),
        ("blocks", Reveal::Blocks),
    ];
    /// ALL contiene las opciones de Ajustes de la shell; ANY añade opciones configurables en style.json.
    const ANY: [(&'static str, Reveal); 7] = [
        ("dither", Reveal::Dither),
        ("scan", Reveal::Scan),
        ("noise", Reveal::Noise),
        ("wipe", Reveal::Wipe),
        ("blocks", Reveal::Blocks),
        ("fade", Reveal::Fade),
        ("none", Reveal::Off),
    ];
    pub fn from_id(s: &str) -> Reveal {
        Reveal::ANY
            .iter()
            .find(|(id, _)| *id == s)
            .map(|x| x.1)
            .unwrap_or(Reveal::Dither)
    }
}

static REVEAL: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
static GRAIN: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

/// Define el patrón y tamaño de celdas para todo el proceso; `grain` multiplica el tamaño de celda (1–4).
pub fn set_reveal(r: Reveal, grain: i32) {
    let i = Reveal::ANY.iter().position(|x| x.1 == r).unwrap_or(0) as u8;
    REVEAL.store(i, std::sync::atomic::Ordering::Relaxed);
    GRAIN.store(
        grain.clamp(1, 4) as u8,
        std::sync::atomic::Ordering::Relaxed,
    );
}

fn reveal() -> (Reveal, i32) {
    let i = REVEAL.load(std::sync::atomic::Ordering::Relaxed) as usize;
    let r = Reveal::ANY.get(i).map(|x| x.1).unwrap_or(Reveal::Dither);
    (r, GRAIN.load(std::sync::atomic::Ordering::Relaxed) as i32)
}

const BAYER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
/// Orden de líneas para el barrido: primero las alternas y luego las intermedias, como en un fotograma entrelazado.
const SCAN: [u8; 16] = [0, 8, 4, 12, 2, 10, 6, 14, 1, 9, 5, 13, 3, 11, 7, 15];

/// Hash de celda de bajo coste: genera ruido sin un generador aleatorio y conserva el mismo patrón en cada fotograma.
#[inline]
fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^ (h >> 12)
}

impl<'a> Canvas<'a> {
    pub fn new(buf: &'a mut [u32], w: i32, h: i32) -> Canvas<'a> {
        let (w, h) = if w > 0
            && h > 0
            && (w as usize)
                .checked_mul(h as usize)
                .is_some_and(|n| n <= buf.len())
        {
            (w, h)
        } else {
            (0, 0)
        };
        Canvas {
            buf,
            w,
            h,
            ox: 0,
            oy: 0,
            clip: R::new(0, 0, w, h),
            clips: vec![],
            opacity: 1.0,
            blur: vec![],
            photos: vec![],
            reach: 0,
            shade: C(SHADE.load(std::sync::atomic::Ordering::Relaxed)),
            text_shade: None,
            style: crate::style::current(),
        }
    }

    /// Efecto de aparición del panel: una celda se muestra si su umbral es inferior a `k`. El patrón procede de los ajustes
    /// (`set_reveal`): Bayer, líneas, ruido, diagonal o bloques grandes.
    pub fn dissolve(&mut self, k: f32, cell: i32) {
        let r = R::new(-self.ox, -self.oy, self.w, self.h);
        self.dissolve_rect(r, k, cell);
    }

    /// Aplica el mismo efecto solo dentro de `r` (por ejemplo, para iconos individuales o menús dentro de una ventana).
    pub fn dissolve_rect(&mut self, r: R, k: f32, cell: i32) {
        let (style, grain) = reveal();
        self.dissolve_rect_as(r, k, cell, style, grain);
    }

    /// Aplica un patrón propio (cada panel de la shell puede tener el suyo); `grain` establece el tamaño de celda, de 1 a 4.
    pub fn dissolve_as(&mut self, k: f32, cell: i32, style: Reveal, grain: i32) {
        let r = R::new(-self.ox, -self.oy, self.w, self.h);
        self.dissolve_rect_as(r, k, cell, style, grain);
    }

    /// Aplica el mismo efecto dentro de `r` (tarjetas de notificación y vistas de ejemplo en la pestaña Animaciones).
    pub fn dissolve_rect_as(&mut self, r: R, k: f32, cell: i32, style: Reveal, grain: i32) {
        let grain = grain.clamp(1, 4) * if style == Reveal::Blocks { 2 } else { 1 };
        if k >= 1.0 {
            return;
        }
        let r = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h).inter(&R::new(0, 0, self.w, self.h));
        if r.empty() {
            return;
        }
        if style == Reveal::Off {
            return;
        }
        if style == Reveal::Fade {
            let m = (k.clamp(0.0, 1.0) * 256.0) as u32;
            for y in r.y..r.bottom() {
                let row = (y * self.w + r.x) as usize;
                for p in &mut self.buf[row..row + r.w as usize] {
                    let v = *p;
                    let rb = (((v & 0x00ff_00ff) * m) >> 8) & 0x00ff_00ff;
                    let ag = (((v >> 8 & 0x00ff_00ff) * m) >> 8) & 0x00ff_00ff;
                    *p = ag << 8 | rb;
                }
            }
            return;
        }
        let cell = (cell * grain).max(1);
        // Umbral de celda entre 0 y 256; la celda se muestra si su umbral es menor que `lvl`.
        let lvl = (k.clamp(0.0, 1.0) * 256.0) as i32;
        // Hay tres implementaciones; las mediciones indican que cada una es la más rápida para su patrón (tools: ~0,2–0,3 ms
        // por panel de 780×560 en la shell): Bayer consulta cada celda en una tabla; líneas y diagonal usan segmentos
        // de ceros (bloques continuos); el ruido aplica una máscara sin bifurcaciones.
        if matches!(style, Reveal::Dither | Reveal::Blocks) {
            // Precalcula cuatro filas del patrón a lo ancho para evitar dividir por el tamaño de celda dentro del bucle.
            let l = lvl / 16;
            let pat: Vec<Vec<bool>> = (0..4)
                .map(|by| {
                    (0..r.w)
                        .map(|i| BAYER[by][((i / cell) & 3) as usize] as i32 >= l)
                        .collect()
                })
                .collect();
            let w = self.w;
            for y in r.y..r.bottom() {
                let hide = &pat[(((y - r.y) / cell) & 3) as usize];
                let row = (y * w + r.x) as usize;
                for (p, &h) in self.buf[row..row + r.w as usize].iter_mut().zip(hide) {
                    if h {
                        *p = 0;
                    }
                }
            }
            return;
        }
        let (cols, rows) = ((r.w + cell - 1) / cell, (r.h + cell - 1) / cell);
        let span = (cols + rows).max(1);
        let th = |cx: i32, cy: i32| match style {
            Reveal::Scan => SCAN[(cy & 15) as usize] as i32 * 16,
            Reveal::Noise => (hash(cx, cy) & 255) as i32,
            // Diagonal desde arriba a la izquierda; el borde se escalona con el patrón Bayer.
            _ => ((cx + cy) * 200 / span) + BAYER[(cy & 3) as usize][(cx & 3) as usize] as i32 * 3,
        };
        if style == Reveal::Noise {
            let mut keep = vec![0u32; r.w as usize];
            for y in r.y..r.bottom() {
                let ly = y - r.y;
                if ly % cell == 0 {
                    for cx in 0..cols {
                        let m = if th(cx, ly / cell) >= lvl {
                            0
                        } else {
                            u32::MAX
                        };
                        keep[(cx * cell) as usize..((cx + 1) * cell).min(r.w) as usize].fill(m);
                    }
                }
                let row = (y * self.w + r.x) as usize;
                for (p, &m) in self.buf[row..row + r.w as usize].iter_mut().zip(&keep) {
                    *p &= m;
                }
            }
            return;
        }
        let mut runs: Vec<(usize, usize)> = Vec::with_capacity(cols as usize);
        for y in r.y..r.bottom() {
            let ly = y - r.y;
            if ly % cell == 0 {
                runs.clear();
                for cx in 0..cols {
                    if th(cx, ly / cell) >= lvl {
                        let (a, b) = ((cx * cell) as usize, ((cx + 1) * cell).min(r.w) as usize);
                        match runs.last_mut() {
                            Some(last) if last.1 == a => last.1 = b,
                            _ => runs.push((a, b)),
                        }
                    }
                }
            }
            let row = (y * self.w + r.x) as usize;
            let line = &mut self.buf[row..row + r.w as usize];
            for &(a, b) in &runs {
                line[a..b].fill(0);
            }
        }
    }

    /// Líneas de barrido: oscurece una de cada dos líneas por el factor `k` (solo donde hay contenido;
    /// como el color está premultiplicado, escala los canales y conserva el alfa).
    pub fn scanlines(&mut self, k: f32) {
        if self.w <= 0
            || self.h <= 0
            || (self.w as usize)
                .checked_mul(self.h as usize)
                .is_none_or(|n| n > self.buf.len())
        {
            return;
        }
        let m = ((1.0 - k.clamp(0.0, 1.0)) * 256.0) as u32;
        for y in (1..self.h).step_by(2) {
            let row = (y * self.w) as usize;
            for p in &mut self.buf[row..row + self.w as usize] {
                let v = *p;
                if v >> 24 == 0 {
                    continue;
                }
                let rb = (((v & 0x00ff_00ff) * m) >> 8) & 0x00ff_00ff;
                let g = (((v & 0x0000_ff00) * m) >> 8) & 0x0000_ff00;
                *p = (v & 0xff00_0000) | rb | g;
            }
        }
    }

    /// Dibuja un contorno discontinuo («hormigas marchantes»); `phase` desplaza los trazos.
    pub fn ants(&mut self, r: R, c: C, dash: i32, phase: i32) {
        let d = dash.max(1);
        let on = |i: i32| ((i + phase).rem_euclid(2 * d)) < d;
        for i in 0..r.w {
            if on(i) {
                self.fill(R::new(r.x + i, r.y, 1, 1), c);
            }
            if on(i + r.h) {
                self.fill(R::new(r.right() - 1 - i, r.bottom() - 1, 1, 1), c);
            }
        }
        for j in 0..r.h {
            if on(j + r.w) {
                self.fill(R::new(r.right() - 1, r.y + j, 1, 1), c);
            }
            if on(j) {
                self.fill(R::new(r.x, r.bottom() - 1 - j, 1, 1), c);
            }
        }
    }

    pub fn clear(&mut self, c: C) {
        let v = c.premul();
        self.buf.fill(v);
    }

    pub fn push_clip(&mut self, r: R) {
        self.clips.push(self.clip);
        let r = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h);
        self.clip = self.clip.inter(&r);
    }
    /// Devuelve el recorte actual en coordenadas del búfer, igual que las zonas de Ui.
    pub fn clip_rect(&self) -> R {
        self.clip
    }
    pub fn pop_clip(&mut self) {
        if let Some(c) = self.clips.pop() {
            self.clip = c;
        }
    }

    #[inline]
    fn blend_at(&mut self, i: usize, src: u32) {
        self.buf[i] = over(self.buf[i], src);
    }

    fn eff(&self, c: C) -> u32 {
        if self.opacity >= 1.0 {
            c.premul()
        } else {
            c.fade(self.opacity).premul()
        }
    }

    pub fn fill(&mut self, r: R, c: C) {
        if c.a() == 0 {
            return;
        }
        let r = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h).inter(&self.clip);
        if r.empty() {
            return;
        }
        let src = self.eff(c);
        let w = self.w as usize;
        for y in r.y..r.y + r.h {
            let row = y as usize * w;
            if src >> 24 == 255 {
                self.buf[row + r.x as usize..row + (r.x + r.w) as usize].fill(src);
            } else {
                for x in r.x..r.x + r.w {
                    self.blend_at(row + x as usize, src);
                }
            }
        }
    }

    /// Reemplaza píxeles sin mezcla; permite crear un «hueco» transparente.
    pub fn set(&mut self, r: R, c: C) {
        let r = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h).inter(&self.clip);
        if r.empty() {
            return;
        }
        let src = c.premul();
        let w = self.w as usize;
        for y in r.y..r.y + r.h {
            let row = y as usize * w;
            self.buf[row + r.x as usize..row + (r.x + r.w) as usize].fill(src);
        }
    }

    /// Dibuja un píxel con alfa ya premultiplicado, para texto e imágenes.
    #[inline]
    fn put(&mut self, x: i32, y: i32, src: u32) {
        let x = x + self.ox;
        let y = y + self.oy;
        if x < self.clip.x
            || y < self.clip.y
            || x >= self.clip.x + self.clip.w
            || y >= self.clip.y + self.clip.h
        {
            return;
        }
        let i = y as usize * self.w as usize + x as usize;
        self.blend_at(i, src);
    }

    pub fn outline(&mut self, r: R, c: C, s: i32) {
        self.fill(R::new(r.x, r.y, r.w, s), c);
        self.fill(R::new(r.x, r.bottom() - s, r.w, s), c);
        self.fill(R::new(r.x, r.y + s, s, r.h - 2 * s), c);
        self.fill(R::new(r.right() - s, r.y + s, s, r.h - 2 * s), c);
    }

    /// Dibuja un rectángulo con las esquinas recortadas (notched_fill de px.rs).
    pub fn notched(&mut self, r: R, n: i32, c: C) {
        match self.style.corners {
            Corners::Square => self.fill(r, c),
            Corners::Round => self.rounded(r, self.rad(r, n), c),
            Corners::Notch => self.cut_corners(r, n, c),
        }
    }

    pub fn cut_corners(&mut self, r: R, n: i32, c: C) {
        if r.w <= 0 || r.h <= 0 {
            return;
        }
        let n = n.max(0).min((r.w.min(r.h) - 1) / 2);
        if n == 0 {
            self.fill(r, c);
            return;
        }
        self.fill(R::new(r.x + n, r.y, r.w - 2 * n, r.h), c);
        self.fill(R::new(r.x, r.y + n, n, r.h - 2 * n), c);
        self.fill(R::new(r.right() - n, r.y + n, n, r.h - 2 * n), c);
    }

    /// Dibuja el bisel de `a` excluyendo el de `b`: la sombra sólida solo aparece donde el panel no la cubre. De lo contrario,
    /// la sombra se transparenta a través del cristal semitransparente como un segundo marco desplazado (#16).
    pub fn notched_minus(&mut self, a: R, b: R, n: i32, c: C) {
        let n = if self.style.corners == Corners::Square {
            0
        } else {
            n
        };
        let span = |r: R, y: i32| -> Option<(i32, i32)> {
            if y < r.y || y >= r.bottom() {
                return None;
            }
            let cut = r.w > 2 * n && r.h > 2 * n && (y < r.y + n || y >= r.bottom() - n);
            Some(if cut {
                (r.x + n, r.right() - n)
            } else {
                (r.x, r.right())
            })
        };
        // Divide en franjas dentro de las que ambos segmentos permanecen constantes.
        let mut ys = [
            a.y,
            a.y + n,
            a.bottom() - n,
            a.bottom(),
            b.y,
            b.y + n,
            b.bottom() - n,
            b.bottom(),
        ]
        .map(|y| y.clamp(a.y, a.bottom()));
        ys.sort_unstable();
        for w in ys.windows(2) {
            let (y0, y1) = (w[0], w[1]);
            let Some((a0, a1)) = span(a, y0).filter(|_| y1 > y0) else {
                continue;
            };
            match span(b, y0) {
                Some((b0, b1)) if b0 < a1 && b1 > a0 => {
                    if b0 > a0 {
                        self.fill(R::new(a0, y0, b0 - a0, y1 - y0), c);
                    }
                    if b1 < a1 {
                        self.fill(R::new(b1, y0, a1 - b1, y1 - y0), c);
                    }
                }
                _ => self.fill(R::new(a0, y0, a1 - a0, y1 - y0), c),
            }
        }
    }

    /// Difumina el fondo bajo `r`, dejando limpios los bordes de las esquinas con bisel `n`.
    pub fn blur_rect(&mut self, r: R, n: i32) {
        let rad = self.rad(r, n);
        let n = if self.style.corners == Corners::Square {
            0
        } else {
            n
        };
        let r = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h);
        if self
            .blur
            .iter()
            .any(|b| b.x <= r.x && b.y <= r.y && b.right() >= r.right() && b.bottom() >= r.bottom())
        {
            return;
        }
        if self.style.corners == Corners::Round && rad > 0 {
            // Aproxima las esquinas redondeadas por escalones para que el desenfoque no se salga de ellas.
            self.blur.push(R::new(r.x, r.y + rad, r.w, r.h - 2 * rad));
            for j in 0..rad {
                let d = rad as f32 - 0.5 - j as f32;
                let cut = rad - ((rad * rad) as f32 - d * d).max(0.0).sqrt().round() as i32;
                self.blur.push(R::new(r.x + cut, r.y + j, r.w - 2 * cut, 1));
                self.blur
                    .push(R::new(r.x + cut, r.bottom() - 1 - j, r.w - 2 * cut, 1));
            }
        } else if n > 0 {
            self.blur.push(R::new(r.x, r.y + n, r.w, r.h - 2 * n));
            self.blur.push(R::new(r.x + n, r.y, r.w - 2 * n, r.h));
        } else {
            self.blur.push(r);
        }
    }

    /// Calcula el radio de las esquinas redondeadas para un bisel `n`; los elementos pequeños usan un radio menor que los paneles.
    fn rad(&self, r: R, n: i32) -> i32 {
        if self.style.corners != Corners::Round || n <= 0 {
            return 0;
        }
        (self.style.radius as i32 * n / 2)
            .min(r.w / 2)
            .min(r.h / 2)
            .max(0)
    }

    /// Dibuja un rectángulo redondeado con esquinas suavizadas.
    fn rounded(&mut self, r: R, rad: i32, c: C) {
        if rad <= 0 {
            return self.fill(r, c);
        }
        self.fill(R::new(r.x, r.y + rad, r.w, r.h - 2 * rad), c);
        self.fill(R::new(r.x + rad, r.y, r.w - 2 * rad, rad), c);
        self.fill(R::new(r.x + rad, r.bottom() - rad, r.w - 2 * rad, rad), c);
        self.round_corners(r, rad, 0, c);
    }

    /// Dibuja las cuatro esquinas como un anillo entre los radios `rad` e `inner` (cero produce una esquina sólida).
    fn round_corners(&mut self, r: R, rad: i32, inner: i32, c: C) {
        let src = self.eff(c);
        for j in 0..rad {
            for i in 0..rad {
                let (dx, dy) = (rad as f32 - i as f32 - 0.5, rad as f32 - j as f32 - 0.5);
                let d = (dx * dx + dy * dy).sqrt();
                let mut cov = (rad as f32 - d + 0.5).clamp(0.0, 1.0);
                if inner > 0 {
                    cov -= (inner as f32 - d + 0.5).clamp(0.0, 1.0);
                }
                if cov <= 0.0 {
                    continue;
                }
                let p = if cov >= 1.0 {
                    src
                } else {
                    scale_premul(src, cov)
                };
                self.put(r.x + i, r.y + j, p);
                self.put(r.right() - 1 - i, r.y + j, p);
                self.put(r.x + i, r.bottom() - 1 - j, p);
                self.put(r.right() - 1 - i, r.bottom() - 1 - j, p);
            }
        }
    }

    /// Dibuja un contorno de grosor `s` con esquinas redondeadas.
    fn round_ring(&mut self, r: R, rad: i32, s: i32, c: C) {
        self.fill(R::new(r.x + rad, r.y, r.w - 2 * rad, s), c);
        self.fill(R::new(r.x + rad, r.bottom() - s, r.w - 2 * rad, s), c);
        self.fill(R::new(r.x, r.y + rad, s, r.h - 2 * rad), c);
        self.fill(R::new(r.right() - s, r.y + rad, s, r.h - 2 * rad), c);
        self.round_corners(r, rad, rad - s, c);
    }

    pub fn pxbox(&mut self, r: R, st: &BoxStyle) {
        if self.style.corners != Corners::Notch || self.style.shadow != Shadow::Hard {
            return self.box_styled(r, st);
        }
        let n = st.notch;
        // El panel de vidrio está en la capa superior y el fondo se difumina debajo; no se dibuja sombra en los paneles (petición del usuario).
        if st.shadow > 0 && st.fill.a() < 255 {
            self.blur_rect(r, n);
        }
        self.notched(r, n, st.fill);
        if st.bevel {
            let hi = st
                .fill
                .lerp(C(0xffffffff), if st.pressed { 0.0 } else { 0.22 });
            let lo = st
                .fill
                .lerp(C(0xff000000), if st.pressed { 0.1 } else { 0.45 });
            self.fill(R::new(r.x + n, r.y, r.w - 2 * n, 1), hi);
            self.fill(R::new(r.x, r.y + n, 1, r.h - 2 * n), hi);
            self.fill(R::new(r.x + n, r.bottom() - 1, r.w - 2 * n, 1), lo);
            self.fill(R::new(r.right() - 1, r.y + n, 1, r.h - 2 * n), lo);
        }
        let s = st.stroke;
        if s > 0 && st.outline.a() > 0 {
            let o = st.outline;
            self.fill(R::new(r.x + n, r.y, r.w - 2 * n, s), o);
            self.fill(R::new(r.x + n, r.bottom() - s, r.w - 2 * n, s), o);
            self.fill(R::new(r.x, r.y + n, s, r.h - 2 * n), o);
            self.fill(R::new(r.right() - s, r.y + n, s, r.h - 2 * n), o);
            if n > s {
                let k = n - s;
                self.fill(R::new(r.x + s, r.y + s, k, k), o);
                self.fill(R::new(r.right() - n, r.y + s, k, k), o);
                self.fill(R::new(r.x + s, r.bottom() - n, k, k), o);
                self.fill(R::new(r.right() - n, r.bottom() - n, k, k), o);
            }
        }
    }

    /// Versión de pxbox para estilos no pixelados: conserva el vidrio y el contorno, usa las esquinas del estilo y no dibuja sombras.
    fn box_styled(&mut self, r: R, st: &BoxStyle) {
        let n = if self.style.corners == Corners::Square {
            0
        } else {
            st.notch
        };
        let rad = self.rad(r, n);
        if st.shadow > 0 && st.fill.a() < 255 {
            self.blur_rect(r, n);
        }
        self.notched(r, n, st.fill);
        if st.bevel && self.style.bevel {
            let hi = st
                .fill
                .lerp(C(0xffffffff), if st.pressed { 0.0 } else { 0.22 });
            let lo = st
                .fill
                .lerp(C(0xff000000), if st.pressed { 0.1 } else { 0.45 });
            let m = n.max(rad);
            self.fill(R::new(r.x + m, r.y, r.w - 2 * m, 1), hi);
            self.fill(R::new(r.x, r.y + m, 1, r.h - 2 * m), hi);
            self.fill(R::new(r.x + m, r.bottom() - 1, r.w - 2 * m, 1), lo);
            self.fill(R::new(r.right() - 1, r.y + m, 1, r.h - 2 * m), lo);
        }
        let s = st.stroke;
        if s > 0 && st.outline.a() > 0 {
            match self.style.corners {
                Corners::Round if rad > s => self.round_ring(r, rad, s, st.outline),
                Corners::Notch => {
                    let o = st.outline;
                    self.fill(R::new(r.x + n, r.y, r.w - 2 * n, s), o);
                    self.fill(R::new(r.x + n, r.bottom() - s, r.w - 2 * n, s), o);
                    self.fill(R::new(r.x, r.y + n, s, r.h - 2 * n), o);
                    self.fill(R::new(r.right() - s, r.y + n, s, r.h - 2 * n), o);
                    if n > s {
                        let k = n - s;
                        self.fill(R::new(r.x + s, r.y + s, k, k), o);
                        self.fill(R::new(r.right() - n, r.y + s, k, k), o);
                        self.fill(R::new(r.x + s, r.bottom() - n, k, k), o);
                        self.fill(R::new(r.right() - n, r.bottom() - n, k, k), o);
                    }
                }
                _ => self.outline(r, st.outline, s),
            }
        }
    }

    /// Dibuja un icono 7×7 desde un mapa de bits con celdas de tamaño `cell`; los estilos suavizados redondean las celdas.
    pub fn icon(&mut self, name: &str, x: i32, y: i32, cell: i32, c: C) {
        if self.style.smooth {
            return self.icon_smooth(name, x, y, cell, c);
        }
        if let Some(rows) = icon7(name) {
            for (j, row) in rows.iter().enumerate() {
                for (i, ch) in row.bytes().enumerate() {
                    if ch == b'#' {
                        self.fill(
                            R::new(x + i as i32 * cell, y + j as i32 * cell, cell, cell),
                            c,
                        );
                    }
                }
            }
        }
    }
    fn icon_smooth(&mut self, name: &str, x: i32, y: i32, cell: i32, c: C) {
        if cell <= 0 || cell > 64 {
            return;
        }
        let src = self.eff(c);
        let size = 7 * cell;
        ICONS.with(|m| {
            let mut m = m.borrow_mut();
            let key = (name.to_string(), cell);
            let cov = m.entry(key).or_insert_with(|| {
                icon7(name)
                    .map(|rows| smooth_glyph(rows, cell))
                    .unwrap_or_default()
            });
            if cov.len() != (size * size) as usize {
                return;
            }
            for j in 0..size {
                for i in 0..size {
                    let v = cov[(j * size + i) as usize];
                    if v > 0 {
                        self.put(
                            x + i,
                            y + j,
                            if v == 255 {
                                src
                            } else {
                                scale_premul(src, v as f32 / 255.0)
                            },
                        );
                    }
                }
            }
        });
    }

    /// Dibuja una batería con celdas, como los iconos icon7: carcasa de 10×7 con bisel y terminal (11 celdas de ancho),
    /// y seis segmentos de carga; los apagados usan `empty`. Si `frac` es mayor que cero, se ilumina al menos uno.
    #[allow(clippy::too_many_arguments)]
    pub fn battery(&mut self, x: i32, y: i32, cell: i32, frac: f32, body: C, fill: C, empty: C) {
        let c =
            |i: i32, j: i32, w: i32, h: i32| R::new(x + i * cell, y + j * cell, w * cell, h * cell);
        for r in [
            c(1, 0, 8, 1),
            c(1, 6, 8, 1),
            c(0, 1, 1, 5),
            c(9, 1, 1, 5),
            c(10, 2, 1, 3),
        ] {
            self.fill(r, body);
        }
        let lit = if frac <= 0.0 {
            0
        } else {
            ((frac.min(1.0) * 6.0).ceil() as i32).max(1)
        };
        for k in 0..6 {
            self.fill(c(2 + k, 2, 1, 3), if k < lit { fill } else { empty });
        }
    }
    /// Dibuja un icono centrado en el rectángulo.
    pub fn icon_in(&mut self, name: &str, r: R, cell: i32, c: C) {
        let s = 7 * cell;
        self.icon(name, r.x + (r.w - s) / 2, r.y + (r.h - s) / 2, cell, c);
    }

    pub fn image(&mut self, img: &Img, x: i32, y: i32, k: f32) {
        if img.w <= 0
            || img.h <= 0
            || (img.w as usize)
                .checked_mul(img.h as usize)
                .is_none_or(|n| img.px.len() < n)
        {
            return;
        }
        let k = k * self.opacity;
        for j in 0..img.h {
            for i in 0..img.w {
                let p = img.px[(j * img.w + i) as usize];
                if p >> 24 == 0 {
                    continue;
                }
                let p = if k >= 1.0 { p } else { scale_premul(p, k) };
                self.put(x + i, y + j, p);
            }
        }
    }

    /// Dibuja una portada con una copia filtrada para el tamaño lógico y conserva su origen para el render HiDPI.
    pub fn photo(&mut self, photo: &std::rc::Rc<crate::photo::Photo>, r: R) {
        self.photo_if(photo, r, |_, _| true);
    }

    /// Dibuja solo los píxeles aceptados por `keep` y vuelve a dibujar la foto nítida tras escalar el lienzo.
    pub fn photo_if(
        &mut self,
        photo: &std::rc::Rc<crate::photo::Photo>,
        r: R,
        keep: impl Fn(i32, i32) -> bool,
    ) {
        if r.empty() {
            return;
        }
        let low = photo.at(r.w, r.h);
        let k = self.opacity;
        for y in 0..r.h {
            for x in 0..r.w {
                if keep(x, y) {
                    let c = low.px[(y * r.w + x) as usize];
                    self.put(
                        r.x + x,
                        r.y + y,
                        if k >= 1.0 { c } else { scale_premul(c, k) },
                    );
                }
            }
        }
        self.photos.push(crate::photo::Placed::new(
            photo.clone(),
            low,
            R::new(r.x + self.ox, r.y + self.oy, r.w, r.h),
        ));
    }

    /// Copia una imagen opaca a escala 1:1 por filas (captura de pantalla congelada).
    pub fn blit(&mut self, img: &Img, x: i32, y: i32) {
        if img.w <= 0
            || img.h <= 0
            || (img.w as usize)
                .checked_mul(img.h as usize)
                .is_none_or(|n| img.px.len() < n)
        {
            return;
        }
        let x = x + self.ox;
        let y = y + self.oy;
        let c = self.clip.inter(&R::new(x, y, img.w, img.h));
        if c.empty() {
            return;
        }
        let w = self.w as usize;
        for row in c.y..c.bottom() {
            let sy = (row - y) as usize;
            let sx = (c.x - x) as usize;
            let src = &img.px[sy * img.w as usize + sx..sy * img.w as usize + sx + c.w as usize];
            let d = row as usize * w + c.x as usize;
            self.buf[d..d + c.w as usize].copy_from_slice(src);
        }
    }

    /// Dibuja una imagen escalada sin suavizado en el rectángulo (fondos y portadas).
    pub fn image_scaled(&mut self, img: &Img, r: R, k: f32) {
        if img.w <= 0
            || img.h <= 0
            || r.empty()
            || (img.w as usize)
                .checked_mul(img.h as usize)
                .is_none_or(|n| img.px.len() < n)
        {
            return;
        }
        let k = k * self.opacity;
        for j in 0..r.h {
            let sy = (j as i64 * img.h as i64 / r.h as i64) as i32;
            for i in 0..r.w {
                let sx = (i as i64 * img.w as i64 / r.w as i64) as i32;
                let p = img.px[(sy * img.w + sx) as usize];
                if p >> 24 == 0 {
                    continue;
                }
                let p = if k >= 1.0 { p } else { scale_premul(p, k) };
                self.put(r.x + i, r.y + j, p);
            }
        }
    }

    /// Dibuja la imagen en `r` con interpolación de vecino más cercano, sin mezcla ni transparencia (fondo a pantalla completa):
    /// calcula cada fila una sola vez y copia las repeticiones; si el ancho coincide, copia la fila completa. En 1080p tarda
    /// aproximadamente 1 ms frente a los ~10 ms de `image_scaled`.
    pub fn image_fast(&mut self, img: &Img, r: R) {
        if img.w <= 0
            || img.h <= 0
            || r.empty()
            || (img.w as usize)
                .checked_mul(img.h as usize)
                .is_none_or(|n| img.px.len() < n)
        {
            return;
        }
        let o = R::new(r.x + self.ox, r.y + self.oy, r.w, r.h);
        let d = o.inter(&self.clip);
        if d.empty() {
            return;
        }
        let (w, n, iw) = (self.w as usize, d.w as usize, img.w as usize);
        let same = img.w == o.w;
        let xs: Vec<usize> = if same {
            vec![]
        } else {
            (d.x..d.right())
                .map(|x| (((x - o.x) as i64 * img.w as i64 / o.w as i64) as usize).min(iw - 1))
                .collect()
        };
        let mut prev: Option<(i32, usize)> = None;
        for y in d.y..d.bottom() {
            let sy = (((y - o.y) as i64 * img.h as i64 / o.h as i64) as i32).clamp(0, img.h - 1);
            let row = y as usize * w + d.x as usize;
            if let Some((py, prow)) = prev.filter(|p| p.0 == sy) {
                self.buf.copy_within(prow..prow + n, row);
                prev = Some((py, row));
                continue;
            }
            let src = &img.px[sy as usize * iw..(sy as usize + 1) * iw];
            if same {
                let a = (d.x - o.x) as usize;
                self.buf[row..row + n].copy_from_slice(&src[a..a + n]);
            } else {
                for (p, &sx) in self.buf[row..row + n].iter_mut().zip(&xs) {
                    *p = src[sx];
                }
            }
            prev = Some((sy, row));
        }
    }

    // ── Texto ───────────────────────────────────────────────────────────────
    /// Dibuja una línea desde el borde izquierdo; `y` es el inicio de la línea `face.line()` de alto. Devuelve el ancho.
    pub fn text(&mut self, fonts: &mut Fonts, face: Face, x: i32, y: i32, s: &str, c: C) -> i32 {
        if let Some(sh) = self.text_shade {
            // Desplaza un «píxel» tipográfico: 1/8 del tamaño de Tiny5 o 1 px para texto pequeño.
            let d = (fonts.line(face) / 16).max(1);
            self.glyphs(fonts, face, x + d, y + d, s, sh);
        }
        let w = self.glyphs(fonts, face, x, y, s, c);
        if w > 0 {
            self.reach = self.reach.max(y + fonts.line(face));
        }
        if WATCH.load(std::sync::atomic::Ordering::Relaxed) && w > 0 {
            let r = R::new(x + self.ox, y + self.oy, w, fonts.line(face));
            if let Ok(mut l) = LAID.lock() {
                l.push(Laid {
                    r,
                    clip: self.clip,
                    buf: self.buf.as_ptr() as usize,
                    s: s.to_string(),
                    cut: false,
                    fit: 0,
                    layer: LAYER.load(std::sync::atomic::Ordering::Relaxed),
                });
            }
        }
        w
    }

    fn glyphs(&mut self, fonts: &mut Fonts, face: Face, x: i32, y: i32, s: &str, c: C) -> i32 {
        let col = self.eff(c);
        let mut pen = x;
        let base = y + fonts.ascent(face);
        for ch in s.chars() {
            if ch == '\n' {
                continue;
            }
            let g = fonts.glyph(face, ch);
            if let Some(g) = g {
                let gx = pen + g.left;
                let gy = base + g.top;
                for j in 0..g.h {
                    for i in 0..g.w {
                        let cov = g.cov[(j * g.w + i) as usize];
                        if cov == 0 {
                            continue;
                        }
                        let p = if cov == 255 {
                            col
                        } else {
                            scale_premul(col, cov as f32 / 255.0)
                        };
                        self.put(gx + i, gy + j, p);
                    }
                }
                pen += g.adv;
            }
        }
        pen - x
    }

    /// Dibuja una línea de dígitos de fuente arbitraria usando `y` como línea base; devuelve el ancho.
    pub fn text_digits(
        &mut self,
        digits: &mut crate::digits::Digits,
        big: u16,
        x: i32,
        y: i32,
        s: &str,
        c: C,
    ) -> i32 {
        let col = self.eff(c);
        let mut pen = x;
        for ch in s.chars() {
            let g = digits.glyph(big, ch);
            let gx = pen + g.left;
            let gy = y + g.top;
            for j in 0..g.h {
                for i in 0..g.w {
                    let Some(&cov) = g.cov.get((j * g.w + i) as usize) else {
                        continue;
                    };
                    if cov == 0 {
                        continue;
                    }
                    let p = if cov == 255 {
                        col
                    } else {
                        scale_premul(col, cov as f32 / 255.0)
                    };
                    self.put(gx + i, gy + j, p);
                }
            }
            pen += g.adv;
            if g.w > 0 && g.h > 0 {
                self.reach = self.reach.max(gy + g.h);
            }
        }
        pen - x
    }

    /// Centra el texto verticalmente en `r` y lo trunca con puntos suspensivos si excede su ancho.
    pub fn text_in(&mut self, fonts: &mut Fonts, face: Face, r: R, s: &str, c: C) -> i32 {
        let y = r.y + (r.h - fonts.line(face)) / 2;
        if fonts.width(face, s) <= r.w {
            self.text(fonts, face, r.x, y, s, c)
        } else {
            let e = fonts.elide(face, s, r.w);
            let w = self.text(fonts, face, r.x, y, &e, c);
            laid_cut(s);
            w
        }
    }
    pub fn text_center(&mut self, fonts: &mut Fonts, face: Face, r: R, s: &str, c: C) -> i32 {
        let w = fonts.width(face, s).min(r.w);
        self.text_in(fonts, face, R::new(r.x + (r.w - w) / 2, r.y, w, r.h), s, c)
    }
    pub fn text_right(&mut self, fonts: &mut Fonts, face: Face, r: R, s: &str, c: C) -> i32 {
        let w = fonts.width(face, s).min(r.w);
        self.text_in(fonts, face, R::new(r.right() - w, r.y, w, r.h), s, c)
    }
    /// Ajusta el texto por palabras y devuelve la altura resultante.
    pub fn text_wrap(
        &mut self,
        fonts: &mut Fonts,
        face: Face,
        r: R,
        s: &str,
        c: C,
        max_lines: usize,
    ) -> i32 {
        let lines = fonts.wrap(face, s, r.w, max_lines);
        let lh = fonts.line(face) + 2;
        for (i, l) in lines.iter().enumerate() {
            self.text(fonts, face, r.x, r.y + i as i32 * lh, l, c);
        }
        // El texto excedió `max_lines` y se omitió el resto.
        let solid = |t: &str| t.chars().filter(|c| !c.is_whitespace()).count();
        if WATCH.load(std::sync::atomic::Ordering::Relaxed)
            && lines.iter().map(|l| solid(l)).sum::<usize>() < solid(s)
        {
            laid_cut(s);
        }
        lines.len() as i32 * lh
    }

    // ── Elementos compuestos ───────────────────────────────────────────────
    /// Cabecera de ventana: franja translúcida con línea inferior. Usa las esquinas del estilo; de lo contrario, el rectángulo
    /// cuadrado cubriría el arco del contorno en las esquinas del panel.
    pub fn header(&mut self, t: &Theme, r: R) {
        self.blur_rect(r, 2);
        self.notched(r, 2, t.glass_panel());
        self.fill(R::new(r.x, r.bottom() - 1, r.w, 1), t.border);
    }

    /// Dibuja una escala segmentada con brillo superior y celdas vacías visibles.
    pub fn gauge(&mut self, r: R, segments: i32, value: f32, c: C, empty: C, gap: i32) {
        let v = value.clamp(0.0, 1.0);
        if !self.style.cells {
            self.notched(r, 2, empty);
            let fw = (r.w as f32 * v).round() as i32;
            if fw > 0 {
                self.notched(R::new(r.x, r.y, fw, r.h), 2, c);
            }
            return;
        }
        let cw = r.w / segments.max(1);
        for i in 0..segments {
            let x = r.x + i * cw;
            let cell = R::new(x, r.y, cw - gap, r.h);
            self.fill(cell, empty);
            let amount = (v * segments as f32 - i as f32).clamp(0.0, 1.0);
            let fw = (cell.w as f32 * amount).round() as i32;
            if fw > 0 {
                self.fill(R::new(x, r.y, fw, r.h), c);
                self.fill(R::new(x, r.y, fw, 1), c.lerp(C(0xffffffff), 0.35));
            }
        }
    }

    /// Dibuja un separador punteado para la barra.
    pub fn sep(&mut self, x: i32, cy: i32, c: C) {
        for i in 0..4 {
            self.fill(R::new(x, cy - 8 + i * 4, 2, 2), c);
        }
    }
}

/// Compone `src` sobre `d`; ambos valores tienen el alfa premultiplicado.
#[inline]
pub fn over(d: u32, src: u32) -> u32 {
    let sa = src >> 24;
    if sa == 255 {
        return src;
    }
    if sa == 0 {
        return d;
    }
    let inv = 255 - sa;
    let ch = |s: u32| {
        let sv = (src >> s) & 255;
        let dv = (d >> s) & 255;
        ((sv + (dv * inv + 127) / 255).min(255)) << s
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

#[inline]
pub fn scale_premul(p: u32, k: f32) -> u32 {
    let m = |s: u32| ((((p >> s) & 255) as f32 * k).round() as u32).min(255) << s;
    m(24) | m(16) | m(8) | m(0)
}

thread_local! {
    /// Iconos suavizados: (nombre, tamaño de celda) → cobertura; la interfaz contiene decenas de iconos.
    static ICONS: std::cell::RefCell<std::collections::HashMap<(String, i32), Vec<u8>>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Convierte un mapa de bits 7×7 en cobertura suavizada: crea una máscara ampliada, aplica desenfoque y umbral (redondeando las esquinas),
/// y luego reduce el resultado al tamaño del icono.
fn smooth_glyph(rows: &[&str; 7], cell: i32) -> Vec<u8> {
    const OVER: i32 = 4;
    let cell = cell.max(1);
    let n = 7 * cell * OVER;
    let mut mask = vec![0u8; (n * n) as usize];
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.bytes().enumerate() {
            if ch != b'#' {
                continue;
            }
            let (x0, y0) = (i as i32 * cell * OVER, j as i32 * cell * OVER);
            for y in y0..y0 + cell * OVER {
                let a = (y * n + x0) as usize;
                mask[a..a + (cell * OVER) as usize].fill(1);
            }
        }
    }
    // Suma dentro de una ventana mediante sumas acumuladas en ambos ejes; la ventana mide un tercio de celda.
    let rad = (cell * OVER / 3).max(1);
    let wide = 2 * rad + 1;
    let mut acc = vec![0u32; ((n + 1) * (n + 1)) as usize];
    for y in 0..n {
        let mut line = 0u32;
        for x in 0..n {
            line += mask[(y * n + x) as usize] as u32;
            acc[((y + 1) * (n + 1) + x + 1) as usize] = acc[(y * (n + 1) + x + 1) as usize] + line;
        }
    }
    let area = |x0: i32, y0: i32, x1: i32, y1: i32| -> u32 {
        let (x0, y0, x1, y1) = (
            x0.clamp(0, n),
            y0.clamp(0, n),
            x1.clamp(0, n),
            y1.clamp(0, n),
        );
        let at = |x: i32, y: i32| acc[(y * (n + 1) + x) as usize];
        at(x1, y1) + at(x0, y0) - at(x0, y1) - at(x1, y0)
    };
    let size = 7 * cell;
    let mut out = vec![0u8; (size * size) as usize];
    for j in 0..size {
        for i in 0..size {
            let mut hit = 0;
            for sy in 0..OVER {
                for sx in 0..OVER {
                    let (px, py) = (i * OVER + sx, j * OVER + sy);
                    if area(px - rad, py - rad, px - rad + wide, py - rad + wide) * 2
                        >= (wide * wide) as u32
                    {
                        hit += 1;
                    }
                }
            }
            out[(j * size + i) as usize] = (hit * 255 / (OVER * OVER)) as u8;
        }
    }
    out
}

#[derive(Clone, Copy)]
pub struct BoxStyle {
    pub fill: C,
    pub outline: C,
    pub notch: i32,
    pub stroke: i32,
    pub shadow: i32,
    pub bevel: bool,
    pub pressed: bool,
}

impl BoxStyle {
    pub fn new(fill: C, outline: C) -> BoxStyle {
        BoxStyle {
            fill,
            outline,
            notch: 2,
            stroke: 1,
            shadow: 0,
            bevel: false,
            pressed: false,
        }
    }
    pub fn shadow(mut self, s: i32) -> Self {
        self.shadow = s;
        self
    }
    pub fn bevel(mut self, b: bool) -> Self {
        self.bevel = b;
        self
    }
    pub fn pressed(mut self, b: bool) -> Self {
        self.pressed = b;
        self
    }
}

/// Devuelve el mapa de bits 7×7 de un icono (Icon de px.rs).
pub const ASPIRE_A_ICON: [&str; 7] = [
    "...#...", "..#.#..", ".#...#.", ".#####.", ".#...#.", ".#...#.", ".#...#.",
];

pub fn icon7(name: &str) -> Option<&'static [&'static str; 7]> {
    Some(match name {
        "sliders" => &[
            "..#....", "#######", "..#....", ".......", "....#..", "#######", "....#..",
        ],
        "keys" => &[
            ".......", "#######", "#.#.#.#", "#######", "##...##", "#######", ".......",
        ],
        "copy" => &[
            "####...", "#..#...", "#.####.", "#.#..#.", "###..#.", "..#..#.", "..####.",
        ],
        "send" => &[
            "#......", "###....", "#####..", "#######", "#####..", "###....", "#......",
        ],
        "stop" => &[
            ".......", ".#####.", ".#####.", ".#####.", ".#####.", ".#####.", ".......",
        ],
        "plus" => &[
            "...#...", "...#...", "...#...", "#######", "...#...", "...#...", "...#...",
        ],
        "gear" => &[
            "#.###.#", ".#####.", "##...##", "##...##", "##...##", ".#####.", "#.###.#",
        ],
        "close" => &[
            "#.....#", ".#...#.", "..#.#..", "...#...", "..#.#..", ".#...#.", "#.....#",
        ],
        "max" => &[
            "#######", "#######", "#.....#", "#.....#", "#.....#", "#.....#", "#######",
        ],
        "restore" => &[
            "..#####", "..#...#", "#####.#", "#####.#", "#...###", "#...#..", "#####..",
        ],
        "min" => &[
            ".......", ".......", ".......", ".......", ".......", "#######", "#######",
        ],
        "search" => &[
            ".###...", "#...#..", "#...#..", "#...#..", ".####..", "....##.", ".....##",
        ],
        "down" => &[
            "...#...", "...#...", "...#...", "#..#..#", ".#.#.#.", "..###..", "...#...",
        ],
        "up" => &[
            "...#...", "..###..", ".#.#.#.", "#..#..#", "...#...", "...#...", "...#...",
        ],
        "left" => &[
            "...#...", "..#....", ".#.....", "#######", ".#.....", "..#....", "...#...",
        ],
        "right" => &[
            "...#...", "....#..", ".....#.", "#######", ".....#.", "....#..", "...#...",
        ],
        "check" => &[
            "......#", ".....##", "#...##.", "##.##..", ".###...", "..#....", ".......",
        ],
        "folder" => &[
            "###....", "#..####", "#.....#", "#.....#", "#.....#", "#######", ".......",
        ],
        "trash" => &[
            "..###..", "#######", ".#.#.#.", ".#.#.#.", ".#.#.#.", ".#.#.#.", "..###..",
        ],
        "pin" => &[
            "..###..", ".#####.", ".#####.", "..###..", "...#...", "...#...", "...#...",
        ],
        "drop" => &[
            "...#...", "..###..", ".#####.", ".##.##.", "##.####", "#######", ".#####.",
        ],
        "dropper" => &[
            "....##.", "...####", "..#.###", ".#.#.#.", "#...#..", "#..#...", ".##....",
        ],
        "image" => &[
            "#######", "#.....#", "#.#...#", "#...#.#", "#..####", "#.#####", "#######",
        ],
        "power" => &[
            "...#...", ".#.#.#.", "#..#..#", "#.....#", "#.....#", ".#...#.", "..###..",
        ],
        "user" => &[
            "..###..", "..###..", "..###..", ".......", ".#####.", "#######", "#######",
        ],
        "bolt" => &[
            "....##.", "...##..", "..##...", ".#####.", "...##..", "..##...", ".##....",
        ],
        "leaf" => &[
            "....###", "..#####", ".###..#", ".##..##", "#.#.##.", "#..##..", "#......",
        ],
        "gauge" => &[
            ".......", "..###..", ".#...#.", "#..#..#", "#.#...#", "#.....#", "#######",
        ],
        "lock" => &[
            "..###..", ".#...#.", ".#...#.", "#######", "###.###", "###.###", "#######",
        ],
        "speaker" => &[
            "...#...", "..##.#.", "####..#", "####..#", "####..#", "..##.#.", "...#...",
        ],
        "mute" => &[
            "...#...", "..##...", "####.#.", "####..#", "####.#.", "..##...", "...#...",
        ],
        "mic" => &[
            "..###..", "..###..", "..###..", "#.###.#", ".#####.", "...#...", "..###..",
        ],
        "float" => &[
            "####...", "#..#...", "#.#####", "###...#", "..#...#", "..#...#", "..#####",
        ],
        "tile" => &[
            "###.###", "#.#.#.#", "#.#.#.#", "#.#.#.#", "#.#.#.#", "#.#.#.#", "###.###",
        ],
        "moon" => &[
            "..###..", ".##....", "##.....", "##.....", "##.....", ".##...#", "..####.",
        ],
        "sun" => &[
            "...#...", ".#...#.", "..###..", "#.###.#", "..###..", ".#...#.", "...#...",
        ],
        "calc" => &[
            "#######", "#.....#", "#######", "#.#.#.#", "#######", "#.#.#.#", "#######",
        ],
        "qr" => &[
            "###.###", "#.#.#.#", "###.###", ".......", "###.#.#", "#.#..#.", "###.#.#",
        ],
        "term" => &[
            ".......", "#......", ".#.....", "..#....", ".#.....", "#..###.", ".......",
        ],
        "reboot" => &[
            "..####.", ".#...##", "#...###", "#......", "#.....#", ".#...#.", "..###..",
        ],
        "exit" => &[
            "####...", "#......", "#...#..", "#.#####", "#...#..", "#......", "####...",
        ],
        "top" => &[
            "#######", ".......", "...#...", "..###..", ".#.#.#.", "...#...", "...#...",
        ],
        "shade" => &[
            "#######", "#######", ".......", ".......", ".......", ".......", ".......",
        ],
        "sticky" => &[
            "..####.", "..#..#.", "####.#.", "#..###.", "#..#...", "####...", ".......",
        ],
        "wifi" => &[
            ".#####.", "#.....#", "..###..", ".#...#.", "...#...", "..#.#..", "...#...",
        ],
        "net" => &[
            "...#...", "..###..", ".#.#.#.", "...#...", "...#...", "...#...", "#######",
        ],
        // Iconos del clima (weather.rs): nube, sol entre nubes, lluvia, nieve, tormenta y niebla.
        "cloud" => &[
            ".......", "..##...", ".####..", ".#####.", "#######", "#######", ".......",
        ],
        "cloudsun" => &[
            "#.#....", ".##....", "#..##..", "..####.", ".######", "#######", ".......",
        ],
        "rain" => &[
            "..##...", ".####..", "#######", "#######", ".......", "#.#.#..", ".#.#.#.",
        ],
        "snow" => &[
            "..##...", ".####..", "#######", ".......", "#..#..#", ".......", ".#..#..",
        ],
        "storm" => &[
            "..##...", ".####..", "#######", "...#...", "..##...", "...#...", "..#....",
        ],
        "fog" => &[
            ".......", "#####..", ".......", ".######", ".......", "#####..", ".......",
        ],
        // Red cableada: nodo y dos equipos (módulo `net` de la barra).
        "lan" => &[
            "..###..", "..###..", "...#...", ".#####.", ".#...#.", "###.###", "###.###",
        ],
        "bt" => &[
            "...##..", "#..#.#.", ".#.#.#.", "..##...", ".#.#.#.", "#..#.#.", "...##..",
        ],
        "link" => &[
            "###....", "#.#....", "####...", "..###..", "...####", "....#.#", "....###",
        ],
        "play" => &[
            ".#.....", ".##....", ".###...", ".####..", ".###...", ".##....", ".#.....",
        ],
        "pause" => &[
            ".##.##.", ".##.##.", ".##.##.", ".##.##.", ".##.##.", ".##.##.", ".##.##.",
        ],
        "next" => &[
            "#...#.#", "##..#.#", "###.#.#", "####..#", "###.#.#", "##..#.#", "#...#.#",
        ],
        "prev" => &[
            "#.#...#", "#.#..##", "#.#.###", "#..####", "#.#.###", "#.#..##", "#.#...#",
        ],
        "bell" => &[
            "...#...", "..###..", ".#####.", ".#####.", ".#####.", "#######", "...#...",
        ],
        "bellx" => &[
            "#..#...", ".####..", ".##.##.", ".###.#.", ".####.#", "#######", "...#...",
        ],
        "cpu" => &[
            ".#.#.#.", "#######", ".#...#.", "##.#.##", ".#...#.", "#######", ".#.#.#.",
        ],
        "temp" => &[
            "..##...", "..#.#..", "..##...", "..#.#..", ".####..", "######.", ".####..",
        ],
        "ram" => &[
            "#######", "#.#.#.#", "#.#.#.#", "#######", ".#.#.#.", ".#.#.#.", ".......",
        ],
        "clock" => &[
            "..###..", ".#.#.#.", "#..#..#", "#..##.#", "#.....#", ".#...#.", "..###..",
        ],
        "cal" => &[
            "#.#.#.#", "#######", "#.....#", "#.#.#.#", "#.....#", "#.#.#.#", "#######",
        ],
        "grid" => &[
            "##.##..", "##.##..", ".......", "##.##..", "##.##..", ".......", ".......",
        ],
        "drag" => &[
            "#.#.#.#", ".......", "#.#.#.#", ".......", "#.#.#.#", ".......", "#.#.#.#",
        ],
        "eye" => &[
            ".......", "..###..", ".#...#.", "#..#..#", ".#...#.", "..###..", ".......",
        ],
        "eyeoff" => &[
            "#......", ".####..", "#.#.#.#", "#.##..#", ".#..#.#", "..##.#.", "......#",
        ],
        "music" => &[
            "..####.", "..#..#.", "..#..#.", "..#..#.", "###.###", "###.###", ".......",
        ],
        "about" => &[
            ".#####.", "#.....#", "#.#.#.#", "#.....#", ".#.#.#.", "..###..", ".......",
        ],
        "chart" => &[
            "......#", ".....##", "...#.##", "..##.##", "#.##.##", "#.##.##", "#######",
        ],
        "menu" => &[
            "#######", ".......", "#######", ".......", "#######", ".......", ".......",
        ],
        "dots" => &[
            ".......", ".......", ".......", "#..#..#", ".......", ".......", ".......",
        ],
        // Iconos del módulo launcher de la barra (menuIcon): la A retro de Aspire y la montaña de Arch.
        "aspire" => &ASPIRE_A_ICON,
        "arch" => &[
            "...#...", "..###..", ".##.##.", ".#####.", "#######", "##.#.##", "##...##",
        ],
        // Capturador de pantalla.
        "camera" => &[
            ".......", "..##...", "#######", "#..#..#", "#.#.#.#", "#..#..#", "#######",
        ],
        "cursor" => &[
            "#......", "##.....", "###....", "####...", "#####..", "##.....", "#.#....",
        ],
        "pen" => &[
            ".....##", "....###", "...###.", "..###..", ".###...", "##.....", "#......",
        ],
        "rect" => &[
            ".......", "#######", "#.....#", "#.....#", "#.....#", "#######", ".......",
        ],
        "arrow" => &[
            "...####", ".....##", "....#.#", "...#..#", "..#....", ".#.....", "#......",
        ],
        "marker" => &[
            ".......", ".......", "#######", "#######", "#######", ".......", ".......",
        ],
        "mosaic" => &[
            "##..##.", "##..##.", "..##..#", "..##..#", "##..##.", "##..##.", "..##..#",
        ],
        "count" => &[
            ".#####.", "##.#.##", "#..#..#", "##.#.##", "#..#..#", "##...##", ".#####.",
        ],
        "text" => &[
            "#######", "#..#..#", "...#...", "...#...", "...#...", "...#...", "..###..",
        ],
        "window" => &[
            "#######", "#######", "#.....#", "#.....#", "#.....#", "#.....#", "#######",
        ],
        "screen" => &[
            "#######", "#.....#", "#.....#", "#.....#", "#######", "...#...", "..###..",
        ],
        "timer" => &[
            "..###..", "...#...", ".#####.", "#..#..#", "#..##.#", "#.....#", ".#####.",
        ],
        // Visor de imágenes.
        "rotl" => &[
            ".####..", "#....#.", "#.....#", "###...#", ".#....#", "......#", "..####.",
        ],
        "rotr" => &[
            "..####.", ".#....#", "#.....#", "#...###", "#....#.", "#......", ".####..",
        ],
        "fliph" => &[
            "...#...", "#..#..#", "##.#.##", "####.##", "##.#.##", "#..#..#", "...#...",
        ],
        "fit" => &[
            "##...##", "#.....#", "..###..", "..###..", "..###..", "#.....#", "##...##",
        ],
        "one" => &[
            "...#...", "..##...", "...#...", "...#...", "...#...", "...#...", "..###..",
        ],
        "full" => &[
            "###.###", "#.....#", "#.....#", ".......", "#.....#", "#.....#", "###.###",
        ],
        "zoomin" => &[
            ".###...", "#.#.#..", "#####..", "#.#.#..", ".####..", "....##.", ".....##",
        ],
        "zoomout" => &[
            ".###...", "#...#..", "#####..", "#...#..", ".####..", "....##.", ".....##",
        ],
        "crop" => &[
            ".#.....", ".######", ".#...#.", ".#...#.", ".#...#.", "######.", ".....#.",
        ],
        "save" => &[
            "######.", "#....##", "#.....#", "#######", "#.###.#", "#.###.#", "#######",
        ],
        "slides" => &[
            "#######", "#.....#", "#.#...#", "#.##..#", "#.#...#", "#.....#", "#######",
        ],
        "redo" => &[
            "...#...", "....#..", "#######", "....#..", "...#...", ".......", ".......",
        ],
        _ => return None,
    })
}

/// Analiza la salida PPM de `grim -t ppm`: P6, ancho, alto, 255 y datos RGB.
fn parse_ppm(b: &[u8]) -> Option<Img> {
    let mut fields = vec![];
    let mut i = 0;
    while fields.len() < 4 && i < b.len() {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if b.get(i) == Some(&b'#') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        let s = i;
        while i < b.len() && !b[i].is_ascii_whitespace() {
            i += 1;
        }
        fields.push(String::from_utf8_lossy(&b[s..i]).to_string());
    }
    i += 1;
    if fields.first().map(|f| f != "P6").unwrap_or(true)
        || fields.get(3).map(|f| f != "255").unwrap_or(true)
    {
        return None;
    }
    let w: i32 = fields.get(1)?.parse().ok()?;
    let h: i32 = fields.get(2)?.parse().ok()?;
    if w <= 0 || h <= 0 || w > 32768 || h > 32768 {
        return None;
    }
    let nbytes = (w as usize).checked_mul(h as usize)?.checked_mul(3)?;
    let end = i.checked_add(nbytes)?;
    let data = b.get(i..end)?;
    let px = data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| 0xff000000 | (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32)
        .collect();
    Some(Img { w, h, px })
}

/// Captura un monitor con grim (capturador de pantalla y cortina de pantalla compartida).
pub fn grab_output(out: &str) -> Option<Img> {
    let o = std::process::Command::new("grim")
        .args(["-o", out, "-t", "ppm", "-"])
        .output()
        .ok()?;
    if !o.status.success() {
        return None;
    }
    parse_ppm(&o.stdout)
}

/// Calcula el tamaño físico del búfer para el tamaño lógico `w×h` con la escala de salida `scale`
/// (por ejemplo, 1.0, 1.25 o 2.0, de wp_fractional_scale: preferred_scale / 120).
pub fn phys(w: i32, h: i32, scale: f64) -> (i32, i32) {
    (
        ((w as f64) * scale).round().max(1.0) as i32,
        ((h as f64) * scale).round().max(1.0) as i32,
    )
}

/// Amplía el lienzo lógico `src` (`w×h`) al búfer `dst` (`pw×ph`) con vecino más cercano, conservando los píxeles:
/// a escala 2, cada píxel de la shell ocupa exactamente 2×2, sin el desenfoque que produciría el reescalado bilineal del compositor.
/// Las escalas fraccionarias generan celdas ligeramente irregulares, pero nítidas.
pub fn upscale(src: &[u32], w: i32, h: i32, dst: &mut [u32], pw: i32, ph: i32) {
    if crate::style::current().smooth {
        return upscale_smooth(src, w, h, dst, pw, ph);
    }
    if w <= 0 || h <= 0 || pw <= 0 || ph <= 0 {
        return;
    }
    let (w, h, pw, ph) = (w as usize, h as usize, pw as usize, ph as usize);
    let (Some(sn), Some(dn)) = (w.checked_mul(h), pw.checked_mul(ph)) else {
        return;
    };
    if src.len() < sn || dst.len() < dn {
        return;
    }
    if pw % w == 0 && ph % h == 0 && pw / w == ph / h {
        // Escala entera: amplía cada fila una vez y luego la copia.
        let k = pw / w;
        for y in 0..h {
            let row = &src[y * w..y * w + w];
            let first = y * k * pw;
            {
                let out = &mut dst[first..first + pw];
                for (x, &p) in row.iter().enumerate() {
                    out[x * k..x * k + k].fill(p);
                }
            }
            for r in 1..k {
                dst.copy_within(first..first + pw, first + r * pw);
            }
        }
        return;
    }
    let xs: Vec<usize> = (0..pw).map(|x| (x * w / pw).min(w - 1)).collect();
    let mut last = usize::MAX;
    for y in 0..ph {
        let sy = (y * h / ph).min(h - 1);
        let out = y * pw;
        if sy == last {
            dst.copy_within(out - pw..out, out);
            continue;
        }
        last = sy;
        let row = &src[sy * w..sy * w + w];
        for (x, &sx) in xs.iter().enumerate() {
            dst[out + x] = row[sx];
        }
    }
}

/// Escala mediante interpolación bilineal para estilos suavizados, donde los bordes escalonados del vecino más cercano se notarían más.
fn upscale_smooth(src: &[u32], w: i32, h: i32, dst: &mut [u32], pw: i32, ph: i32) {
    if w <= 0 || h <= 0 || pw <= 0 || ph <= 0 {
        return;
    }
    let (w, h, pw, ph) = (w as usize, h as usize, pw as usize, ph as usize);
    let (Some(sn), Some(dn)) = (w.checked_mul(h), pw.checked_mul(ph)) else {
        return;
    };
    if src.len() < sn || dst.len() < dn {
        return;
    }
    // Calcula una sola vez por fotograma el índice y la fracción del vecino izquierdo de cada columna.
    let map = |n: usize, m: usize| -> Vec<(usize, usize, u32)> {
        (0..m)
            .map(|i| {
                let f = ((i as f32 + 0.5) * n as f32 / m as f32 - 0.5).clamp(0.0, (n - 1) as f32);
                let a = f as usize;
                (a, (a + 1).min(n - 1), ((f - a as f32) * 256.0) as u32)
            })
            .collect()
    };
    let (xs, ys) = (map(w, pw), map(h, ph));
    let mix = |a: u32, b: u32, t: u32| {
        let it = 256 - t;
        let rb = ((a & 0x00ff_00ff) * it + (b & 0x00ff_00ff) * t) >> 8 & 0x00ff_00ff;
        let ag = ((a >> 8 & 0x00ff_00ff) * it + (b >> 8 & 0x00ff_00ff) * t) >> 8 & 0x00ff_00ff;
        ag << 8 | rb
    };
    for (y, &(ya, yb, ty)) in ys.iter().enumerate() {
        let (ra, rb) = (&src[ya * w..ya * w + w], &src[yb * w..yb * w + w]);
        let out = &mut dst[y * pw..y * pw + pw];
        for (p, &(xa, xb, tx)) in out.iter_mut().zip(&xs) {
            *p = mix(mix(ra[xa], ra[xb], tx), mix(rb[xa], rb[xb], tx), ty);
        }
    }
}

/// Superpone el lienzo lógico `src` (`w×h`, ARGB premultiplicado; 0 es transparente) sobre el búfer físico
/// `dst` (`pw×ph`) con vecino más cercano: por ejemplo, la interfaz del reproductor sobre un fotograma de vídeo
/// ya dibujado a resolución completa. Omite las celdas transparentes.
pub fn overlay_up(src: &[u32], w: i32, h: i32, dst: &mut [u32], pw: i32, ph: i32) {
    if w <= 0 || h <= 0 || pw <= 0 || ph <= 0 {
        return;
    }
    let (w, h, pw, ph) = (w as usize, h as usize, pw as usize, ph as usize);
    let (Some(sn), Some(dn)) = (w.checked_mul(h), pw.checked_mul(ph)) else {
        return;
    };
    if src.len() < sn || dst.len() < dn {
        return;
    }
    let xs: Vec<usize> = (0..pw).map(|x| (x * w / pw).min(w - 1)).collect();
    for y in 0..ph {
        let row = &src[(y * h / ph).min(h - 1) * w..][..w];
        if row.iter().all(|&p| p >> 24 == 0) {
            continue;
        }
        let out = &mut dst[y * pw..y * pw + pw];
        for (x, &sx) in xs.iter().enumerate() {
            let s = row[sx];
            let a = s >> 24;
            if a == 255 {
                out[x] = s;
            } else if a > 0 {
                let d = out[x];
                let inv = 255 - a;
                let ch = |sh: u32| {
                    (((s >> sh) & 255) + (((d >> sh) & 255) * inv + 127) / 255).min(255) << sh
                };
                out[x] = 0xff00_0000 | ch(16) | ch(8) | ch(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{Corners, Shadow, Style};

    #[test]
    fn round_corners_leave_the_box_corners_unpainted() {
        let mut buf = vec![0u32; 60 * 50];
        {
            let mut cv = Canvas::new(&mut buf, 60, 50);
            cv.style = Style {
                corners: Corners::Round,
                radius: 8,
                shadow: Shadow::Hard,
                bevel: false,
                cells: true,
                smooth: false,
            };
            cv.pxbox(
                R::new(2, 2, 36, 26),
                &BoxStyle::new(C(0xffffffff), C(0xffffffff)).shadow(3),
            );
        }
        let at = |x: usize, y: usize| buf[y * 60 + x];
        assert_eq!(at(2, 2), 0, "corner must stay unpainted");
        assert_eq!(at(37, 27), 0, "corner must stay unpainted");
        assert_eq!(at(40, 30), 0, "no shadow is painted outside the box");
        assert_eq!(at(1, 10), 0, "no shadow is painted outside the box");
        assert_ne!(at(20, 15), 0, "center painted");
        assert_ne!(at(2, 15), 0, "left edge painted");
        assert_ne!(at(20, 2), 0, "top edge painted");
    }

    #[test]
    fn header_keeps_the_frame_border_at_rounded_corners() {
        // Con esquinas redondas el encabezado (franja translúcida) respeta el arco: no pinta la esquina
        // fuera del arco, para que el borde del marco (`pxbox`) siga visible ahí.
        let draw = |corners: Corners, radius: u8| -> Vec<u32> {
            let mut buf = vec![0u32; 120 * 90];
            {
                let mut cv = Canvas::new(&mut buf, 120, 90);
                cv.style = Style {
                    corners,
                    radius,
                    shadow: Shadow::Off,
                    bevel: false,
                    cells: false,
                    smooth: false,
                };
                let t = Theme::new(0xff112233, 0.0, 0.5, 0.0, 0.5, false);
                let r = R::new(10, 10, 100, 60);
                cv.header(&t, r);
                let border = C(0xffff0000);
                cv.pxbox(r, &BoxStyle::new(C(0x00000000), border));
            }
            buf
        };
        let round = draw(Corners::Round, 8);
        // Esquina del encabezado: fuera del arco redondeado no se pinta.
        assert_eq!(
            round[10 * 120 + 10],
            0,
            "corner square stays unpainted with round corners"
        );
        // Borde del marco en las franjas adyacentes al arco.
        assert_eq!(round[10 * 120 + 18], 0xffff0000, "top frame border painted");
        assert_eq!(
            round[18 * 120 + 10],
            0xffff0000,
            "left frame border painted"
        );
        // Control: con esquinas cuadradas el encabezado rellena la esquina.
        let square = draw(Corners::Square, 0);
        assert_ne!(
            square[10 * 120 + 10],
            0,
            "corner square filled with square corners"
        );
    }

    #[test]
    fn radius_and_corner_style_change_the_panel_shape() {
        // El control de radio y el de esquinas deben cambiar de verdad el dibujo del panel.
        let draw = |corners: Corners, radius: u8| -> Vec<u32> {
            let mut buf = vec![0u32; 40 * 40];
            {
                let mut cv = Canvas::new(&mut buf, 40, 40);
                cv.style = Style {
                    corners,
                    radius,
                    shadow: Shadow::Off,
                    bevel: false,
                    cells: false,
                    smooth: false,
                };
                cv.pxbox(
                    R::new(2, 2, 30, 30),
                    &BoxStyle::new(C(0xffffffff), C(0xffffffff)),
                );
            }
            buf
        };
        let square = draw(Corners::Square, 8);
        assert_ne!(
            draw(Corners::Round, 8),
            square,
            "round corners differ from square ones"
        );
        assert_ne!(
            draw(Corners::Round, 12),
            draw(Corners::Round, 8),
            "the radius changes the shape"
        );
        assert_eq!(
            draw(Corners::Round, 0),
            square,
            "radius 0 draws square corners"
        );
    }
}
