"""Register the squirrel clips on all three classic spruce routes and export PNGs and video."""

import argparse
import json
import math
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFont
from scipy import ndimage

from compose import PAPER, RESAMPLE, STAGE_HEIGHT, caption, matte

# Near hind and fore toes in the approved clip, in classic.png pixels.
SOURCE_START = ((155, 435), (202, 421))
SOURCE_LAND = ((327, 465), (363, 449))
ROUTES = [
    (SOURCE_START, SOURCE_LAND, False),
    (((439, 417), (392, 423)), ((248, 438), (212, 423)), True),
    (((153, 354), (200, 347)), ((355, 354), (390, 365)), False),
]
UPPER_BOUGH = [
    (242, 277),
    (252, 268),
    (265, 261),
    (281, 257),
    (298, 256),
    (313, 257),
    (331, 263),
    (349, 273),
    (365, 279),
    (383, 291),
    (379, 296),
    (369, 293),
    (358, 284),
    (350, 286),
    (339, 281),
    (337, 290),
    (328, 289),
    (321, 282),
    (314, 276),
    (313, 286),
    (306, 294),
    (300, 287),
    (296, 291),
    (290, 286),
    (292, 279),
    (284, 284),
    (278, 295),
    (266, 300),
    (265, 293),
    (271, 284),
    (262, 286),
    (267, 275),
    (257, 283),
    (246, 286),
]
PIXELS_PER_TEXEL = 2
APP_RECT = (164, 187)
FPS = 24


def affine_between(source, target, mirror):
    """Match two planted paws using one uniform scale, rotation and optional mirror."""
    a, b = np.asarray(source, dtype=float)
    c, d = np.asarray(target, dtype=float)
    reflect = np.diag([-1 if mirror else 1, 1])
    u = reflect @ (b - a)
    v = d - c
    angle = math.atan2(v[1], v[0]) - math.atan2(u[1], u[0])
    cosine, sine = math.cos(angle), math.sin(angle)
    rotation = np.array(((cosine, -sine), (sine, cosine)))
    linear = rotation @ reflect * (np.linalg.norm(v) / np.linalg.norm(u))
    return linear, c - linear @ a


def transform_at(frame, start, end):
    # At full support, the matrix stays still. Transitions complete before forepaw contact.
    t = min(1.0, max(0.0, (frame - 65) / (95 - 65)))
    t = t * t * (3 - 2 * t)
    return tuple(a * (1 - t) + b * t for a, b in zip(start, end))


def placed(stem, transform, tree_size):
    meta = json.loads(stem.with_suffix(".json").read_text())
    linear, center = transform
    d = PIXELS_PER_TEXEL
    layer_size = tuple(d * n for n in tree_size)
    # Convert Blender screen pixels to registered tree pixels, then to the 2× layer.
    translation = d * (linear @ meta["placement"] + center)
    inv = np.linalg.inv(d * meta["scale"] * linear)
    matrix = np.column_stack((inv, -inv @ translation)).ravel()
    with Image.open(stem) as raw:
        layer = raw.convert("RGBA").transform(
            layer_size, Image.Transform.AFFINE, tuple(matrix), RESAMPLE.BICUBIC
        )
    toes = {
        key: list(linear @ (np.array(value) * meta["scale"] + meta["placement"]) + center)
        for key, value in meta.items()
        if key in ("foreR", "foreL", "hindR", "hindL")
    }
    return layer, toes


def foreground(tree, route):
    if route < 2:
        return matte(tree)
    # Sample actual needle colors within the drawn contour, as in the approved route.
    band = Image.new("L", tree.size)
    ImageDraw.Draw(band).polygon(UPPER_BOUGH, fill=255)
    inside = np.asarray(band) > 0
    distance = ndimage.distance_transform_edt(inside) - ndimage.distance_transform_edt(~inside)
    rgb = np.asarray(tree, dtype=float)
    light = rgb[:, :, :3] @ np.array((0.3, 0.59, 0.11))
    coverage = np.clip((light - 23) / 38 + distance * 0.125 - 0.22, 0, 1)
    coverage[distance < -3] = 0
    coverage[distance > 4] = 1
    return Image.fromarray(np.uint8(255 * coverage))


