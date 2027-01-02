//! The "Warp" moving background: the cover, softened to a few colors, flows like liquid.
//! The picture is this soft that a small one drawn on the CPU and stretched by the GPU is enough.
use rust_glass::{Context, ImageId};
use std::sync::Arc;

/// Colors along each side of the source. Fewer make it softer.
const SRC: usize = 8;
const W: usize = 128;
const H: usize = 72;
const SATURATION: f32 = 1.5;
/// Seconds in which a new cover or video frame mostly takes over.
const EASE: f64 = 0.25;

pub type Wash = Vec<[f32; 3]>;

/// Averages a `w` by `h` picture down to the source size, from up to 4 by 4 points per cell.
fn shrink(w: usize, h: usize, pixel: impl Fn(usize, usize) -> [f32; 3]) -> Wash {
    (0..SRC * SRC)
        .map(|cell| {
            let mut sum = [0.; 3];
            for n in 0..16 {
                let x = ((cell % SRC) * 4 + n % 4) * w / (SRC * 4);
                let y = ((cell / SRC) * 4 + n / 4) * h / (SRC * 4);
                let p = pixel(x.min(w - 1), y.min(h - 1));
                for c in 0..3 {
                    sum[c] += p[c] / 16.;
                }
            }
            sum
        })
        .collect()
}

pub fn from_rgba(rgba: &[u8]) -> Option<Wash> {
    let edge = (rgba.len() / 4).isqrt();
    (edge >= 2).then(|| {
        shrink(edge, edge, |x, y| {
            let at = (y * edge + x) * 4;
            std::array::from_fn(|c| rgba[at + c] as f32)
        })
    })
}

/// Full-range BT.709, as the video is drawn.
pub fn from_nv12(data: &[u8], w: usize, h: usize) -> Option<Wash> {
    (w >= 2 && h >= 2 && w % 2 == 0 && data.len() >= w * (h + h.div_ceil(2))).then(|| {
        shrink(w, h, |x, y| {
            let luma = data[y * w + x] as f32;
            let at = w * h + (y / 2) * w + (x & !1);
            let (u, v) = (data[at] as f32 - 128., data[at + 1] as f32 - 128.);
            [luma + 1.5748 * v, luma - 0.187324 * u - 0.468124 * v, luma + 1.8556 * u].map(|c| c.clamp(0., 255.))
        })
    })
}

