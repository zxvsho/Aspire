use crate::app::{App, Msg, SKind};
use crate::gfx::{Img, R};
use crate::ui::Ui;
use smithay_client_toolkit::shell::wlr_layer::{Anchor, KeyboardInteractivity, Layer};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const CELL: f32 = 8.0;
const COLS_MAX: i32 = 320;
const RUN: f32 = 2300.0;
const BURN: [f32; 4] = [55.0, 45.0, 60.0, 60.0];
const BURN_ALL: f32 = BURN[0] + BURN[1] + BURN[2] + BURN[3];
const GONE: u8 = 5;
const HOLD_MAX: Duration = Duration::from_millis(700);
const READY_MAX: Duration = Duration::from_millis(450);
static SHOOTING: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Shoot,
    Cover,
    Wait,
    Run,
}

pub(crate) struct Wave {
    id: u64,
    phase: Phase,
    at: Instant,
    recolor: bool,
    wait_wall: bool,
    screens: HashMap<String, Screen>,
}

struct Screen {
    img: Img,
    cell: i32,
    due: Vec<f32>,
    shown: bool,
}

fn hash(x: i32, y: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ salt.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^ (h >> 15)
}

fn spread(cols: i32, rows: i32, cost: &[u32], start: usize) -> Vec<u32> {
    let mut due = vec![u32::MAX; cost.len()];
    let mut heap = BinaryHeap::new();
    if start >= due.len() || cols <= 0 || rows <= 0 {
        return due;
    }
    due[start] = 0;
    heap.push(Reverse((0u32, start)));
    while let Some(Reverse((time, index))) = heap.pop() {
        if time > due[index] {
            continue;
        }
        let (x, y) = (index as i32 % cols, index as i32 / cols);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            if nx < 0 || ny < 0 || nx >= cols || ny >= rows {
                continue;
            }
            let next_index = (ny * cols + nx) as usize;
            let step = if dx != 0 && dy != 0 { cost[next_index].saturating_mul(181) / 128 } else { cost[next_index] };
            let next = time.saturating_add(step.max(1));
            if next < due[next_index] {
                due[next_index] = next;
                heap.push(Reverse((next, next_index)));
            }
        }
    }
    due
}

fn look(ms: f32) -> u8 {
    if ms < 0.0 {
        return 0;
    }
    let mut at = 0.0;
    for (i, duration) in BURN.iter().enumerate() {
        at += duration;
        if ms < at {
            return i as u8 + 1;
        }
    }
    GONE
}

const SPARKS: [u16; 4] = [0b0000_0100_0001_0000, 0b0010_0000_0100_0001, 0b1000_0001_0000_0100, 0b0000_1000_0010_0000];
const CRUST: [u16; 4] = [0b0111_1101_1110_0110, 0b1011_1110_0111_1101, 0b1110_0111_1101_1010, 0b0110_1111_1011_1110];
const CRUMBS: [u16; 4] = [0b0001_0000_0100_0000, 0b0000_0010_0000_1000, 0b0100_0000_0010_0000, 0b0000_1000_0000_0001];

impl Screen {
    fn new(img: Img, logical: (i32, i32), origin: (f32, f32), salt: u32) -> Option<Screen> {
        if img.w <= 0 || img.h <= 0 || logical.0 <= 0 || logical.1 <= 0 || img.px.len() != (img.w as usize).checked_mul(img.h as usize)? {
            return None;
        }
        let scale = img.w as f32 / logical.0 as f32;
        let cell = (((CELL * scale / 4.0).round() as i32).max(1) * 4).max(((img.w + 4 * COLS_MAX - 1) / (4 * COLS_MAX)).max(1) * 4);
        let (cols, rows) = ((img.w + cell - 1) / cell, (img.h + cell - 1) / cell);
        let len = (cols as usize).checked_mul(rows as usize)?;
        let costs: Vec<u32> = (0..len)
            .map(|i| 90 + hash(i as i32 % cols, i as i32 / cols, salt) % 70)
            .collect();
        let sx = ((origin.0 * scale / cell as f32).floor() as i32).clamp(0, cols - 1);
        let sy = ((origin.1 * scale / cell as f32).floor() as i32).clamp(0, rows - 1);
        let raw = spread(cols, rows, &costs, (sy * cols + sx) as usize);
        let max = raw.iter().copied().filter(|v| *v != u32::MAX).max().unwrap_or(1).max(1) as f32;
        let due = raw.into_iter().map(|v| v as f32 / max * (RUN - BURN_ALL)).collect();
        Some(Screen { img, cell, due, shown: false })
    }

