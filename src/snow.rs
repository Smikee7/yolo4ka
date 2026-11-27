use crate::art::{plaque_bounds, region};
use image::RgbaImage;
use std::time::Instant;

const FLAKES: usize = 56;

pub fn frame_interval(height: i32) -> u32 {
    match height {
        ..=900 => 30,
        901..=1400 => 40,
        _ => 50,
    }
}

#[derive(Clone, Copy, Default)]
struct Flake {
    x: f32,
    y: f32,
    speed: f32,
    phase: f32,
    radius: f32,
}

pub struct Snowfall {
    flakes: [Flake; FLAKES],
    last: Option<Instant>,
    accumulation: f32,
    seed: u32,
}

impl Default for Snowfall {
    fn default() -> Self {
        Self {
            flakes: [Flake::default(); FLAKES],
            last: None,
            accumulation: 0.0,
            seed: 0,
        }
    }
}

impl Snowfall {
    pub fn reset(&mut self) {
        self.last = None;
        self.accumulation = 0.0;
    }

    pub fn draw(
        &mut self,
        image: &mut RgbaImage,
        now: Instant,
        plaque: bool,
        advance: bool,
        density: u8,
    ) {
        let dt = if let Some(last) = self.last.replace(now) {
            if advance {
                (now - last).as_secs_f32().min(0.11)
            } else {
                0.0
            }
        } else {
            self.seed = 0x4f5b_26d3;
            self.accumulation = 0.07;
            self.flakes = std::array::from_fn(|_| new_flake(&mut self.seed, true));
            0.0
        };
        let (w, h) = (image.width() as f32, image.height() as f32);
        let (left, top, pw, ph) = plaque_bounds(image.width(), image.height());
        let visible = |x: f32, y: f32| {
            !plaque
                || x < left as f32
                || y < top as f32
                || x >= (left + pw) as f32
                || y >= (top + ph) as f32
        };
        let ground = h - 1.0;
        let depth = h * (0.006 + self.accumulation * 0.054);
        let spread = w * (0.18 + self.accumulation * if plaque { 0.24 } else { 0.14 });
        region(
            image,
            (w * 0.5 - spread, ground - depth, w * 0.5 + spread, h),
            |x, y| {
                if !visible(x, y) {
                    return None;
                }
                let along = (x - w * 0.5) / spread;
                let profile =
                    (1.0 - along.powi(2)).max(0.0) * (0.88 + 0.12 * (along * 8.0 + 1.0).cos());
                let t = (ground - y) / depth;
                (t <= profile).then_some([
                    (182.0 + t * 66.0) as u8,
                    (207.0 + t * 45.0) as u8,
                    (222.0 + t * 32.0) as u8,
                    ((profile - t) * depth * 235.0).clamp(65.0, 239.0) as u8,
                ])
            },
        );
        for flake in self.flakes.iter_mut().take(usize::from(density)) {
            flake.y += dt * flake.speed;
            flake.phase += dt * 1.9;
            if flake.y >= (ground - depth * 0.36) / h {
                if (flake.x - 0.5).abs() < 0.34 {
                    self.accumulation = (self.accumulation + 0.027).min(1.0);
                }
                *flake = new_flake(&mut self.seed, false);
                continue;
            }
            let x = (flake.x + flake.phase.sin() * 0.024) * w;
            let y = flake.y * h;
            let r = (h * 0.0035 * flake.radius).clamp(0.62, 6.0);
            region(image, (x - r, y - r, x + r, y + r), |px, py| {
                if !visible(px, py) {
                    return None;
                }
                let (dx, dy) = (px - x, py - y);
                let d = (dx * dx + dy * dy).sqrt();
                let alpha = ((r - d + 0.3).clamp(0.0, 1.0) * (133.0 + flake.radius * 46.0))
                    .min(241.0) as u8;
                (alpha > 0).then_some([224, 240, 251, alpha])
            });
        }
    }
}

fn new_flake(seed: &mut u32, initial: bool) -> Flake {
    let mut next = || {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        (*seed >> 8) as f32 / 16_777_215.0
    };
    Flake {
        x: 0.04 + next() * 0.92,
        y: if initial { next() * 0.97 } else { -0.032 },
        speed: 0.14 + next() * 0.17,
        phase: next() * std::f32::consts::TAU,
        radius: 0.64 + next() * 1.33,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn pile_grows_to_a_limit_and_preserves_the_countdown() {
        let start = Instant::now();
        let mut snow = Snowfall::default();
        let mut frame = RgbaImage::new(164, 200);
        let (x, y, w, h) = plaque_bounds(164, 200);
        for i in 0..100 {
            frame.as_mut().fill(0);
            snow.draw(
                &mut frame,
                start + Duration::from_millis(i * 100),
                true,
                true,
                32,
            );
        }
        assert!(snow.accumulation > 0.85 && snow.accumulation <= 1.0);
        assert!(
            (y..y + h)
                .all(|row| (x..x + w).all(|col| frame.get_pixel(col as u32, row as u32)[3] == 0))
        );
        assert!((0..164).any(|col| frame.get_pixel(col, 199)[3] > 0));
        snow.reset();
        assert_eq!(snow.accumulation, 0.0);
    }
}
