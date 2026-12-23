//! Carga de fuentes y dibujo de texto con `cosmic-text`.
//!
//! Todo el ecosistema Aspire usa "JetBrainsMono Nerd Font". Para que el
//! arranque sea rápido no se escanea fontconfig: se cargan unas pocas rutas
//! conocidas y se registra la primera familia Nerd Font encontrada.
//! El motor (`FontSystem` + `SwashCache`) se reutiliza entre frames.

use cosmic_text::{
    Align, Attrs, Buffer, Color as CosmicColor, Family, FontSystem, Metrics, Shaping,
    SwashCache, Weight,
};
use tiny_skia::PixmapMut;

use crate::draw::{self, ClipRect};

pub const FONT_FAMILY: &str = "JetBrainsMono Nerd Font";

/// Ubicaciones habituales de la fuente en los sistemas del dotfile.
pub const FONT_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFont-Regular.ttf",
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFontMono-Regular.ttf",
    "/usr/share/fonts/TTF/JetBrainsMonoNerdFontPropo-Regular.ttf",
    "/usr/share/fonts/OTF/JetBrainsMonoNerdFont-Regular.otf",
    "/usr/share/fonts/TTF/JetBrainsMono-Regular.ttf",
    "/usr/share/fonts/TTF/JetBrainsMono-Bold.ttf",
];

/// Motor de texto persistente: `FontSystem` y caché de glifos se reutilizan.
pub struct TextEngine {
    font_system: FontSystem,
    cache: SwashCache,
    family: String,
}

impl TextEngine {
    /// Load the user-selected interface font into a small private database.
    pub fn load_global_font(db: &mut fontdb::Database) -> Option<String> {
        let home = std::env::var_os("HOME")?;
        let preference = std::path::PathBuf::from(home).join(".config/color-engine/font-global");
        let configured = std::fs::read_to_string(preference).ok()?;
        let family = configured.trim();
        if family.is_empty() {
            return None;
        }
        let output = std::process::Command::new("fc-match")
            .args(["--format", "%{file}", "--", family])
            .output()
            .ok()?;
        let path = std::str::from_utf8(&output.stdout).ok()?;
        db.load_font_file(path).ok()?;
        let found = db.faces().any(|face| {
            face.families.iter().any(|(name, _)| name.eq_ignore_ascii_case(family))
        });
        found.then(|| family.to_string())
    }

    /// Fuentes instaladas (familias mono del sistema), para selectores de
    /// fuente. Devuelve nombres únicos ordenados.
    pub fn installed_fonts() -> Vec<String> {
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let mut out: Vec<String> = db
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Crea el motor con la familia indicada. `None`/vacía o desconocida →
    /// `JetBrainsMono Nerd Font` (carga rápida sin escaneo del sistema).
    pub fn configured(family: Option<&str>) -> Self {
        let requested = family.map(str::trim).unwrap_or("");
        if requested.is_empty() || requested == FONT_FAMILY {
            return Self::new();
        }
        let mut db = fontdb::Database::new();
        db.load_system_fonts();
        let found = db.faces().any(|face| {
            face.families.iter().any(|(name, _)| name.eq_ignore_ascii_case(requested))
        });
        if !found {
            eprintln!("aspire-graph: fuente {requested:?} no encontrada; uso JetBrainsMono Nerd Font");
            return Self::new();
        }
        db.set_monospace_family(requested.to_string());
        db.set_sans_serif_family(requested.to_string());
        Self {
            font_system: FontSystem::new_with_locale_and_db("es-ES".to_string(), db),
            cache: SwashCache::new(),
            family: requested.to_string(),
        }
    }

    pub fn new() -> Self {
        let mut db = fontdb::Database::new();
        if let Some(family) = Self::load_global_font(&mut db) {
            db.set_sans_serif_family(family.clone());
            db.set_monospace_family(family.clone());
            return Self {
                font_system: FontSystem::new_with_locale_and_db("es-ES".to_string(), db),
                cache: SwashCache::new(),
                family,
            };
        }
        let mut loaded = 0usize;

        for path in FONT_CANDIDATES {
            if !std::path::Path::new(path).exists() {
                continue;
            }
            if db.load_font_file(path).is_ok() {
                loaded += 1;
            }
        }

        if loaded == 0 {
            eprintln!(
                "aspire-graph: no se encontró JetBrainsMono Nerd Font; \
                 se usará el escaneo de fuentes del sistema (arranque más lento)."
            );
            return Self {
                font_system: FontSystem::new(),
                cache: SwashCache::new(),
                family: FONT_FAMILY.to_string(),
            };
        }

        // Preferir la familia "JetBrainsMono Nerd Font" (regular).
        let family = db
            .faces()
            .find_map(|face| {
                face.families.iter().find_map(|(name, _)| {
                    (name == FONT_FAMILY).then(|| name.clone())
                })
            })
            .unwrap_or_else(|| {
                db.faces()
                    .next()
                    .and_then(|face| face.families.first().map(|(name, _)| name.clone()))
                    .unwrap_or_else(|| FONT_FAMILY.to_string())
            });

        db.set_sans_serif_family(family.clone());
        db.set_monospace_family(family);

        Self {
            font_system: FontSystem::new_with_locale_and_db("es-ES".to_string(), db),
            cache: SwashCache::new(),
            family: FONT_FAMILY.to_string(),
        }
    }

    fn attrs(&self, weight: Weight) -> Attrs<'_> {
        Attrs::new().family(Family::Name(&self.family)).weight(weight)
    }

