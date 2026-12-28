use crate::gfx::Img;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Instant;

const MAX_SIDE: i32 = 720;
const OUTLINE_MS: f32 = 560.0;
const FILL_MS: f32 = 1380.0;

pub struct Map {
    cols: i32,
    rows: i32,
    cell: i32,
    edge_order: Vec<u16>,
    distance: Vec<u16>,
    max_distance: u16,
}

pub(crate) struct Transition {
    old: Rc<Img>,
    new: Rc<Img>,
    map: Map,
    at: Instant,
}

fn noise(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn luma(pixel: u32) -> i32 {
    let (r, g, b) = ((pixel >> 16) & 255, (pixel >> 8) & 255, pixel & 255);
    ((77 * r + 150 * g + 29 * b) >> 8) as i32
}

impl Map {
    pub(crate) fn from_image(img: &Img) -> Option<Map> {
        if img.w <= 0 || img.h <= 0 || img.px.len() != (img.w as usize).checked_mul(img.h as usize)? {
            return None;
        }
        let cell = ((img.w.max(img.h) + MAX_SIDE - 1) / MAX_SIDE).max(1);
        let (cols, rows) = ((img.w + cell - 1) / cell, (img.h + cell - 1) / cell);
        let len = (cols as usize).checked_mul(rows as usize)?;
        let mut gray = vec![0u8; len];
        for cy in 0..rows {
            let y0 = cy * cell;
            let y1 = (y0 + cell).min(img.h);
            for cx in 0..cols {
                let x0 = cx * cell;
                let x1 = (x0 + cell).min(img.w);
                let mut sum = 0i64;
                let count = i64::from((x1 - x0) * (y1 - y0));
                for y in y0..y1 {
                    let row = (y * img.w + x0) as usize;
                    sum += img.px[row..row + (x1 - x0) as usize].iter().map(|pixel| i64::from(luma(*pixel))).sum::<i64>();
                }
                gray[(cy * cols + cx) as usize] = (sum / count.max(1)) as u8;
            }
        }

        let mut gx = vec![0i16; len];
        let mut gy = vec![0i16; len];
        let mut magnitude = vec![0u16; len];
        let mut max_magnitude = 0u16;
        if cols >= 3 && rows >= 3 {
            for y in 1..rows - 1 {
                for x in 1..cols - 1 {
                    let i = (y * cols + x) as usize;
                    let (tl, t, tr) = (gray[i - cols as usize - 1] as i32, gray[i - cols as usize] as i32, gray[i - cols as usize + 1] as i32);
                    let (l, r) = (gray[i - 1] as i32, gray[i + 1] as i32);
                    let (bl, b, br) = (gray[i + cols as usize - 1] as i32, gray[i + cols as usize] as i32, gray[i + cols as usize + 1] as i32);
                    let (dx, dy) = (-tl + tr - 2 * l + 2 * r - bl + br, -tl - 2 * t - tr + bl + 2 * b + br);
                    let mag = ((dx * dx + dy * dy) as f32).sqrt().round() as u16;
                    gx[i] = dx as i16;
                    gy[i] = dy as i16;
                    magnitude[i] = mag;
                    max_magnitude = max_magnitude.max(mag);
                }
            }
        }

        let high = (max_magnitude / 4).clamp(8, 160);
        let low = (high / 2).max(4);
        let mut weak = vec![false; len];
        let mut edges = vec![false; len];
        let mut queue = VecDeque::new();
        for y in 1..rows.saturating_sub(1) {
            for x in 1..cols.saturating_sub(1) {
                let i = (y * cols + x) as usize;
                let mag = magnitude[i];
                if mag < low {
                    continue;
                }
                let (ax, ay) = (i32::from(gx[i]).abs(), i32::from(gy[i]).abs());
                let (a, b) = if ax > ay * 2 {
                    (i - 1, i + 1)
                } else if ay > ax * 2 {
                    (i - cols as usize, i + cols as usize)
                } else if i32::from(gx[i]) * i32::from(gy[i]) >= 0 {
                    (i - cols as usize - 1, i + cols as usize + 1)
                } else {
                    (i - cols as usize + 1, i + cols as usize - 1)
                };
                if mag < magnitude[a] || mag < magnitude[b] {
                    continue;
                }
                weak[i] = true;
                if mag >= high {
                    edges[i] = true;
                    queue.push_back(i);
                }
            }
        }
        if queue.is_empty() {
            if let Some((i, _)) = magnitude.iter().copied().enumerate().max_by_key(|(_, mag)| *mag).filter(|(_, mag)| *mag >= low) {
                edges[i] = true;
                queue.push_back(i);
            }
        }
        while let Some(i) = queue.pop_front() {
            let (x, y) = (i as i32 % cols, i as i32 / cols);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= cols || ny >= rows {
                        continue;
                    }
                    let next = (ny * cols + nx) as usize;
                    if weak[next] && !edges[next] {
                        edges[next] = true;
                        queue.push_back(next);
                    }
                }
            }
        }

        let mut edge_order = vec![u16::MAX; len];
        for (i, edge) in edges.iter().enumerate() {
            if *edge {
                edge_order[i] = (noise(i as i32 % cols, i as i32 / cols) % u32::from(u16::MAX)) as u16;
            }
        }
        let mut distance = vec![u16::MAX; len];
        let mut spread = VecDeque::new();
        for (i, edge) in edges.iter().enumerate() {
            if *edge {
                distance[i] = 0;
                spread.push_back(i);
            }
        }
        if spread.is_empty() {
            let center = ((rows / 2) * cols + cols / 2) as usize;
            distance[center] = 0;
            spread.push_back(center);
        }
        while let Some(i) = spread.pop_front() {
            let (x, y) = (i as i32 % cols, i as i32 / cols);
            let next_distance = distance[i].saturating_add(1);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= cols || ny >= rows {
                        continue;
                    }
                    let next = (ny * cols + nx) as usize;
                    if distance[next] == u16::MAX {
                        distance[next] = next_distance;
                        spread.push_back(next);
                    }
                }
            }
        }
        let max_distance = distance.iter().copied().max().unwrap_or(0);
        Some(Map { cols, rows, cell, edge_order, distance, max_distance })
    }

    fn fill_cell(&self, index: usize, output: &mut [u32], image: &Img, color: Option<u32>) {
        let (cx, cy) = (index as i32 % self.cols, index as i32 / self.cols);
        let (x0, x1) = (cx * self.cell, ((cx + 1) * self.cell).min(image.w));
        let (y0, y1) = (cy * self.cell, ((cy + 1) * self.cell).min(image.h));
        for y in y0..y1 {
            let start = (y * image.w + x0) as usize;
            let end = start + (x1 - x0) as usize;
            if let Some(color) = color {
                output[start..end].fill(color);
            } else {
                output[start..end].copy_from_slice(&image.px[start..end]);
            }
        }
    }
}

