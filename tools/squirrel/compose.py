"""Align the orthographic render to classic.png, cut by foreground needles and encode."""

import argparse
import json
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFont
from scipy import ndimage

# A transparent plate has a fixed origin on the source painting (2 pixels per texel).
ROI = (28, 286, 404, 492)
SIZE = ((ROI[2] - ROI[0]) * 2, (ROI[3] - ROI[1]) * 2)
FPS = 24
VIDEO = (720, 400)
STAGE_HEIGHT = 362
PAPER = (225, 228, 219)
INK = (44, 58, 47)
RESAMPLE = Image.Resampling


def matte(tree):
    # Outer contour of the foreground bough that the squirrel passes behind.
    # Within each narrow contour band, the painted needle brightness provides
    # subpixel coverage. Core and background regions stay fully opaque/clear.
    regions = [
        [
            (236, 405),
            (238, 393),
            (247, 381),
            (260, 373),
            (278, 365),
            (292, 362),
            (305, 363),
            (320, 368),
            (339, 376),
            (355, 385),
            (374, 392),
            (389, 401),
            (397, 414),
            (382, 413),
            (367, 407),
            (354, 402),
            (350, 398),
            (345, 403),
            (338, 397),
            (333, 389),
            (328, 385),
            (328, 397),
            (321, 396),
            (315, 390),
            (310, 382),
            (309, 389),
            (302, 395),
            (297, 391),
            (294, 386),
            (288, 398),
            (280, 407),
            (268, 410),
            (265, 406),
            (268, 397),
            (275, 387),
            (264, 396),
            (253, 402),
            (243, 408),
        ],
    ]
    rgb = np.asarray(tree, dtype=float)
    light = 0.30 * rgb[:, :, 0] + 0.59 * rgb[:, :, 1] + 0.11 * rgb[:, :, 2]
    result = np.zeros(light.shape)
    for outline in regions:
        area = Image.new("L", tree.size)
        ImageDraw.Draw(area).polygon(outline, fill=255)
        inside = np.asarray(area) > 0
        distance = ndimage.distance_transform_edt(inside) - ndimage.distance_transform_edt(~inside)
        # Separate lit needles from the much darker foliage immediately behind them.
        coverage = np.clip((light - 23) / 38 + distance * 0.125 - 0.22, 0, 1)
        coverage[distance < -3] = 0
        coverage[distance > 4] = 1
        result = np.maximum(result, coverage)
    return Image.fromarray(np.uint8(result * 255))


