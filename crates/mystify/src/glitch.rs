//! The glitch backdrop (`--backdrop: glitch`): a torn neon picture that now and then breaks
//! up further. It stays still with reduced motion and while the window is not in front.
use rust_glass::{Context, ImageId, Rect};
use std::sync::Arc;

const PICTURES: [&[u8]; 6] = [
    include_bytes!("../glitch/rest.png"),
    include_bytes!("../glitch/a1.png"),
    include_bytes!("../glitch/a2.png"),
    include_bytes!("../glitch/a3.png"),
    include_bytes!("../glitch/b1.png"),
    include_bytes!("../glitch/b2.png"),
];
/// Which picture is shown, and for how many seconds, over and over.
const STEPS: [(usize, f64); 7] = [(0, 1.32), (1, 0.09), (2, 0.09), (3, 0.09), (0, 1.1), (4, 0.09), (5, 0.09)];

/// The picture at `time`, and the seconds until the next one.
fn step(time: f64) -> (usize, f64) {
    let mut at = time.rem_euclid(STEPS.iter().map(|s| s.1).sum());
    for (picture, length) in STEPS {
        if at < length {
            return (picture, length - at);
        }
        at -= length;
    }
    (0, STEPS[0].1)
}

#[derive(Default)]
pub struct Glitch {
    textures: [Option<ImageId>; 6],
    size: (u32, u32),
}

impl Glitch {
    fn texture(&mut self, ctx: &mut Context, n: usize) -> Option<ImageId> {
        if self.textures[n].is_none() {
            let mut picture = image::load_from_memory(PICTURES[n]).ok()?.into_rgba8();
            picture.pixels_mut().for_each(|p| p.0.swap(0, 2));
            self.size = picture.dimensions();
            self.textures[n] = ctx.upload_bgra(None, self.size.0, self.size.1, Arc::new(picture.into_raw()));
        }
        self.textures[n]
    }

    /// Covers the window. `false` where pictures cannot be streamed (software rendering).
    pub fn draw(&mut self, ctx: &mut Context, moving: bool) -> bool {
        let (n, wait) = if moving { step(ctx.time) } else { (0, 0.) };
        // All at once, so that the first burst does not stutter.
        for other in 0..PICTURES.len() {
            if moving || other == 0 {
                self.texture(ctx, other);
            }
        }
        let Some(id) = self.textures[n] else { return false };
        if moving {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait.max(0.005)));
        }
        let screen = ctx.screen;
        // Fills the window without stretching.
        let shape = (self.size.0 as f32 / self.size.1 as f32) / (screen.width() / screen.height().max(1.));
        let (w, h) = ((1. / shape).min(1.), shape.min(1.));
        let uv = Rect { min: rust_glass::vec2((1. - w) / 2., (1. - h) / 2.), max: rust_glass::vec2((1. + w) / 2., (1. + h) / 2.) };
        ctx.background().image(screen, 0., id, uv, rust_glass::Color::WHITE);
        true
    }

    pub fn release(&mut self, ctx: &mut Context) {
        for id in self.textures.iter_mut().filter_map(Option::take) {
            ctx.remove_image(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rests_between_bursts_and_repeats() {
        assert_eq!(step(0.).0, 0);
        assert_eq!(step(1.36).0, 1);
        assert_eq!(step(1.45).0, 2);
        assert_eq!(step(2.75).0, 4);
        let all: f64 = STEPS.iter().map(|s| s.1).sum();
        assert_eq!(step(all + 1.36).0, 1);
        assert!(PICTURES.iter().all(|p| image::load_from_memory(p).is_ok()));
    }
}
