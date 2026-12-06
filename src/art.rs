use crate::{
    long_visits,
    model::{
        Design, Garland, Lights, Ornament, OrnamentKind, Silhouette, Stand, Strand, Theme, Topper,
    },
};
use image::{GenericImageView, GrayImage, Pixel, Rgba, RgbaImage, imageops};
use std::{
    cell::OnceCell,
    f32::consts::{PI, TAU},
    sync::OnceLock,
};
mod reward_motion;
pub use reward_motion::{FRAME_MS as REWARD_FRAME_MS, phase as reward_phase};

pub type Color = [u8; 4];

pub struct PositionedSprite {
    pub image: RgbaImage,
    pub x: i32,
    pub y: i32,
}

pub struct TreeArt {
    pub image: RgbaImage,
    pub ornament_mask: Option<GrayImage>,
    pub actor_mask: Option<GrayImage>,
}

pub struct Assets {
    classic: RgbaImage,
    retro: RgbaImage,
    ornaments: [RgbaImage; OrnamentKind::ALL.len()],
    trees: [OnceCell<RgbaImage>; 2],
    squirrels: [OnceCell<RgbaImage>; 4],
    toppers: [OnceCell<RgbaImage>; Topper::ALL.len() - 2],
    stands: [OnceCell<RgbaImage>; 3],
}

fn load_png(bytes: &[u8]) -> image::ImageResult<RgbaImage> {
    image::load_from_memory_with_format(bytes, image::ImageFormat::Png)
        .map(|image| image.into_rgba8())
}

pub fn firefly_sprite() -> &'static RgbaImage {
    static SPRITE: OnceLock<RgbaImage> = OnceLock::new();
    SPRITE.get_or_init(|| {
        load_png(include_bytes!("../assets/squirrel/firefly.png")).expect("embedded firefly")
    })
}

impl Assets {
    pub fn load() -> image::ImageResult<Self> {
        let load = load_png;
        let mut ornaments = [
            load(include_bytes!("../assets/ornaments/ruby.png"))?,
            load(include_bytes!("../assets/ornaments/gold.png"))?,
            load(include_bytes!("../assets/ornaments/ice.png"))?,
            load(include_bytes!("../assets/ornaments/flake.png"))?,
            load(include_bytes!("../assets/ornaments/cane.png"))?,
            load(include_bytes!("../assets/ornaments/wood.png"))?,
            load(include_bytes!("../assets/ornaments/ruby.png"))?,
            load(include_bytes!("../assets/ornaments/glass-cone.png"))?,
            load(include_bytes!("../assets/ornaments/icicle.png"))?,
            load(include_bytes!("../assets/ornaments/cottage.png"))?,
            load(include_bytes!("../assets/ornaments/painted.png"))?,
            load(include_bytes!("../assets/ornaments/cosmonaut.png"))?,
            load(include_bytes!("../assets/ornaments/bird.png"))?,
            load(include_bytes!("../assets/ornaments/squirrel-acorn.png"))?,
            load(include_bytes!("../assets/ornaments/velvet-bow.png"))?,
            load(include_bytes!("../assets/ornaments/milk-glass.png"))?,
            load(include_bytes!("../assets/ornaments/copper-cone.png"))?,
            load(include_bytes!("../assets/ornaments/flamingo.png"))?,
            load(include_bytes!("../assets/ornaments/convertible.png"))?,
            load(include_bytes!("../assets/ornaments/palm.png"))?,
            load(include_bytes!("../assets/ornaments/pearl-shell.png"))?,
            load(include_bytes!("../assets/ornaments/disco-ball.png"))?,
            load(include_bytes!("../assets/ornaments/key-fob.png"))?,
            load(include_bytes!("../assets/ornaments/helicopter.png"))?,
            load(include_bytes!("../assets/ornaments/roller-skate.png"))?,
            load(include_bytes!("../assets/ornaments/cassette.png"))?,
            load(include_bytes!("../assets/ornaments/beach-hotel.png"))?,
            load(include_bytes!("../assets/ornaments/cocktail.png"))?,
            load(include_bytes!("../assets/ornaments/neon-heart.png"))?,
            load(include_bytes!("../assets/ornaments/brass-bell.png"))?,
            load(include_bytes!("../assets/ornaments/crystal-drop.png"))?,
            load(include_bytes!("../assets/ornaments/ribbon-gift.png"))?,
            load(include_bytes!("../assets/ornaments/glass-mushroom.png"))?,
            load(include_bytes!("../assets/ornaments/glass-clock.png"))?,
            load(include_bytes!("../assets/ornaments/felt-mitten.png"))?,
            load(include_bytes!("../assets/ornaments/pearl-drop.png"))?,
            load(include_bytes!("../assets/ornaments/berry-sprig.png"))?,
            load(include_bytes!(
                "../assets/ornaments/squirrel-forest-lantern.png"
            ))?,
            load(include_bytes!(
                "../assets/ornaments/squirrel-snow-globe.png"
            ))?,
        ];
        for ((kind, _), sprite) in OrnamentKind::ALL.into_iter().zip(&mut ornaments) {
            for pixel in sprite.pixels_mut() {
                if pixel[3] < 17 {
                    *pixel = Rgba([0; 4]);
                } else if kind.is_coastal() {
                    let [r, g, b, a] = pixel.0;
                    let light = f32::from(r) * 0.22 + f32::from(g) * 0.69 + f32::from(b) * 0.09;
                    let [r, g, b] = [r, g, b].map(|c| {
                        ((light + (f32::from(c) - light) * 1.18) * 1.05 + 2.0).clamp(0.0, 255.0)
                            as u8
                    });
                    *pixel = Rgba([r, g, b, a]);
                }
            }
        }
        for pixel in ornaments[OrnamentKind::Blush.index()].pixels_mut() {
            let [r, g, b, a] = pixel.0;
            if r.saturating_sub(g) > 38 && g.abs_diff(b) < 34 {
                *pixel = Rgba([
                    (f32::from(r) * 0.62 + 87.0) as u8,
                    (f32::from(g) * 0.42 + f32::from(r) * 0.47 + 33.0) as u8,
                    (f32::from(b) * 0.43 + f32::from(r) * 0.51 + 36.0) as u8,
                    a,
                ]);
            }
        }
        Ok(Self {
            classic: load(include_bytes!("../assets/classic.png"))?,
            retro: load(include_bytes!("../assets/retro.png"))?,
            ornaments,
            trees: Default::default(),
            squirrels: Default::default(),
            toppers: Default::default(),
            stands: Default::default(),
        })
    }

    pub fn ornament_icon(&self, kind: OrnamentKind, theme: Theme, side: u32) -> RgbaImage {
        if theme == Theme::Classic {
            return imageops::resize(
                &self.ornaments[kind.index()],
                side,
                side,
                imageops::FilterType::Triangle,
            );
        }
        if kind.uses_bitmap_in_retro() {
            let sample = imageops::resize(
                &self.ornaments[kind.index()],
                15,
                15,
                imageops::FilterType::Triangle,
            );
            return imageops::resize(&sample, side, side, imageops::FilterType::Nearest);
        }
        let mut sample = RgbaImage::new(228, 228);
        ornament(&mut sample, &Ornament::new(kind, 0.5, 0.5), true);
        let middle = imageops::crop(&mut sample, 104, 104, 20, 20).to_image();
        imageops::resize(&middle, side, side, imageops::FilterType::Nearest)
    }

    pub fn squirrel(
        &self,
        width: u32,
        height: u32,
        pose: crate::squirrel::Pose,
        theme: Theme,
    ) -> PositionedSprite {
        let sprite = self.squirrels[pose.frame].get_or_init(|| {
            let bytes: &[u8] = match pose.frame {
                1 => include_bytes!("../assets/squirrel/leap.png"),
                2 => include_bytes!("../assets/squirrel/run.png"),
                3 => include_bytes!("../assets/squirrel/feed.png"),
                _ => include_bytes!("../assets/squirrel/peek.png"),
            };
            load_png(bytes).expect("embedded squirrel")
        });
        let h = height as f32
            * if matches!(pose.frame, 1 | 2) {
                0.086
            } else {
                0.106
            };
        let w = h * sprite.width() as f32 / sprite.height() as f32;
        let left = pose.foot[0] * width as f32 - w * 0.50;
        let top = pose.foot[1] * height as f32 - h;
        let mut out = PositionedSprite {
            image: RgbaImage::new(w.ceil() as u32 + 1, h.ceil() as u32 + 1),
            x: left.floor() as i32,
            y: top.floor() as i32,
        };
        let x = left - left.floor();
        let y = top - top.floor();
        let unit = if theme == Theme::Retro {
            (h / 10.0).max(1.0)
        } else {
            1.0
        };
        region(&mut out.image, (x, y, x + w, y + h), |px, py| {
            let mut u = (((px - x) / unit).floor() * unit / w).clamp(0.0, 0.9999);
            let v = (((py - y) / unit).floor() * unit / h).clamp(0.0, 0.9999);
            if pose.left {
                u = 0.9999 - u;
            }
            let [r, g, b, a] = sprite
                .get_pixel(
                    (u * sprite.width() as f32) as u32,
                    (v * sprite.height() as f32) as u32,
                )
                .0;
            let fringe = if pose.frame == 0 && v > 0.88 + (u * 9.0).sin() * 0.04 {
                0.0
            } else {
                1.0
            };
            let a = (f32::from(a) * pose.opacity * fringe) as u8;
            (a > 0).then_some([r, g, b, a])
        });
        out
    }

