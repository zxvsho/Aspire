use super::oklab::{average, distance_squared};
use crate::color::{Oklab, Rgb};

const CLUSTER_COUNT: usize = 16;
const KMEANS_ITERATIONS: usize = 24;
const CONVERGENCE: f32 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    KMeans,
    MedianCut,
    HueHistogram,
}

impl Algorithm {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "kmeans" => Some(Self::KMeans),
            "mediancut" => Some(Self::MedianCut),
            "hue" => Some(Self::HueHistogram),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::KMeans => "kmeans",
            Self::MedianCut => "mediancut",
            Self::HueHistogram => "hue",
        }
    }
}

pub(super) fn quantize(pixels: &[Rgb], algorithm: Algorithm, seed: u64) -> Vec<Rgb> {
    let colors = match algorithm {
        Algorithm::KMeans => kmeans(pixels, seed),
        Algorithm::MedianCut => median_cut(pixels),
        Algorithm::HueHistogram => hue_histogram(pixels),
    };
    with_extremes(colors, pixels)
}

fn kmeans(pixels: &[Rgb], seed: u64) -> Vec<Rgb> {
    if pixels.is_empty() {
        return Vec::new();
    }

    let points: Vec<Oklab> = pixels.iter().map(|pixel| pixel.to_oklab()).collect();
    let count = points.len().min(CLUSTER_COUNT);
    let mut random = DeterministicRandom::new(seed);
    let mut centers = Vec::with_capacity(count);
    centers.push(points[random.index(points.len())]);

    // k-means++ manteniendo la distancia mínima a los centros ya elegidos.
    // Evita recalcular k² distancias por cada punto en cada iteración.
    let mut min_distances = vec![f32::INFINITY; points.len()];
    while centers.len() < count {
        let last = *centers.last().expect("al menos un centro");
        let mut total = 0.0_f64;
        for (point, distance) in points.iter().zip(min_distances.iter_mut()) {
            *distance = distance.min(distance_squared(*point, last));
            total += f64::from(*distance);
        }
        if total <= f64::EPSILON {
            centers.push(points[random.index(points.len())]);
            continue;
        }
        let mut threshold = random.unit() * total;
        let mut selected = points.len() - 1;
        for (index, distance) in min_distances.iter().enumerate() {
            threshold -= f64::from(*distance);
            if threshold <= 0.0 {
                selected = index;
                break;
            }
        }
        centers.push(points[selected]);
    }

    // Los colores saturados definen la identidad de la imagen; un peso suave
    // evita que una gran zona gris absorba los acentos al promediar.
    let weights: Vec<f32> = points
        .iter()
        .map(|point| 1.0 + 2.0 * (point.a * point.a + point.b * point.b).sqrt().min(0.35))
        .collect();

    let mut labels = vec![usize::MAX; points.len()];
    for iteration in 0..KMEANS_ITERATIONS {
        let mut changed = false;
        let mut sums = vec![[0.0_f64; 3]; centers.len()];
        let mut counts = vec![0.0_f64; centers.len()];
        for (index, point) in points.iter().enumerate() {
            let mut nearest = 0;
            let mut best = f32::INFINITY;
            for (cluster, center) in centers.iter().enumerate() {
                let distance = distance_squared(*point, *center);
                if distance < best {
                    best = distance;
                    nearest = cluster;
                }
            }
            changed |= labels[index] != nearest;
            labels[index] = nearest;
            let weight = f64::from(weights[index]);
            sums[nearest][0] += f64::from(point.l) * weight;
            sums[nearest][1] += f64::from(point.a) * weight;
            sums[nearest][2] += f64::from(point.b) * weight;
            counts[nearest] += weight;
        }
        let mut movement = 0.0_f32;
        for (index, center) in centers.iter_mut().enumerate() {
            if counts[index] > 0.0 {
                let next = Oklab {
                    l: (sums[index][0] / counts[index]) as f32,
                    a: (sums[index][1] / counts[index]) as f32,
                    b: (sums[index][2] / counts[index]) as f32,
                };
                movement = movement.max(distance_squared(*center, next));
                *center = next;
            }
        }
        if !changed || (iteration > 1 && movement < CONVERGENCE) {
            break;
        }
    }

    unique_colors(centers.into_iter().map(Oklab::to_rgb).collect())
}