    fn frame(&self, ms: f32, tones: [u32; 3]) -> Img {
        let (w, h) = (self.img.w, self.img.h);
        let cols = (w + self.cell - 1) / self.cell;
        let mut out = self.img.clone();
        let q = self.cell / 4;
        for (i, due) in self.due.iter().enumerate() {
            let state = look(ms - due);
            if state == 0 {
                continue;
            }
            let (cx, cy) = (i as i32 % cols, i as i32 / cols);
            let kind = (hash(cx, cy, 3) & 3) as usize;
            let bits = match state {
                1 => SPARKS[kind],
                2 => 0xffff,
                3 => CRUST[kind],
                4 => CRUMBS[kind],
                _ => 0,
            };
            for y in cy * self.cell..((cy + 1) * self.cell).min(h) {
                let row = bits >> (((y - cy * self.cell) / q) * 4);
                for part in 0..4 {
                    let (x0, x1) = (cx * self.cell + part * q, (cx * self.cell + (part + 1) * q).min(w));
                    if x0 >= x1 {
                        break;
                    }
                    let lit = (row >> part) & 1 == 1;
                    let color = match state {
                        1 if lit => Some(tones[0]),
                        1 => None,
                        2 => Some(tones[1]),
                        3 if lit => Some(tones[2]),
                        3 => Some(0),
                        4 if lit => Some(tones[0]),
                        4 | GONE => Some(0),
                        _ => None,
                    };
                    if let Some(color) = color {
                        let start = (y * w + x0) as usize;
                        out.px[start..start + (x1 - x0) as usize].fill(color);
                    }
                }
            }
        }
        out
    }
}

pub(crate) fn draw(ui: &mut Ui, wave: Option<&Wave>, output: &str, w: i32, h: i32, speed: f32) {
    let Some(wave) = wave else { return };
    let Some(screen) = wave.screens.get(output) else { return };
    if matches!(wave.phase, Phase::Run) {
        let ms = wave.at.elapsed().as_secs_f32() * 1000.0 / speed.clamp(0.1, 4.0);
        let t = ui.t;
        let img = screen.frame(ms, [t.red, t.ember, t.blood].map(|c| c.premul()));
        ui.cv.image_fast(&img, R::new(0, 0, w, h));
    } else {
        ui.cv.image_fast(&screen.img, R::new(0, 0, w, h));
    }
    ui.anim = matches!(wave.phase, Phase::Cover | Phase::Run);
}

pub fn settle() {
    let started = Instant::now();
    while SHOOTING.load(Ordering::Acquire) > 0 && started.elapsed() < HOLD_MAX {
        std::thread::sleep(Duration::from_millis(4));
    }
}

impl App {
    pub(crate) fn theme_wave_begin(&mut self, recolor: bool) -> bool {
        if let Some(wave) = self.theme_wave.as_mut() {
            wave.recolor |= recolor;
            return true;
        }
        if !self.st.set.theme_wave || !self.st.set.anim() || self.st.locked || self.st.game.fullscreen || self.st.game.game || self.st.started.elapsed() < Duration::from_secs(3) || !crate::proc::have("grim") {
            return false;
        }
        let outputs = self.output_names();
        if outputs.is_empty() {
            return false;
        }
        self.theme_wave_seq = self.theme_wave_seq.wrapping_add(1);
        let id = self.theme_wave_seq;
        self.theme_wave = Some(Wave { id, phase: Phase::Shoot, at: Instant::now(), recolor, wait_wall: false, screens: HashMap::new() });
        SHOOTING.fetch_add(1, Ordering::AcqRel);
        let tx = self.tx.clone();
        let spawn = std::thread::Builder::new().name("theme-wave-shot".into()).spawn(move || {
            let images = std::thread::scope(|scope| {
                let jobs: Vec<_> = outputs
                    .iter()
                    .map(|output| {
                        let output = output.clone();
                        scope.spawn(move || crate::gfx::grab_output(&output).map(|img| (output, img)))
                    })
                    .collect();
                jobs.into_iter().filter_map(|job| job.join().ok().flatten()).collect::<HashMap<_, _>>()
            });
            SHOOTING.fetch_sub(1, Ordering::AcqRel);
            let _ = tx.send(Msg::ThemeWave(id, images));
        });
        if spawn.is_err() {
            SHOOTING.fetch_sub(1, Ordering::AcqRel);
            self.theme_wave = None;
            return false;
        }
        true
    }