    pub fn compose(&self, width: u32, height: u32, theme: Theme, design: &Design) -> TreeArt {
        self.compose_animated(width, height, theme, design, None)
    }

    pub fn compose_animated(
        &self,
        width: u32,
        height: u32,
        theme: Theme,
        design: &Design,
        motion: Option<usize>,
    ) -> TreeArt {
        self.compose_tree(width, height, theme, design, None, motion)
    }

    pub fn compose_visit(
        &self,
        width: u32,
        height: u32,
        design: &Design,
        patch: Option<long_visits::Patch>,
        fade: u8,
        motion: Option<usize>,
    ) -> TreeArt {
        let decoded = patch.map(|patch| (patch, fade));
        self.compose_tree(width, height, Theme::Classic, design, decoded, motion)
    }

    fn compose_tree(
        &self,
        width: u32,
        height: u32,
        theme: Theme,
        design: &Design,
        visit: Option<(long_visits::Patch, u8)>,
        motion: Option<usize>,
    ) -> TreeArt {
        let mut scene = RgbaImage::new(width, height);
        let retro = theme == Theme::Retro;
        let original = design.silhouette == Silhouette::Spruce;
        let (sprite, span) = match design.silhouette {
            Silhouette::Spruce => (if retro { &self.retro } else { &self.classic }, 1.0),
            Silhouette::Fir => (
                self.trees[0].get_or_init(|| {
                    load_png(include_bytes!("../assets/fir.png")).expect("embedded fir")
                }),
                0.70,
            ),
            Silhouette::Pine => (
                self.trees[1].get_or_init(|| {
                    load_png(include_bytes!("../assets/pine.png")).expect("embedded pine")
                }),
                0.96,
            ),
        };
        let tree_width = (width as f32 * span).round().max(1.0) as u32;
        let tree_y = (height as f32 * 0.064).round() as u32;
        let tree_height = ((height - tree_y) as f32 * if original { 1.0 } else { 0.96 })
            .round()
            .max(1.0) as u32;
        let filter = if retro {
            imageops::FilterType::Nearest
        } else {
            imageops::FilterType::Triangle
        };
        let pixel_tree;
        let sprite = if retro && !original {
            pixel_tree = imageops::resize(
                sprite,
                (span * 65.0) as u32,
                76,
                imageops::FilterType::Triangle,
            );
            &pixel_tree
        } else {
            sprite
        };
        let mut tree = imageops::resize(sprite, tree_width, tree_height, filter);
        if design.dim_needles {
            for pixel in tree.pixels_mut() {
                *pixel = dim_needles(*pixel);
            }
        }
        let tree_x = (width - tree_width) / 2;
        let custom_stand = matches!(design.stand, Stand::Basket | Stand::Burlap | Stand::ArtDeco);
        if original && custom_stand {
            for y in tree.height() * 93 / 100..tree.height() {
                for x in tree.width() * 35 / 100..tree.width() * 65 / 100 {
                    tree.put_pixel(x, y, Rgba([0; 4]));
                }
            }
        }
        imageops::replace(&mut scene, &tree, i64::from(tree_x), i64::from(tree_y));
        let visit_mask = visit
            .map(|(patch, fade)| blend_visit_crown(&mut scene, patch, fade, design.dim_needles));
        if custom_stand {
            self.paint_stand(&mut scene, design.stand, retro);
        } else if !original {
            paint_cross(&mut scene);
        }
        if design.presents {
            paint_presents(&mut scene);
        }
        // Keep exact ornament coverage for the garland passes. Transparent holes
        // remain open, while even partially transparent ornament pixels block the lights.
        let ornament_mask = (!design.ornaments.is_empty()).then(|| {
            let mut foreground = RgbaImage::new(width, height);
            for item in &design.ornaments {
                let detailed_sprite = item.kind.uses_bitmap_in_retro();
                if retro && !detailed_sprite {
                    ornament(&mut foreground, item, true);
                } else {
                    let center = (item.x * width as f32, item.y * height as f32);
                    let side = (height as f32 * 0.068 * f32::from(item.size) / 100.0).max(4.0);
                    let side = side * if detailed_sprite { 1.24 } else { 1.0 };
                    if let Some(frame) =
                        motion.and_then(|phase| reward_motion::ornament(item.kind, phase))
                    {
                        paint_ornament(&mut foreground, &*frame, center, side, item.angle, retro);
                    } else {
                        paint_ornament(
                            &mut foreground,
                            &self.ornaments[item.kind.index()],
                            center,
                            side,
                            item.angle,
                            retro,
                        );
                    }
                }
                if item.behind && item.y > 0.20 {
                    // Restore a small irregular fringe of the source needles above the ornament.
                    let (x, y) = (item.x * width as f32, item.y * height as f32);
                    let radius = (height as f32 * 0.034 * f32::from(item.size) / 100.0).max(2.0);
                    let fringe = ((item.y * 21.0).sin() * 0.25 + 0.33) * radius;
                    region(
                        &mut foreground,
                        (x - radius, y - radius, x + radius, y - fringe),
                        |px, py| {
                            let point = ((px - x) * 2.1).sin() * radius * 0.16;
                            if py > y - fringe + point || py < tree_y as f32 {
                                return None;
                            }
                            let original = if visit_mask.is_some() {
                                scene.get_pixel_checked(px as u32, py as u32)?
                            } else {
                                tree.get_pixel_checked(
                                    (px as u32).checked_sub(tree_x)?,
                                    (py as u32).checked_sub(tree_y)?,
                                )?
                            };
                            (original[3] > 120 && original[1] > 42).then_some(original.0)
                        },
                    );
                }
            }
            let mask =
                GrayImage::from_fn(width, height, |x, y| image::Luma([foreground[(x, y)][3]]));
            if let Some(visit_mask) = &visit_mask {
                for (pixel, actor) in foreground.pixels_mut().zip(visit_mask.pixels()) {
                    pixel[3] = scale_alpha(pixel[3], 255 - actor[0]);
                }
            }
            imageops::overlay(&mut scene, &foreground, 0, 0);
            mask
        });
        let ornament_mask = match (ornament_mask, visit_mask.as_ref()) {
            (Some(mut ornaments), Some(actor)) => {
                for (coverage, body) in ornaments.pixels_mut().zip(actor.pixels()) {
                    coverage[0] = coverage[0].max(body[0]);
                }
                Some(ornaments)
            }
            (ornaments, actor) => ornaments.or_else(|| actor.cloned()),
        };
        if design.brightness > 0 {
            let mut canvas = GarlandCanvas {
                image: &mut scene,
                ornament_mask: ornament_mask.as_ref(),
            };
            let mut wire = |a: [f32; 2], b: [f32; 2]| {
                line_points(
                    (a[0] * width as f32, a[1] * height as f32),
                    (b[0] * width as f32, b[1] * height as f32),
                    |point| canvas.circle(point, 0.375, [99, 82, 49, 175]),
                );
            };
            if design.strands.is_empty() {
                for row in DEFAULT_ROWS {
                    for step in 0..24 {
                        let a = strand_point(design.silhouette, row, step as f32 / 24.0);
                        let b = strand_point(design.silhouette, row, (step + 1) as f32 / 24.0);
                        wire([a.0, a.1], [b.0, b.1]);
                    }
                }
            } else {
                for strand in &design.strands {
                    for pair in strand.points.windows(2) {
                        wire(pair[0], pair[1]);
                    }
                }
            }
        }
        let [x, y] = design.topper_center();
        let center = (width as f32 * x, height as f32 * y);
        self.paint_topper(
            &mut scene,
            center,
            design.topper,
            retro,
            visit_mask.as_ref(),
            motion,
        );
        TreeArt {
            image: scene,
            ornament_mask,
            actor_mask: visit_mask,
        }
    }

