use crate::model::OrnamentKind;
use image::{RgbaImage, SubImage, imageops};
use std::sync::OnceLock;

pub const FRAME_MS: u32 = 120;
const SIDE: u32 = 128;
const COLUMNS: u32 = 4;
const FRAMES: usize = 16;

#[derive(Clone, Copy)]
pub(super) enum Clip {
    Acorn,
    Lantern,
    SnowGlobe,
    Firefly,
    PolarStar,
}

const SHEETS: [&[u8]; 5] = [
    include_bytes!("../../assets/reward-motion/acorn.png"),
    include_bytes!("../../assets/reward-motion/lantern.png"),
    include_bytes!("../../assets/reward-motion/snow-globe.png"),
    include_bytes!("../../assets/reward-motion/firefly.png"),
    include_bytes!("../../assets/reward-motion/topper-star.png"),
];

pub fn phase(seconds: f32) -> usize {
    ((seconds * 1000.0 / FRAME_MS as f32) as usize) % FRAMES
}

pub(super) fn ornament(kind: OrnamentKind, phase: usize) -> Option<SubImage<&'static RgbaImage>> {
    let clip = match kind {
        OrnamentKind::Acorn => Clip::Acorn,
        OrnamentKind::ForestLantern => Clip::Lantern,
        OrnamentKind::SnowGlobe => Clip::SnowGlobe,
        _ => return None,
    };
    Some(frame(clip, phase))
}

pub(super) fn frame(clip: Clip, phase: usize) -> SubImage<&'static RgbaImage> {
    static ATLAS: [OnceLock<RgbaImage>; SHEETS.len()] = [const { OnceLock::new() }; SHEETS.len()];
    let index = clip as usize;
    let atlas = ATLAS[index].get_or_init(|| super::load_png(SHEETS[index]).expect("reward atlas"));
    let phase = (phase % FRAMES) as u32;
    imageops::crop_imm(
        atlas,
        phase % COLUMNS * SIDE,
        phase / COLUMNS * SIDE,
        SIDE,
        SIDE,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_motion_has_visible_changes_and_wraps() {
        for clip in [
            Clip::Acorn,
            Clip::Lantern,
            Clip::SnowGlobe,
            Clip::Firefly,
            Clip::PolarStar,
        ] {
            let first = frame(clip, 0).to_image();
            assert!(first.pixels().any(|pixel| pixel[3] == 0));
            assert!((1..FRAMES).any(|phase| frame(clip, phase).to_image() != first));
            assert_eq!(frame(clip, FRAMES).to_image(), first);
        }
    }
}
