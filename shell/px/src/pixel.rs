// Conversión de iconos a una cuadrícula pixelada: conserva el arte nativo, cuantiza en OKLab y
// limpia el contorno sin descartar trazos finos. PixStyle comparte el esquema icon* del shell.

use crate::gfx::{Img, C};
use crate::theme::Theme;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Edge {
    #[default]
    Soft,
    Dark,
    Off,
}

impl Edge {
    pub fn from_id(id: &str) -> Edge {
        match id {
            "dark" => Edge::Dark,
            "none" => Edge::Off,
            _ => Edge::Soft,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PixStyle {
    pub ramp: [u32; 5],
    pub tint: bool,
    pub mix: f32,
    pub edge: Edge,
    pub cell: i32,
    pub vivid: f32,
    pub shade: bool,
}

impl PixStyle {
    pub const fn new(ramp: [u32; 5]) -> PixStyle {
        PixStyle {
            ramp,
            tint: false,
            mix: 1.0,
            edge: Edge::Soft,
            cell: 0,
            vivid: 1.1,
            shade: true,
        }
    }

    pub fn from_json(v: &serde_json::Value, theme: &Theme) -> PixStyle {
        let f = |key: &str, default: f32| {
            v.get(key)
                .and_then(|x| x.as_f64())
                .map_or(default, |x| x as f32)
        };
        let s = |key: &str| v.get(key).and_then(|x| x.as_str()).unwrap_or("");
        let b = |key: &str, default: bool| v.get(key).and_then(|x| x.as_bool()).unwrap_or(default);
        PixStyle {
            ramp: ramp(theme, s("iconTone")),
            tint: b("iconTint", false),
            mix: f("iconMix", 1.0).clamp(0.0, 1.0),
            edge: Edge::from_id(s("iconEdge")),
            cell: v
                .get("iconCell")
                .and_then(|x| x.as_i64())
                .unwrap_or(0)
                .clamp(0, 6) as i32,
            vivid: f("iconVivid", 1.1).clamp(0.0, 2.0),
            shade: b("iconShade", true),
        }
    }
}

/// Genera los cinco tonos de icono de un tema, un tono doble, gris o un RGB explícito.
pub fn ramp(theme: &Theme, tone: &str) -> [u32; 5] {
    if tone == "mono" {
        let [_, a, b] = lab(theme.text.0);
        return [0.12, 0.32, 0.54, 0.76, 0.95].map(|l| lab_hex([l, a * 0.5, b * 0.5]));
    }
    let base = match (tone, crate::theme::parse_hex(tone)) {
        ("duo", _) => theme.red,
        (_, Some(rgb)) => C::hex(rgb),
        _ => return theme.icon_ramp().map(|c| c | 0xff00_0000),
    };
    let [l, a, b] = lab(base.0);
    let (chroma, hue) = ((a * a + b * b).sqrt(), b.atan2(a));
    let turn = if tone == "duo" {
        [-1.9, -1.5, -0.7, 0.0, 0.5]
    } else {
        [-0.25, -0.18, 0.0, 0.08, 0.15]
    };
    let mid = l.clamp(0.5, 0.72);
    let ls = [0.14, mid * 0.58, mid * 0.84, mid * 1.12, 0.93];
    let ks = [0.35, 0.8, 1.0, 0.85, 0.28];
    std::array::from_fn(|i| {
        lab_hex([
            ls[i].min(0.97),
            chroma * ks[i] * (hue + turn[i]).cos(),
            chroma * ks[i] * (hue + turn[i]).sin(),
        ])
    })
}

type Lab = [f32; 3];

fn to_lin(v: u8) -> f32 {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|i| {
            let x = i as f32 / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        })
    })[v as usize]
}

fn lab(color: u32) -> Lab {
    let (r, g, b) = (
        to_lin((color >> 16) as u8),
        to_lin((color >> 8) as u8),
        to_lin(color as u8),
    );
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

fn lab_hex([l, a, b]: Lab) -> u32 {
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let channel = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        let value = if x <= 0.003_130_8 {
            x * 12.92
        } else {
            1.055 * x.powf(1.0 / 2.4) - 0.055
        };
        (value * 255.0 + 0.5) as u32
    };
    0xff00_0000
        | channel(4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_) << 16
        | channel(-1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_4 * s_) << 8
        | channel(-0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_)
}

fn distance(a: &Lab, b: &Lab) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