    fn paint_stand(&self, image: &mut RgbaImage, stand: Stand, retro: bool) {
        let (index, bytes, span) = match stand {
            Stand::Basket => (0, &include_bytes!("../assets/stand-wicker.png")[..], 0.30),
            Stand::Burlap => (1, &include_bytes!("../assets/stand-linen.png")[..], 0.24),
            Stand::ArtDeco => (2, &include_bytes!("../assets/stand-ceramic.png")[..], 0.39),
            _ => return,
        };
        let sprite = self.stands[index].get_or_init(|| load_png(bytes).expect("embedded stand"));
        let width = (image.width() as f32 * span).round().max(1.0) as u32;
        let height = (width as f32 * sprite.height() as f32 / sprite.width() as f32)
            .round()
            .max(1.0) as u32;
        let stand = if retro && width > 33 {
            let sample_height = (height * 33 / width).max(1);
            let sample =
                imageops::resize(sprite, 33, sample_height, imageops::FilterType::Triangle);
            imageops::resize(&sample, width, height, imageops::FilterType::Nearest)
        } else {
            imageops::resize(sprite, width, height, imageops::FilterType::Triangle)
        };
        let x = (i64::from(image.width()) - i64::from(width)) / 2;
        let y = i64::from(image.height()) - i64::from(height) - 1;
        imageops::overlay(image, &stand, x, y);
    }

    fn paint_topper(
        &self,
        image: &mut RgbaImage,
        (x, y): (f32, f32),
        topper: Topper,
        retro: bool,
        actor_mask: Option<&GrayImage>,
        motion: Option<usize>,
    ) {
        let (slot, png): (usize, &[u8]) = match topper {
            Topper::Star | Topper::PolarStar => (0, include_bytes!("../assets/toppers/star.png")),
            Topper::Snowflake => (1, include_bytes!("../assets/toppers/snowflake.png")),
            Topper::Finial => (2, include_bytes!("../assets/toppers/finial.png")),
            Topper::Bow => (3, include_bytes!("../assets/toppers/bow.png")),
            Topper::Moon => (4, include_bytes!("../assets/toppers/moon.png")),
            Topper::GasSign => (5, include_bytes!("../assets/toppers/gas.png")),
            Topper::NeonSix => (6, include_bytes!("../assets/toppers/neon-six.png")),
            Topper::None => return,
        };
        let sprite = self.toppers[slot].get_or_init(|| load_png(png).expect("embedded topper"));
        let ratio = if topper == Topper::NeonSix {
            0.130
        } else {
            0.114
        };
        let side = (image.height() as f32 * ratio).round().max(1.0) as u32;
        let edge = if retro { side.min(16) } else { side };
        let mut tile = if let (Topper::PolarStar, Some(phase)) = (topper, motion) {
            let frame = reward_motion::frame(reward_motion::Clip::PolarStar, phase);
            imageops::resize(&*frame, edge, edge, imageops::FilterType::Triangle)
        } else {
            imageops::resize(sprite, edge, edge, imageops::FilterType::Triangle)
        };
        if edge != side {
            tile = imageops::resize(&tile, side, side, imageops::FilterType::Nearest);
        }
        if topper == Topper::GasSign {
            paint_gas_symbol(&mut tile);
        }
        let half = side as f32 / 2.0;
        let left = (x - half).round() as i64;
        let top = (y - half).round() as i64;
        if let Some(mask) = actor_mask {
            for (x, y, pixel) in tile.enumerate_pixels_mut() {
                if let Some(coverage) = mask
                    .get_pixel_checked((left + i64::from(x)) as u32, (top + i64::from(y)) as u32)
                {
                    pixel[3] = scale_alpha(pixel[3], 255 - coverage[0]);
                }
            }
        }
        imageops::overlay(image, &tile, left, top);
    }
}

fn dim_needles(pixel: Rgba<u8>) -> Rgba<u8> {
    let [r, g, b, a] = pixel.0;
    let light = (u32::from(r) * 54 + u32::from(g) * 180 + u32::from(b) * 22) / 256;
    Rgba([
        ((u32::from(r) * 57 + light * 13) / 100) as u8,
        ((u32::from(g) * 62 + light * 16) / 100) as u8,
        ((u32::from(b) * 67 + light * 16) / 100) as u8,
        a,
    ])
}

fn scale_alpha(value: u8, weight: u8) -> u8 {
    ((u16::from(value) * u16::from(weight) + 127) / 255) as u8
}

fn crossfade_pixel(base: Rgba<u8>, video: Rgba<u8>, weight: u8) -> Rgba<u8> {
    if weight == 255 {
        return video;
    }
    if weight == 0 {
        return base;
    }
    let base_weight = u32::from(base[3]) * u32::from(255 - weight);
    let video_weight = u32::from(video[3]) * u32::from(weight);
    let alpha = base_weight + video_weight;
    if alpha == 0 {
        return Rgba([0; 4]);
    }
    let mix = |i| {
        ((u32::from(base[i]) * base_weight + u32::from(video[i]) * video_weight + alpha / 2)
            / alpha) as u8
    };
    Rgba([mix(0), mix(1), mix(2), ((alpha + 127) / 255) as u8])
}

fn blend_visit_crown(
    scene: &mut RgbaImage,
    patch: long_visits::Patch,
    fade: u8,
    dim: bool,
) -> GrayImage {
    let (width, height) = scene.dimensions();
    let (x, y) = patch.origin;
    let (left, top, right, bottom) = (
        scale_patch_edge(x, width, long_visits::PATCH_CANVAS_WIDTH),
        scale_patch_edge(y, height, long_visits::PATCH_CANVAS_HEIGHT),
        scale_patch_edge(
            x + patch.tree.width(),
            width,
            long_visits::PATCH_CANVAS_WIDTH,
        ),
        scale_patch_edge(
            y + patch.tree.height(),
            height,
            long_visits::PATCH_CANVAS_HEIGHT,
        ),
    );
    let (patch_w, patch_h) = (right - left, bottom - top);
    let mut cover = GrayImage::new(width, height);
    if patch_w == 0 || patch_h == 0 {
        return cover;
    }
    let filter = imageops::FilterType::Triangle;
    let tree = imageops::resize(&patch.tree, patch_w, patch_h, filter);
    let mask = imageops::resize(&patch.mask, patch_w, patch_h, filter);
    let blend = imageops::resize(&patch.blend, patch_w, patch_h, filter);
    for ((x, y, video), (coverage, blend_weight)) in tree
        .enumerate_pixels()
        .zip(mask.pixels().zip(blend.pixels()))
    {
        let weight = scale_alpha(blend_weight[0], fade);
        if weight == 0 {
            continue;
        }
        let at = (left + x, top + y);
        let video = if dim {
            crossfade_pixel(dim_needles(*video), *video, coverage[0])
        } else {
            *video
        };
        cover[at][0] = scale_alpha(coverage[0], fade);
        scene[at] = crossfade_pixel(scene[at], video, weight);
    }
    cover
}

fn scale_patch_edge(edge: u32, length: u32, source: u32) -> u32 {
    (edge * length + source / 2) / source
}

