//! Hand-painted procedural reward ornaments. Coordinates use a 100 × 100 canvas.
use image::{Rgba, RgbaImage};

const SIDE: u32 = 200;
type Paint = [u8; 4];

fn polygon(image: &mut RgbaImage, points: &[(f32, f32)], color: Paint) {
    for y in 0..SIDE {
        for x in 0..SIDE {
            let (px, py) = (
                (x as f32 + 0.5) * 100.0 / SIDE as f32,
                (y as f32 + 0.5) * 100.0 / SIDE as f32,
            );
            let mut inside = false;
            let mut j = points.len() - 1;
            for i in 0..points.len() {
                let (xi, yi) = points[i];
                let (xj, yj) = points[j];
                if (yi > py) != (yj > py) && px < (xj - xi) * (py - yi) / (yj - yi) + xi {
                    inside = !inside;
                }
                j = i;
            }
            if inside {
                image.put_pixel(x, y, Rgba(color));
            }
        }
    }
}

fn ellipse(image: &mut RgbaImage, cx: f32, cy: f32, rx: f32, ry: f32, color: Paint) {
    for y in 0..SIDE {
        for x in 0..SIDE {
            let px = (x as f32 + 0.5) * 100.0 / SIDE as f32;
            let py = (y as f32 + 0.5) * 100.0 / SIDE as f32;
            if ((px - cx) / rx).powi(2) + ((py - cy) / ry).powi(2) <= 1.0 {
                image.put_pixel(x, y, Rgba(color));
            }
        }
    }
}

fn stroke(image: &mut RgbaImage, a: (f32, f32), b: (f32, f32), width: f32, color: Paint) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    let (nx, ny) = (-dy / len * width / 2.0, dx / len * width / 2.0);
    polygon(
        image,
        &[
            (a.0 + nx, a.1 + ny),
            (b.0 + nx, b.1 + ny),
            (b.0 - nx, b.1 - ny),
            (a.0 - nx, a.1 - ny),
        ],
        color,
    );
}

pub(super) fn lantern_sprite() -> RgbaImage {
    let mut image = RgbaImage::new(SIDE, SIDE);
    // Open brass hanging loop and domed roof.
    ellipse(&mut image, 50.0, 10.0, 11.0, 9.0, [90, 58, 28, 255]);
    ellipse(&mut image, 50.0, 10.0, 7.0, 5.2, [0, 0, 0, 0]);
    stroke(
        &mut image,
        (42.0, 8.0),
        (45.0, 4.0),
        1.8,
        [248, 204, 112, 255],
    );
    polygon(
        &mut image,
        &[
            (39.0, 17.0),
            (61.0, 17.0),
            (64.0, 23.0),
            (75.0, 30.0),
            (76.0, 35.0),
            (24.0, 35.0),
            (25.0, 30.0),
            (36.0, 23.0),
        ],
        [34, 63, 47, 255],
    );
    polygon(
        &mut image,
        &[
            (39.0, 19.0),
            (60.0, 19.0),
            (62.0, 24.0),
            (72.0, 30.0),
            (28.0, 30.0),
            (38.0, 24.0),
        ],
        [82, 105, 66, 255],
    );
    stroke(
        &mut image,
        (30.0, 30.0),
        (70.0, 30.0),
        2.0,
        [205, 156, 77, 255],
    );
    // The amber panes remain large and bright when reduced to tree size.
    polygon(
        &mut image,
        &[(27.0, 32.0), (73.0, 32.0), (69.0, 80.0), (31.0, 80.0)],
        [66, 52, 31, 255],
    );
    polygon(
        &mut image,
        &[(32.0, 36.0), (68.0, 36.0), (65.0, 75.0), (35.0, 75.0)],
        [230, 151, 53, 255],
    );
    polygon(
        &mut image,
        &[(37.0, 39.0), (63.0, 39.0), (61.0, 72.0), (39.0, 72.0)],
        [255, 202, 99, 255],
    );
    ellipse(&mut image, 50.0, 59.0, 8.0, 12.0, [255, 226, 145, 255]);
    // Frame, center mullion and feet.
    stroke(
        &mut image,
        (31.0, 34.0),
        (35.0, 77.0),
        4.5,
        [68, 84, 49, 255],
    );
    stroke(
        &mut image,
        (69.0, 34.0),
        (65.0, 77.0),
        4.5,
        [46, 70, 47, 255],
    );
    stroke(
        &mut image,
        (50.0, 35.0),
        (50.0, 77.0),
        2.4,
        [132, 91, 42, 255],
    );
    stroke(
        &mut image,
        (34.0, 53.0),
        (66.0, 53.0),
        2.0,
        [153, 107, 48, 255],
    );
    stroke(
        &mut image,
        (32.0, 35.0),
        (34.0, 74.0),
        1.0,
        [237, 193, 103, 255],
    );
    polygon(
        &mut image,
        &[
            (30.0, 76.0),
            (70.0, 76.0),
            (73.0, 81.0),
            (69.0, 86.0),
            (31.0, 86.0),
            (27.0, 81.0),
        ],
        [38, 65, 45, 255],
    );
    polygon(
        &mut image,
        &[(28.0, 79.0), (72.0, 79.0), (72.0, 82.0), (28.0, 82.0)],
        [211, 165, 86, 255],
    );
    polygon(
        &mut image,
        &[(34.0, 86.0), (66.0, 86.0), (70.0, 91.0), (30.0, 91.0)],
        [92, 63, 34, 255],
    );
    stroke(
        &mut image,
        (31.0, 90.0),
        (69.0, 90.0),
        1.7,
        [237, 190, 96, 255],
    );
    image
}