def app_view(tree, plate):
    scene = Image.new("RGBA", (164, 200))
    scene.alpha_composite(tree.resize((164, 187), RESAMPLE.BILINEAR), (0, 13))
    # Resize the entire registered overlay once so its subpixel origin is preserved.
    overlay = Image.new("RGBA", (1194, 1440))
    overlay.paste(plate, (ROI[0] * 2, ROI[1] * 2))
    scene.alpha_composite(overlay.resize((164, 187), RESAMPLE.BILINEAR), (0, 13))
    view = Image.new("RGBA", (720, STAGE_HEIGHT), PAPER)
    view.alpha_composite(scene, ((720 - 164) // 2, (STAGE_HEIGHT - 200) // 2))
    return view


def close_view(tree, plate):
    base = tree.crop(ROI).resize(SIZE, RESAMPLE.BICUBIC)
    base.alpha_composite(plate)
    # Use the same non-square texel mapping as the app's 164 x 187 bitmap.
    # 7 times the 96-DPI view, fixed camera for the entire second pass.
    sx, sy = 164 / 597 * 7, 187 / 720 * 7
    cx, cy = SIZE[0] / 2, SIZE[1] / 2
    box = (cx - 720 / sx, cy - STAGE_HEIGHT / sy, cx + 720 / sx, cy + STAGE_HEIGHT / sy)
    view = Image.new("RGBA", (720, STAGE_HEIGHT), PAPER)
    view.alpha_composite(base.resize(view.size, RESAMPLE.LANCZOS, box))
    return view


def caption(view, title, scale, font):
    result = Image.new("RGB", VIDEO, (241, 242, 235))
    result.paste(view, (0, 0))
    draw = ImageDraw.Draw(result)
    draw.line((0, STAGE_HEIGHT, 719, STAGE_HEIGHT), fill=(191, 198, 186))
    draw.text((20, STAGE_HEIGHT + 19), title, fill=INK, font=font, anchor="lm")
    draw.text((700, STAGE_HEIGHT + 19), scale, fill=INK, font=font, anchor="rm")
    return result


def plate_at(stem, mask):
    marks = json.loads(stem.with_suffix(".json").read_text())
    x, y = marks["placement"]
    factor = marks["scale"]
    # Pillow maps destination pixel coordinates back into source space.
    projection = (
        1 / (2 * factor),
        0,
        (ROI[0] - x) / factor,
        0,
        1 / (2 * factor),
        (ROI[1] - y) / factor,
    )
    with Image.open(stem) as sprite:
        raw = sprite.convert("RGBA").transform(
            SIZE, Image.Transform.AFFINE, projection, RESAMPLE.BICUBIC
        )
    plate = raw.copy()
    plate.putalpha(ImageChops.multiply(raw.getchannel("A"), ImageChops.invert(mask)))
    return plate


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--tree", required=True, type=Path)
    parser.add_argument("--renders", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--font", default="/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    plates = args.out / "frames"
    plates.mkdir(exist_ok=True)
    tree = Image.open(args.tree).convert("RGBA")
    if tree.size != (597, 720):
        raise ValueError("Expected the original 597 x 720 classic.png")
    mask = matte(tree).crop(ROI).resize(SIZE, RESAMPLE.BICUBIC)
    font = ImageFont.truetype(args.font, 15)
    sources = sorted(args.renders.glob("source-*.png"))
    if not sources:
        raise ValueError("No Blender frames found")
    if len(sources) != 36:
        raise ValueError(f"Expected 36 samples of the complete jump; found {len(sources)}")
    records = []
    for i, stem in enumerate(sources, 1):
        plate = plate_at(stem, mask)
        name = f"{i:04}.png"
        plate.save(plates / name)
        records.append({"png": name, "action_frame": int(stem.stem.split("-")[-1])})
    registration = {
        "fps": FPS,
        "tree": "assets/classic.png",
        "tree_size": list(tree.size),
        "crop_on_tree_left_top_right_bottom": list(ROI),
        "pixels_per_tree_texel": 2,
        "app_tree_rect_xywh_at_96_dpi": [0, 13, 164, 187],
        "app_window_size": [164, 200],
        "alpha": "straight RGBA, foreground needles already cut out",
        "frames": records,
    }
    (args.out / "registration.json").write_text(json.dumps(registration, indent=2) + "\n")
    frames = [plates / f"{i:04}.png" for i in range(1, len(sources) + 1)]
    timeline = [frames[0]] * 8 + frames + [frames[-1]] * 13
    cmd = [
        "ffmpeg",
        "-v",
        "error",
        "-y",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        "720x400",
        "-r",
        str(FPS),
        "-i",
        "-",
        "-an",
        "-c:v",
        "libx264",
        "-preset",
        "medium",
        "-crf",
        "15",
        "-pix_fmt",
        "yuv420p",
        "-metadata",
        "title=Ёлочка — один прыжок",
        "-metadata",
        "comment=Red Squirrel by MajorNightmare, https://blendswap.com/blend/24348, CC BY 4.0. Adapted timing, IK contacts, tail, lighting and compositing.",
        "-movflags",
        "+faststart",
        str(args.out / "jump.mp4"),
    ]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for builder, title, scale in [
            (app_view, "Масштаб приложения", "96 DPI · 1:1"),
            (close_view, "Крупный план · ×7", "Red Squirrel · MajorNightmare · CC BY 4.0"),
        ]:
            for path in timeline:
                with Image.open(path) as plate:
                    view = builder(tree, plate)
                encoder.stdin.write(caption(view, title, scale, font).tobytes())
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("FFmpeg failed")


if __name__ == "__main__":
    main()