pub fn squirrel_bubble(
    layout: crate::squirrel::BubbleLayout,
    title: &str,
    hungry: bool,
) -> RgbaImage {
    use crate::platform::{fit_font_size, text};
    use windows_sys::Win32::Foundation::RECT;

    let width = layout.width;
    let height = layout.height;
    let mut image = RgbaImage::new(width as u32, height as u32);
    let body_top = if layout.below { layout.tail_height } else { 0 };
    let body_bottom = body_top + height - layout.tail_height;
    let radius = (layout.padding as f32 * 1.1)
        .min((body_bottom - body_top) as f32 / 2.0)
        .min(width as f32 / 2.0);
    let stroke = (layout.padding as f32 / 8.0).max(1.0);
    let gold = [158, 108, 57, 252];
    let cream = [255, 241, 204, 252];
    region(
        &mut image,
        (0.0, body_top as f32, width as f32, body_bottom as f32),
        |x, y| {
            let left = (radius - x).max(x - (width as f32 - 1.0 - radius)).max(0.0);
            let top = (body_top as f32 + radius - y)
                .max(y - (body_bottom as f32 - 1.0 - radius))
                .max(0.0);
            let distance = (left * left + top * top).sqrt();
            if distance > radius {
                None
            } else if distance > radius - stroke
                || x < stroke
                || x >= width as f32 - stroke
                || y < body_top as f32 + stroke
                || y >= body_bottom as f32 - stroke
            {
                Some(gold)
            } else {
                Some(cream)
            }
        },
    );
    let tail = layout.tail;
    let tail_height = layout.tail_height;
    let (tail_top, tail_bottom) = if layout.below {
        (0, body_top + stroke.ceil() as i32 + 1)
    } else {
        (body_bottom - stroke.ceil() as i32 - 1, height)
    };
    region(
        &mut image,
        (
            (tail - tail_height) as f32,
            tail_top as f32,
            (tail + tail_height + 1) as f32,
            tail_bottom as f32,
        ),
        |x, y| {
            let span = if layout.below {
                y + 1.0
            } else {
                height as f32 - y
            } * 0.72;
            let distance = (x - tail as f32).abs();
            (distance <= span).then_some(if distance > span - stroke {
                gold
            } else {
                cream
            })
        },
    );

    let padding_x = layout.padding.min(width / 4);
    let padding_y = layout.padding.min((body_bottom - body_top) / 6);
    let rows = title.lines().count().max(1) as i32;
    let hint_height = if hungry {
        (layout.hint_size * 6 / 5).min((body_bottom - body_top) / 3)
    } else {
        0
    };
    let gap = if hungry { padding_y / 3 } else { 0 };
    let row_height = (body_bottom - body_top - padding_y * 2 - gap - hint_height) / rows;
    let bounds = RECT {
        left: padding_x,
        top: body_top + padding_y,
        right: width - padding_x,
        bottom: body_top + padding_y + row_height,
    };
    let font = "Segoe UI";
    let size = title
        .lines()
        .map(|line| fit_font_size(line, bounds, font, layout.title_size, true))
        .min()
        .unwrap_or(layout.title_size);
    for (index, line) in title.lines().enumerate() {
        let offset = index as i32 * row_height;
        let row = RECT {
            top: bounds.top + offset,
            bottom: bounds.bottom + offset,
            ..bounds
        };
        text(&mut image, line, row, font, size, [57, 34, 21, 255], true);
    }
    if hungry {
        let caption = "Нажми на белочку";
        let hint = RECT {
            top: body_bottom - padding_y - hint_height,
            bottom: body_bottom - padding_y,
            ..bounds
        };
        text(
            &mut image,
            caption,
            hint,
            font,
            fit_font_size(caption, hint, font, layout.hint_size, false),
            [105, 68, 36, 255],
            false,
        );
    }
    image
}

fn paint_ornament(
    image: &mut RgbaImage,
    sprite: &impl GenericImageView<Pixel = Rgba<u8>>,
    (x, y): (f32, f32),
    side: f32,
    angle: f32,
    retro: bool,
) {
    let edge = if retro {
        (side / 3.0).ceil() as u32
    } else {
        side.ceil() as u32
    };
    let tile = imageops::resize(sprite, edge, edge, imageops::FilterType::Triangle);
    let scale = side / edge as f32;
    let center = side / 2.0;
    let radius = center * 1.42;
    let (sin, cos) = angle.to_radians().sin_cos();
    region(
        image,
        (x - radius, y - radius, x + radius, y + radius),
        |px, py| {
            let (dx, dy) = (px - x, py - y);
            let u = dx * cos + dy * sin + center;
            let v = -dx * sin + dy * cos + center;
            if u < 0.0 || v < 0.0 {
                return None;
            }
            tile.get_pixel_checked((u / scale) as u32, (v / scale) as u32)
                .map(|pixel| pixel.0)
        },
    );
}

fn paint_gas_symbol(image: &mut RgbaImage) {
    let side = image.width() as f32;
    let (x, y, r) = (side * 0.50, side * 0.64, side * 0.43);
    let ink = [24, 22, 18, 255];
    region(
        image,
        (x - r * 0.56, y - r * 0.43, x + r * 0.56, y + r * 0.26),
        |px, py| {
            let u = (px - x) / r;
            let v = (py - y) / r;
            let valve = ((u / 0.30).powi(2) + (v / 0.22).powi(2)).sqrt();
            let pipe = v.abs() < 0.085 && (0.25..0.55).contains(&u.abs());
            let flange = v.abs() < 0.14 && (0.35..0.44).contains(&u.abs());
            let tap = (u.abs() < 0.041 && (-0.40..-0.19).contains(&v))
                || (u.abs() < 0.15 && (-0.41..-0.35).contains(&v));
            let valve_rim = (0.81..=1.14).contains(&valve);
            ((pipe && valve > 0.80) || flange || tap || valve_rim).then_some(ink)
        },
    );
    if r >= 21.0 {
        const LETTERING: [&[u8; 11]; 5] = [
            b"###..#..##.",
            b"#...#.#...#",
            b"#...###..#.",
            b"#...#.#...#",
            b"#...#.#.##.",
        ];
        let step = (r / 25.0).floor().max(1.0) as i32;
        let left = (x - 5.5 * step as f32).round() as i32;
        let top = (y - 2.5 * step as f32).round() as i32;
        for (row, line) in LETTERING.into_iter().enumerate() {
            for (col, &mark) in line.iter().enumerate() {
                if mark == b'#' {
                    fill(
                        image,
                        left + col as i32 * step,
                        top + row as i32 * step,
                        step,
                        step,
                        ink,
                    );
                }
            }
        }
    }
}

pub fn fill(image: &mut RgbaImage, x: i32, y: i32, width: i32, height: i32, color: Color) {
    region(
        image,
        (x as f32, y as f32, (x + width) as f32, (y + height) as f32),
        |_, _| Some(color),
    );
}

pub fn region(
    image: &mut RgbaImage,
    bounds: (f32, f32, f32, f32),
    mut shade: impl FnMut(f32, f32) -> Option<Color>,
) {
    let (left, top, right, bottom) = bounds;
    let (width, height) = image.dimensions();
    for y in (top.floor() as u32)..(bottom.ceil() as u32).min(height) {
        for x in (left.floor() as u32)..(right.ceil() as u32).min(width) {
            if let Some(color) = shade(x as f32, y as f32) {
                image.get_pixel_mut(x, y).blend(&Rgba(color));
            }
        }
    }
}

fn circle(image: &mut RgbaImage, center: (f32, f32), radius: f32, color: Color) {
    let (x, y) = center;
    region(
        image,
        (x - radius, y - radius, x + radius, y + radius),
        circle_shade(center, radius, color),
    );
}

fn circle_shade(
    (x, y): (f32, f32),
    radius: f32,
    color: Color,
) -> impl FnMut(f32, f32) -> Option<Color> {
    move |px, py| {
        let (dx, dy) = (px - x, py - y);
        let distance = (dx * dx + dy * dy).sqrt();
        let alpha = ((radius - distance + 0.5).clamp(0.0, 1.0) * color[3] as f32) as u8;
        (alpha > 0).then_some([color[0], color[1], color[2], alpha])
    }
}

fn line(image: &mut RgbaImage, a: (f32, f32), b: (f32, f32), width: f32, color: Color) {
    line_points(a, b, |point| circle(image, point, width / 2.0, color));
}

fn line_points(a: (f32, f32), b: (f32, f32), mut paint: impl FnMut((f32, f32))) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length = dx.hypot(dy);
    let steps = length.ceil().max(1.0) as u32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        paint((a.0 + dx * t, a.1 + dy * t));
    }
}

fn paint_cross(image: &mut RgbaImage) {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let x = w * 0.5;
    for dx in [-0.13, 0.13] {
        line(
            image,
            (x, h * 0.961),
            (x + w * dx, h * 0.985),
            h * 0.016,
            [103, 63, 39, 255],
        );
        line(
            image,
            (x, h * 0.955),
            (x + w * dx, h * 0.978),
            h * 0.004,
            [178, 120, 71, 255],
        );
    }
}