fn median_cut(pixels: &[Rgb]) -> Vec<Rgb> {
    if pixels.is_empty() {
        return Vec::new();
    }
    let mut buckets = vec![pixels.to_vec()];
    while buckets.len() < CLUSTER_COUNT {
        let Some((bucket_index, bucket)) = buckets
            .iter()
            .enumerate()
            .filter(|(_, bucket)| bucket.len() > 1)
            .max_by(|(_, left), (_, right)| {
                channel_range(left)
                    .total_cmp(&channel_range(right))
                    .then_with(|| left.len().cmp(&right.len()))
            })
        else {
            break;
        };
        let channel = widest_channel(bucket);
        let mut split = bucket.clone();
        split.sort_by(|left, right| {
            channel_value(*left, channel).total_cmp(&channel_value(*right, channel))
        });
        let right = split.split_off(split.len() / 2);
        buckets.remove(bucket_index);
        buckets.insert(bucket_index, right);
        buckets.insert(bucket_index, split);
    }
    unique_colors(buckets.iter().map(|bucket| average(bucket)).collect())
}

fn hue_histogram(pixels: &[Rgb]) -> Vec<Rgb> {
    let mut bins: Vec<Vec<Rgb>> = (0..24).map(|_| Vec::new()).collect();
    let mut neutral = Vec::new();
    for &pixel in pixels {
        let lch = pixel.to_oklch();
        if lch.c < 0.025 {
            neutral.push(pixel);
        } else {
            let index = ((lch.h / 15.0).floor() as usize).min(23);
            if let Some(bin) = bins.get_mut(index) {
                bin.push(pixel);
            }
        }
    }
    let mut colors: Vec<Rgb> = bins
        .iter()
        .filter(|bin| !bin.is_empty())
        .map(|bin| average(bin))
        .collect();
    if !neutral.is_empty() {
        colors.push(average(&neutral));
    }
    unique_colors(colors)
}

fn widest_channel(bucket: &[Rgb]) -> usize {
    (0..3)
        .max_by(|left, right| {
            let range = |channel| {
                let (min, max) =
                    bucket
                        .iter()
                        .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), color| {
                            let value = channel_value(*color, channel);
                            (min.min(value), max.max(value))
                        });
                max - min
            };
            range(*left).total_cmp(&range(*right))
        })
        .unwrap_or(0)
}

fn channel_range(bucket: &[Rgb]) -> f32 {
    (0..3)
        .map(|channel| {
            let (min, max) =
                bucket
                    .iter()
                    .fold((f32::INFINITY, f32::NEG_INFINITY), |(min, max), color| {
                        let value = channel_value(*color, channel);
                        (min.min(value), max.max(value))
                    });
            max - min
        })
        .fold(0.0, f32::max)
}

fn channel_value(color: Rgb, channel: usize) -> f32 {
    let lab = color.to_oklab();
    match channel {
        0 => lab.l,
        1 => lab.a,
        _ => lab.b,
    }
}

fn unique_colors(colors: Vec<Rgb>) -> Vec<Rgb> {
    let mut unique = Vec::with_capacity(colors.len());
    for color in colors {
        let lab = color.to_oklab();
        if unique
            .iter()
            .all(|existing: &Rgb| distance_squared(existing.to_oklab(), lab) > 1e-4)
        {
            unique.push(color);
        }
    }
    unique
}

/// Añade los extremos reales de la imagen (negro, blanco y el color más
/// saturado) si los centros no los representan. Mejora el contraste del fondo
/// y evita que un acento vivo desaparezca al promediar.
fn with_extremes(mut colors: Vec<Rgb>, pixels: &[Rgb]) -> Vec<Rgb> {
    if pixels.is_empty() {
        return colors;
    }
    let mut darkest = (f32::INFINITY, pixels[0]);
    let mut lightest = (f32::NEG_INFINITY, pixels[0]);
    let mut vivid = (f32::NEG_INFINITY, pixels[0]);
    for &pixel in pixels {
        let lab = pixel.to_oklab();
        if lab.l < darkest.0 {
            darkest = (lab.l, pixel);
        }
        if lab.l > lightest.0 {
            lightest = (lab.l, pixel);
        }
        let chroma = lab.a * lab.a + lab.b * lab.b;
        if chroma > vivid.0 {
            vivid = (chroma, pixel);
        }
    }
    for (_, color) in [darkest, lightest, vivid] {
        let lab = color.to_oklab();
        if colors
            .iter()
            .all(|existing| distance_squared(existing.to_oklab(), lab) > 4e-4)
        {
            colors.push(color);
        }
    }
    colors
}

struct DeterministicRandom(u64);

impl DeterministicRandom {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn unit(&mut self) -> f64 {
        ((self.next() >> 11) as f64) / ((1_u64 << 53) as f64)
    }

    fn index(&mut self, length: usize) -> usize {
        (self.next() % length as u64) as usize
    }
}