impl Transition {
    pub(crate) fn new(old: Rc<Img>, new: Rc<Img>, map: Map) -> Option<Transition> {
        if old.w <= 0 || old.h <= 0 || new.w <= 0 || new.h <= 0
            || old.px.len() != (old.w as usize).checked_mul(old.h as usize)?
            || new.px.len() != (new.w as usize).checked_mul(new.h as usize)?
            || map.cols * map.cell < new.w || map.rows * map.cell < new.h
        {
            return None;
        }
        Some(Transition { old, new, map, at: Instant::now() })
    }

    pub(crate) fn finished(&self, speed: f32) -> bool {
        self.at.elapsed().as_secs_f32() * 1000.0 / speed.clamp(0.3, 2.0) >= OUTLINE_MS + FILL_MS
    }

    pub(crate) fn frame(&self, speed: f32) -> Img {
        self.frame_at(self.at.elapsed().as_secs_f32() * 1000.0 / speed.clamp(0.3, 2.0))
    }

    fn frame_at(&self, ms: f32) -> Img {
        if ms >= OUTLINE_MS + FILL_MS {
            return (*self.new).clone();
        }
        let (w, h) = (self.new.w, self.new.h);
        let mut pixels = if (self.old.w, self.old.h) == (w, h) {
            self.old.px.clone()
        } else {
            let mut px = vec![0; (w * h) as usize];
            for y in 0..h {
                let sy = (i64::from(y) * i64::from(self.old.h) / i64::from(h)) as i32;
                for x in 0..w {
                    let sx = (i64::from(x) * i64::from(self.old.w) / i64::from(w)) as i32;
                    px[(y * w + x) as usize] = self.old.px[(sy * self.old.w + sx) as usize];
                }
            }
            px
        };
        if ms < OUTLINE_MS {
            let progress = (ms / OUTLINE_MS).clamp(0.0, 1.0);
            let threshold = (progress * (u16::MAX as f32 + 1.0)) as u32;
            for (i, order) in self.map.edge_order.iter().enumerate() {
                if *order != u16::MAX && u32::from(*order) < threshold {
                    let cx = i as i32 % self.map.cols;
                    let cy = i as i32 / self.map.cols;
                    let x = (cx * self.map.cell + self.map.cell / 2).min(w - 1);
                    let y = (cy * self.map.cell + self.map.cell / 2).min(h - 1);
                    let pen = if luma(self.new.px[(y * w + x) as usize]) > 128 { 0xff10_1010 } else { 0xfff0_f0f0 };
                    self.map.fill_cell(i, &mut pixels, &self.new, Some(pen));
                }
            }
        } else {
            let progress = ((ms - OUTLINE_MS) / FILL_MS).clamp(0.0, 1.0);
            let threshold = (f32::from(self.map.max_distance) * progress).round() as u16;
            for (i, distance) in self.map.distance.iter().enumerate() {
                if *distance <= threshold {
                    self.map.fill_cell(i, &mut pixels, &self.new, None);
                }
            }
        }
        Img { w, h, px: pixels }
    }
}