fn paint_presents(image: &mut RgbaImage) {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let gifts = [
        (0.165, 0.139, 0.079, 0.997, [143, 38, 53], [239, 185, 99]),
        (0.094, 0.085, 0.052, 0.999, [163, 106, 43], [246, 220, 168]),
        (0.831, 0.134, 0.082, 0.998, [41, 98, 104], [223, 194, 118]),
        (0.904, 0.077, 0.054, 0.999, [156, 58, 68], [245, 196, 113]),
    ];
    for (cx, span, tall, foot, color, ribbon) in gifts {
        let (x, y, rw, rh) = (w * cx, h * (foot - tall), w * span, h * tall);
        let left = x - rw * 0.5;
        region(image, (left, y, left + rw, y + rh), |px, py| {
            let u = (px - left) / rw;
            let v = (py - y) / rh;
            let tied = (u - 0.43).abs() < 0.073 || (v - 0.39).abs() < 0.083;
            let shade = if u > 0.76 {
                0.70
            } else if v < 0.14 {
                1.18
            } else {
                0.95
            };
            let [r, g, b] =
                if tied { ribbon } else { color }.map(|c| (c as f32 * shade).min(255.0) as u8);
            Some([r, g, b, 255])
        });
        let knot = (x - rw * 0.07, y);
        let color = [ribbon[0], ribbon[1], ribbon[2], 255];
        for dx in [-0.25, 0.25] {
            let bend = (knot.0 + rw * dx, y - rh * 0.21);
            line(image, knot, bend, rh * 0.065, color);
            line(image, bend, (bend.0, y), rh * 0.065, color);
        }
    }
}

fn star(image: &mut RgbaImage, center: (f32, f32), radius: f32, color: Color, retro: bool) {
    let (x, y) = center;
    let points: [(f32, f32); 10] = std::array::from_fn(|i| {
        let angle = i as f32 * PI / 5.0 - PI / 2.0;
        let r = if i % 2 == 0 { radius } else { radius * 0.47 };
        (x + angle.cos() * r, y + angle.sin() * r)
    });
    region(
        image,
        (x - radius, y - radius, x + radius, y + radius),
        |px, py| {
            let scale = if retro { (radius / 4.0).max(1.0) } else { 1.0 };
            let (px, py) = ((px / scale).floor() * scale, (py / scale).floor() * scale);
            let mut filled = false;
            for i in 0..10 {
                let a = points[i];
                let b = points[(i + 1) % 10];
                if (a.1 > py) != (b.1 > py) && px < (b.0 - a.0) * (py - a.1) / (b.1 - a.1) + a.0 {
                    filled = !filled;
                }
            }
            if !filled {
                return None;
            }
            let light = ((px - x).atan2(py - y) / TAU * 10.0).floor() as i32;
            let tone = if light % 2 == 0 { 1.0 } else { 0.72 };
            Some([
                (color[0] as f32 * tone) as u8,
                (color[1] as f32 * tone) as u8,
                (color[2] as f32 * tone) as u8,
                color[3],
            ])
        },
    );
    if !retro {
        circle(
            image,
            (x - radius * 0.14, y - radius * 0.20),
            radius * 0.12,
            [255, 245, 158, 245],
        );
    }
}

fn snowflake(
    image: &mut RgbaImage,
    center: (f32, f32),
    radius: f32,
    angle: f32,
    color: Color,
    retro: bool,
) {
    let (x, y) = center;
    let width = (radius * if retro { 0.27 } else { 0.17 }).max(0.95);
    for i in 0..6 {
        let a = i as f32 * TAU / 6.0 + angle;
        let point = |r: f32, a: f32| (x + a.cos() * r, y + a.sin() * r);
        line(image, center, point(radius, a), width, color);
        let joint = point(radius * 0.61, a);
        line(image, joint, point(radius * 0.88, a - 0.3), width, color);
        line(image, joint, point(radius * 0.88, a + 0.3), width, color);
    }
    circle(image, center, width, color);
}

pub fn ornament(image: &mut RgbaImage, item: &Ornament, retro: bool) {
    let (x, y) = (
        item.x * image.width() as f32,
        item.y * image.height() as f32,
    );
    let r = (image.height() as f32 * 0.024 * f32::from(item.size) / 100.0).max(2.0);
    let angle = item.angle.to_radians();
    if item.kind == OrnamentKind::Snowflake {
        snowflake(image, (x, y), r * 1.23, angle, [225, 252, 255, 252], retro);
        return;
    }
    if item.kind == OrnamentKind::Wood {
        star(image, (x, y), r * 1.16, [220, 169, 119, 255], retro);
        return;
    }
    let color: [u8; 3] = match item.kind {
        OrnamentKind::Ruby => [203, 24, 48],
        OrnamentKind::Gold => [229, 153, 41],
        OrnamentKind::Ice => [82, 162, 218],
        OrnamentKind::Blush => [222, 134, 155],
        _ => [0; 3],
    };
    let pixel = if retro { (r / 2.7).max(1.0) } else { 1.0 };
    region(
        image,
        (x - r * 1.65, y - r * 1.8, x + r * 1.65, y + r * 1.8),
        |px, py| {
            let dx = (((px - x) / pixel).floor() * pixel) / r;
            let dy = (((py - y) / pixel).floor() * pixel) / r;
            let u = dx * angle.cos() + dy * angle.sin();
            let v = -dx * angle.sin() + dy * angle.cos();
            if item.kind == OrnamentKind::Cane {
                let hook = (u - 0.02).hypot(v + 0.54);
                let stem = (u + 0.49).abs() < 0.21 && (-0.55..1.05).contains(&v);
                let curved_tip = (hook - 0.5).abs() < 0.21 && v < -0.45;
                return (stem || curved_tip).then_some(
                    if ((u + v) * 4.0).floor() as i32 % 2 == 0 {
                        [255, 229, 207, 255]
                    } else {
                        [193, 37, 56, 255]
                    },
                );
            }
            if u.abs() < 0.27 && (-1.37..-0.84).contains(&v) {
                return Some([223, 170, 90, 255]);
            }
            let distance = u.hypot(v);
            if distance > 1.04 {
                return None;
            }
            let highlight = (1.0 - (u + 0.34).hypot(v + 0.42) * 1.8).max(0.0).powi(2);
            let reflection = (1.0 - (u - 0.56).hypot(v - 0.47) * 2.0).max(0.0) * 0.28;
            let light = (0.93 - distance * 0.27 - (u + v) * 0.13).max(0.32);
            let alpha = if retro {
                255
            } else {
                ((1.04 - distance) * r * 255.0).clamp(0.0, 255.0) as u8
            };
            let channel = |i| {
                (f32::from(color[i]) * light + 248.0 * (highlight + reflection)).clamp(0.0, 255.0)
                    as u8
            };
            Some([channel(0), channel(1), channel(2), alpha])
        },
    );
}

const DEFAULT_ROWS: [f32; 4] = [0.29, 0.44, 0.59, 0.74];

fn strand_point(silhouette: Silhouette, y: f32, t: f32) -> (f32, f32) {
    let width = y * 0.86 * silhouette.branch_width();
    (
        0.5 + (t - 0.5) * width,
        y + (1.0 - (t * 2.0 - 1.0).powi(2)) * 0.046,
    )
}

fn sample_lamps(strand: &Strand, mut lamp: impl FnMut(f32, f32, f32)) {
    let count = usize::from(strand.density);
    let length =
        |a: [f32; 2], b: [f32; 2]| ((b[0] - a[0]) * crate::model::TREE_RATIO).hypot(b[1] - a[1]);
    let total: f32 = strand
        .points
        .windows(2)
        .map(|pair| length(pair[0], pair[1]))
        .sum();
    if total <= f32::EPSILON {
        return;
    }
    let step = total / (count - 1) as f32;
    let mut travelled = 0.0;
    let mut index = 0;
    for pair in strand.points.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let segment = length(a, b);
        if segment <= f32::EPSILON {
            continue;
        }
        while index < count && index as f32 * step <= travelled + segment + 0.00001 {
            let t = ((index as f32 * step - travelled) / segment).clamp(0.0, 1.0);
            lamp(
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                index as f32 / (count - 1) as f32,
            );
            index += 1;
        }
        travelled += segment;
    }
}

#[cfg(test)]
#[test]
fn custom_lamps_follow_distance_across_segments_and_keep_both_ends() {
    let strand = Strand {
        points: vec![[0.2, 0.2], [0.2, 0.2], [0.2, 0.4], [0.2, 0.8]],
        density: 4,
        ..Strand::default()
    };
    let mut lamps = Vec::new();
    sample_lamps(&strand, |x, y, _| lamps.push([x, y]));
    assert_eq!(lamps.len(), 4);
    for (i, [x, y]) in lamps.into_iter().enumerate() {
        assert_eq!(x, 0.2);
        assert!((y - 0.2 * (i + 1) as f32).abs() < 0.0001);
    }
}

