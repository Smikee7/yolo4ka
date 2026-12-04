use super::{PositionedSprite, load_png};
use crate::squirrel::{ClassicClip, ClassicPose};
use image::{GenericImageView, RgbaImage, imageops};
use serde::Deserialize;
use std::cell::OnceCell;

const TREE_WIDTH: u32 = 597;
const TREE_HEIGHT: u32 = 720;

const SHEETS: [(&[u8], &str); 3] = [
    (
        include_bytes!("../../assets/squirrel/classic-spruce-1.png"),
        include_str!("../../assets/squirrel/classic-spruce-1.json"),
    ),
    (
        include_bytes!("../../assets/squirrel/classic-spruce-2.png"),
        include_str!("../../assets/squirrel/classic-spruce-2.json"),
    ),
    (
        include_bytes!("../../assets/squirrel/classic-spruce-3.png"),
        include_str!("../../assets/squirrel/classic-spruce-3.json"),
    ),
];

#[derive(Deserialize)]
struct ClipLayout {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    atlas_top: u32,
    columns: u32,
    frames: u32,
}

#[derive(Deserialize)]
struct ClipLayouts {
    jump: ClipLayout,
    wait: ClipLayout,
    feed_start: ClipLayout,
    feed_land: ClipLayout,
}

struct SpriteSheet {
    image: RgbaImage,
    clips: ClipLayouts,
}

impl SpriteSheet {
    fn load(route: usize) -> Self {
        let (png, manifest) = SHEETS[route];
        let mut image = load_png(png).expect("embedded classic spruce squirrel");
        let clips = serde_json::from_str(manifest).expect("embedded squirrel frame registration");
        // Resample premultiplied RGBA so transparent hair and needle edges stay clean.
        for pixel in image.pixels_mut() {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel.0[..3] {
                *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
            }
        }
        Self { image, clips }
    }
}

#[derive(Default)]
pub(super) struct SquirrelSprites([OnceCell<SpriteSheet>; 3]);

impl SquirrelSprites {
    pub(super) fn sprite(
        &self,
        pose: ClassicPose,
        tree_width: u32,
        tree_height: u32,
        tree_y: u32,
    ) -> PositionedSprite {
        let sheet = self.0[pose.route].get_or_init(|| SpriteSheet::load(pose.route));
        let clip = match pose.clip {
            ClassicClip::Jump => &sheet.clips.jump,
            ClassicClip::Wait => &sheet.clips.wait,
            ClassicClip::FeedStart => &sheet.clips.feed_start,
            ClassicClip::FeedLand => &sheet.clips.feed_land,
        };
        let frame = pose.frame.min(clip.frames - 1);
        let tile = sheet.image.view(
            frame % clip.columns * clip.width,
            clip.atlas_top + frame / clip.columns * clip.height,
            clip.width,
            clip.height,
        );
        let x = project(clip.left, tree_width, TREE_WIDTH);
        let y = project(clip.top, tree_height, TREE_HEIGHT);
        let w = project(clip.left + clip.width, tree_width, TREE_WIDTH) - x;
        let h = project(clip.top + clip.height, tree_height, TREE_HEIGHT) - y;
        let mut image =
            imageops::resize(&*tile, w.max(1), h.max(1), imageops::FilterType::Triangle);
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
    use crate::{
        art::Assets,
        model::TREE_RATIO,
        squirrel::{ClassicClip, ClassicPose},
    };

    #[test]
    fn all_classic_clips_stay_registered_at_supported_sizes() {
        let assets = Assets::load().unwrap();
        for height in [148, 200, 300, 1500] {
            let width = (height as f32 * TREE_RATIO).round() as u32;
            for route in 0..3 {
                for (clip, last) in [
                    (ClassicClip::Jump, 35),
                    (ClassicClip::Wait, 11),
                    (ClassicClip::FeedStart, 13),
                    (ClassicClip::FeedLand, 13),
                ] {
                    let sprite = |frame| {
                        assets.classic_squirrel(width, height, ClassicPose { route, clip, frame })
                    };
                    let start = sprite(0);
                    let end = sprite(last);
                    assert_eq!((start.x, start.y), (end.x, end.y));
                    assert_eq!(start.image.dimensions(), end.image.dimensions());
                    for sample in [start, end] {
                        assert!(sample.x + sample.image.width() as i32 <= width as i32);
                        assert!(sample.y + sample.image.height() as i32 <= height as i32);
                        assert!(sample.image.pixels().any(|pixel| pixel[3] == 0));
                        assert!(sample.image.pixels().any(|pixel| pixel[3] > 232));
                    }
                }
            }
        }
    }
}