fn smooth(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

/// Smooth value noise between -1 and 1.
fn noise(x: f32, y: f32) -> f32 {
    let at = |ix: i32, iy: i32| {
        let mut n = (ix as u32).wrapping_mul(0x27d4eb2d) ^ (iy as u32).wrapping_mul(0x165667b1);
        n = (n ^ (n >> 15)).wrapping_mul(0x85ebca6b);
        (n >> 8) as f32 / 8_388_608. - 1.
    };
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (smooth(x - ix), smooth(y - iy));
    let (ix, iy) = (ix as i32, iy as i32);
    let top = at(ix, iy) + (at(ix + 1, iy) - at(ix, iy)) * fx;
    let bottom = at(ix, iy + 1) + (at(ix + 1, iy + 1) - at(ix, iy + 1)) * fx;
    top + (bottom - top) * fy
}

fn sample(src: &Wash, u: f32, v: f32) -> [f32; 3] {
    let x = u.clamp(0., 1.) * (SRC - 1) as f32;
    let y = v.clamp(0., 1.) * (SRC - 1) as f32;
    let (x0, y0) = (x as usize, y as usize);
    let (x1, y1) = ((x0 + 1).min(SRC - 1), (y0 + 1).min(SRC - 1));
    let (fx, fy) = (smooth(x - x0 as f32), smooth(y - y0 as f32));
    std::array::from_fn(|c| {
        let top = src[y0 * SRC + x0][c] * (1. - fx) + src[y0 * SRC + x1][c] * fx;
        let bottom = src[y1 * SRC + x0][c] * (1. - fx) + src[y1 * SRC + x1][c] * fx;
        top * (1. - fy) + bottom * fy
    })
}

/// The picture at `time` seconds as BGRA, and how bright its brighter parts are, from 0 to 255.
fn render(src: &Wash, time: f32) -> (Vec<u8>, f32) {
    let t = time * 0.09;
    let mut out = Vec::with_capacity(W * H * 4);
    let mut lumas = Vec::with_capacity(W * H);
    for py in 0..H {
        for px in 0..W {
            let (u, v) = (px as f32 / (W - 1) as f32, py as f32 / (H - 1) as f32);
            let (x, y) = ((u - 0.5) * 1.78, v - 0.5);
            // Long folds bend the whole picture before the layers are read.
            let wx = x + 0.3 * noise(x * 1.1 + t, y * 1.3 - t * 0.6);
            let wy = y + 0.3 * noise(x * 1.1 - t * 0.7 + 17., y * 1.3 + t * 0.5);
            // Three turning copies of the colors, each taking over in its own patches.
            let mut rgb = [0.; 3];
            let mut total = 0.;
            for (k, (turn, zoom)) in [(0.9f32, 0.4f32), (-1.3, 0.52), (1.7, 0.68)].into_iter().enumerate() {
                let (sin, cos) = (t * turn + k as f32 * 2.1).sin_cos();
                let mirror = |a: f32| 1. - (a.rem_euclid(2.) - 1.).abs();
                let c = sample(src, mirror((wx * cos - wy * sin) * zoom + 0.5), mirror((wx * sin + wy * cos) * zoom + 0.5));
                let k = k as f32;
                let weight = (0.55 + 0.45 * noise(wx * 1.2 + k * 11. + t * 0.8, wy * 1.2 - k * 7. - t * 0.5)).max(0.02).powi(2);
                for i in 0..3 {
                    rgb[i] += c[i] * weight;
                }
                total += weight;
            }
            let rgb = rgb.map(|c| c / total);
            let gray = 0.299 * rgb[0] + 0.587 * rgb[1] + 0.114 * rgb[2];
            let shade = 1. - 0.3 * ((u - 0.5).powi(2) + (v - 0.5).powi(2));
            let [r, g, b] = rgb.map(|c| ((gray + (c - gray) * SATURATION) * shade).clamp(0., 255.) as u8);
            lumas.push(0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32);
            out.extend_from_slice(&[b, g, r, 255]);
        }
    }
    let pick = lumas.len() * 19 / 20;
    let light = *lumas.select_nth_unstable_by(pick, f32::total_cmp).1;
    (out, light)
}

#[derive(Default)]
pub struct Warp {
    colors: Wash,
    drawn: Wash,
    drawn_at: f32,
    last: Option<f64>,
    tex: Option<ImageId>,
    pub light: f32,
}

impl Warp {
    /// Brings the picture up to date. `None` where it cannot be streamed (software rendering).
    pub fn update(&mut self, ctx: &mut Context, target: &Wash, time: f32, moving: bool) -> Option<ImageId> {
        let dt = self.last.replace(ctx.time).map_or(0., |last| (ctx.time - last).clamp(0., 0.1));
        if !moving || self.colors.len() != target.len() {
            self.colors.clone_from(target);
        } else {
            let k = 1. - (-dt / EASE).exp() as f32;
            let mut far = false;
            for (a, b) in self.colors.iter_mut().zip(target) {
                for c in 0..3 {
                    a[c] += (b[c] - a[c]) * k;
                    far |= (b[c] - a[c]).abs() > 1.;
                }
            }
            if far {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(1. / 30.));
            }
        }
        if self.tex.is_none() || time != self.drawn_at || self.colors != self.drawn {
            let (pixels, light) = render(&self.colors, time);
            self.tex = ctx.upload_bgra(self.tex, W as u32, H as u32, Arc::new(pixels));
            self.light = light;
            self.drawn_at = time;
            self.drawn.clone_from(&self.colors);
        }
        self.tex
    }

    pub fn release(&mut self, ctx: &mut Context) {
        if let Some(id) = self.tex.take() {
            ctx.remove_image(id);
        }
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warp_moves_and_keeps_the_cover_colors() {
        let mut rgba = Vec::new();
        for n in 0..48 * 48 {
            rgba.extend_from_slice(if n % 48 < 24 { &[200, 20, 20, 255] } else { &[20, 20, 200, 255] });
        }
        let src = from_rgba(&rgba).unwrap();
        let (a, light) = render(&src, 0.);
        assert_eq!(a.len(), W * H * 4);
        assert_ne!(a, render(&src, 20.).0);
        assert!(light > 0. && a.chunks_exact(4).all(|p| p[1] <= 30));
    }

    #[test]
    fn video_frames_are_read_and_short_ones_refused() {
        let mut data = vec![100; 64 * 64];
        data.extend(vec![128; 64 * 32]);
        assert!(from_nv12(&data, 64, 64).unwrap().iter().all(|p| p.iter().all(|c| (c - 100.).abs() < 0.1)));
        assert!(from_nv12(&data[1..], 64, 64).is_none());
        assert!(from_rgba(&[0; 4]).is_none());
    }
}