    pub(crate) fn theme_wave_wait_wall(&mut self) {
        self.theme_wave_begin(false);
        if let Some(wave) = self.theme_wave.as_mut() {
            wave.wait_wall = true;
        }
    }

    pub(crate) fn theme_wave_shot(&mut self, id: u64, images: HashMap<String, Img>) {
        if self.theme_wave.as_ref().is_none_or(|wave| wave.id != id || wave.phase != Phase::Shoot) {
            return;
        }
        let outputs = self.output_names();
        if outputs.iter().any(|output| !images.contains_key(output)) {
            self.theme_wave_end();
            return;
        }
        let mut screens = HashMap::new();
        for (output, img) in images {
            if !outputs.contains(&output) {
                continue;
            }
            let logical = self.output_size(&output);
            let center = (logical.0 as f32 / 2.0, logical.1 as f32 / 2.0);
            let origin = self.ptr.and_then(|(sid, x, y)| {
                let surface = self.surfs.get(&sid)?;
                (surface.output == output).then_some((surface.applied.0 as f32 + x as f32, surface.applied.1 as f32 + y as f32))
            }).unwrap_or(center);
            let Some(screen) = Screen::new(img, logical, origin, id as u32 ^ self.theme_wave_seq as u32) else { continue };
            let sid = self.mk(SKind::ThemeWave, &output, Layer::Overlay, "aspire-theme-wave", Anchor::all(), (0, 0), (0, 0, 0, 0), -1, KeyboardInteractivity::None);
            if let Some(surface) = self.surfs.get_mut(&sid) {
                surface.input = Some(vec![]);
                screens.insert(output, screen);
            }
        }
        if screens.len() != outputs.len() {
            self.theme_wave_end();
            return;
        }
        if let Some(wave) = self.theme_wave.as_mut() {
            wave.screens = screens;
            wave.phase = Phase::Cover;
            wave.at = Instant::now();
        }
    }

    pub(crate) fn theme_wave_shown(&mut self, output: &str) {
        let ready = if let Some(wave) = self.theme_wave.as_mut().filter(|wave| wave.phase == Phase::Cover) {
            if let Some(screen) = wave.screens.get_mut(output) {
                screen.shown = true;
            }
            wave.screens.values().all(|screen| screen.shown)
        } else {
            false
        };
        if ready {
            if let Some(wave) = self.theme_wave.as_mut() {
                wave.phase = Phase::Wait;
                wave.at = Instant::now();
            }
            self.dirty_all();
            self.theme_wave_try_start();
        }
    }

    pub(crate) fn theme_wave_recolored(&mut self) {
        if let Some(wave) = self.theme_wave.as_mut() {
            wave.recolor = false;
        }
        self.theme_wave_try_start();
    }

    pub(crate) fn theme_wave_wall_ready(&mut self) {
        if let Some(wave) = self.theme_wave.as_mut() {
            wave.wait_wall = false;
        }
        self.theme_wave_try_start();
    }

    fn theme_wave_try_start(&mut self) {
        let start = if let Some(wave) = self.theme_wave.as_mut() {
            if wave.phase == Phase::Wait && !wave.recolor && !wave.wait_wall {
                wave.phase = Phase::Run;
                wave.at = Instant::now();
                true
            } else {
                false
            }
        } else {
            false
        };
        if start {
            self.dirty(&SKind::ThemeWave);
        }
    }