pub fn grid(size: i32) -> (i32, i32) {
    grid_of(size, 0)
}

pub(crate) fn grid_of(size: i32, requested: i32) -> (i32, i32) {
    let automatic = match size {
        ..=29 => 1,
        30..=59 => 2,
        60..=89 => 3,
        _ => 4,
    };
    let cell = if requested > 0 {
        requested.min((size / 8).max(1))
    } else {
        automatic
    };
    ((size / cell.max(1)).max(1), cell.max(1))
}

pub fn source_size(size: i32, style: &PixStyle) -> i32 {
    let (grid, _) = grid_of(size, style.cell);
    if grid * 4 <= 96 {
        96
    } else {
        192
    }
}

fn solid(pixel: u32, minimum_alpha: u32) -> Option<u32> {
    let alpha = pixel >> 24;
    if alpha < minimum_alpha {
        return None;
    }
    let unpremultiply = |channel: u32| ((channel * 255 + alpha / 2) / alpha).min(255);
    Some(
        0xff00_0000
            | unpremultiply((pixel >> 16) & 255) << 16
            | unpremultiply((pixel >> 8) & 255) << 8
            | unpremultiply(pixel & 255),
    )
}

fn native(src: &Img) -> Option<(i32, Vec<Option<u32>>)> {
    if src.w != src.h || src.w < 12 {
        return None;
    }
    let size = src.w;
    'candidate: for cells in [16, 12, 18, 20, 22, 24, 32, 48] {
        if size % cells != 0 || size / cells < 2 {
            continue;
        }
        let cell = size / cells;
        let mut colors = Vec::with_capacity((cells * cells) as usize);
        for cy in 0..cells {
            for cx in 0..cells {
                let center =
                    src.px[((cy * cell + cell / 2) * size + cx * cell + cell / 2) as usize];
                for y in 0..cell {
                    for x in 0..cell {
                        let pixel = src.px[((cy * cell + y) * size + cx * cell + x) as usize];
                        if (0..4).any(|i| {
                            ((pixel >> (i * 8)) & 255).abs_diff((center >> (i * 8)) & 255) > 6
                        }) {
                            continue 'candidate;
                        }
                    }
                }
                colors.push(solid(center, 96));
            }
        }
        return Some((cells, colors));
    }
    None
}

fn bucket(color: u32) -> u16 {
    ((color >> 19 & 31) << 10 | (color >> 11 & 31) << 5 | (color >> 3 & 31)) as u16
}