pub(super) fn snow_globe_sprite() -> RgbaImage {
    let mut image = RgbaImage::new(SIDE, SIDE);
    // Hanging loop sits behind the glass globe.
    ellipse(&mut image, 50.0, 7.0, 9.0, 7.0, [116, 154, 165, 255]);
    ellipse(&mut image, 50.0, 7.0, 5.0, 3.5, [0, 0, 0, 0]);
    ellipse(&mut image, 50.0, 44.0, 36.0, 35.0, [61, 110, 142, 255]);
    ellipse(&mut image, 50.0, 43.0, 33.0, 32.0, [123, 191, 215, 255]);
    ellipse(&mut image, 50.0, 41.0, 30.0, 29.0, [165, 220, 235, 255]);
    // Snow bank and miniature fir, with three snowy tiers.
    ellipse(&mut image, 50.0, 63.0, 25.0, 7.0, [232, 247, 247, 255]);
    polygon(
        &mut image,
        &[(47.0, 53.0), (53.0, 53.0), (53.0, 64.0), (47.0, 64.0)],
        [94, 73, 53, 255],
    );
    polygon(
        &mut image,
        &[
            (50.0, 23.0),
            (38.0, 42.0),
            (43.0, 41.0),
            (33.0, 52.0),
            (39.0, 51.0),
            (29.0, 61.0),
            (71.0, 61.0),
            (61.0, 51.0),
            (67.0, 52.0),
            (57.0, 41.0),
            (62.0, 42.0),
        ],
        [22, 91, 72, 255],
    );
    polygon(
        &mut image,
        &[(50.0, 25.0), (44.0, 36.0), (50.0, 33.0), (56.0, 37.0)],
        [240, 251, 247, 255],
    );
    polygon(
        &mut image,
        &[
            (42.0, 43.0),
            (50.0, 40.0),
            (60.0, 45.0),
            (56.0, 46.0),
            (50.0, 44.0),
            (43.0, 47.0),
            (39.0, 47.0),
        ],
        [220, 245, 239, 255],
    );
    polygon(
        &mut image,
        &[
            (36.0, 54.0),
            (49.0, 50.0),
            (64.0, 56.0),
            (58.0, 57.0),
            (49.0, 54.0),
            (39.0, 58.0),
            (33.0, 58.0),
        ],
        [217, 242, 238, 255],
    );
    for (x, y, r) in [
        (31.0, 31.0, 1.6),
        (68.0, 30.0, 1.8),
        (27.0, 46.0, 1.3),
        (73.0, 47.0, 1.4),
        (64.0, 20.0, 1.2),
    ] {
        ellipse(&mut image, x, y, r, r, [250, 255, 255, 255]);
    }
    stroke(
        &mut image,
        (25.0, 29.0),
        (21.5, 39.0),
        2.5,
        [232, 253, 255, 255],
    );
    stroke(
        &mut image,
        (27.0, 25.0),
        (31.0, 20.0),
        2.0,
        [232, 253, 255, 255],
    );
    // A broad deep-blue pedestal gives the globe its distinctive silhouette.
    polygon(
        &mut image,
        &[
            (27.0, 70.0),
            (73.0, 70.0),
            (70.0, 76.0),
            (75.0, 88.0),
            (25.0, 88.0),
            (30.0, 76.0),
        ],
        [38, 76, 105, 255],
    );
    polygon(
        &mut image,
        &[(27.0, 70.0), (73.0, 70.0), (73.0, 75.0), (27.0, 75.0)],
        [202, 231, 234, 255],
    );
    polygon(
        &mut image,
        &[(30.0, 77.0), (69.0, 77.0), (72.0, 85.0), (27.0, 85.0)],
        [56, 111, 143, 255],
    );
    polygon(
        &mut image,
        &[(24.0, 86.0), (76.0, 86.0), (76.0, 91.0), (24.0, 91.0)],
        [35, 67, 94, 255],
    );
    stroke(
        &mut image,
        (28.0, 87.0),
        (72.0, 87.0),
        1.5,
        [167, 213, 223, 255],
    );
    image
}
