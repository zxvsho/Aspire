// Portadas de música: conserva el original, prepara una copia Lanczos por tamaño y vuelve a dibujarla
// a resolución física después de ampliar el lienzo lógico.

use crate::gfx::{Img, R};
use std::cell::RefCell;
use std::rc::Rc;

const KEEP: usize = 6;

pub struct Photo {
    pub full: Img,
    sizes: RefCell<Vec<Rc<Img>>>,
}

pub struct Placed {
    photo: Rc<Photo>,
    low: Rc<Img>,
    r: R,
}

impl Photo {
    pub fn new(full: Img) -> Rc<Photo> {
        Rc::new(Photo {
            full,
            sizes: Default::default(),
        })
    }

    /// Devuelve una copia Lanczos para el tamaño lógico y olvida las copias menos usadas.
    pub fn at(&self, w: i32, h: i32) -> Rc<Img> {
        let mut sizes = self.sizes.borrow_mut();
        if let Some(i) = sizes.iter().position(|i| i.w == w && i.h == h) {
            let hit = sizes.remove(i);
            sizes.push(hit.clone());
            return hit;
        }
        let img = Rc::new(resize(&self.full, w, h));
        if sizes.len() >= KEEP {
            sizes.remove(0);
        }
        sizes.push(img.clone());
        img
    }

    /// Descarta las copias escaladas cuando la foto deja de estar visible.
    pub fn rest(&self) {
        self.sizes.borrow_mut().clear();
    }
}

impl Placed {
    pub(crate) fn new(photo: Rc<Photo>, low: Rc<Img>, r: R) -> Placed {
        Placed { photo, low, r }
    }
}

/// Redimensiona una imagen opaca con Lanczos3; una entrada inválida produce negro en vez de un panic.
pub fn resize(src: &Img, w: i32, h: i32) -> Img {
    let (w, h) = (w.max(1), h.max(1));
    if (src.w, src.h) == (w, h) {
        return src.clone();
    }
    let mut raw = Vec::with_capacity(src.px.len().saturating_mul(3));
    for p in &src.px {
        raw.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
    }
    let Some(rgb) = image::RgbImage::from_raw(src.w.max(0) as u32, src.h.max(0) as u32, raw)
        .filter(|i| !i.is_empty())
    else {
        return Img {
            w,
            h,
            px: vec![0xff00_0000; w as usize * h as usize],
        };
    };
    let out = image::imageops::resize(
        &rgb,
        w as u32,
        h as u32,
        image::imageops::FilterType::Lanczos3,
    );
    Img {
        w,
        h,
        px: out
            .pixels()
            .map(|p| 0xff00_0000 | (p.0[0] as u32) << 16 | (p.0[1] as u32) << 8 | p.0[2] as u32)
            .collect(),
    }
}

/// Reemplaza la copia ampliada del lienzo con la foto en resolución física, solo donde sigue visible.
pub fn sharpen(
    list: &[Placed],
    src: &[u32],
    (w, h): (i32, i32),
    dst: &mut [u32],
    (pw, ph): (i32, i32),
) {
    if w <= 0
        || h <= 0
        || pw <= 0
        || ph <= 0
        || src.len() < w as usize * h as usize
        || dst.len() < pw as usize * ph as usize
    {
        return;
    }
    let (kx, ky) = (pw as f32 / w as f32, ph as f32 / h as f32);
    for p in list {
        let (x0, y0) = (
            (p.r.x as f32 * kx).round() as i32,
            (p.r.y as f32 * ky).round() as i32,
        );
        let (x1, y1) = (
            (p.r.right() as f32 * kx).round() as i32,
            (p.r.bottom() as f32 * ky).round() as i32,
        );
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let hi = p.photo.at(x1 - x0, y1 - y0);
        for y in y0.max(0)..y1.min(ph) {
            let ly = (y as i64 * h as i64 / ph as i64) as i32;
            for x in x0.max(0)..x1.min(pw) {
                let lx = (x as i64 * w as i64 / pw as i64) as i32;
                let (ix, iy) = (lx - p.r.x, ly - p.r.y);
                if ix < 0 || iy < 0 || ix >= p.low.w || iy >= p.low.h {
                    continue;
                }
                if src[(ly * w + lx) as usize] == p.low.px[(iy * p.low.w + ix) as usize] {
                    dst[(y * pw + x) as usize] = hi.px[((y - y0) * hi.w + x - x0) as usize];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::{upscale, Canvas, C};

    fn stripes(n: i32) -> Img {
        Img {
            w: n,
            h: n,
            px: (0..n * n)
                .map(|i| {
                    if i % n % 2 == 0 {
                        0xffff_ffff
                    } else {
                        0xff00_0000
                    }
                })
                .collect(),
        }
    }

    #[test]
    fn keeps_detail_when_the_screen_is_scaled_and_preserves_overlays() {
        let photo = Photo::new(stripes(16));
        let mut low = vec![0u32; 12 * 12];
        let mut cv = Canvas::new(&mut low, 12, 12);
        cv.photo(&photo, R::new(2, 2, 8, 8));
        cv.fill(R::new(4, 4, 2, 2), C(0xffff_0000));
        let placed = std::mem::take(&mut cv.photos);
        drop(cv);
        let mut hi = vec![0u32; 24 * 24];
        upscale(&low, 12, 12, &mut hi, 24, 24);
        sharpen(&placed, &low, (12, 12), &mut hi, (24, 24));
        assert_eq!((hi[4 * 24 + 4], hi[4 * 24 + 5]), (0xffff_ffff, 0xff00_0000));
        assert_eq!(hi[9 * 24 + 9], 0xffff_0000);
        assert_eq!(hi[0], 0);
    }

    #[test]
    fn bounds_the_size_cache_and_handles_invalid_images() {
        let p = Photo::new(stripes(8));
        for i in 1..40 {
            p.at(i, i);
        }
        assert_eq!(p.sizes.borrow().len(), KEEP);
        assert!(Rc::ptr_eq(&p.at(39, 39), &p.at(39, 39)));
        p.rest();
        assert!(p.sizes.borrow().is_empty());
        assert_eq!(
            resize(
                &Img {
                    w: 9,
                    h: 9,
                    px: vec![]
                },
                2,
                2
            )
            .px,
            vec![0xff00_0000; 4]
        );
    }
}