fn palette(pixels: &[Option<u32>], limit: usize) -> (Vec<Lab>, HashMap<u16, u8>) {
    let mut histogram: HashMap<u16, ([u32; 3], u32)> = HashMap::new();
    for color in pixels.iter().flatten() {
        let entry = histogram.entry(bucket(*color)).or_default();
        entry.0[0] += color >> 16 & 255;
        entry.0[1] += color >> 8 & 255;
        entry.0[2] += color & 255;
        entry.1 += 1;
    }
    let mut points: Vec<(u16, Lab, f32)> = histogram
        .into_iter()
        .map(|(key, (sum, count))| {
            (
                key,
                lab((sum[0] / count) << 16 | (sum[1] / count) << 8 | sum[2] / count),
                count as f32,
            )
        })
        .collect();
    points.sort_unstable_by_key(|point| point.0);
    let total: f32 = points.iter().map(|point| point.2).sum();
    if points.is_empty() {
        return (vec![], HashMap::new());
    }
    let first = points
        .iter()
        .max_by(|a, b| a.2.total_cmp(&b.2))
        .map(|point| point.1)
        .unwrap_or_default();
    let mut centers = vec![first];
    while centers.len() < limit {
        let farthest = points
            .iter()
            .map(|point| {
                (
                    point.1,
                    centers
                        .iter()
                        .map(|center| distance(center, &point.1))
                        .fold(f32::MAX, f32::min)
                        * (point.2 / total).powf(0.6),
                )
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        match farthest {
            Some((color, distance)) if distance > 0.000_04 => centers.push(color),
            _ => break,
        }
    }
    let nearest = |centers: &[Lab], color: &Lab| {
        (0..centers.len())
            .min_by(|&a, &b| distance(&centers[a], color).total_cmp(&distance(&centers[b], color)))
            .unwrap_or(0)
    };
    for _ in 0..6 {
        let mut sums = vec![[0.0f32; 4]; centers.len()];
        for (_, color, count) in &points {
            let sum = &mut sums[nearest(&centers, color)];
            for i in 0..3 {
                sum[i] += color[i] * count;
            }
            sum[3] += count;
        }
        for (center, sum) in centers.iter_mut().zip(&sums) {
            if sum[3] > 0.0 {
                *center = [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3]];
            }
        }
    }
    let mut i = 0;
    while i < centers.len() {
        if (0..i).any(|j| distance(&centers[i], &centers[j]) < 0.0012) {
            centers.remove(i);
        } else {
            i += 1;
        }
    }
    let map = points
        .iter()
        .map(|(key, color, _)| (*key, nearest(&centers, color) as u8))
        .collect();
    (centers, map)
}

fn bounds(src: &Img) -> Option<(i32, i32, i32, i32)> {
    let (mut x0, mut y0, mut x1, mut y1) = (src.w, src.h, 0, 0);
    for y in 0..src.h {
        for x in 0..src.w {
            if src.px[(y * src.w + x) as usize] >> 24 >= 110 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    (x1 > x0 && y1 > y0).then_some((x0, y0, x1, y1))
}

fn redraw(src: &Img, grid: i32, rim: i32) -> Vec<Option<Lab>> {
    let mut output = vec![None; (grid * grid) as usize];
    let Some((x0, y0, x1, y1)) = bounds(src) else {
        return output;
    };
    let room = (grid - 2 * rim).max(1);
    let full = src.w.max(src.h) as f32;
    let side = ((x1 - x0).max(y1 - y0) as f32).max(full / 1.2);
    let step = side / room as f32;
    let (cx, cy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
    let snap = |low: i32, high: i32| {
        let cells = ((high - low) as f32 / step).round() as i32;
        if (cells + grid) % 2 != 0 {
            0.5
        } else {
            0.0
        }
    };
    let (ox, oy) = (
        cx - (grid as f32 / 2.0 + snap(x0, x1)) * step,
        cy - (grid as f32 / 2.0 + snap(y0, y1)) * step,
    );
    let flat: Vec<Option<u32>> = src.px.iter().map(|pixel| solid(*pixel, 128)).collect();
    let limit = (grid / 3).clamp(5, 9) as usize;
    let (colors, which) = palette(&flat, limit);
    if colors.is_empty() {
        return output;
    }
    let indices: Vec<u8> = flat
        .iter()
        .map(|color| {
            color
                .and_then(|color| which.get(&bucket(color)).copied())
                .unwrap_or(255)
        })
        .collect();
    let mut shares = vec![0u32; colors.len()];
    for index in indices.iter().filter(|index| **index != 255) {
        shares[*index as usize] += 1;
    }
    let mut cells = vec![None; (grid * grid) as usize];
    let mut coverage = vec![0.0f32; (grid * grid) as usize];
    let mut votes = vec![0.0f32; colors.len()];
    for gy in 0..grid {
        for gx in 0..grid {
            let (sx0, sy0) = (ox + gx as f32 * step, oy + gy as f32 * step);
            let (sx1, sy1) = (sx0 + step, sy0 + step);
            votes.fill(0.0);
            let mut alpha = 0.0f32;
            for y in (sy0.floor() as i32).max(0)..(sy1.ceil() as i32).min(src.h) {
                let wy = sy1.min(y as f32 + 1.0) - sy0.max(y as f32);
                for x in (sx0.floor() as i32).max(0)..(sx1.ceil() as i32).min(src.w) {
                    let weight = wy * (sx1.min(x as f32 + 1.0) - sx0.max(x as f32));
                    let index = (y * src.w + x) as usize;
                    alpha += weight * (src.px[index] >> 24) as f32;
                    if indices[index] != 255 {
                        votes[indices[index] as usize] += weight;
                    }
                }
            }
            let index = (gy * grid + gx) as usize;
            coverage[index] = alpha / (step * step * 255.0);
            let total: f32 = votes.iter().sum();
            let Some(top) = (0..colors.len())
                .max_by(|&a, &b| votes[a].total_cmp(&votes[b]))
                .filter(|_| total > 0.0)
            else {
                continue;
            };
            let thin = (0..colors.len())
                .filter(|&j| {
                    j != top
                        && votes[j] >= total * 0.36
                        && shares[j] * 2 < shares[top]
                        && distance(&colors[j], &colors[top]) > 0.045
                })
                .max_by(|&a, &b| votes[a].total_cmp(&votes[b]));
            cells[index] = Some(thin.unwrap_or(top) as u8);
        }
    }
    let raw: Vec<bool> = coverage.iter().map(|value| *value >= 0.48).collect();
    let at = |mask: &[bool], x: i32, y: i32| {
        x >= 0 && y >= 0 && x < grid && y < grid && mask[(y * grid + x) as usize]
    };
    let neighbors4 = |mask: &[bool], x: i32, y: i32| {
        [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .iter()
            .filter(|(dx, dy)| at(mask, x + dx, y + dy))
            .count()
    };
    let mut on = raw.clone();
    for y in 0..grid {
        for x in 0..grid {
            let i = (y * grid + x) as usize;
            let neighbors = neighbors4(&raw, x, y);
            if raw[i] && (neighbors == 0 || neighbors == 1 && coverage[i] < 0.7) {
                on[i] = false;
            } else if !raw[i] && (neighbors == 4 || neighbors == 3 && coverage[i] > 0.25) {
                on[i] = true;
            }
        }
    }
    let mut cell_votes = vec![0u32; colors.len()];
    let neighbors8 = |x: i32, y: i32| {
        (-1..=1)
            .flat_map(move |dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
            .filter(move |point| *point != (x, y))
    };
    for _ in 0..2 {
        let old = cells.clone();
        for y in 0..grid {
            for x in 0..grid {
                let i = (y * grid + x) as usize;
                let Some(me) = old[i].filter(|_| on[i]) else {
                    continue;
                };
                cell_votes.fill(0);
                for (nx, ny) in neighbors8(x, y).filter(|(nx, ny)| at(&on, *nx, *ny)) {
                    if let Some(color) = old[(ny * grid + nx) as usize] {
                        cell_votes[color as usize] += if nx == x || ny == y { 2 } else { 1 };
                    }
                }
                let Some(top) = (0..colors.len()).max_by_key(|&j| cell_votes[j]) else {
                    continue;
                };
                if cell_votes[me as usize] == 0
                    && cell_votes[top] >= 5
                    && distance(&colors[me as usize], &colors[top]) < 0.03
                {
                    cells[i] = Some(top as u8);
                }
            }
        }
    }
    for (i, output) in output.iter_mut().enumerate() {
        if on[i] {
            let color = cells[i].or_else(|| {
                neighbors8(i as i32 % grid, i as i32 / grid)
                    .filter(|(x, y)| at(&on, *x, *y))
                    .find_map(|(x, y)| cells[(y * grid + x) as usize])
            });
            *output = color.map(|index| colors[index as usize]);
        }
    }
    output
}

fn tone(ramp: &[Lab; 4], value: f32) -> Lab {
    let scaled = value.clamp(0.0, 1.0) * 3.0;
    let index = (scaled as usize).min(2);
    let t = scaled - index as f32;
    std::array::from_fn(|i| ramp[index][i] + (ramp[index + 1][i] - ramp[index][i]) * t)
}

pub fn pixelate(src: &Img, size: i32, style: &PixStyle) -> Img {
    let Some(expected) = usize::try_from(src.w)
        .ok()
        .and_then(|w| usize::try_from(src.h).ok().and_then(|h| w.checked_mul(h)))
    else {
        return Img {
            w: 0,
            h: 0,
            px: vec![],
        };
    };
    if size <= 0
        || size > 4096
        || src.w <= 0
        || src.h <= 0
        || src.w > 4096
        || src.h > 4096
        || src.px.len() < expected
    {
        return Img {
            w: 0,
            h: 0,
            px: vec![],
        };
    }
    let (mut grid, mut cell) = grid_of(size, style.cell);
    let rim = i32::from(style.edge != Edge::Off);
    let mut own = false;
    let mut cells = match native(src).filter(|(native_grid, _)| *native_grid <= size) {
        Some((native_grid, colors)) => {
            own = true;
            (grid, cell) = (native_grid, (size / native_grid).max(1));
            colors.into_iter().map(|color| color.map(lab)).collect()
        }
        None => redraw(src, grid, rim),
    };
    let ink = |cells: &[Option<Lab>], x: i32, y: i32| {
        if x >= 0 && y >= 0 && x < grid && y < grid {
            cells[(y * grid + x) as usize]
        } else {
            None
        }
    };
    if !own {
        for color in cells.iter_mut().flatten() {
            let relative_luma = color[0] - 0.55;
            color[1] = color[1] * style.vivid + relative_luma * 0.012;
            color[2] = color[2] * style.vivid + relative_luma * 0.022;
            color[0] = (0.55 + relative_luma * 1.07).clamp(0.06, 0.985);
        }
    }
    if style.tint && style.mix > 0.0 {
        let ramp: [Lab; 4] = std::array::from_fn(|i| lab(style.ramp[i + 1]));
        let mut lightness: Vec<f32> = cells.iter().flatten().map(|color| color[0]).collect();
        lightness.sort_unstable_by(f32::total_cmp);
        let quantile = |q: f32| {
            lightness
                .get((lightness.len().saturating_sub(1) as f32 * q) as usize)
                .copied()
                .unwrap_or(0.5)
        };
        let (low, high) = (quantile(0.02), quantile(0.98));
        for color in cells.iter_mut().flatten() {
            let value = if high - low < 0.08 {
                0.55
            } else {
                (color[0] - low) / (high - low)
            };
            let target = tone(&ramp, value);
            for i in 0..3 {
                color[i] += (target[i] - color[i]) * style.mix.min(1.0);
            }
        }
    }
    if style.shade && !own {
        let flat = cells.clone();
        for y in 0..grid {
            for x in 0..grid {
                let (up, down) = (
                    ink(&flat, x, y - 1).is_none(),
                    ink(&flat, x, y + 1).is_none(),
                );
                if let Some(color) = cells[(y * grid + x) as usize].as_mut() {
                    if up != down {
                        color[0] = (color[0] + if up { 0.055 } else { -0.075 }).clamp(0.05, 0.99);
                    }
                }
            }
        }
    }
    let offset = (size - grid * cell) / 2;
    let mut pixels = vec![0u32; size as usize * size as usize];
    let mut put = |x: i32, y: i32, color: u32| {
        for dy in 0..cell {
            for dx in 0..cell {
                let (px, py) = (offset + x * cell + dx, offset + y * cell + dy);
                if px >= 0 && py >= 0 && px < size && py < size {
                    pixels[(py * size + px) as usize] = color;
                }
            }
        }
    };
    for y in 0..grid {
        for x in 0..grid {
            if let Some(color) = ink(&cells, x, y) {
                put(x, y, lab_hex(color));
            }
        }
    }
    if style.edge == Edge::Dark || style.edge == Edge::Soft && !own {
        let outside = offset / cell.max(1);
        for y in -outside..grid + outside {
            for x in -outside..grid + outside {
                if ink(&cells, x, y).is_some() {
                    continue;
                }
                let sides =
                    [(0, 1), (0, -1), (1, 0), (-1, 0)].map(|(dx, dy)| ink(&cells, x + dx, y + dy));
                let count = sides.iter().flatten().count();
                if count == 0 {
                    continue;
                }
                if style.edge == Edge::Dark {
                    put(x, y, style.ramp[0] | 0xff00_0000);
                    continue;
                }
                let mut color = [0.0f32; 3];
                for side in sides.iter().flatten() {
                    for i in 0..3 {
                        color[i] += side[i] / count as f32;
                    }
                }
                let scale = if sides[0].is_some() { 0.60 } else { 0.42 };
                let luma = if color[0] < 0.30 {
                    color[0] + 0.17
                } else {
                    color[0] * scale
                };
                put(x, y, lab_hex([luma, color[1] * 0.75, color[2] * 0.75]));
            }
        }
    }
    Img {
        w: size,
        h: size,
        px: pixels,
    }
}

pub fn stamp(style: &PixStyle) -> u64 {
    let mut hash = crate::FNV0;
    for value in style.ramp.into_iter().chain([
        style.tint as u32,
        style.mix.to_bits(),
        style.edge as u32,
        style.cell as u32,
        style.vivid.to_bits(),
        style.shade as u32,
    ]) {
        hash = crate::fnv(hash, &value.to_le_bytes());
    }
    hash
}

pub fn swatch(ramp: &[u32; 5]) -> [C; 4] {
    std::array::from_fn(|i| C(ramp[i + 1] | 0xff00_0000))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAMP: [u32; 5] = [
        0xff10_1010,
        0xff40_2020,
        0xff80_4040,
        0xffc0_6060,
        0xfff0_e0e0,
    ];

    fn disc(n: i32, color: u32) -> Img {
        let radius = n as f32 / 2.0 - 2.0;
        let pixels = (0..n * n).map(|i| {
            let (x, y) = (
                (i % n) as f32 + 0.5 - n as f32 / 2.0,
                (i / n) as f32 + 0.5 - n as f32 / 2.0,
            );
            if x * x + y * y <= radius * radius {
                color
            } else {
                0
            }
        });
        Img {
            w: n,
            h: n,
            px: pixels.collect(),
        }
    }

    #[test]
    fn oklab_round_trip_stays_within_one_channel_value() {
        for color in [
            0xff00_0000u32,
            0xffff_ffff,
            0xffc4_161c,
            0xff12_3456,
            0xff69_7fa8,
        ] {
            let back = lab_hex(lab(color));
            for shift in [0, 8, 16] {
                assert!((color >> shift & 255).abs_diff(back >> shift & 255) <= 1);
            }
        }
    }

    #[test]
    fn native_pixel_art_is_preserved_cell_for_cell() {
        let art = |x: i32, y: i32| match (x + y * 3) % 5 {
            0 => 0u32,
            1 => 0xffc4_161c,
            2 => 0xff30_a0e0,
            _ => 0xfff0_f0f0,
        };
        let src = Img {
            w: 96,
            h: 96,
            px: (0..96 * 96).map(|i| art(i % 96 / 6, i / 96 / 6)).collect(),
        };
        let mut style = PixStyle::new(RAMP);
        style.edge = Edge::Soft;
        let out = pixelate(&src, 48, &style);
        for y in 0..48 {
            for x in 0..48 {
                let (got, want) = (out.px[(y * 48 + x) as usize], art(x / 3, y / 3));
                for shift in [0, 8, 16, 24] {
                    assert!(
                        (got >> shift & 255).abs_diff(want >> shift & 255) <= 1,
                        "{x},{y}: {got:x} != {want:x}"
                    );
                }
            }
        }
    }

    #[test]
    fn smooth_shapes_are_symmetric_and_deterministic() {
        let src = disc(96, 0xff30_60c0);
        let style = PixStyle::new(RAMP);
        for size in [24, 32, 40, 48, 63] {
            let a = pixelate(&src, size, &style);
            assert_eq!(a.px, pixelate(&src, size, &style).px);
            for y in 0..size {
                for x in 0..size / 2 {
                    assert_eq!(
                        a.px[(y * size + x) as usize] >> 24,
                        a.px[(y * size + size - 1 - x) as usize] >> 24
                    );
                }
            }
            assert_eq!(a.px[(size / 2 * size + size / 2) as usize] >> 24, 255);
        }
    }

    #[test]
    fn tint_moves_colors_toward_the_configured_ramp() {
        let src = disc(96, 0xff20_c040);
        let mut style = PixStyle {
            tint: true,
            edge: Edge::Off,
            shade: false,
            ..PixStyle::new(RAMP)
        };
        let center = |img: &Img| img.px[(img.w * img.h / 2 + img.w / 2) as usize];
        let full = center(&pixelate(&src, 40, &style));
        assert!(full >> 16 & 255 > full >> 8 & 255);
        style.mix = 0.0;
        let own = center(&pixelate(&src, 40, &style));
        assert!(own >> 8 & 255 > own >> 16 & 255);
        style.mix = 0.5;
        let half = center(&pixelate(&src, 40, &style));
        assert_ne!(half, own);
        assert_ne!(half, full);
    }

    #[test]
    fn invalid_and_small_sources_are_bounded() {
        let style = PixStyle::new(RAMP);
        assert_eq!(
            pixelate(
                &Img {
                    w: 0,
                    h: 0,
                    px: vec![]
                },
                40,
                &style
            )
            .w,
            0
        );
        assert!(pixelate(
            &Img {
                w: 5,
                h: 90,
                px: vec![0xffff_ffff; 450]
            },
            40,
            &style
        )
        .px
        .iter()
        .any(|pixel| *pixel != 0));
        assert!(pixelate(
            &Img {
                w: 64,
                h: 64,
                px: vec![0; 4096]
            },
            40,
            &style
        )
        .px
        .iter()
        .all(|pixel| *pixel == 0));
        for size in [1, 2, 3, 7, 200] {
            assert_eq!(pixelate(&disc(64, 0xff80_8080), size, &style).w, size);
        }
    }
}