#[test]
fn garland_leaves_the_ornament_in_front_in_both_themes() {
    let assets = Assets::load().expect("embedded assets");
    let design = Design {
        ornaments: vec![Ornament::new(OrnamentKind::Ruby, 0.5, 0.5)],
        strands: vec![Strand {
            points: vec![[0.5, 0.5], [0.75, 0.5]],
            density: 2,
            ..Strand::default()
        }],
        brightness: 100,
        glow: 100,
        ..Design::default()
    };

    for theme in [Theme::Classic, Theme::Retro] {
        let base = assets.compose(200, 200, theme, &design);
        let without_wire = assets.compose(
            200,
            200,
            theme,
            &Design {
                brightness: 0,
                ..design.clone()
            },
        );
        let mask = base.ornament_mask.as_ref().expect("ornament coverage");
        let mut lit = base.image.clone();
        glow(&mut lit, Some(mask), &design, theme, None, 0, false);

        assert!(mask[(100, 100)][0] > 0);
        for (x, y, coverage) in mask.enumerate_pixels() {
            if coverage[0] > 0 {
                assert_eq!(
                    lit[(x, y)],
                    without_wire.image[(x, y)],
                    "{theme:?} at {x},{y}"
                );
            }
        }
        assert_ne!(
            base.image[(125, 100)],
            without_wire.image[(125, 100)],
            "{theme:?}"
        );
        assert_ne!(lit[(150, 100)], base.image[(150, 100)], "{theme:?}");
        if theme == Theme::Classic {
            // Outside the second bulb's core, its halo is visible too.
            assert_ne!(lit[(154, 100)], base.image[(154, 100)]);
        }
    }
}

pub fn glow(
    image: &mut RgbaImage,
    ornament_mask: Option<&GrayImage>,
    design: &Design,
    theme: Theme,
    time: Option<f32>,
    december: u32,
    highlight: bool,
) {
    let (width, height) = (image.width() as f32, image.height() as f32);
    let retro = theme == Theme::Retro;
    let resized_mask;
    let ornament_mask = if let Some(mask) = ornament_mask
        && mask.dimensions() != image.dimensions()
    {
        let filter = if retro {
            imageops::FilterType::Nearest
        } else {
            imageops::FilterType::Triangle
        };
        resized_mask = imageops::resize(mask, image.width(), image.height(), filter);
        Some(&resized_mask)
    } else {
        ornament_mask
    };
    let mut canvas = GarlandCanvas {
        image,
        ornament_mask,
    };
    let level = (design.brightness as f32 / 100.0 * if highlight { 1.35 } else { 1.0 }).min(1.0);
    let radius = (height * 0.014).max(1.6);
    let halo = f32::from(design.glow) / 100.0;
    let time = time.map(|elapsed| elapsed * f32::from(design.speed) / 100.0);
    let mode = design.effective_mode();
    let palette = [
        [255, 191, 75],
        [250, 83, 104],
        [123, 226, 149],
        [95, 187, 255],
    ];
    if level > 0.0 {
        let mut i = 0;
        let mut lamp = |x: f32, y: f32, t: f32, lights: Lights, mode: Garland| {
            let color = match lights {
                Lights::Warm => palette[0],
                Lights::Ice => [148, 219, 255],
                Lights::Multicolor => palette[i % palette.len()],
                Lights::Custom => design.custom_light,
                Lights::Coastal => {
                    let colors = [[255, 123, 148], [255, 82, 176], [84, 232, 220]];
                    let shift = if mode == Garland::Steady {
                        0.0
                    } else {
                        time.unwrap_or(0.0) * 0.36
                    };
                    let lane = (i as f32 * 0.63 + shift).rem_euclid(colors.len() as f32);
                    let index = lane as usize;
                    let t = lane.fract();
                    let mix = t * t * (3.0 - 2.0 * t);
                    std::array::from_fn(|channel| {
                        let start = colors[index][channel] as f32;
                        let end = colors[(index + 1) % colors.len()][channel] as f32;
                        (start + (end - start) * mix).round() as u8
                    })
                }
            };
            let wave = |phase: f32| 0.5 + phase.sin() * 0.5;
            let (color, pulse) = match (mode, time) {
                _ if highlight => (color, 1.0),
                (Garland::Fireflies, time) => firefly_lamp(color, t, y, time.unwrap_or_default()),
                (Garland::Breathe, Some(time)) => (color, 0.38 + wave(time * 1.65) * 0.62),
                (Garland::Shimmer, Some(time)) => {
                    (color, 0.37 + wave(time * 2.2 + y * 18.0 + t * 5.0) * 0.63)
                }
                (Garland::Wave, Some(time)) => (
                    color,
                    0.27 + wave(time * 3.25 + y * 18.0 - t * 2.3).powi(3) * 0.73,
                ),
                (Garland::Sparkle, Some(time)) => (
                    color,
                    0.58 + wave(time * 1.28 + i as f32 * 2.3999).powi(12) * 0.42,
                ),
                _ => (color, 1.0),
            };
            canvas.lamp(
                (x * width, y * height),
                radius,
                color,
                level * pulse,
                retro,
                halo,
            );
            if mode == Garland::Fireflies && !retro && !highlight && pulse > 0.48 {
                canvas.firefly(
                    (x * width, y * height),
                    radius,
                    level * ((pulse - 0.48) / 0.52),
                    reward_phase(time.unwrap_or_default()),
                );
            }
            i += 1;
        };
        if design.strands.is_empty() {
            for (index, y) in DEFAULT_ROWS.into_iter().enumerate() {
                let count = 5 + index * 2;
                for index in 0..count {
                    let t = index as f32 / (count - 1) as f32;
                    let (x, y) = strand_point(design.silhouette, y, t);
                    lamp(x, y, t, design.lights, mode);
                }
            }
        } else {
            for strand in &design.strands {
                let lights = strand.lights.unwrap_or(design.lights);
                let mode = strand.mode.unwrap_or(mode);
                sample_lamps(strand, |x, y, t| lamp(x, y, t, lights, mode));
            }
        }
    }
    if design.december_lights && december > 0 {
        for index in 0..december.min(31) {
            let along = 0.08 + (index as f32 / 30.0) * 0.84;
            let (x, y) = strand_point(design.silhouette, 0.805, along);
            canvas.lamp(
                (x * width, y * height),
                radius * 0.63,
                [255, 216, 136],
                0.83,
                retro,
                halo,
            );
        }
    }
}

fn firefly_lamp(base: [u8; 3], along: f32, row: f32, time: f32) -> ([u8; 3], f32) {
    let envelope = |head: f32| {
        let distance = ((along - head + 0.5_f32).rem_euclid(1.0) - 0.5).abs();
        (1.0 - distance / 0.19).max(0.0).powi(2)
    };
    let amber = envelope(time * 0.19 + row * 0.9);
    let jade = envelope(0.61 - time * 0.13 + row * 0.42);
    let (hue, strength): ([u8; 3], f32) = if amber >= jade {
        ([255, 215, 120], amber)
    } else {
        ([171, 252, 157], jade)
    };
    let color = std::array::from_fn(|channel| {
        let start = f32::from(base[channel]);
        (start + (f32::from(hue[channel]) - start) * strength * 0.75).round() as u8
    });
    (color, 0.18 + strength * 0.82)
}

#[test]
fn fireflies_move_in_opposite_directions_and_leave_a_dim_background() {
    let base = [180, 191, 170];
    let row = 0.50;
    let (amber, early_amber) = firefly_lamp(base, 0.45, row, 0.0);
    let (jade, early_jade) = firefly_lamp(base, 0.82, row, 0.0);
    assert!(early_amber > 0.95 && early_jade > 0.95);
    assert!(amber[0] > amber[1] && jade[1] > jade[0]);
    assert!(firefly_lamp(base, 0.15, row, 0.0).1 < 0.25);
    assert!(firefly_lamp(base, 0.45, row, 1.0).1 < 0.35);
    assert!(firefly_lamp(base, 0.64, row, 1.0).1 > 0.95);
    assert!(firefly_lamp(base, 0.69, row, 1.0).1 > 0.95);
}

pub fn strand_guide(image: &mut RgbaImage, points: &[[f32; 2]]) {
    let w = image.width() as f32;
    let h = image.height() as f32;
    for edge in points.windows(2) {
        line(
            image,
            (edge[0][0] * w, edge[0][1] * h),
            (edge[1][0] * w, edge[1][1] * h),
            1.5,
            [255, 224, 163, 230],
        );
    }
    for point in points.iter().step_by(3) {
        circle(
            image,
            (point[0] * w, point[1] * h),
            2.4,
            [255, 240, 191, 255],
        );
    }
}