def clips(jump_dir, perch_dir, start, end):
    return {
        "jump": [
            (path, transform_at(int(path.stem.split("-")[-1]), start, end))
            for path in sorted(jump_dir.glob("source-*.png"))
        ],
        "wait": [(path, start) for path in sorted(perch_dir.glob("wait-*.png"))],
        "feed-start": [(path, start) for path in sorted(perch_dir.glob("feed-start-*.png"))],
        "feed-land": [(path, end) for path in sorted(perch_dir.glob("feed-land-*.png"))],
    }


def save_clip(tree, frames, mask, out, speed):
    out.mkdir(parents=True, exist_ok=True)
    records = []
    for index, (stem, transform) in enumerate(frames):
        sprite, toes = placed(stem, transform, tree.size)
        area = sprite.getbbox()
        if area is None:
            raise ValueError(f"Empty pose at {stem}")
        if area[0] == 0 or area[1] == 0 or area[2] == sprite.width or area[3] == sprite.height:
            raise ValueError(f"Pose touches the canvas edge at {stem}")
        original = sprite.getchannel("A")
        visible = ImageChops.multiply(original, mask)
        area_ratio = 1 - np.asarray(visible).sum() / np.asarray(original).sum()
        # Round the crop out to whole tree texels for the runtime manifest.
        bounds = tuple((v // 2 if i < 2 else (v + 1) // 2) * 2 for i, v in enumerate(area))
        sprite.putalpha(visible)
        png = f"{index:04}.png"
        sprite.crop(bounds).save(out / png, optimize=True)
        records.append(
            {
                "png": png,
                "source": stem.stem,
                "x": bounds[0] // 2,
                "y": bounds[1] // 2,
                "toe_positions": toes,
                "occluded": round(float(area_ratio), 4),
            }
        )
    (out / "registration.json").write_text(
        json.dumps(
            {
                "fps": speed,
                "tree": "assets/classic.png",
                "tree_size": list(tree.size),
                "pixels_per_tree_texel": PIXELS_PER_TEXEL,
                "frames": records,
            },
            indent=2,
        )
        + "\n"
    )
    return records


def pack_route(data, folder, route):
    """Keep one sprite rectangle per clip so the feeding hit box stays stable."""
    columns = 6
    strips = []
    top = 0
    metadata = {}
    for name in ("jump", "wait", "feed-start", "feed-land"):
        directory, records, _ = data[name]
        if name.startswith("feed-"):
            records = records[:14]  # 6 pickup frames and one 8-frame chewing cycle
        sizes = []
        for record in records:
            with Image.open(directory / record["png"]) as tile:
                sizes.append((tile.width // 2, tile.height // 2))
        left = min(r["x"] for r in records) - 2
        upper = min(r["y"] for r in records) - 2
        width = max(r["x"] + w for r, (w, _) in zip(records, sizes)) - left + 2
        height = max(r["y"] + h for r, (_, h) in zip(records, sizes)) - upper + 2
        atlas_width = min(columns, len(records)) * width
        rows = (len(records) + columns - 1) // columns
        strip = Image.new("RGBA", (atlas_width, rows * height))
        for index, record in enumerate(records):
            with Image.open(directory / record["png"]) as frame:
                full = Image.new("RGBA", (width * 2, height * 2))
                full.paste(frame, (2 * (record["x"] - left), 2 * (record["y"] - upper)))
                tile = full.resize((width, height), RESAMPLE.LANCZOS)
                strip.paste(tile, (index % columns * width, index // columns * height))
        strips.append(strip)
        metadata[name.replace("-", "_")] = {
            "left": left,
            "top": upper,
            "width": width,
            "height": height,
            "atlas_top": top,
            "columns": columns,
            "frames": len(records),
        }
        top += strip.height
    sheet = Image.new("RGBA", (max(strip.width for strip in strips), top))
    for strip, info in zip(strips, metadata.values()):
        sheet.paste(strip, (0, info["atlas_top"]))
    stem = folder / f"classic-spruce-{route}"
    sheet.save(stem.with_suffix(".png"), optimize=True)
    stem.with_suffix(".json").write_text(json.dumps(metadata, indent=2) + "\n")


def app_frame(tree, sprite, _position):
    stage = Image.new("RGBA", (720, STAGE_HEIGHT), PAPER)
    scene = Image.new("RGBA", (164, 200))
    scene.alpha_composite(tree.resize(APP_RECT, RESAMPLE.BILINEAR), (0, 13))
    scene.alpha_composite(sprite.resize(APP_RECT, RESAMPLE.BILINEAR), (0, 13))
    stage.alpha_composite(scene, (278, 81))
    return stage


def close_frame(tree, sprite, position):
    sx, sy = 164 / 597 * 6, 187 / 720 * 6
    half_w, half_h = 360 / sx, STAGE_HEIGHT / 2 / sy
    x = min(tree.width - half_w, max(half_w, position[0]))
    y = min(tree.height - half_h, max(half_h, position[1]))
    box = (x - half_w, y - half_h, x + half_w, y + half_h)
    stage = Image.new("RGBA", (720, STAGE_HEIGHT), PAPER)
    stage.alpha_composite(tree.resize(stage.size, RESAMPLE.BICUBIC, box))
    stage.alpha_composite(sprite.resize(stage.size, RESAMPLE.BICUBIC, tuple(2 * p for p in box)))
    return stage


def preview(tree, out, results, font_path):
    font = ImageFont.truetype(font_path, 15)
    command = [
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
        "17",
        "-pix_fmt",
        "yuv420p",
        "-metadata",
        "comment=Red Squirrel by MajorNightmare, CC BY 4.0, https://blendswap.com/blend/24348",
        "-movflags",
        "+faststart",
        str(out / "classic-spruce.mp4"),
    ]
    labels = {
        "wait": "Ожидание ореха",
        "feed-start": "Кормление на месте",
        "jump": "Прыжок",
        "feed-land": "Кормление после посадки",
    }
    with subprocess.Popen(command, stdin=subprocess.PIPE) as encoder:
        for builder, scale in ((app_frame, "96 DPI · 1:1"), (close_frame, "Крупный план · ×6")):
            for route, data in enumerate(results, 1):
                for clip in ("wait", "feed-start", "jump", "feed-land"):
                    directory, records, native_fps = data[clip]
                    title = f"Маршрут {route} · {labels[clip]}"
                    mid = ((216, 358), (365, 363), (265, 300))[route - 1]
                    if clip != "jump":
                        perch = records[0]["toe_positions"]["hindR"]
                        mid = (perch[0], perch[1] - 33)
                    video_frames = (
                        [records[0]] * 6
                        + [r for r in records for _ in range(FPS // native_fps)]
                        + [records[-1]] * 8
                    )
                    for record in video_frames:
                        with Image.open(directory / record["png"]) as tile:
                            layer = Image.new("RGBA", (tree.width * 2, tree.height * 2))
                            layer.paste(tile, (record["x"] * 2, record["y"] * 2))
                        encoder.stdin.write(
                            caption(builder(tree, layer, mid), title, scale, font).tobytes()
                        )
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("FFmpeg failed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tree", required=True, type=Path)
    parser.add_argument("--jump", required=True, type=Path)
    parser.add_argument("--perch", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--assets", type=Path, help="directory for the application's sprite sheets")
    parser.add_argument("--font", default="/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    tree = Image.open(args.tree).convert("RGBA")
    if tree.size != (597, 720):
        raise ValueError("Expected the original 597 × 720 classic.png")
    results = []
    for index, (launch, landing, mirror) in enumerate(ROUTES):
        start = affine_between(SOURCE_START, launch, mirror)
        end = affine_between(SOURCE_LAND, landing, mirror)
        mask = ImageChops.invert(foreground(tree, index)).resize(
            (tree.width * 2, tree.height * 2), RESAMPLE.BICUBIC
        )
        result = {}
        for clip, frames in clips(args.jump, args.perch, start, end).items():
            expected = {"jump": 36, "wait": 12, "feed-start": 22, "feed-land": 22}[clip]
            if len(frames) != expected:
                raise ValueError(f"Expected {expected} frames for {clip}, found {len(frames)}")
            directory = args.out / f"route-{index+1}" / clip
            fps = 24 if clip == "jump" else 12
            records = save_clip(tree, frames, mask, directory, fps)
            result[clip] = directory, records, fps
        results.append(result)
        if args.assets:
            args.assets.mkdir(parents=True, exist_ok=True)
            pack_route(result, args.assets, index + 1)
    preview(tree, args.out, results, args.font)


if __name__ == "__main__":
    main()
