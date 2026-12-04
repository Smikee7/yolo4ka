use super::{PositionedSprite, load_png};
use crate::squirrel::CLASSIC_JUMP_FRAMES;
use image::{GenericImageView, RgbaImage, imageops};
use std::cell::OnceCell;

const COLUMNS: u32 = 6;
const FRAME_WIDTH: u32 = 376;
const FRAME_HEIGHT: u32 = 206;
const LEFT: u32 = 28;
const TOP: u32 = 286;
const TREE_WIDTH: u32 = 597;
const TREE_HEIGHT: u32 = 720;

#[derive(Default)]
pub(super) struct SquirrelJump(OnceCell<RgbaImage>);

impl SquirrelJump {
    pub(super) fn sprite(
        &self,
        frame: u32,
        tree_width: u32,
        tree_height: u32,
        tree_y: u32,
    ) -> PositionedSprite {
        let atlas = self.0.get_or_init(|| {
            let mut atlas = load_png(include_bytes!(
                "../../assets/squirrel/classic-spruce-jump.png"
            ))
            .expect("embedded classic spruce jump");
            assert_eq!(
                atlas.dimensions(),
                (
                    COLUMNS * FRAME_WIDTH,
                    CLASSIC_JUMP_FRAMES.div_ceil(COLUMNS) * FRAME_HEIGHT
                ),
            );
            // Resample premultiplied RGBA so transparent hair and needle edges stay clean.
            for pixel in atlas.pixels_mut() {
                let alpha = u16::from(pixel[3]);
                for channel in &mut pixel.0[..3] {
                    *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
                }
            }
            atlas
        });
        let tile = atlas.view(
            frame % COLUMNS * FRAME_WIDTH,
            frame / COLUMNS * FRAME_HEIGHT,
            FRAME_WIDTH,
            FRAME_HEIGHT,
        );
        let x = project(LEFT, tree_width, TREE_WIDTH);
        let y = project(TOP, tree_height, TREE_HEIGHT);
        let w = project(LEFT + FRAME_WIDTH, tree_width, TREE_WIDTH) - x;
        let h = project(TOP + FRAME_HEIGHT, tree_height, TREE_HEIGHT) - y;
        let mut image = imageops::resize(&*tile, w, h, imageops::FilterType::Triangle);
        for pixel in image.pixels_mut() {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel.0[..3] {
                *channel = (u16::from(*channel) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or(0)
                    .min(255) as u8;
            }
        }
        PositionedSprite {
            image,
            x: x as i32,
            y: (tree_y + y) as i32,
        }
    }
}

fn project(coordinate: u32, length: u32, source_length: u32) -> u32 {
    (coordinate * length + source_length / 2) / source_length
}

#[cfg(test)]
mod tests {
    use crate::{art::Assets, model::TREE_RATIO};

    #[test]
    fn jump_frames_are_registered_to_the_spruce_at_supported_scales() {
        let assets = Assets::load().unwrap();
        for (height, expected) in [
            (148, (6, 64)),
            (200, (8, 87)),
            (300, (12, 131)),
            (1500, (58, 654)),
        ] {
            let width = (height as f32 * TREE_RATIO).round() as u32;
            for frame in [0, 15, 22, 35] {
                let sprite = assets.classic_squirrel_jump(width, height, frame);
                assert_eq!((sprite.x, sprite.y), expected);
                assert!(sprite.x + sprite.image.width() as i32 <= width as i32);
                assert!(sprite.y + sprite.image.height() as i32 <= height as i32);
                let mut alphas = sprite.image.pixels().map(|pixel| pixel[3]);
                assert!(alphas.any(|alpha| alpha == 0));
                assert!(alphas.any(|alpha| alpha > 240));
            }
        }
        let first = assets.classic_squirrel_jump(164, 200, 0).image;
        let last = assets.classic_squirrel_jump(164, 200, 35).image;
        assert_ne!(first, last);
    }
}