impl crate::app::App {
    pub(crate) fn wall_outline_tick(&mut self) {
        let Some(effect) = self.wall_outline.as_ref() else { return };
        if !self.st.set.wall_outline || !self.st.set.anim() || self.st.locked || self.st.game.fullscreen || self.st.game.game || self.theme_wave.is_some() {
            return self.wall_outline_end();
        }
        if effect.finished(self.st.set.anim_speed) {
            self.wall_outline_end();
        } else {
            for surface in self.surfs.values_mut().filter(|surface| surface.kind == crate::app::SKind::Wall) {
                surface.frame_pending = false;
                surface.dirty = true;
            }
        }
    }

    pub(crate) fn wall_outline_end(&mut self) {
        if self.wall_outline.take().is_some() {
            self.dirty(&crate::app::SKind::Wall);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Map, Transition, OUTLINE_MS};
    use crate::gfx::Img;
    use std::rc::Rc;

    #[test]
    fn canny_map_detects_a_high_contrast_wallpaper_edge() {
        let mut px = vec![0xff00_0000; 32 * 16];
        for y in 0..16 {
            for x in 16..32 {
                px[y * 32 + x] = 0xffff_ffff;
            }
        }
        let img = Img { w: 32, h: 16, px };
        let map = Map::from_image(&img).unwrap();
        assert!(map.edge_order.iter().any(|order| *order != u16::MAX));
        assert!(map.max_distance > 0);
    }

    #[test]
    fn outline_transition_keeps_old_frame_then_reveals_new_frame() {
        let old = Rc::new(Img { w: 16, h: 12, px: vec![0xff12_3456; 16 * 12] });
        let new = Rc::new(Img { w: 16, h: 12, px: vec![0xffab_cdef; 16 * 12] });
        let map = Map::from_image(&new).unwrap();
        let transition = Transition::new(old.clone(), new.clone(), map).unwrap();

        assert_eq!(transition.frame_at(0.0).px, old.px);
        assert_eq!(transition.frame_at(OUTLINE_MS + 1400.0).px, new.px);
    }

    #[test]
    fn outline_map_accepts_a_uniform_image_and_still_has_a_finite_reveal() {
        let img = Img { w: 9, h: 7, px: vec![0xff33_5577; 9 * 7] };
        let map = Map::from_image(&img).unwrap();
        assert_eq!(map.distance.len(), 9 * 7);
        assert!(map.distance.iter().all(|distance| *distance != u16::MAX));
    }
}