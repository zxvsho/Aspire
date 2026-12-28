// La paleta deriva todos sus tonos de un único color de acento.
// Se guarda en ~/.local/state/aspire-shell/palette.json; tools/theme.py la usa para recolorear
// Qt, KDE, GTK, Kitty, los bordes del compositor y los fondos de pantalla.

use crate::gfx::C;

pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub accent: u32,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "blood",
        name: "кровь",
        accent: 0xc4161c,
    },
    Preset {
        id: "ash",
        name: "пепел",
        accent: 0xa8a29c,
    },
    Preset {
        id: "sakura",
        name: "сакура",
        accent: 0xd9577c,
    },
    Preset {
        id: "amber",
        name: "янтарь",
        accent: 0xd98e1f,
    },
    Preset {
        id: "venom",
        name: "яд",
        accent: 0x5fae34,
    },
    Preset {
        id: "ice",
        name: "лёд",
        accent: 0x3a9fd0,
    },
    Preset {
        id: "dusk",
        name: "сумрак",
        accent: 0x8a5cf0,
    },
    Preset {
        id: "pine",
        name: "хвоя",
        accent: 0x2f9e62,
    },
    Preset {
        id: "frost",
        name: "иней",
        accent: 0x8fc7dd,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub bg: C,
    pub panel: C,
    pub surface: C,
    pub surface_hi: C,
    pub code_bg: C,
    pub border: C,
    pub dim: C,
    pub red: C,
    pub blood: C,
    pub glow: C,
    pub ember: C,
    pub selection: C,
    pub text: C,
    pub text_dim: C,
    pub text_faint: C,
    pub on_accent: C,
    /// Texto de alto contraste para elementos enfocados o seleccionados: claro en tema oscuro y oscuro en tema claro.
    pub text_hi: C,
    /// Sombra pixelada marcada bajo paneles y botones.
    pub shade: C,
    pub ok: C,
    pub warn: C,
    pub ansi: [Option<C>; 16],
    pub semantic: [Option<C>; 6],
    pub glass: f32,
    pub light: bool,
}

const SEMANTIC_COLORS: [&str; 6] = ["red", "green", "yellow", "blue", "magenta", "cyan"];

pub const WHITE: C = C(0xffffffff);
pub const CLEAR: C = C(0);

fn hsv(c: C) -> (f32, f32, f32) {
    let (r, g, b) = c.rgbf();
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    (h, s, max)
}

fn from_hsv(h: f32, s: f32, v: f32) -> C {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match (i as i32).rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    C::from_f(r, g, b)
}

/// Equivalente a Qt.lighter / Qt.darker: ajusta el valor HSV y compensa el exceso con la saturación.
pub fn scale_v(c: C, k: f32) -> C {
    let (h, mut s, mut v) = hsv(c);
    v *= k;
    if v > 1.0 {
        s = (s - (v - 1.0)).max(0.0);
        v = 1.0;
    }
    from_hsv(h, s, v)
}

pub fn lightness(c: C) -> f32 {
    let (r, g, b) = c.rgbf();
    (r.max(g).max(b) + r.min(g).min(b)) / 2.0
}

fn luminance(c: C) -> f32 {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = c.rgbf();
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn contrast(a: C, b: C) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn ensure_contrast(color: C, background: C, preferred: C, minimum: f32) -> C {
    if contrast(color, background) >= minimum {
        return color;
    }
    let target = if contrast(preferred, background) >= minimum {
        preferred
    } else {
        [WHITE, C::hex(0x000000)]
            .into_iter()
            .max_by(|a, b| contrast(*a, background).total_cmp(&contrast(*b, background)))
            .unwrap_or(WHITE)
    };
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..16 {
        let middle = (low + high) / 2.0;
        if contrast(color.lerp(target, middle), background) >= minimum {
            high = middle;
        } else {
            low = middle;
        }
    }
    color.lerp(target, high)
}

pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(h, 16).ok()
}