    /// Dibuja una línea de texto. `y` es el borde superior de la caja de línea.
    /// Si se indica `clip`, los glifos solo se mezclan dentro del rectángulo.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        pixmap: &mut PixmapMut<'_>,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        color: (u8, u8, u8, u8),
        max_width: Option<f32>,
        align: Align,
        clip: Option<ClipRect>,
    ) {
        if text.is_empty() {
            return;
        }

        let metrics = Metrics::new(size, size * 1.3);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(max_width, None);

        let attrs = self.attrs(weight);
        buffer.set_text(text, &attrs, Shaping::Basic, Some(align));

        let color = CosmicColor::rgba(color.0, color.1, color.2, color.3);
        let ox = x.round() as i32;
        let oy = y.round() as i32;

        buffer.draw(
            &mut self.font_system,
            &mut self.cache,
            color,
            |gx, gy, gw, gh, glyph_color| {
                draw::blend_rect(pixmap, ox + gx, oy + gy, gw, gh, glyph_color, clip);
            },
        );
    }

    /// Alto total en píxeles de un párrafo envuelto a `width`.
    /// Útil para calcular el desplazamiento máximo en vistas previas.
    pub fn paragraph_height(&mut self, text: &str, size: f32, width: f32) -> f32 {
        if text.is_empty() || width <= 0.0 {
            return 0.0;
        }
        let metrics = Metrics::new(size, size * 1.3);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(Some(width), None);
        let attrs = self.attrs(Weight::NORMAL);
        buffer.set_text(text, &attrs, Shaping::Basic, Some(Align::Left));
        buffer.shape_until_scroll(&mut self.font_system, false);
        let lines = buffer.layout_runs().count();
        lines as f32 * metrics.line_height
    }

    /// Dibuja un párrafo envuelto a `width` en `(x, y)`. `scroll` desplaza
    /// el contenido hacia arriba (en píxeles). `clip` recorta los glifos al
    /// rectángulo indicado (la vista previa no debe sangrar fuera de él).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_paragraph(
        &mut self,
        pixmap: &mut PixmapMut<'_>,
        text: &str,
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        width: f32,
        color: (u8, u8, u8, u8),
        scroll: f32,
        clip: Option<ClipRect>,
    ) {
        if text.is_empty() || width <= 0.0 {
            return;
        }

        let metrics = Metrics::new(size, size * 1.3);
        let mut buffer = Buffer::new(&mut self.font_system, metrics);
        buffer.set_size(Some(width), None);

        let attrs = self.attrs(weight);
        buffer.set_text(text, &attrs, Shaping::Basic, Some(Align::Left));
        buffer.shape_until_scroll(&mut self.font_system, false);

        let color = CosmicColor::rgba(color.0, color.1, color.2, color.3);
        let ox = x.round() as i32;
        let oy = (y - scroll).round() as i32;

        buffer.draw(
            &mut self.font_system,
            &mut self.cache,
            color,
            |gx, gy, gw, gh, glyph_color| {
                draw::blend_rect(pixmap, ox + gx, oy + gy, gw, gh, glyph_color, clip);
            },
        );
    }

    /// Ancho de una línea de texto en píxeles.
    pub fn width(&mut self, text: &str, size: f32, weight: Weight) -> f32 {
        if text.is_empty() {
            return 0.0;
        }

        let mut buffer = Buffer::new(&mut self.font_system, Metrics::new(size, size * 1.3));
        buffer.set_size(None, None);
        let attrs = self.attrs(weight);
        buffer.set_text(text, &attrs, Shaping::Basic, None);
        buffer.shape_until_scroll(&mut self.font_system, false);

        buffer.layout_runs().next().map_or(0.0, |run| run.line_w)
    }

    /// Recorta el inicio del texto para que quepa, mostrando el final.
    pub fn fit_tail(&mut self, text: &str, size: f32, weight: Weight, max_width: f32) -> String {
        if max_width <= 0.0 {
            return String::new();
        }
        if self.width(text, size, weight) <= max_width {
            return text.to_string();
        }

        let chars: Vec<char> = text.chars().collect();
        for start in 0..chars.len() {
            let mut candidate = String::with_capacity(chars.len() - start + 3);
            candidate.push('…');
            candidate.extend(chars[start..].iter().copied());
            if self.width(&candidate, size, weight) <= max_width {
                return candidate;
            }
        }
        "…".to_string()
    }
}