struct GarlandCanvas<'a> {
    image: &'a mut RgbaImage,
    ornament_mask: Option<&'a GrayImage>,
}

impl GarlandCanvas<'_> {
    fn paint(
        &mut self,
        bounds: (f32, f32, f32, f32),
        mut shade: impl FnMut(f32, f32) -> Option<Color>,
    ) {
        let mask = self.ornament_mask;
        region(self.image, bounds, |x, y| {
            if mask.is_some_and(|mask| mask[(x as u32, y as u32)][0] > 0) {
                return None;
            }
            shade(x, y)
        });
    }

    fn circle(&mut self, (x, y): (f32, f32), radius: f32, color: Color) {
        self.paint(
            (x - radius, y - radius, x + radius, y + radius),
            circle_shade((x, y), radius, color),
        );
    }

    fn firefly(&mut self, (x, y): (f32, f32), radius: f32, opacity: f32, phase: usize) {
        let sprite = reward_motion::frame(reward_motion::Clip::Firefly, phase);
        let sprite = &*sprite;
        let side = (radius * 1.9).max(4.0);
        let left = x - side / 2.0;
        let top = y - side * 0.65;
        self.paint((left, top, left + side, top + side), |px, py| {
            let sx = ((px - left) / side * sprite.width() as f32) as u32;
            let sy = ((py - top) / side * sprite.height() as f32) as u32;
            if sx >= sprite.width() || sy >= sprite.height() {
                return None;
            }
            let [r, g, b, a] = sprite.get_pixel(sx, sy).0;
            let alpha = (f32::from(a) * opacity) as u8;
            (alpha > 0).then_some([r, g, b, alpha])
        });
    }

    fn lamp(
        &mut self,
        (x, y): (f32, f32),
        r: f32,
        color: [u8; 3],
        level: f32,
        retro: bool,
        glow: f32,
    ) {
        if retro {
            let size = r.ceil() as i32;
            let left = (x as i32 - size / 2) as f32;
            let top = (y as i32 - size / 2) as f32;
            self.paint(
                (left, top, left + size as f32, top + size as f32),
                |_, _| Some([color[0], color[1], color[2], (level * 255.0) as u8]),
            );
            return;
        }
        if glow > 0.0 {
            let halo = r * (0.80 + glow * 1.65);
            let inverse = halo.recip();
            let alpha_scale = level * (135.0 + glow * 120.0);
            self.paint((x - halo, y - halo, x + halo, y + halo), |px, py| {
                let (dx, dy) = (px - x, py - y);
                let strength = (1.0 - (dx * dx + dy * dy).sqrt() * inverse).max(0.0);
                let alpha = (strength * strength * alpha_scale) as u8;
                (alpha > 0).then_some([color[0], color[1], color[2], alpha])
            });
        }
        self.circle(
            (x, y),
            (r * 0.39).max(0.8),
            [255, 246, 209, (level * 245.0) as u8],
        );
    }
}

pub fn plaque_bounds(width: u32, height: u32) -> (i32, i32, i32, i32) {
    let height = height as f32;
    let w = (height * 0.55) as i32;
    let h = (height * 0.127).max(27.0) as i32;
    let x = (width as i32 - w) / 2;
    let y = height as i32 - h - (height * 0.022) as i32;
    (x, y, w, h)
}

pub fn mask_plaque(mask: &mut GrayImage, retro: bool) {
    let (x, y, w, h) = plaque_bounds(mask.width(), mask.height());
    let corner = if retro { 2 } else { 4 };
    let left = x.max(0) as u32;
    let top = y.max(0) as u32;
    let right = (x + w).clamp(0, mask.width() as i32) as u32;
    let bottom = (y + h).clamp(0, mask.height() as i32) as u32;
    for py in top..bottom {
        for px in left..right {
            let dx = (px as i32 - x).min(x + w - 1 - px as i32);
            let dy = (py as i32 - y).min(y + h - 1 - py as i32);
            if dx + dy >= corner {
                mask[(px, py)] = image::Luma([255]);
            }
        }
    }
}

pub fn plaque(image: &mut RgbaImage, retro: bool) -> (i32, i32, i32, i32) {
    let (x, y, w, h) = plaque_bounds(image.width(), image.height());
    region(
        image,
        (x as f32, y as f32, (x + w) as f32, (y + h) as f32),
        |px, py| {
            let dx = (px as i32 - x).min(x + w - 1 - px as i32);
            let dy = (py as i32 - y).min(y + h - 1 - py as i32);
            if dx + dy < if retro { 2 } else { 4 } {
                return None;
            }
            let edge = dx.min(dy);
            let t = (py - y as f32) / h as f32;
            Some(match edge {
                0 => [236, 185, 105, 255],
                2 if !retro => [148, 93, 72, 255],
                _ => [(104.0 - 34.0 * t) as u8, (38.0 - 12.0 * t) as u8, 42, 255],
            })
        },
    );
    for cx in [x + (h / 5).max(3), x + w - (h / 5).max(3)] {
        let cy = y + h / 2;
        let r = (h / 8).max(1);
        line(
            image,
            ((cx - r) as f32, cy as f32),
            ((cx + r) as f32, cy as f32),
            1.0,
            [247, 198, 117, 255],
        );
        line(
            image,
            (cx as f32, (cy - r) as f32),
            (cx as f32, (cy + r) as f32),
            1.0,
            [247, 198, 117, 255],
        );
    }
    (x, y, w, h)
}

pub fn resize_outline(image: &mut RgbaImage) {
    let (w, h) = (image.width() as i32, image.height() as i32);
    let color = [255, 223, 163, 240];
    for x in (0..w).step_by(7) {
        fill(image, x, 0, 4, 1, color);
        fill(image, x, h - 1, 4, 1, color);
    }
    for y in (0..h).step_by(7) {
        fill(image, 0, y, 1, 4, color);
        fill(image, w - 1, y, 1, 4, color);
    }
    for (x, y) in [(0, 0), (w - 6, 0), (0, h - 6), (w - 6, h - 6)] {
        fill(image, x, y, 6, 6, color);
    }
}

pub fn effect(image: &mut RgbaImage, elapsed: f32, lunch: bool, retro: bool) {
    let (w, h) = (image.width() as f32, image.height() as f32);
    let opacity = ((2.1 - elapsed) * 2.5).clamp(0.0, 1.0);
    if lunch {
        let height = h * 0.64;
        region(image, (0.0, 0.0, w, height), |x, y| {
            let dx = (x / w - 0.5) * 2.0;
            let dy = (y / height - 0.52) * 2.0;
            let edge = (1.0 - (dx * dx + dy * dy).sqrt()).max(0.0);
            let grain = ((x as u32).wrapping_mul(73) ^ (y as u32).wrapping_mul(29)) % 9;
            (edge > 0.0).then_some([216, 237, 242, (edge * 155.0 * opacity) as u8 + grain as u8])
        });
        let r = h * 0.13;
        let (x, y) = (w * 0.5, h * 0.37);
        let cup = [235, 235, 210, (234.0 * opacity) as u8];
        circle(image, (x + r * 0.7, y), r * 0.43, cup);
        circle(image, (x + r * 0.7, y), r * 0.27, [113, 150, 156, 255]);
        fill(
            image,
            (x - r * 0.8) as i32,
            (y - r * 0.5) as i32,
            (r * 1.5) as i32,
            r as i32,
            cup,
        );
        circle(image, (x - r * 0.07, y + r * 0.39), r * 0.62, cup);
        for i in 0..3 {
            for j in 0..30 {
                let t = j as f32 / 29.0;
                let offset = ((t * 5.0 + elapsed * 3.0 + i as f32).sin()) * r * 0.13;
                circle(
                    image,
                    (
                        x + r * (i as f32 - 1.0) * 0.36 + offset,
                        y - r * (0.73 + t * 0.65),
                    ),
                    r * 0.041,
                    [246, 254, 255, (120.0 * (1.0 - t) * opacity) as u8],
                );
            }
        }
        return;
    }
    let impact = (elapsed - 0.30).max(0.0);
    if elapsed < 0.30 {
        let t = elapsed / 0.30;
        let r = (t * t * 0.17 + 0.019) * h;
        let center = (w * (0.14 + t * 0.36), h * (0.05 + t * t * 0.31));
        snow_clump(image, center, r, 255, retro);
    } else {
        for i in 0..50 {
            let angle = i as f32 * 2.399_963;
            let velocity = 0.21 + ((i * 19 % 31) as f32 / 31.0) * 0.85;
            let distance = (1.0 - (-impact * 2.5).exp()) * velocity * w * 0.61;
            let center = (
                w * 0.5 + angle.cos() * distance,
                h * 0.37 + angle.sin() * distance * 0.82 + impact * impact * h * 0.11,
            );
            let r = h * (0.012 + (i * 7 % 17) as f32 * 0.0023) * (1.0 - impact * 0.26).max(0.4);
            let alpha = (opacity * (1.0 - impact * 0.23).max(0.4) * 246.0) as u8;
            snow_clump(image, center, r, alpha, retro);
        }
    }
}