impl Theme {
    /// `lift` eleva los fondos oscuros hacia un gris claro; `inner` controla la opacidad de tarjetas
    /// y gráficos (0.2 casi transparente, 1 opaco); `light` selecciona el tema claro.
    pub fn new(accent: u32, tint: f32, glass: f32, lift: f32, inner: f32, light: bool) -> Theme {
        if light {
            return Theme::light(accent, tint, glass, lift, inner);
        }
        let a = C::hex(accent);
        let light = C::hex(0x4a4242).lerp(a, 0.12 * tint);
        let lift = lift.clamp(0.0, 1.0) * 0.55;
        let mix = |base: u32, k: f32| C::hex(base).lerp(a, k).lerp(light, lift);
        let inner = inner.clamp(0.2, 1.0);
        let bg = mix(0x080707, 0.035 * tint);
        let panel = mix(0x0e0c0c, 0.055 * tint);
        Theme {
            bg,
            panel,
            surface: mix(0x161313, 0.08 * tint).alpha(inner),
            surface_hi: mix(0x1f1b1b, 0.12 * tint).alpha(inner.max(0.5)),
            code_bg: mix(0x050404, 0.02 * tint).alpha(inner),
            border: panel.lerp(a, 0.3),
            dim: panel.lerp(a, 0.45),
            red: a,
            blood: scale_v(a, 1.0 / 1.6),
            glow: scale_v(a, 1.0 / 1.15),
            ember: scale_v(a, 1.3),
            selection: bg.lerp(a, 0.72),
            text: mix(0xebe5e4, 0.05),
            text_dim: mix(0x8c8282, 0.12),
            text_faint: mix(0x5c5252, 0.1),
            on_accent: if lightness(a) > 0.6 {
                C::hex(0x0b0909)
            } else {
                WHITE
            },
            text_hi: WHITE,
            shade: C(0xff000000),
            ok: C::hex(0x78c878),
            warn: C::hex(0xffaa28),
            ansi: [None; 16],
            semantic: [None; 6],
            glass,
            light: false,
        }
    }

    /// Tema claro: papel en lugar de grafito. El acento se oscurece hasta ser legible sobre el fondo
    /// claro; «más brillante» aquí significa «más profundo», por lo que el resaltado oscurece el tono.
    /// `lift` controla cuánto se atenúa el blanco hacia el gris.
    fn light(accent: u32, tint: f32, glass: f32, lift: f32, inner: f32) -> Theme {
        let src = C::hex(accent);
        let mut a = src;
        for _ in 0..12 {
            if lightness(a) <= 0.46 {
                break;
            }
            a = scale_v(a, 0.9);
        }
        let grey = C::hex(0xb9b2ae).lerp(src, 0.1 * tint);
        let lift = lift.clamp(0.0, 1.0) * 0.45;
        let mix = |base: u32, k: f32| C::hex(base).lerp(src, k).lerp(grey, lift);
        let inner = inner.clamp(0.2, 1.0);
        let bg = mix(0xf4f0ed, 0.04 * tint);
        let panel = mix(0xebe6e2, 0.06 * tint);
        let text = C::hex(0x1c1717).lerp(a, 0.06);
        Theme {
            bg,
            panel,
            surface: mix(0xddd6d1, 0.08 * tint).alpha(inner),
            surface_hi: mix(0xd0c8c2, 0.12 * tint).alpha(inner.max(0.5)),
            code_bg: mix(0xfbf9f7, 0.02 * tint).alpha(inner),
            border: panel.lerp(a, 0.38),
            dim: panel.lerp(a, 0.55),
            red: a,
            blood: scale_v(a, 1.0 / 1.35),
            glow: scale_v(a, 1.0 / 1.1),
            ember: scale_v(a, 0.82),
            selection: bg.lerp(src, 0.3),
            text,
            text_dim: C::hex(0x5e5555).lerp(a, 0.1),
            text_faint: C::hex(0x958c89).lerp(a, 0.08),
            on_accent: if lightness(a) > 0.6 {
                C::hex(0x0b0909)
            } else {
                WHITE
            },
            text_hi: C::hex(0x000000),
            shade: C(0xff000000),
            ok: C::hex(0x2e8b3a),
            warn: C::hex(0xb86a00),
            ansi: [None; 16],
            semantic: [None; 6],
            glass,
            light: true,
        }
    }

