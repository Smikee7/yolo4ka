//! Only automatic placement looks for free branches. Explicit drags retain
//! freedom to layer ornaments, but may not hide them under the countdown.
use super::{Design, Ornament, Topper, plaque_bounds};
use crate::model::TREE_RATIO;
use image::RgbaImage;

fn radius(item: &Ornament) -> f32 {
    let sprite = if item.kind.uses_bitmap_in_retro() {
        1.24
    } else {
        1.0
    };
    0.034 * f32::from(item.size) / 100.0 * sprite
}

pub fn covers_plaque((w, h): (i32, i32), item: &Ornament) -> bool {
    let (left, top, width, height) = plaque_bounds(w as u32, h as u32);
    let x = item.x * w as f32;
    let y = item.y * h as f32;
    let r = radius(item) * h as f32 + 1.0;
    x + r > left as f32
        && x - r < (left + width) as f32
        && y + r > top as f32
        && y - r < (top + height) as f32
}

pub fn free_branch(
    scene: &RgbaImage,
    design: &Design,
    item: &Ornament,
    plaque_size: Option<(i32, i32)>,
) -> Option<(f32, f32)> {
    let (width, height) = scene.dimensions();
    let mut best = None;
    let mut score = f32::NEG_INFINITY;
    let r = radius(item);
    for row in 0..=23 {
        let y = 0.23 + row as f32 * 0.024;
        for col in 0..=32 {
            let x = 0.1 + col as f32 * 0.025;
            if scene.get_pixel((x * width as f32) as u32, (y * height as f32) as u32)[3] < 160 {
                continue;
            }
            let distance = |cx: f32, cy: f32| ((x - cx) * TREE_RATIO).hypot(y - cy);
            let [tx, ty] = design.topper_center();
            if design.topper != Topper::None && distance(tx, ty) < 0.073 + r {
                continue;
            }
            if plaque_size.is_some_and(|size| {
                covers_plaque(
                    size,
                    &Ornament {
                        x,
                        y,
                        ..item.clone()
                    },
                )
            }) {
                continue;
            }
            let gap = design
                .ornaments
                .iter()
                .map(|other| distance(other.x, other.y) - radius(other) - r)
                .fold(0.06, f32::min);
            if gap < 0.003 {
                continue;
            }
            let value = gap - 0.14 * distance(0.5, 0.53);
            if value > score {
                score = value;
                best = Some((x, y));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        art::Assets,
        model::{Look, OrnamentKind, Theme},
    };

    #[test]
    fn repeated_clicks_choose_distinct_branches_on_every_builtin() {
        let assets = Assets::load().unwrap();
        for (look, _, _) in Look::ALL {
            let mut design = Design::preset(look);
            let scene = assets.compose(328, 400, look.theme(Theme::Classic), &design);
            for _ in 0..3 {
                let mut toy = Ornament::new(OrnamentKind::Ruby, 0.5, 0.53);
                (toy.x, toy.y) = free_branch(&scene.image, &design, &toy, Some((121, 148)))
                    .unwrap_or_else(|| panic!("no branch on {look:?}"));
                assert!(!covers_plaque((121, 148), &toy));
                assert!(design.ornaments.iter().all(|other| {
                    ((toy.x - other.x) * TREE_RATIO).hypot(toy.y - other.y)
                        > radius(&toy) + radius(other)
                }));
                design.ornaments.push(toy);
            }
        }
    }

    #[test]
    fn plaque_guard_uses_actual_height_not_only_editor_height() {
        let item = Ornament::new(OrnamentKind::Ruby, 0.50, 0.82);
        assert!(covers_plaque((121, 148), &item));
        assert!(!covers_plaque((615, 750), &item));
        assert!(free_branch(&RgbaImage::new(164, 200), &Design::default(), &item, None).is_none());
    }
}