fn snow_clump(image: &mut RgbaImage, center: (f32, f32), r: f32, alpha: u8, retro: bool) {
    let (x, y) = center;
    if retro {
        let extent = r.round() as i32;
        fill(
            image,
            x as i32 - extent,
            y as i32 - extent,
            extent * 2,
            extent * 2,
            [213, 236, 252, alpha],
        );
        return;
    }
    region(image, (x - r, y - r, x + r, y + r), |px, py| {
        let (dx, dy) = ((px - x) / r, (py - y) / r);
        let jagged = (dx.atan2(dy) * 7.0).sin() * 0.086;
        let distance = dx.hypot(dy);
        if distance > 0.91 + jagged {
            return None;
        }
        let grain = ((px as u32).wrapping_mul(13) ^ (py as u32).wrapping_mul(53)) % 21;
        let highlight = (223.0 - (dy + dx) * 13.0 + grain as f32).clamp(168.0, 249.0) as u8;
        Some([
            highlight.saturating_sub(14),
            highlight.saturating_add(3),
            highlight.saturating_add(13),
            alpha,
        ])
    });
}

#[cfg(test)]
mod visit_tests {
    use super::*;

    #[test]
    fn animated_actor_covers_the_star_and_keeps_the_uncovered_part() {
        let assets = Assets::load().unwrap();
        let mut design = Design {
            ornaments: Vec::new(),
            brightness: 0,
            topper: Topper::None,
            ..Design::default()
        };
        let patch = || long_visits::Patch {
            origin: (205, 18),
            tree: RgbaImage::from_pixel(84, 42, Rgba([180, 90, 45, 255])),
            mask: GrayImage::from_fn(84, 42, |x, _| image::Luma([if x < 42 { 255 } else { 0 }])),
            blend: GrayImage::from_pixel(84, 42, image::Luma([255])),
        };
        let mut overlap = false;
        let mut uncovered = false;
        let (width, height) = (384, 468);
        let with_no_star = assets.compose_visit(width, height, &design, Some(patch()), 255, None);
        design.topper = Topper::PolarStar;
        let with_star = assets.compose_visit(width, height, &design, Some(patch()), 255, Some(4));
        let mut reference = with_no_star.image.clone();
        let [x, y] = design.topper_center();
        assets.paint_topper(
            &mut reference,
            (x * width as f32, y * height as f32),
            Topper::PolarStar,
            false,
            None,
            Some(4),
        );
        let mask = with_star.actor_mask.as_ref().unwrap();
        for (x, y, pixel) in reference.enumerate_pixels() {
            let at = (x, y);
            if *pixel == with_no_star.image[at] {
                continue;
            }
            match mask[at][0] {
                255 => {
                    overlap = true;
                    assert_eq!(with_star.image[at], with_no_star.image[at]);
                }
                0 => {
                    uncovered = true;
                    assert_eq!(&with_star.image[at], pixel);
                }
                _ => {}
            }
        }
        assert!(overlap && uncovered);
    }

    #[test]
    fn long_visits_keep_the_original_crown_and_mask_the_toys_and_garland() {
        let assets = Assets::load().expect("embedded assets");
        let fixture = long_visits::test_pack(3, 6);
        let supplied = std::env::var_os("ELOCHKA_TEST_SQUIRREL_PACK").map(std::path::PathBuf::from);
        let mut pack = long_visits::Pack::open(supplied.as_deref().unwrap_or(&fixture.path))
            .expect("valid pack");
        for clip in 0..pack.clip_count() {
            let count = pack.frame_count(clip);
            let frame = |index| long_visits::Frame {
                clip,
                index,
                fade: 255,
            };
            assert!(pack.decode(frame(0)).is_none());
            assert!(pack.decode(frame(count - 1)).is_none());
            for index in 2..count - 2 {
                let patch = pack
                    .decode(frame(index))
                    .expect("valid high-resolution patch");
                assert_eq!(patch.tree.dimensions(), patch.mask.dimensions());
                assert_eq!(patch.tree.dimensions(), patch.blend.dimensions());
                assert!(
                    patch
                        .mask
                        .pixels()
                        .zip(patch.blend.pixels())
                        .all(|(m, b)| m[0] <= b[0])
                );
            }

            let index = count / 2;
            let mut design = Design {
                ornaments: Vec::new(),
                brightness: 0,
                presents: false,
                ..Design::default()
            };
            for (w, h) in [(164, 200), (384, 468)] {
                let normal = assets.compose(w, h, Theme::Classic, &design);
                let first = assets.compose_visit(w, h, &design, pack.decode(frame(0)), 0, None);
                assert_eq!(normal.image, first.image);

                let patch = pack.decode(frame(index)).unwrap();
                let (left, top, right, bottom) = (
                    scale_patch_edge(patch.origin.0, w, long_visits::PATCH_CANVAS_WIDTH),
                    scale_patch_edge(patch.origin.1, h, long_visits::PATCH_CANVAS_HEIGHT),
                    scale_patch_edge(
                        patch.origin.0 + patch.tree.width(),
                        w,
                        long_visits::PATCH_CANVAS_WIDTH,
                    ),
                    scale_patch_edge(
                        patch.origin.1 + patch.tree.height(),
                        h,
                        long_visits::PATCH_CANVAS_HEIGHT,
                    ),
                );
                let undecorated = assets.compose_visit(w, h, &design, Some(patch), 255, None);
                for (x, y, pixel) in undecorated.image.enumerate_pixels() {
                    if !(left..right).contains(&x) || !(top..bottom).contains(&y) {
                        assert_eq!(*pixel, normal.image[(x, y)]);
                    }
                }
                let actor = undecorated.ornament_mask.as_ref().unwrap();
                let (x, y, _) = actor
                    .enumerate_pixels()
                    .find(|(x, y, p)| *x > 12 && *x < w - 12 && *y > 25 && p[0] == 255)
                    .unwrap();
                design.ornaments.push(Ornament::new(
                    OrnamentKind::Ruby,
                    x as f32 / w as f32,
                    y as f32 / h as f32,
                ));
                let decorated =
                    assets.compose_visit(w, h, &design, pack.decode(frame(index)), 255, None);
                assert_eq!(decorated.image[(x, y)], undecorated.image[(x, y)]);
                assert_eq!(decorated.ornament_mask.as_ref().unwrap()[(x, y)][0], 255);

                let mut lit = undecorated.image;
                design.ornaments.clear();
                design.brightness = 100;
                glow(
                    &mut lit,
                    Some(actor),
                    &design,
                    Theme::Classic,
                    None,
                    0,
                    false,
                );
                assert_eq!(lit[(x, y)], decorated.image[(x, y)]);
                design.brightness = 0;
            }
        }
    }

    #[test]
    fn garland_leaves_plaque_pixels_untouched_when_masked() {
        let mut design = Design::preset(crate::model::Look::Classic);
        design.december_lights = true;
        design.brightness = 100;
        design.glow = 100;
        design.strands.push(Strand {
            points: vec![[0.10, 0.90], [0.90, 0.90]],
            density: 18,
            lights: None,
            mode: None,
        });
        let (w, h) = (246, 300);
        let mut image = RgbaImage::new(w, h);
        plaque(&mut image, false);
        let before = image.clone();
        let mut mask = GrayImage::new(w, h);
        mask_plaque(&mut mask, false);
        glow(
            &mut image,
            Some(&mask),
            &design,
            Theme::Classic,
            None,
            31,
            false,
        );
        let (px, py, pw, ph) = plaque_bounds(w, h);
        for y in (py as u32)..((py + ph) as u32) {
            for x in (px as u32)..((px + pw) as u32) {
                assert_eq!(
                    image[(x, y)],
                    before[(x, y)],
                    "plaque pixel ({x}, {y}) modified"
                );
            }
        }
    }
}