    /// Aplica encima de los tonos derivados del acento los colores de style.json; las claves coinciden con palette_json.
    pub fn override_colors(&mut self, colors: &serde_json::Map<String, serde_json::Value>) {
        for (k, v) in colors {
            let Some(c) = v.as_str().and_then(parse_hex) else {
                continue;
            };
            let c = C::hex(c);
            if let Some(index) = k.strip_prefix("ansi").or_else(|| k.strip_prefix("color")).and_then(|i| i.parse::<usize>().ok()).filter(|i| *i < self.ansi.len()) {
                self.ansi[index] = Some(c);
                continue;
            }
            if let Some(index) = SEMANTIC_COLORS.iter().position(|name| *name == k) {
                self.semantic[index] = Some(c);
                continue;
            }
            let slot = match k.as_str() {
                "bg" => &mut self.bg,
                "panel" => &mut self.panel,
                "surface" => &mut self.surface,
                "surfaceHi" => &mut self.surface_hi,
                "codeBg" => &mut self.code_bg,
                "border" => &mut self.border,
                "dim" => &mut self.dim,
                "accent" => &mut self.red,
                "deep" => &mut self.blood,
                "glow" => &mut self.glow,
                "bright" => &mut self.ember,
                "selection" => &mut self.selection,
                "text" => &mut self.text,
                "textDim" => &mut self.text_dim,
                "textFaint" => &mut self.text_faint,
                "onAccent" => &mut self.on_accent,
                "textHi" => &mut self.text_hi,
                "ok" => &mut self.ok,
                "warn" => &mut self.warn,
                _ => continue,
            };
            *slot = c;
        }
        self.text = ensure_contrast(self.text, self.bg, self.text, 4.5);
        self.text_dim = ensure_contrast(self.text_dim, self.bg, self.text, 4.5);
        self.text_faint = ensure_contrast(self.text_faint, self.bg, self.text, 3.0);
    }

    /// Establece el tema actual del proceso para los lienzos (por ejemplo, la sombra).
    pub fn apply(&self) -> Theme {
        crate::gfx::set_shade(self.shade);
        *self
    }

    /// Fondo de paneles con transparencia de cristal.
    pub fn glass_bg(&self) -> C {
        self.bg.alpha(self.glass)
    }
    pub fn glass_panel(&self) -> C {
        self.panel.alpha((self.glass + 0.08).min(1.0))
    }

    /// Color visible para un estado activo sobre el fondo indicado.
    pub fn active_indicator_on(&self, background: C) -> C {
        if contrast(self.red, background) >= 3.0 {
            return self.red;
        }
        [
            self.ember,
            self.glow,
            self.text,
            self.text_hi,
            self.on_accent,
            self.bg,
        ]
        .into_iter()
        .max_by(|a, b| contrast(*a, background).total_cmp(&contrast(*b, background)))
        .unwrap_or(self.red)
    }

    /// Color de icono o texto con contraste sobre un fondo activo.
    pub fn active_foreground(&self, background: C) -> C {
        [
            self.on_accent,
            self.text_hi,
            self.text,
            self.code_bg,
            self.bg,
        ]
        .into_iter()
        .max_by(|a, b| contrast(*a, background).total_cmp(&contrast(*b, background)))
        .unwrap_or(self.text_hi)
    }

    /// Fondo para una fila seleccionada: elige el relleno más vívido (mayor saturación)
    /// entre los que respetan el contraste, para que launcher, portapapeles y tarjetas
    /// se vean tan vivos como las áreas de trabajo y el módulo de ventanas de la barra.
    pub fn selected_fill_on(&self, background: C) -> C {
        let mut best: Option<C> = None;
        for fill in [self.red, self.selection, self.glow] {
            if contrast(fill, background) >= 3.0 && hsv(fill).1 >= 0.45 {
                match best {
                    None => best = Some(fill),
                    Some(cur) if hsv(fill).1 > hsv(cur).1 => best = Some(fill),
                    _ => {}
                }
            }
        }
        if let Some(fill) = best {
            return fill;
        }
        let target = [WHITE, C::hex(0x000000)]
            .into_iter()
            .max_by(|a, b| contrast(*a, background).total_cmp(&contrast(*b, background)))
            .unwrap_or(WHITE);
        let mut fill = self.selection.lerp(target, 0.18);
        for _ in 0..10 {
            if contrast(fill, background) >= 3.0 {
                return fill;
            }
            fill = fill.lerp(target, 0.2);
        }
        fill
    }

