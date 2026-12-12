//! Seat each trunk between the back and the front of its stand.
use super::{
    Assets, Design, Silhouette, Stand, load_png, load_premultiplied, resize_premultiplied,
};
use image::{
    Pixel, Rgba, RgbaImage,
    imageops::{self, FilterType},
};

// Only the two spruce sprites include a stand. The first traces of the wooden
// arms begin at source rows 662 and 147; allow for the triangle filter's halo.
// Extend just the last strip of bare bark down into the replacement socket.
pub(super) fn strip_cross(tree: &mut RgbaImage, retro: bool) {
    let (width, height) = tree.dimensions();
    let (cut, left, right) = if retro {
        (height as f32 * 147.0 / 160.0, 59.0 / 128.0, 67.0 / 128.0)
    } else {
        (
            height as f32 * 662.0 / 720.0 - 0.5,
            279.0 / 597.0,
            314.0 / 597.0,
        )
    };
    let cut = (cut.round() as u32).max(1);
    let trunk = (width as f32 * left).round() as u32..(width as f32 * right).round() as u32;
    for y in cut..height {
        for x in width / 3..width - width / 3 {
            tree[(x, y)] = if y < height * 95 / 100 && trunk.contains(&x) {
                tree[(x, cut - 1)]
            } else {
                Rgba([0; 4])
            };
        }
    }
}

impl Assets {
    pub(super) fn paint_stand(
        &self,
        image: &mut RgbaImage,
        design: &Design,
        retro: bool,
        tree_x: u32,
        tree_width: u32,
    ) {
        // Source trunk axes aren't the canvas midpoint, especially on the fir.
        let axis = match design.silhouette {
            Silhouette::Spruce if design.stand == Stand::Original => return,
            Silhouette::Spruce if retro => 63.0 / 128.0,
            Silhouette::Spruce => 296.5 / 597.0,
            Silhouette::Fir => 249.5 / 480.0,
            Silhouette::Pine => 307.5 / 610.0,
        };
        let center = tree_x as f32 + axis * tree_width as f32;
        let width = |fraction: f32| ((image.width() as f32 * fraction).round() as u32).max(1);
        let height = |fraction: f32| ((image.height() as f32 * fraction).round() as u32).max(1);
        let natural = |index: usize, bytes: &[u8], span: f32| {
            let sprite = self.stands[index].get_or_init(|| load_premultiplied(bytes));
            resize_premultiplied(sprite, width(span), height(0.089))
        };
        let pot = |index: usize, bytes: &[u8], span: f32| {
            let sprite =
                self.stands[index].get_or_init(|| load_png(bytes).expect("embedded stand"));
            let (w, h) = (width(span), height(0.089));
            if retro && w > 33 {
                let sample =
                    imageops::resize(sprite, 33, (h * 33 / w).max(1), FilterType::Triangle);
                imageops::resize(&sample, w, h, FilterType::Nearest)
            } else {
                imageops::resize(sprite, w, h, FilterType::Triangle)
            }
        };
        // The middle of the *near* rim is at a different row in each painting.
        let (stand, lip, curve, margin) = match design.stand {
            Stand::Basket if retro => (
                pot(
                    0,
                    include_bytes!("../../assets/stand-wicker-retro.png"),
                    0.215,
                ),
                29.0 / 115.0,
                2.2,
                height(0.003),
            ),
            Stand::Burlap if retro => (
                pot(
                    1,
                    include_bytes!("../../assets/stand-linen-retro.png"),
                    0.18,
                ),
                25.0 / 115.0,
                6.0,
                height(0.003),
            ),
            Stand::Basket => (
                natural(3, include_bytes!("../../assets/stand-wicker.png"), 0.215),
                39.0 / 162.0,
                0.95,
                height(0.003),
            ),
            Stand::Burlap => (
                natural(4, include_bytes!("../../assets/stand-linen.png"), 0.18),
                29.0 / 162.0,
                3.3,
                height(0.003),
            ),
            Stand::ArtDeco => (
                pot(2, include_bytes!("../../assets/stand-ceramic.png"), 0.324),
                17.0 / 113.0,
                1.5,
                height(0.003),
            ),
            Stand::Original | Stand::Cross => {
                // Reuse the real four legs and fasteners rather than drawing a V
                // under the fir and pine. The explicit cross has a wider stance.
                let (base, filter) = if retro {
                    (
                        imageops::crop_imm(&self.retro, 45, 147, 36, 12),
                        FilterType::Nearest,
                    )
                } else {
                    (
                        imageops::crop_imm(&self.classic, 221, 662, 150, 52),
                        FilterType::Triangle,
                    )
                };
                let span = if design.stand == Stand::Original {
                    0.255
                } else {
                    0.319
                };
                (
                    imageops::resize(&*base, width(span), height(0.068), filter),
                    0.18,
                    9.0,
                    height(0.009),
                )
            }
        };
        seat(image, &stand, center, margin, lip, curve);
    }
}

