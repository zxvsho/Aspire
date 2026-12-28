use super::oklab::{average, distance_squared};
use crate::color::{Oklab, Rgb};

const CLUSTER_COUNT: usize = 16;
const KMEANS_ITERATIONS: usize = 24;
const CONVERGENCE: f32 = 1e-6;
const CHROMA_BOOST_THRESHOLD: f32 = 0.04;
const CHROMA_BOOST_RAMP: f32 = 0.16;
const CHROMA_BOOST_MAX_EXTRA: usize = 3;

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
    let mut boosted = Vec::with_capacity(pixels.len().saturating_mul(2));
    for pixel in pixels {
        let lab = pixel.to_oklab();
        boosted.push(lab);
        let chroma = (lab.a * lab.a + lab.b * lab.b).sqrt();
        for _ in 0..chroma_extra_copies(chroma) {
            boosted.push(lab);
        }
    }
    let mut buckets = vec![boosted];
    while buckets.len() < CLUSTER_COUNT {
        let Some(bucket_index) = largest_bucket(&buckets) else {
            break;
        };
        let mut split = buckets.remove(bucket_index);
        let channel = longest_axis(&split);
        split.sort_by(|left, right| {
            lab_channel(*left, channel).total_cmp(&lab_channel(*right, channel))
        });
        let right = split.split_off(split.len() / 2);
        buckets.insert(bucket_index, right);
        buckets.insert(bucket_index, split);
    }
    let mut colors = buckets
        .iter()
        .map(|bucket| {
            let lab = bucket.iter().fold(
                Oklab {
                    l: 0.0,
                    a: 0.0,
                    b: 0.0,
                },
                |sum, sample| Oklab {
                    l: sum.l + sample.l,
                    a: sum.a + sample.a,
                    b: sum.b + sample.b,
                },
            );
            let count = bucket.len();
            let color = Oklab {
                l: lab.l / count as f32,
                a: lab.a / count as f32,
                b: lab.b / count as f32,
            }
            .to_rgb();
            (count, color)
        })
        .collect::<Vec<_>>();
    colors.sort_by(|left, right| right.0.cmp(&left.0));
    unique_colors(colors.into_iter().map(|(_, color)| color).collect())
}

fn chroma_extra_copies(chroma: f32) -> usize {
    if chroma <= CHROMA_BOOST_THRESHOLD {
        return 0;
    }
    let ramp = (chroma - CHROMA_BOOST_THRESHOLD) / CHROMA_BOOST_RAMP;
    (ramp * CHROMA_BOOST_MAX_EXTRA as f32)
        .round()
        .clamp(1.0, CHROMA_BOOST_MAX_EXTRA as f32) as usize
}

fn largest_bucket(buckets: &[Vec<Oklab>]) -> Option<usize> {
    let volume = |bucket: &[Oklab]| {
        let ranges = lab_ranges(bucket);
        ranges[0] * ranges[1] * ranges[2] * bucket.len() as f32
    };
    let mut largest = None;
    let mut max_volume = 0.0;
    for (index, bucket) in buckets
        .iter()
        .enumerate()
        .filter(|(_, bucket)| bucket.len() > 1)
    {
        let candidate = volume(bucket);
        if candidate > max_volume {
            max_volume = candidate;
            largest = Some(index);
        }
    }
    if largest.is_some() {
        return largest;
    }
    // Grayscale and one-dimensional distributions have zero 3D volume; still split them by range.
    buckets
        .iter()
        .enumerate()
        .filter(|(_, bucket)| bucket.len() > 1)
        .max_by(|(_, left), (_, right)| {
            let score = |bucket: &[Oklab]| {
                lab_ranges(bucket).into_iter().fold(0.0, f32::max) * bucket.len() as f32
            };
            score(left).total_cmp(&score(right))
        })
        .map(|(index, _)| index)
}

fn lab_ranges(bucket: &[Oklab]) -> [f32; 3] {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for &lab in bucket {
        for channel in 0..3 {
            let value = lab_channel(lab, channel);
            min[channel] = min[channel].min(value);
            max[channel] = max[channel].max(value);
        }
    }
    [max[0] - min[0], max[1] - min[1], max[2] - min[2]]
}

fn longest_axis(bucket: &[Oklab]) -> usize {
    let ranges = lab_ranges(bucket);
    let l_range = ranges[0] * 1.2;
    if l_range >= ranges[1] && l_range >= ranges[2] {
        0
    } else if ranges[1] >= ranges[2] {
        1
    } else {
        2
    }
}

fn lab_channel(lab: Oklab, channel: usize) -> f32 {
    match channel {
        0 => lab.l,
        1 => lab.a,
        _ => lab.b,
    }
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

#[cfg(test)]
mod tests {
    use super::{chroma_extra_copies, median_cut};
    use crate::color::Rgb;

    #[test]
    fn median_cut_preserves_a_small_chromatic_region_in_a_neutral_wallpaper() {
        let mut pixels = vec![Rgb::new(112, 112, 112); 4_000];
        pixels.extend(vec![Rgb::new(228, 72, 48); 20]);

        let colors = median_cut(&pixels);
        let source = Rgb::new(228, 72, 48).to_oklch();
        assert!(colors.iter().any(|color| {
            let tone = color.to_oklch();
            tone.c > 0.08 && super::super::oklab::hue_distance(tone.h, source.h) < 12.0
        }));
    }

    #[test]
    fn chromatic_boost_uses_a_bounded_ramp() {
        assert_eq!(chroma_extra_copies(0.02), 0);
        assert_eq!(chroma_extra_copies(0.04), 0);
        assert_eq!(chroma_extra_copies(0.041), 1);
        assert_eq!(chroma_extra_copies(0.12), 2);
        assert_eq!(chroma_extra_copies(0.5), 3);
    }
}