    /// Color del texto de una tarjeta seleccionada, elegido para contrastar con el tema.
    pub fn selected_foreground(&self, background: C) -> C {
        [
            self.text_hi,
            self.text,
            self.on_accent,
            WHITE,
            C::hex(0x000000),
        ]
        .into_iter()
        .max_by(|a, b| contrast(*a, background).total_cmp(&contrast(*b, background)))
        .unwrap_or(self.text_hi)
    }

    /// Indicador para un interruptor pequeño sobre code_bg.
    pub fn active_indicator(&self) -> C {
        self.active_indicator_on(self.code_bg)
    }

    /// Tonos de los iconos pixelados de aplicaciones: contorno y luego de oscuro a claro.
    pub fn icon_ramp(&self) -> [u32; 5] {
        // Los iconos son iguales en ambos temas: contorno oscuro y reflejo claro.
        if self.light {
            [
                self.text.0 | 0xff000000,
                self.blood.0,
                self.red.0,
                scale_v(self.red, 1.3).0,
                self.code_bg.0 | 0xff000000,
            ]
        } else {
            [
                self.code_bg.0,
                self.blood.0,
                self.red.0,
                self.ember.0,
                self.text.0,
            ]
        }
    }

    pub fn palette_json(&self) -> String {
        let pairs = [
            ("bg", self.bg),
            ("panel", self.panel),
            ("surface", self.surface),
            ("surfaceHi", self.surface_hi),
            ("codeBg", self.code_bg),
            ("border", self.border),
            ("dim", self.dim),
            ("accent", self.red),
            ("deep", self.blood),
            ("glow", self.glow),
            ("bright", self.ember),
            ("selection", self.selection),
            ("text", self.text),
            ("textDim", self.text_dim),
            ("textFaint", self.text_faint),
            ("onAccent", self.on_accent),
            ("textHi", self.text_hi),
            ("ok", self.ok),
            ("warn", self.warn),
        ];
        let mut body: Vec<String> = pairs
            .iter()
            .map(|(k, c)| format!("  \"{k}\": \"{}\"", c.hex_str()))
            .collect();
        body.push(format!(
            "  \"mode\": \"{}\"",
            if self.light { "light" } else { "dark" }
        ));
        for (i, color) in self.ansi.iter().enumerate() {
            if let Some(color) = color {
                body.push(format!("  \"ansi{i}\": \"{}\"", color.hex_str()));
            }
        }
        for (name, color) in SEMANTIC_COLORS.iter().zip(self.semantic) {
            if let Some(color) = color {
                body.push(format!("  \"{name}\": \"{}\"", color.hex_str()));
            }
        }
        format!("{{\n{}\n}}\n", body.join(",\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::{contrast, luminance, Theme, C};

    #[test]
    fn shell_shadows_are_opaque_black_in_both_themes() {
        for light in [false, true] {
            let theme = Theme::new(0xc4161c, 1.0, 0.55, 0.0, 1.0, light);
            assert_eq!(theme.shade, C(0xff000000));
        }
    }

    #[test]
    fn active_indicator_falls_back_when_yaml_accent_blends_into_background() {
        let mut theme = Theme::new(0x101010, 1.0, 0.55, 0.0, 1.0, false);
        theme.code_bg = C::hex(0x080808);
        theme.red = C::hex(0x090909);
        theme.ember = C::hex(0x0a0a0a);
        theme.glow = C::hex(0x0b0b0b);
        theme.text = C::hex(0xf0f0f0);
        theme.text_hi = C::hex(0xe0e0e0);
        theme.on_accent = C::hex(0xc0c0c0);

        assert_eq!(theme.active_indicator(), theme.text);
        assert!(contrast(theme.active_indicator(), theme.code_bg) >= 3.0);
    }

    #[test]
    fn active_buttons_have_contrasting_fill_and_icon_for_yaml_themes() {
        let mut theme = Theme::new(0x101010, 1.0, 0.55, 0.0, 1.0, false);
        theme.surface = C::hex(0x080808);
        theme.red = C::hex(0x090909);
        theme.ember = C::hex(0x0a0a0a);
        theme.glow = C::hex(0x0b0b0b);
        theme.text = C::hex(0xf0f0f0);
        theme.text_hi = C::hex(0xe0e0e0);
        theme.on_accent = C::hex(0xc0c0c0);

        let fill = theme.active_indicator_on(theme.surface);
        let foreground = theme.active_foreground(fill);
        assert!(contrast(fill, theme.surface) >= 3.0);
        assert!(contrast(foreground, fill) >= 3.0);
    }

    #[test]
    fn selected_theme_cards_have_distinct_fill_and_readable_text_for_yaml_themes() {
        for light in [false, true] {
            let mut theme = Theme::new(0x337bb4, 1.0, 0.55, 0.0, 1.0, light);
            theme.surface = C::hex(if light { 0xdddddd } else { 0x101010 });
            theme.selection = theme.surface;

            let fill = theme.selected_fill_on(theme.surface);
            let foreground = theme.selected_foreground(fill);

            assert!(contrast(fill, theme.surface) >= 3.0);
            assert!(contrast(foreground, fill) >= 4.5);
            assert!(super::hsv(fill).1 >= 0.45);
            assert_eq!(luminance(fill) > luminance(theme.surface), !light);
        }
    }

    #[test]
    fn selected_rows_prefer_the_vivid_accent_over_a_muted_selection_color() {
        let mut theme = Theme::new(0xc4161c, 1.0, 0.55, 0.0, 1.0, false);
        theme.surface = C::hex(0x050505);
        theme.red = C::hex(0xc4161c);
        theme.selection = C::hex(0xa14b88);

        assert!(contrast(theme.selection, theme.surface) >= 3.0);
        assert!(super::hsv(theme.selection).1 >= 0.45);
        assert_eq!(theme.selected_fill_on(theme.surface), theme.red);
    }

    #[test]
    fn selected_rows_do_not_choose_the_base24_bright_red_role() {
        let mut theme = Theme::new(0x337bb4, 1.0, 0.55, 0.0, 1.0, false);
        theme.surface = C::hex(0x101010);
        theme.selection = C::hex(0x263e50);
        theme.red = C::hex(0x337bb4);
        theme.glow = C::hex(0x2a6591);
        theme.ember = C::hex(0xfb4934);

        let fill = theme.selected_fill_on(theme.surface);

        assert_ne!(fill, theme.ember);
        assert!(contrast(fill, theme.surface) >= 3.0);
    }

    #[test]
    fn terminal_and_semantic_color_overrides_are_published() {
        let mut theme = Theme::new(0x337bb4, 1.0, 0.55, 0.0, 1.0, false);
        let colors = serde_json::from_value::<serde_json::Value>(serde_json::json!({
            "ansi0": "#010203",
            "ansi15": "#fefdfc",
            "red": "#ea6962",
            "green": "#a9b665"
        }))
        .unwrap()
        .as_object()
        .unwrap()
        .clone();

        theme.override_colors(&colors);

        let palette: serde_json::Value = serde_json::from_str(&theme.palette_json()).unwrap();
        assert_eq!(palette["ansi0"], "#010203");
        assert_eq!(palette["ansi15"], "#fefdfc");
        assert_eq!(palette["red"], "#ea6962");
        assert_eq!(palette["green"], "#a9b665");
    }

    #[test]
    fn focused_task_keeps_yaml_selection_and_uses_contrasting_text() {
        let mut theme = Theme::new(0x3788b3, 1.0, 0.55, 0.0, 1.0, false);
        theme.selection = C::hex(0x45323a);
        theme.text_hi = C::hex(0xffffff);
        theme.text = C::hex(0xf6dcac);
        theme.on_accent = C::hex(0xffffff);

        let fill = theme.selection;
        let foreground = theme.selected_foreground(fill);

        assert_eq!(fill, C::hex(0x45323a));
        assert!(contrast(foreground, fill) >= 4.5);
        assert!(luminance(foreground) > luminance(fill));
    }

    #[test]
    fn yaml_text_roles_keep_readable_contrast() {
        let mut theme = Theme::new(0xb35072, 1.0, 0.55, 0.0, 1.0, false);
        let colors = serde_json::json!({
            "bg": "#282a36",
            "text": "#f8f8f2",
            "textDim": "#6272a4",
            "textFaint": "#58607a"
        });
        theme.override_colors(colors.as_object().unwrap());

        assert!(contrast(theme.text, theme.bg) >= 4.5);
        assert!(contrast(theme.text_dim, theme.bg) >= 4.5);
        assert!(contrast(theme.text_faint, theme.bg) >= 3.0);
    }
}
