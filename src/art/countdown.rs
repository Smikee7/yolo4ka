//! Small enamel countdown shared by the desktop and the editor preview.
use super::{Color, TreeArt, region};
use crate::platform::{fit_font_size, text};
use image::{GrayImage, Luma};
use windows_sys::Win32::Foundation::RECT;

pub fn plaque_bounds(width: u32, height: u32) -> (i32, i32, i32, i32) {
    // The tree is already scaled to the monitor. Reserve two lines even on a
    // 148 px tree; keep the outer sixth on each side clear for the presents.
    let height = height as i32;
    let w = (height * 52 / 100).max(81).min(width as i32);
    let h = (height * 127 / 1000).max(31).min(height);
    let x = (width as i32 - w) / 2;
    let y = (height - h - height / 125).max(0);
    (x, y, w, h)
}

// Rounded, inward-cut corners echo the brass fittings of a vintage nameplate.
// The retro version uses stepped corners and a flat, pixel-aligned border.
fn enamel(dx: f32, dy: f32, t: f32, h: f32, retro: bool, ornate: bool) -> Option<Color> {
    let edge = dx.min(dy);
    let rim = (h / 35.0).round().max(1.0);
    let (edge, alpha) = if retro {
        let bevel = dx + dy - (h * 0.14).round();
        if bevel < 0.0 {
            return None;
        }
        (edge.min(bevel), 255)
    } else {
        let corner = if dx < h * 0.3 && dy < h * 0.3 {
            dx.hypot(dy) - h * 0.16
        } else {
            edge
        };
        let coverage = ((corner + 1.0).clamp(0.0, 1.0) * 255.0) as u8;
        if coverage == 0 {
            return None;
        }
        (edge.min(corner), coverage)
    };

    if edge < rim {
        return Some([
            (255.0 - t * 57.0) as u8,
            (224.0 - t * 92.0) as u8,
            (154.0 - t * 91.0) as u8,
            alpha,
        ]);
    }
    if !retro && h >= 50.0 && (edge - (h * 0.08).round()).abs() < 0.55 {
        return Some([176, 107, 68, 255]);
    }

    let mut body = if retro {
        [91, 24, 42, 255]
    } else {
        [
            (122.0 - t * 55.0) as u8,
            (33.0 - t * 16.0) as u8,
            (53.0 - t * 20.0) as u8,
            255,
        ]
    };
    if ornate && dx < 0.48 * h {
        let u = (dx - (h * 0.27).round()).abs();
        let v = (0.5 * (h - 1.0) - dy).abs();
        let gleam = if retro {
            f32::from(u + v < 0.14 * h)
        } else {
            // Four tapered rays and two tiny brass studs on the large sizes.
            let (a, b) = (u * 1.35, v);
            let star = 0.20 * h - a.max(b) - 2.4 * a.min(b);
            let stud = 0.022 * h - u.hypot(v - 0.30 * h);
            (star.max(if h >= 50.0 { stud } else { -1.0 }) * 0.55 + 0.5).clamp(0.0, 1.0)
        };
        for (c, gold) in body[..3].iter_mut().zip([255.0, 224.0, 148.0]) {
            *c = (f32::from(*c) * (1.0 - gleam) + gold * gleam) as u8;
        }
    }
    Some(body)
}

pub fn plaque(tree: &mut TreeArt, retro: bool, value: &str) {
    let image = &mut tree.image;
    let (width, height) = image.dimensions();
    let (x, y, w, h) = plaque_bounds(width, height);
    let ornate = w >= 100;
    let mask = tree
        .ornament_mask
        .get_or_insert_with(|| GrayImage::new(width, height));
    region(
        image,
        (x as f32, y as f32, (x + w) as f32, (y + h) as f32),
        |px, py| {
            let dx = (px - x as f32).min((x + w - 1) as f32 - px);
            let dy = (py - y as f32).min((y + h - 1) as f32 - py);
            // Reserve the same box as the snow pass. A moving halo behind the
            // translucent rim or in a cut-out corner reads as a flickering edge.
            mask[(px as u32, py as u32)] = Luma([255]);
            enamel(dx, dy, (py - y as f32) / h as f32, h as f32, retro, ornate)
        },
    );

    let pad = if h >= 50 { h / 10 } else { (h / 14).max(2) };
    let side = if ornate { h * 53 / 100 } else { h / 5 };
    let mut draw = |label: &str, top, bottom, face, max_size, color| {
        let bounds = RECT {
            left: x + side,
            right: x + w - side,
            top,
            bottom,
        };
        let size = fit_font_size(label, bounds, face, max_size, true);
        text(image, label, bounds, face, size, color, true);
    };
    let face = if retro {
        "Consolas"
    } else if h < 40 {
        "Segoe UI"
    } else {
        "Cambria"
    };
    let top = y + pad;
    let bottom = y + h - pad;
    let ivory = [255, 248, 224, 255];
    if value.starts_with(|c: char| c.is_ascii_digit()) {
        let split = top + (bottom - top) * 43 / 100;
        draw(
            "До Нового года",
            top,
            split,
            "Segoe UI",
            h * 30 / 100,
            [255, 215, 148, 255],
        );
        draw(value, split, bottom, face, h * 49 / 100, ivory);
    } else {
        draw(value, top, bottom, face, h * 41 / 100, ivory);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MAX_HEIGHT, MIN_HEIGHT, TREE_RATIO};
    use image::RgbaImage;

    #[test]
    fn countdown_stays_centered_and_clear_of_the_presents() {
        for height in MIN_HEIGHT..=MAX_HEIGHT * 3 {
            let width = (height as f32 * TREE_RATIO).round() as u32;
            let (x, y, w, h) = plaque_bounds(width, height);
            assert!((width as i32 - w - x * 2).abs() <= 1);
            assert!(x >= width as i32 / 6);
            assert!(w >= 81 && h >= 31);
            assert!(y > 0 && y + h <= height as i32);
        }
    }

    #[test]
    fn both_styles_mask_every_painted_pixel_and_preserve_existing_ornaments() {
        for (height, label) in [
            (148, "1 день"),
            (200, "2 дня"),
            (250, "11 дней"),
            (300, "1 мин"),
            (500, "364:23:59"),
            (750, "С Новым годом!"),
        ] {
            let width = (height as f32 * TREE_RATIO).round() as u32;
            let (x, y, w, h) = plaque_bounds(width, height);
            let corner = (x as u32, y as u32);
            for retro in [false, true] {
                let mut mask = GrayImage::new(width, height);
                mask[(0, 0)] = Luma([255]);
                let mut tree = TreeArt {
                    image: RgbaImage::new(width, height),
                    ornament_mask: Some(mask),
                    actor_mask: None,
                };
                plaque(&mut tree, retro, label);
                let mask = tree.ornament_mask.unwrap();
                assert_eq!(tree.image[corner][3], 0);
                assert_eq!(tree.image[((x + w / 2) as u32, (y + h / 2) as u32)][3], 255);
                assert_eq!(mask[(0, 0)][0], 255);
                let mut has_text = false;
                for (col, row, pixel) in tree.image.enumerate_pixels() {
                    if pixel[3] != 0 {
                        assert_eq!(mask[(col, row)][0], 255, "at {col},{row}");
                    }
                    if (x + w / 4..x + w * 3 / 4).contains(&(col as i32))
                        && (y + h / 5..y + h * 4 / 5).contains(&(row as i32))
                        && pixel[0] > 170
                    {
                        has_text = true;
                    }
                }
                assert!(has_text, "missing text for {label} at {height}");
            }
        }
    }
}