    pub(crate) fn theme_wave_holds(&self) -> bool {
        !self.st.locked
            && !self.st.game.fullscreen
            && !self.st.game.game
            && self.theme_wave.as_ref().is_some_and(|wave| matches!(wave.phase, Phase::Shoot | Phase::Cover))
    }

    pub(crate) fn theme_wave_end(&mut self) {
        if self.theme_wave.take().is_none() {
            return;
        }
        for id in self.find(&SKind::ThemeWave) {
            self.destroy(id);
        }
        self.dirty_all();
    }

    pub(crate) fn theme_wave_tick(&mut self) {
        if self.theme_wave.is_none() {
            return;
        }
        if !self.st.set.theme_wave || !self.st.set.anim() || self.st.locked || self.st.game.fullscreen || self.st.game.game {
            return self.theme_wave_end();
        }
        let outputs = self.output_names();
        if self.theme_wave.as_ref().is_some_and(|wave| {
            !wave.screens.is_empty() && (wave.screens.keys().any(|output| !outputs.contains(output)) || outputs.iter().any(|output| !wave.screens.contains_key(output)))
        }) {
            return self.theme_wave_end();
        }
        let now = Instant::now();
        let mut start = false;
        let mut finish = false;
        let mut redraw = false;
        if let Some(wave) = self.theme_wave.as_mut() {
            match wave.phase {
                Phase::Shoot | Phase::Cover if now.duration_since(wave.at) >= HOLD_MAX => finish = true,
                Phase::Wait if ((!wave.recolor && !wave.wait_wall) && wave.at.elapsed() > Duration::from_millis(30)) || wave.at.elapsed() >= READY_MAX => {
                    wave.phase = Phase::Run;
                    wave.at = now;
                    start = true;
                }
                Phase::Run if wave.at.elapsed() >= Duration::from_secs_f32(RUN * self.st.set.anim_speed.clamp(0.1, 4.0) / 1000.0) => finish = true,
                Phase::Run => redraw = true,
                _ => {}
            }
        }
        if finish {
            self.theme_wave_end();
        } else if start || redraw {
            self.dirty(&SKind::ThemeWave);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spread_is_repeatable_and_reaches_every_cell() {
        let (cols, rows) = (24, 13);
        let cost: Vec<u32> = (0..cols * rows).map(|i| 80 + hash(i % cols, i / cols, 7) % 40).collect();
        let a = spread(cols, rows, &cost, 5 * cols as usize + 8);
        assert_eq!(a, spread(cols, rows, &cost, 5 * cols as usize + 8));
        assert!(a.iter().all(|time| *time != u32::MAX));
        assert_eq!(a[5 * cols as usize + 8], 0);
    }

    #[test]
    fn corrosion_is_monotonic_and_finishes_transparent() {
        let img = Img { w: 97, h: 63, px: vec![0xff12_3456; 97 * 63] };
        let screen = Screen::new(img, (97, 63), (32.0, 24.0), 11).unwrap();
        let mut previous = vec![0; screen.due.len()];
        for frame in 0..=40 {
            let elapsed = RUN * frame as f32 / 40.0;
            let states: Vec<u8> = screen.due.iter().map(|due| look(elapsed - due)).collect();
            assert!(previous.iter().zip(&states).all(|(a, b)| a <= b));
            previous = states;
        }
        assert!(previous.iter().all(|state| *state == GONE));
        let final_frame = screen.frame(RUN, [1, 2, 3]);
        assert!(final_frame.px.iter().all(|pixel| *pixel == 0));
    }

    #[test]
    fn frame_preserves_old_image_before_the_wave_arrives() {
        let img = Img { w: 53, h: 39, px: vec![0xff12_3456; 53 * 39] };
        let screen = Screen::new(img.clone(), (53, 39), (10.0, 10.0), 2).unwrap();
        assert_eq!(screen.frame(-1.0, [1, 2, 3]).px, img.px);
    }
}