// Follow the near arc across the width of the trunk. The linen mouth
// curves up more sharply than the broad, shallow ceramic bowl.
fn seat(image: &mut RgbaImage, stand: &RgbaImage, center: f32, margin: u32, lip: f32, curve: f32) {
    let x = (center - stand.width() as f32 * 0.5).round() as u32;
    let y = image.height().saturating_sub(stand.height() + margin);
    let depth = lip * stand.height() as f32;
    for (u, v, pixel) in stand.enumerate_pixels() {
        if pixel[3] == 0 {
            continue;
        }
        let Some(dest) = image.get_pixel_mut_checked(x + u, y + v) else {
            continue;
        };
        let dx = (u as f32 + 0.5) / stand.width() as f32 - 0.5;
        let lip = (depth * (1.0 - curve * dx * dx)).round();
        if (v as f32) < lip {
            // The bark is in front of the rear edge, darkening as it
            // enters the opening. The front rim masks its cut end.
            let shade = 1.0 - 0.40 * ((v + 1) as f32 / lip).powi(2);
            dest.apply_without_alpha(|c| (c as f32 * shade) as u8);
            let mut back = *pixel;
            back.blend(dest);
            *dest = back;
        } else {
            dest.blend(pixel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MAX_HEIGHT, MIN_HEIGHT, TREE_RATIO, Theme};

    #[test]
    fn back_edge_is_behind_the_bark_and_front_edge_covers_it() {
        let assets = Assets::load().unwrap();
        for height in [MIN_HEIGHT, 200, MAX_HEIGHT] {
            let width = (height as f32 * TREE_RATIO).round() as u32;
            for retro in [false, true] {
                for stand in Stand::ALL {
                    let design = Design {
                        silhouette: Silhouette::Pine,
                        stand,
                        ..Design::default()
                    };
                    let mut socket = RgbaImage::new(width, height);
                    let x = (width as f32 * 307.5 / 610.0) as u32;
                    let mut marked = socket.clone();
                    for y in 0..height {
                        marked[(x, y)] = Rgba([0, 255, 255, 255]);
                    }
                    for scene in [&mut marked, &mut socket] {
                        assets.paint_stand(scene, &design, retro, 0, width);
                    }
                    let near = height * 95 / 100;
                    let far = (0..near).find(|&y| socket[(x, y)][3] > 128).unwrap();
                    assert!(marked[(x, far)][1] > 140, "{stand:?} {height} {retro}");
                    for c in 0..4 {
                        assert!(
                            marked[(x, near)][c].abs_diff(socket[(x, near)][c]) < 12,
                            "{stand:?} {height} {retro}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn every_tree_reaches_its_mount_even_at_the_minimum_size() {
        let assets = Assets::load().unwrap();
        let h = MIN_HEIGHT;
        let w = (h as f32 * TREE_RATIO).round() as u32;
        for theme in [Theme::Classic, Theme::Retro] {
            for silhouette in Silhouette::ALL {
                for stand in Stand::ALL {
                    let design = Design {
                        silhouette,
                        stand,
                        presents: false,
                        brightness: 0,
                        ornaments: Vec::new(),
                        ..Design::default()
                    };
                    let art = assets.compose(w, h, theme, &design);
                    let x = if silhouette == Silhouette::Fir {
                        w / 2 + 2
                    } else {
                        w / 2
                    };
                    for y in h * 90 / 100..h * 96 / 100 {
                        assert!(
                            art.image[(x, y)][3] > 180,
                            "{theme:?} {silhouette:?} {stand:?} y={y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_stand_peeks_out_below_the_countdown() {
        let assets = Assets::load().unwrap();
        let h = 375;
        let w = (h as f32 * TREE_RATIO).round() as u32;
        let (_, y, _, height) = crate::art::plaque_bounds(w, h);
        for theme in [Theme::Classic, Theme::Retro] {
            for stand in Stand::ALL {
                let design = Design {
                    stand,
                    presents: false,
                    brightness: 0,
                    ornaments: Vec::new(),
                    ..Design::default()
                };
                let tree = assets.compose_animated((w, h), theme, &design, true, None);
                for row in (y + height) as u32..h {
                    assert!(
                        (0..w).all(|x| tree.image[(x, row)][3] == 0),
                        "{theme:?} {stand:?} row={row}"
                    );
                }
            }
        }
    }

    #[test]
    fn changing_the_theme_never_reuses_the_other_stand_sprite() {
        let classic_first = Assets::load().unwrap();
        let retro_first = Assets::load().unwrap();
        for stand in [Stand::Basket, Stand::Burlap] {
            let design = Design {
                stand,
                presents: false,
                brightness: 0,
                ornaments: Vec::new(),
                ..Design::default()
            };
            let base = |assets: &Assets, theme| {
                let tree = assets.compose(164, 200, theme, &design);
                imageops::crop_imm(&tree.image, 60, 184, 44, 16).to_image()
            };
            let classic = base(&classic_first, Theme::Classic);
            let retro = base(&retro_first, Theme::Retro);
            assert_ne!(classic, retro);
            assert_eq!(base(&classic_first, Theme::Retro), retro);
            assert_eq!(base(&classic_first, Theme::Classic), classic);
            assert_eq!(base(&retro_first, Theme::Classic), classic);
            assert_eq!(base(&retro_first, Theme::Retro), retro);
        }
    }

    #[test]
    fn a_visit_does_not_change_the_mount_behind_a_low_ornament() {
        use crate::{
            long_visits,
            model::{Ornament, OrnamentKind},
        };
        let assets = Assets::load().unwrap();
        let fixture = long_visits::test_pack(1, 4);
        let mut pack = long_visits::Pack::open(&fixture.path).unwrap();
        let base = |img: &RgbaImage| imageops::crop_imm(img, 0, 175, 164, 25).to_image();
        for stand in [Stand::Basket, Stand::Burlap, Stand::ArtDeco] {
            let design = Design {
                stand,
                ornaments: vec![Ornament {
                    behind: true,
                    ..Ornament::new(OrnamentKind::Ruby, 0.50, 0.94)
                }],
                ..Design::default()
            };
            let patch = pack
                .decode(long_visits::Frame {
                    clip: 0,
                    index: 1,
                    fade: 255,
                })
                .unwrap();
            let preview = assets.compose(164, 200, Theme::Classic, &design);
            let visit = assets.compose_visit((164, 200), &design, false, Some(patch), 255, None);
            assert_eq!(base(&preview.image), base(&visit.image));
        }
    }
}
